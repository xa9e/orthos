/// One bounded composition: insert a space and the missing soft sign in
/// -ешь / -ёшь / -ишь, including their reflexives. Preserve all input letters,
/// including the user's choice of е or ё. Do not generate arbitrary edits.
fn restore_negated_soft_sign(token: &str) -> Option<String> {
    if !matches!(token.get(.."не".len()), Some("не" | "Не" | "НЕ"))
        || token.len() > 128
        || !token.chars().all(|c| matches!(c, 'А'..='я' | 'Ё' | 'ё'))
    {
        return None;
    }
    let uppercase = token.chars().all(char::is_uppercase);
    if !uppercase && token.chars().skip(1).any(char::is_uppercase) {
        return None;
    }
    let lower = lower_ru(token);
    let stem = lower.strip_suffix("ся").unwrap_or(&lower);
    if !["еш", "ёш", "иш"]
        .iter()
        .any(|ending| stem.ends_with(ending))
    {
        return None;
    }
    // Russian Cyrillic letters have the same byte widths in both cases.
    let mut restored = token.to_owned();
    restored.insert(stem.len(), if uppercase { 'Ь' } else { 'ь' });
    Some(restored)
}

fn ne_opencorpora_reading(analysis: &MorphAnalysis) -> bool {
    analysis
        .source_id
        .as_ref()
        .is_some_and(|id| id.as_str() == "opencorpora")
}

fn ne_indicative_second_singular(analysis: &MorphAnalysis) -> bool {
    // OpenCorpora has VERB|2per|sing|indc|pres/futr, not necessarily an
    // explicit verb_form=finite. Require the actual finite inflection.
    let f = &analysis.features;
    analysis.pos == PartOfSpeech::Verb
        && f.person == Some(Person::Second)
        && f.number == Some(Number::Singular)
        && f.mood == Some(Mood::Indicative)
        && matches!(f.tense, Some(Tense::Present | Tense::Future))
        && matches!(f.verb_form, None | Some(VerbForm::Finite))
        && !analysis.has_grammeme(Grammeme::ProperName)
        && !analysis.has_grammeme(Grammeme::Impersonal)
}

/// For the interactive detector only. Never infer a corrected predicate in
/// syntax recovery: it would let an unconfirmed suggestion license other fixes.
pub(crate) fn review_negated_second_person(
    subject: &str,
    token: &str,
    analyzer: &dyn MorphAnalyzer,
) -> Option<NegationSpacingSuggestion> {
    if !matches!(subject, "ты" | "Ты" | "ТЫ") || !analyzer.has_large_opencorpora() {
        return None;
    }
    let restored = restore_negated_soft_sign(token)?;
    let normalized = lower_ru(token);
    let whole = lower_ru(&restored);
    // KEEP wins on a known input. A known whole-word repair also outranks a
    // split: «недосыпаеш» may mean «недосыпаешь», NOT «не досыпаешь».
    // A known unedited remainder is not evidence for adding another letter.
    if !analyzer.analyze(&normalized).is_empty()
        || !analyzer.analyze(&whole).is_empty()
        || !analyzer.analyze(normalized.strip_prefix("не")?).is_empty()
    {
        return None;
    }
    let base = whole.strip_prefix("не")?;
    let readings = analyzer.analyze(base);
    let mut proven = false;
    for analysis in &readings {
        // An explicit ё must agree with the dictionary, even when the lookup
        // bucket folds е/ё. Never silently fix a second vowel.
        if base.contains('ё') && lower_ru(&analysis.form) != base {
            return None;
        }
        // In «ты не знаешь» a parenthetical CONJ|Prnt (знаешь,
        // понимаешь) is not a competing predicate. It cannot prove one.
        if analysis.pos == PartOfSpeech::Conjunction && analysis.has("Prnt") {
            continue;
        }
        if !ne_indicative_second_singular(analysis) {
            return None;
        }
        proven |= ne_opencorpora_reading(analysis);
    }
    if !proven
        || !analyzer.analyze(subject).iter().any(|a| {
            ne_opencorpora_reading(a)
                && a.pos == PartOfSpeech::Pronoun
                && a.features.case == Some(Case::Nominative)
                && a.features.number == Some(Number::Singular)
                && a.features.person == Some(Person::Second)
        })
        || !analyzer.has_large_opencorpora()
    {
        return None;
    }
    Some(NegationSpacingSuggestion {
        replacement: separate_ne_preserving_case(&restored),
        lexical_base: base.to_owned(),
    })
}
