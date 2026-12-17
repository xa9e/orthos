#[derive(Debug, Clone, Default)]
pub struct SuppressionOptions {
    pub inline_enabled: bool,
    pub file_rule_ids: BTreeSet<String>,
}

#[derive(Debug, Clone, Default)]
struct SuppressionIndex {
    file_rules: SuppressionRuleSet,
    line_rules: BTreeMap<usize, SuppressionRuleSet>,
    ignored_ranges: Vec<Range<usize>>,
    chat: Option<ChatGuards>,
}

impl SuppressionIndex {
    fn new(text: &str, line_index: &LineIndex<'_>, check: &CheckOptions) -> Self {
        let options = &check.suppressions;
        let mut index = Self {
            file_rules: SuppressionRuleSet::from_rule_ids(options.file_rule_ids.iter().cloned()),
            chat: (check.rule_filter.profile == Profile::Chat
                && check.rule_filter.include_rule_ids.is_empty()
                && check.rule_filter.statuses.is_empty())
                .then(ChatGuards::default),
            ..Self::default()
        };

        if !options.inline_enabled {
            return index;
        }

        let mut line_start = 0usize;
        for (line_zero, raw_line) in text.split_inclusive('\n').enumerate() {
            let line_no = line_zero + 1;
            let line = raw_line.trim_end_matches(['\r', '\n']);
            let line_end = line_start + line.len();

            for directive in parse_suppression_directives(line) {
                index.ignored_ranges.push((line_start + directive.start)..line_end);
                match directive.scope {
                    SuppressionScope::Line => {
                        index.add_line_rules(line_no, directive.rules);
                    }
                    SuppressionScope::NextLine => {
                        index.add_line_rules(line_no + 1, directive.rules);
                    }
                    SuppressionScope::File => {
                        index.file_rules.merge(directive.rules);
                    }
                }
            }

            line_start += raw_line.len();
        }

        if text.ends_with('\n') {
            let last_line = line_index.position(text.len()).line;
            index.line_rules.entry(last_line).or_default();
        }

        index
    }

    fn add_line_rules(&mut self, line: usize, rules: SuppressionRuleSet) {
        self.line_rules.entry(line).or_default().merge(rules);
    }

    fn is_suppressed(&self, rule: &Rule, ctx: &DetectorContext<'_>, issue: &Issue) -> bool {
        self.file_rules.matches(issue.rule_id.as_str())
            || self
                .line_rules
                .get(&issue.start.line)
                .is_some_and(|rules| rules.matches(issue.rule_id.as_str()))
            || self
                .ignored_ranges
                .iter()
                .any(|range| issue.span.start >= range.start && issue.span.start <= range.end)
            || self.chat.as_ref().is_some_and(|chat| chat.suppresses(rule, ctx, issue))
    }
}

#[derive(Debug, Clone, Default)]
enum SuppressionRuleSet {
    /// No rule is suppressed in this scope.
    #[default]
    None,
    /// Every rule is suppressed; no redundant rule list can coexist with it.
    All,
    /// Only these concrete rule ids are suppressed.
    Rules(BTreeSet<String>),
}

impl SuppressionRuleSet {
    fn from_rule_ids(rule_ids: impl IntoIterator<Item = String>) -> Self {
        let mut rules = BTreeSet::new();
        for rule_id in rule_ids {
            let normalized = rule_id.trim();
            if normalized.is_empty() {
                continue;
            }
            if normalized == "*" || normalized.eq_ignore_ascii_case("all") {
                return Self::All;
            }
            rules.insert(normalized.to_owned());
        }
        if rules.is_empty() {
            Self::None
        } else {
            Self::Rules(rules)
        }
    }

    fn merge(&mut self, other: Self) {
        match (&mut *self, other) {
            (Self::All, _) | (_, Self::None) => {}
            (slot, Self::All) => *slot = Self::All,
            (slot @ Self::None, rules @ Self::Rules(_)) => *slot = rules,
            (Self::Rules(existing), Self::Rules(incoming)) => existing.extend(incoming),
        }
    }

    fn matches(&self, rule_id: &str) -> bool {
        match self {
            Self::None => false,
            Self::All => true,
            Self::Rules(rules) => rules.contains(rule_id),
        }
    }
}

#[derive(Debug, Clone)]
struct SuppressionDirective {
    scope: SuppressionScope,
    rules: SuppressionRuleSet,
    start: usize,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum SuppressionScope {
    File,
    Line,
    NextLine,
}

fn parse_suppression_directives(line: &str) -> Vec<SuppressionDirective> {
    const DIRECTIVES: [(&str, SuppressionScope); 6] = [
        ("orthos-disable-next-line", SuppressionScope::NextLine),
        ("orthos-disable-line", SuppressionScope::Line),
        ("orthos-disable-file", SuppressionScope::File),
        ("rulang-lint-disable-next-line", SuppressionScope::NextLine),
        ("rulang-lint-disable-line", SuppressionScope::Line),
        ("rulang-lint-disable-file", SuppressionScope::File),
    ];

    let mut out = Vec::new();
    for (marker, scope) in DIRECTIVES {
        let Some(start) = line.find(marker) else {
            continue;
        };
        let tail = &line[start + marker.len()..];
        out.push(SuppressionDirective {
            scope,
            rules: parse_suppressed_rule_ids(tail),
            start,
        });
    }
    out
}

fn parse_suppressed_rule_ids(tail: &str) -> SuppressionRuleSet {
    let cleaned = tail
        .trim_start_matches(|ch: char| ch == ':' || ch == '=' || ch == '(' || ch.is_whitespace())
        .trim_end_matches(|ch: char| ch == ')' || ch == '-' || ch == '>' || ch.is_whitespace());

    if cleaned.is_empty() {
        return SuppressionRuleSet::All;
    }

    let ids = cleaned.split(|ch: char| {
        ch.is_whitespace() || matches!(ch, ',' | ';' | '[' | ']' | '(' | ')' | '{' | '}')
    });
    SuppressionRuleSet::from_rule_ids(ids.map(str::to_owned))
}
