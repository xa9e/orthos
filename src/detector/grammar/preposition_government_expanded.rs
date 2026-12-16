#[derive(Debug)]
struct ExpandedPrepositionPattern {
    phrase: Vec<String>,
    expected_case: crate::morph::Case,
}

fn preposition_government_expanded_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    forms: &[String],
    message: &str,
) -> Result<Vec<Issue>> {
    let patterns = forms
        .iter()
        .map(|spec| parse_expanded_preposition_pattern(spec))
        .collect::<Result<Vec<_>>>()?;
    let core_seed = crate::morph::PrepositionGovernmentRegistry::russian_seed();
    let words = ctx.word_tokens();
    let mut out = Vec::new();
    let mut reported = BTreeSet::new();

    for pattern in &patterns {
        let core_exact = exact_core_preposition_owns_pattern(&core_seed, pattern);
        if pattern.phrase.is_empty() || words.len() <= pattern.phrase.len() {
            continue;
        }
        for start in 0..=words.len() - pattern.phrase.len() - 1 {
            let phrase_end = start + pattern.phrase.len();
            if !expanded_phrase_matches(ctx.text, words, start, &pattern.phrase) {
                continue;
            }
            let dependent = &words[phrase_end];
            if !only_whitespace_between(ctx.text, &words[phrase_end - 1], dependent) {
                continue;
            }
            if core_exact {
                if exact_core_conflict_is_already_modeled(
                    ctx,
                    &words[start],
                    dependent,
                    pattern.expected_case,
                ) {
                    continue;
                }
                if !expanded_governor_is_reliably_preposition(ctx, &words[start]) {
                    continue;
                }
            }
            let Some(evidence_end) =
                expanded_dependent_evidence_end(ctx, words, phrase_end, pattern.expected_case)
            else {
                continue;
            };
            let span = Span::new(words[start].span.start, words[evidence_end].span.end);
            if ctx.analysis.span_overlaps_grammar_opaque(span)
                || expanded_homonym_context_is_ambiguous(ctx, words, start, pattern, phrase_end)
            {
                continue;
            }
            if !reported.insert((span.start, span.end)) {
                continue;
            }

            // The case requirement is deterministic, but generating a safe edit
            // for a whole nominal group needs agreement-aware inflection.  Keep
            // this expanded layer diagnostic-only rather than risk a half-fix.
            out.push(mk_issue(rule, ctx, span, message.to_owned(), None));
        }
    }
    Ok(out)
}

fn parse_expanded_preposition_pattern(spec: &str) -> Result<ExpandedPrepositionPattern> {
    let (phrase, case) = spec.split_once("=>").ok_or_else(|| {
        anyhow::anyhow!(
            "invalid expanded preposition government form {spec:?}: expected phrase=>case"
        )
    })?;
    let phrase = phrase.split_whitespace().map(lower_ru).collect::<Vec<_>>();
    if phrase.is_empty() {
        return Err(anyhow::anyhow!(
            "invalid expanded preposition government form {spec:?}: empty phrase"
        ));
    }
    let expected_case = crate::morph::Case::parse(case.trim()).ok_or_else(|| {
        anyhow::anyhow!(
            "invalid expanded preposition government form {spec:?}: unknown case {:?}",
            case.trim()
        )
    })?;
    Ok(ExpandedPrepositionPattern {
        phrase,
        expected_case,
    })
}

fn exact_core_preposition_owns_pattern(
    core_seed: &crate::morph::PrepositionGovernmentRegistry,
    pattern: &ExpandedPrepositionPattern,
) -> bool {
    if pattern.phrase.len() != 1 {
        return false;
    }
    let entries = core_seed.lookup(&pattern.phrase[0]);
    !entries.is_empty()
        && entries
            .iter()
            .all(|entry| entry.allowed_cases.len() == 1 && entry.allows_case(pattern.expected_case))
}

fn exact_core_conflict_is_already_modeled(
    ctx: &DetectorContext<'_>,
    governor: &Token<'_>,
    dependent: &Token<'_>,
    expected_case: crate::morph::Case,
) -> bool {
    ctx.fact_store().government_frames().iter().any(|frame| {
        frame.kind == GovernmentFrameKind::Preposition
            && frame.governor.token.span == governor.span
            && frame.span.start == governor.span.start
            && frame.span.end >= dependent.span.end
            && frame.is_conflict()
            && frame.expected_cases.len() == 1
            && expanded_case_is_compatible(expected_case, frame.expected_cases[0])
    })
}

