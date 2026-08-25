#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NegationSpacingSuggestion {
    pub replacement: String,
    pub lexical_base: String,
}

pub fn split_negated_verb_candidate(
    token: &str,
    analyzer: &dyn MorphAnalyzer,
) -> Option<NegationSpacingSuggestion> {
    split_negated_verb_candidate_with_analyses(token, |surface| analyzer.analyze(surface))
        .map(|(suggestion, _)| suggestion)
}

pub fn split_negated_verb_candidate_with_analyses(
    token: &str,
    analyze: impl Fn(&str) -> Vec<MorphAnalysis>,
) -> Option<(NegationSpacingSuggestion, Vec<MorphAnalysis>)> {
    let normalized = lower_ru(token);
    let base = normalized.strip_prefix("не")?;
    if base.chars().count() < 2 || is_lexicalized_ne_verb(&normalized) {
        return None;
    }

    // A token already known to morphology must not be split merely because
    // removing не exposes a verbal homograph. This protects lexicalized
    // adjectives/participles such as `неприменёнными` and `нерешённой`.
    if !analyze(&normalized).is_empty() {
        return None;
    }

    let analyses = analyze(base);
    analyses
        .iter()
        .any(|analysis| is_separable_ne_base_pos(analysis.pos))
        .then(|| {
            (
                NegationSpacingSuggestion {
                    replacement: format!("не {}", match_case_after_ne(token, base)),
                    lexical_base: base.to_owned(),
                },
                analyses,
            )
        })
}

fn is_separable_ne_base_pos(pos: PartOfSpeech) -> bool {
    // Full participles need syntactic context (dependent words, contrast,
    // degree) to decide не/не-, so this token-local seed intentionally leaves
    // them to a richer rule.
    matches!(pos, PartOfSpeech::Verb | PartOfSpeech::Gerund)
}

fn is_lexicalized_ne_verb(value: &str) -> bool {
    matches!(
        value,
        "ненавидеть"
            | "ненавижу"
            | "ненавидишь"
            | "негодовать"
            | "нездоровиться"
            | "несдобровать"
            | "недоумевать"
            | "неистовствовать"
    )
}

fn match_case_after_ne(original: &str, lower_base: &str) -> String {
    let Some(prefix_end) = original.char_indices().nth(2).map(|(idx, _)| idx) else {
        return lower_base.to_owned();
    };
    let original_base = &original[prefix_end..];
    if original_base.chars().next().is_some_and(char::is_uppercase) {
        uppercase_first(lower_base)
    } else {
        lower_base.to_owned()
    }
}
