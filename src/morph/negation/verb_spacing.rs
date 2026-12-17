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
    // Called for every word, including once more during predicate recovery.
    // Only lower-case and query morphology for a possible Cyrillic prefix.
    if !matches!(token.get(.."не".len()), Some("не" | "Не" | "НЕ" | "нЕ")) {
        return None;
    }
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
                    replacement: separate_ne_preserving_case(token),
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

fn separate_ne_preserving_case(token: &str) -> String {
    // The only edit is one space. Never lowercase «Не» or turn «НЕЗНАЕШЬ»
    // into «не Знаешь». The caller already checked the two-letter prefix.
    let mut result = token.to_owned();
    result.insert("не".len(), ' ');
    result
}