fn expanded_governor_is_reliably_preposition(
    ctx: &DetectorContext<'_>,
    governor: &Token<'_>,
) -> bool {
    let analyses = crate::morph::prefer_project_analyses(ctx.morph.analyze(governor.text));
    !analyses.is_empty()
        && analyses
            .iter()
            .all(|analysis| analysis.pos == PartOfSpeech::Preposition)
}

fn expanded_phrase_matches(
    text: &str,
    words: &[Token<'_>],
    start: usize,
    phrase: &[String],
) -> bool {
    for (offset, expected) in phrase.iter().enumerate() {
        let index = start + offset;
        if lower_ru(words[index].text) != *expected {
            return false;
        }
        if offset > 0 && !only_whitespace_between(text, &words[index - 1], &words[index]) {
            return false;
        }
    }
    true
}

fn only_whitespace_between(text: &str, left: &Token<'_>, right: &Token<'_>) -> bool {
    left.span.end <= right.span.start
        && text[left.span.end..right.span.start]
            .chars()
            .all(char::is_whitespace)
}

fn expanded_homonym_context_is_ambiguous(
    ctx: &DetectorContext<'_>,
    words: &[Token<'_>],
    start: usize,
    pattern: &ExpandedPrepositionPattern,
    dependent_index: usize,
) -> bool {
    let governor = pattern.phrase.join(" ");
    if matches!(governor.as_str(), "подобно" | "соответственно")
        && words
            .get(dependent_index + 1)
            .is_some_and(|token| lower_ru(token.text) == "как")
    {
        return true;
    }

    // `в силу` is also a lexicalized resultative phrase: `вступил в силу
    // новый закон`, `ввели в силу закон`.  In those constructions the
    // following nominative/accusative is not governed by the derived
    // preposition at all.  Restrict the exclusion to the well-defined
    // resultative verb lemmas so genuine `действует в силу закона` remains
    // checkable.
    governor == "в силу" && expanded_v_silu_resultative_context(ctx, words, start)
}

fn expanded_v_silu_resultative_context(
    ctx: &DetectorContext<'_>,
    words: &[Token<'_>],
    start: usize,
) -> bool {
    let Some(previous) = start.checked_sub(1).and_then(|index| words.get(index)) else {
        return false;
    };
    crate::morph::prefer_project_analyses(ctx.morph.analyze(previous.text))
        .iter()
        .filter(|analysis| matches!(analysis.pos, PartOfSpeech::Verb | PartOfSpeech::Participle))
        .map(|analysis| lower_ru(&analysis.lemma))
        .any(|lemma| {
            matches!(
                lemma.as_str(),
                "ввести"
                    | "вводить"
                    | "вступить"
                    | "вступать"
                    | "привести"
                    | "приводить"
                    | "войти"
                    | "входить"
            )
        })
}

fn expanded_dependent_evidence_end(
    ctx: &DetectorContext<'_>,
    words: &[Token<'_>],
    dependent_index: usize,
    expected_case: crate::morph::Case,
) -> Option<usize> {
    let dependent = words.get(dependent_index)?;
    let analyses = crate::morph::prefer_project_analyses(ctx.morph.analyze(dependent.text));
    if !analyses.is_empty() {
        return expanded_dependent_is_reliably_wrong(&analyses, expected_case)
            .then_some(dependent_index);
    }

    // Two adjacent nouns are not necessarily one nominal group: in
    // "вопреки прогнозу дождь закончился", the second noun is the subject.
    // Require a plausible full adjective as the first unknown token, then
    // corroborate its case with the following nominal head. Suffix evidence
    // alone is deliberately weaker than a dictionary analysis.
    let surface = lower_ru(dependent.text);
    if !["ыми", "ими", "ую", "юю", "ому", "ему", "ого", "его", "ая", "яя",
        "ые", "ие", "ое", "ее", "ых", "их", "ый", "ий"]
        .iter()
        .any(|suffix| surface.ends_with(suffix))
    {
        return None;
    }
    let first_cases = expanded_surface_case_candidates(dependent.text)?;
    let next_index = dependent_index + 1;
    let next = words.get(next_index)?;
    if !only_whitespace_between(ctx.text, dependent, next) {
        return None;
    }
    let next_analyses = crate::morph::prefer_project_analyses(ctx.morph.analyze(next.text));
    if !next_analyses.is_empty()
        && !next_analyses.iter().all(|analysis| analysis.pos == PartOfSpeech::Noun)
    {
        return None;
    }
    let second_cases = expanded_token_case_candidates(ctx, next)?;
    let shared_cases = first_cases
        .intersection(&second_cases)
        .copied()
        .collect::<Vec<_>>();
    if shared_cases.is_empty()
        || shared_cases
            .iter()
            .copied()
            .any(|observed| expanded_case_is_compatible(expected_case, observed))
    {
        return None;
    }
    Some(next_index)
}

fn expanded_token_case_candidates(
    ctx: &DetectorContext<'_>,
    token: &Token<'_>,
) -> Option<BTreeSet<crate::morph::Case>> {
    let analyses = crate::morph::prefer_project_analyses(ctx.analysis.raw_surface_readings(token.text).into_owned());
    if analyses.is_empty() {
        return expanded_surface_case_candidates(token.text);
    }
    if analyses.iter().any(|analysis| {
        !matches!(
            analysis.pos,
            PartOfSpeech::Noun
                | PartOfSpeech::Pronoun
                | PartOfSpeech::Adjective
                | PartOfSpeech::Numeral
                | PartOfSpeech::Participle
        )
    }) {
        return None;
    }
    analyses
        .iter()
        .map(|analysis| analysis.features.case)
        .collect::<Option<BTreeSet<_>>>()
}

fn expanded_surface_case_candidates(surface: &str) -> Option<BTreeSet<crate::morph::Case>> {
    use crate::morph::Case;

    let word = lower_ru(surface);
    if word.chars().count() < 3 || !word.chars().all(|ch| ch.is_alphabetic()) {
        return None;
    }

    let cases = if word.ends_with("ыми") || word.ends_with("ими") {
        vec![Case::Instrumental]
    } else if word.ends_with("ую") || word.ends_with("юю") {
        vec![Case::Accusative]
    } else if word.ends_with("ому") || word.ends_with("ему") {
        vec![Case::Dative]
    } else if word.ends_with("ого") || word.ends_with("его") {
        vec![Case::Genitive, Case::Accusative]
    } else if word.ends_with("ая") || word.ends_with("яя") {
        vec![Case::Nominative]
    } else if word.ends_with("ые") || word.ends_with("ие") {
        vec![Case::Nominative, Case::Accusative]
    } else if word.ends_with("ое") || word.ends_with("ее") {
        vec![Case::Nominative, Case::Accusative, Case::Prepositional]
    } else if word.ends_with("ых") || word.ends_with("их") {
        vec![Case::Genitive, Case::Accusative, Case::Prepositional]
    } else if word.ends_with("ами") || word.ends_with("ями") {
        vec![Case::Instrumental]
    } else if word.ends_with("ам") || word.ends_with("ям") {
        vec![Case::Dative]
    } else if word.ends_with("ах") || word.ends_with("ях") {
        vec![Case::Prepositional]
    } else if word.ends_with("ию") {
        vec![Case::Dative, Case::Accusative]
    } else if word.ends_with('у') || word.ends_with('ю') {
        vec![
            Case::Dative,
            Case::Accusative,
            Case::Locative,
            Case::Partitive,
        ]
    } else if word.ends_with("ый") || word.ends_with("ий") {
        vec![Case::Nominative, Case::Accusative]
    } else {
        return None;
    };
    Some(cases.into_iter().collect())
}

fn expanded_dependent_is_reliably_wrong(
    analyses: &[crate::morph::MorphAnalysis],
    expected_case: crate::morph::Case,
) -> bool {
    if analyses.is_empty()
        || analyses.iter().any(|analysis| {
            !matches!(
                analysis.pos,
                PartOfSpeech::Noun
                    | PartOfSpeech::Pronoun
                    | PartOfSpeech::Adjective
                    | PartOfSpeech::Numeral
                    | PartOfSpeech::Participle
            )
        })
    {
        return false;
    }

    let cases = analyses
        .iter()
        .map(|analysis| analysis.features.case)
        .collect::<Option<Vec<_>>>();
    let Some(cases) = cases else {
        return false;
    };
    !cases
        .into_iter()
        .any(|observed| expanded_case_is_compatible(expected_case, observed))
}

fn expanded_case_is_compatible(expected: crate::morph::Case, observed: crate::morph::Case) -> bool {
    expected == observed
        || (expected == crate::morph::Case::Genitive && observed == crate::morph::Case::Partitive)
        || (expected == crate::morph::Case::Prepositional
            && observed == crate::morph::Case::Locative)
}
