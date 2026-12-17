fn numeric_separator_context(text: &str, mark_idx: usize, next_idx: usize) -> bool {
    let prev_digit = char_before(text, mark_idx).is_some_and(|(_, ch)| ch.is_ascii_digit());
    let next_digit = char_after(text, next_idx).is_some_and(|(_, ch)| ch.is_ascii_digit());
    prev_digit && next_digit
}

fn abbreviation_context(text: &str, dot_idx: usize, next_idx: usize) -> bool {
    let Some((_, previous)) = char_before(text, dot_idx) else { return false; };
    let Some((_, next)) = char_after(text, next_idx) else { return false; };
    if !previous.is_alphabetic() || !next.is_uppercase() {
        return false;
    }

    // Narrow the legacy exception only for Cyrillic prose. Other scripts
    // and mixed notation retain their existing conservative behavior.
    let word = text[..dot_idx].rsplit(|ch: char| !ch.is_alphabetic()).next().unwrap_or("");
    if !is_cyrillic(next) || !word.chars().all(is_cyrillic) {
        return true;
    }
    let mut letters = word.chars();
    let initial = letters.next().is_some_and(char::is_uppercase) && letters.next().is_none();
    initial || crate::text::is_known_dotted_abbreviation_word(&lower_ru(word))
}

fn is_closing_punctuation(ch: char) -> bool {
    matches!(ch, ')' | ']' | '}' | '»' | '”')
}

fn parse_delimiter_pairs(raw_pairs: &[String]) -> Vec<(char, char)> {
    if raw_pairs.is_empty() {
        return vec!['(', '[', '{', '«']
            .into_iter()
            .zip([')', ']', '}', '»'])
            .collect();
    }
    raw_pairs
        .iter()
        .filter_map(|pair| {
            let mut chars = pair.chars().filter(|ch| !ch.is_whitespace());
            Some((chars.next()?, chars.next()?))
        })
        .collect()
}

fn span_touches_identifier_underscore(text: &str, span: Span) -> bool {
    text[..span.start].ends_with('_') || text[span.end..].starts_with('_')
}

/// Immutable compiled data scoped to one checker's validated corpus.
#[derive(Debug, Default)]
pub(crate) struct PreparedRuleData {
    regexes: HashMap<String, Regex>,
    replacements: HashMap<Vec<String>, HashMap<String, String>>,
    // Negative evidence only. A generated correction must not itself be a
    // known error, even when its exact detector is disabled for ablation.
    invalid_spellings: HashSet<String>,
}

impl PreparedRuleData {
    pub(crate) fn new(rules: &[Rule]) -> Self {
        let mut prepared = Self::default();
        for rule in rules {
            let forms = match &rule.detector {
                Detector::Regex { pattern, .. } => {
                    // Keep the existing execution-time error for invalid patterns.
                    if let Ok(regex) = Regex::new(pattern) {
                        prepared.regexes.insert(pattern.clone(), regex);
                    }
                    None
                }
                Detector::ConfusableTokens { forms, .. }
                | Detector::PhraseMap { forms, .. }
                | Detector::AfterEventPoCaseBasic { forms, .. } => Some(forms),
                Detector::SibilantOYoAdjectiveFamily { families, .. } => Some(families),
                Detector::FullParticipleDoubleNBasic { safe_replacements, .. } => Some(safe_replacements),
                _ => None,
            };
            if let Some(forms) = forms {
                let map = prepared.replacements.entry(forms.clone()).or_insert_with(|| parse_replacement_map(forms));
                if rule.is_trusted_auto_fix_policy()
                    && matches!(rule.detector, Detector::ConfusableTokens { .. })
                {
                    prepared.invalid_spellings.extend(map.keys().cloned());
                }
            }
        }
        prepared
    }

    pub(crate) fn regex(&self, pattern: &str) -> Option<&Regex> {
        self.regexes.get(pattern)
    }

    pub(crate) fn replacement_map(&self, forms: &[String]) -> Option<&HashMap<String, String>> {
        self.replacements.get(forms)
    }
}

fn prepared_replacement_map<'a>(
    ctx: &'a DetectorContext<'_>,
    values: &[String],
) -> std::borrow::Cow<'a, HashMap<String, String>> {
    match ctx.analysis.prepared_rules().and_then(|rules| rules.replacement_map(values)) {
        Some(map) => std::borrow::Cow::Borrowed(map),
        None => std::borrow::Cow::Owned(parse_replacement_map(values)),
    }
}

fn parse_replacement_map(values: &[String]) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for value in values {
        if let Some((bad, good)) = value.split_once("=>") {
            map.insert(lower_ru(bad.trim()), good.trim().to_string());
        }
    }
    map
}

fn match_case(original: &str, replacement: &str) -> String {
    if original.chars().all(|ch| !ch.is_lowercase()) {
        replacement.to_uppercase()
    } else if original.chars().next().is_some_and(|ch| ch.is_uppercase()) {
        uppercase_first(replacement)
    } else {
        replacement.to_string()
    }
}

fn replace_suffix(word: &str, suffix: &str, replacement: &str) -> String {
    let lower = lower_ru(word);
    if !lower.ends_with(suffix) {
        return word.to_string();
    }
    let stem_bytes = word.len() - suffix.len();
    format!("{}{}", &word[..stem_bytes], replacement)
}


fn phrase_boundary(text: &str, start: usize, end: usize) -> bool {
    let left_ok = start == 0
        || char_before(text, start).is_some_and(|(_, ch)| !ch.is_alphabetic());
    let right_ok = end >= text.len()
        || char_after(text, end).is_some_and(|(_, ch)| !ch.is_alphabetic());
    left_ok && right_ok
}


fn word_tokens_in_span<'a>(tokens: &'a [Token<'a>], span: Span) -> Vec<&'a Token<'a>> {
    tokens
        .iter()
        .filter(|token| {
            token.kind == TokenKind::Word
                && token.span.start >= span.start
                && token.span.end <= span.end
        })
        .collect()
}

fn token_has_unambiguous_pos(
    token: &Token<'_>,
    morph: &dyn MorphAnalyzer,
    pos: PartOfSpeech,
) -> bool {
    let analyses = morph.analyze(token.text);
    !analyses.is_empty() && analyses.iter().all(|analysis| analysis.pos == pos)
}

fn token_is_unambiguous_numeral(token: &Token<'_>, morph: &dyn MorphAnalyzer) -> bool {
    token_has_unambiguous_pos(token, morph, PartOfSpeech::Numeral)
}

fn token_is_known_numeral_component(token: &Token<'_>, morph: &dyn MorphAnalyzer) -> bool {
    morph.analyze(token.text).iter().any(|analysis| {
        analysis.pos == PartOfSpeech::Numeral
            && (numeral_component_class_for_surface(token.text) != NumeralComponentClass::Unknown
                || numeral_component_class_for_surface(&analysis.lemma)
                    != NumeralComponentClass::Unknown)
    })
}
