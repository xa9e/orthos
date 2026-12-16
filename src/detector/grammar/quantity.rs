fn numeral_noun_agreement_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    quantity_government_frame_detector(
        rule,
        ctx,
        message,
        QuantityFrameShape::AdjacentSingleNumeral,
    )
}

fn numeral_nominal_group_agreement_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    quantity_government_frame_detector(
        rule,
        ctx,
        message,
        QuantityFrameShape::SingleNumeralGroup,
    )
}

fn compound_numeral_nominal_group_agreement_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    quantity_government_frame_detector(
        rule,
        ctx,
        message,
        QuantityFrameShape::CompoundNumeral(2),
    )
}

fn typed_compound_numeral_nominal_group_agreement_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    quantity_government_frame_detector(
        rule,
        ctx,
        message,
        QuantityFrameShape::CompoundNumeral(3),
    )
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum QuantityFrameShape {
    AdjacentSingleNumeral,
    SingleNumeralGroup,
    CompoundNumeral(usize),
}

fn quantity_government_frame_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
    shape: QuantityFrameShape,
) -> Result<Vec<Issue>> {
    let mut out = Vec::new();
    let mut reported = BTreeSet::new();

    for frame in ctx
        .fact_store()
        .government_frames()
        .iter()
        .filter(|frame| frame.kind == GovernmentFrameKind::Numeral)
    {
        if ctx.analysis.span_overlaps_grammar_opaque(frame.span) {
            continue;
        }
        if !frame.is_conflict() {
            continue;
        }
        if !quantity_frame_matches_shape(frame, ctx.tokens(), ctx.morph, shape) {
            continue;
        }
        if !reported.insert((frame.span.start, frame.span.end, frame.governor.token.span.start)) {
            continue;
        }
        let mut issue = mk_issue(rule, ctx, frame.span, message.to_owned(), None);
        issue.proof = Some(government_frame_proof(frame));
        issue.replacement = government_frame_replacement(ctx, frame);
        out.push(issue);
    }

    Ok(out)
}

fn quantity_frame_matches_shape<'a>(
    frame: &GovernmentFrame<'a>,
    tokens: &[Token<'a>],
    morph: &dyn MorphAnalyzer,
    shape: QuantityFrameShape,
) -> bool {
    let words = word_tokens_in_span(tokens, frame.span);
    let Some(last) = words.last() else { return false; };
    if last.span != frame.dependent.token.span {
        return false;
    }

    if bounded_range_frame_word_count(&words, frame).is_some() {
        return match shape {
            QuantityFrameShape::AdjacentSingleNumeral => {
                words.len() == 2 && !following_noun_extends_modifier_group(tokens, frame, morph)
            }
            QuantityFrameShape::SingleNumeralGroup => words.len() > 2,
            QuantityFrameShape::CompoundNumeral(_) => false,
        };
    }

    let Some(numeral_prefix_len) = governing_numeral_prefix_len(&words, frame, morph) else {
        return false;
    };
    if words
        .get(numeral_prefix_len)
        .is_some_and(|token| token_is_known_numeral_component(token, morph))
    {
        return false;
    }
    if matches!(shape, QuantityFrameShape::CompoundNumeral(_))
        && preceding_word_is_known_numeral_component(tokens, frame.span, morph)
    {
        return false;
    }

    match shape {
        QuantityFrameShape::AdjacentSingleNumeral => {
            numeral_prefix_len == 1
                && words.len() == 2
                && !following_noun_extends_modifier_group(tokens, frame, morph)
        }
        QuantityFrameShape::SingleNumeralGroup => numeral_prefix_len == 1 && words.len() > 2,
        QuantityFrameShape::CompoundNumeral(expected_len) => numeral_prefix_len == expected_len,
    }
}

fn bounded_range_frame_word_count(
    words: &[&Token<'_>],
    frame: &GovernmentFrame<'_>,
) -> Option<usize> {
    let first = *words.first()?;
    if first.span.start != frame.span.start {
        return None;
    }
    let (_, upper) = bounded_numeral_range_endpoints(first)?;
    (upper.span == frame.governor.token.span).then_some(words.len())
}

fn following_noun_extends_modifier_group(
    tokens: &[Token<'_>],
    frame: &GovernmentFrame<'_>,
    morph: &dyn MorphAnalyzer,
) -> bool {
    let Some(dependent_index) = tokens
        .iter()
        .position(|token| token.span == frame.dependent.token.span)
    else {
        return false;
    };
    let Some(next) = tokens[dependent_index + 1..]
        .iter()
        .find(|token| token.kind != TokenKind::Whitespace)
    else {
        return false;
    };
    if next.kind != TokenKind::Word {
        return false;
    }

    let dependent_is_modifier = morph.analyze(frame.dependent.token.text).iter().any(|analysis| {
        matches!(
            analysis.pos,
            PartOfSpeech::Adjective | PartOfSpeech::Participle | PartOfSpeech::Pronoun
        )
    });
    let next_is_noun = morph
        .analyze(next.text)
        .iter()
        .any(|analysis| analysis.pos == PartOfSpeech::Noun);
    dependent_is_modifier && next_is_noun
}

fn governing_numeral_prefix_len<'a>(
    words: &[&Token<'a>],
    frame: &GovernmentFrame<'a>,
    morph: &dyn MorphAnalyzer,
) -> Option<usize> {
    let governor_position = words
        .iter()
        .position(|token| token.span == frame.governor.token.span)?;
    let prefix = &words[..=governor_position];
    if prefix.len() == 1 {
        return token_is_known_numeral_component(prefix[0], morph).then_some(1);
    }
    let classes = prefix.iter().map(|token| {
        crate::syntax::compound_component_readings(
            token.text,
            crate::morph::prefer_project_analyses(morph.analyze(token.text)),
        ).map(|(class, _)| class)
    }).collect::<Option<Vec<_>>>()?;
    classes.windows(2)
        .all(|pair| numeral_component_classes_can_compose(pair[0], pair[1]))
        .then_some(prefix.len())
}

fn preceding_word_is_known_numeral_component<'a>(
    tokens: &[Token<'a>],
    span: Span,
    morph: &dyn MorphAnalyzer,
) -> bool {
    let words_in_span = word_tokens_in_span(tokens, span);
    let Some(&first_word) = words_in_span.first() else {
        return false;
    };
    let first_start = first_word.span.start;
    tokens
        .iter()
        .take_while(|token| token.span.start < first_start)
        .filter(|token| token.kind == TokenKind::Word)
        .last()
        .is_some_and(|token| token_is_known_numeral_component(token, morph))
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum ExpandedNumeralSeedKind {
    Simple,
    TwentyOneToTwentyFive,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct ExpandedNumeralSeed {
    start_index: usize,
    governor_index: usize,
    kind: ExpandedNumeralSeedKind,
}

fn numeral_government_expanded_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let tokens = ctx.tokens();
    let mut out = Vec::new();
    let mut reported = BTreeSet::new();

    for start_index in 0..tokens.len() {
        let Some(seed) = expanded_numeral_seed(tokens, start_index) else {
            continue;
        };
        let marker_requires_genitive = expanded_genitive_marker_before(tokens, seed.start_index);
        if seed.kind == ExpandedNumeralSeedKind::TwentyOneToTwentyFive
            && marker_requires_genitive
        {
            // Oblique compound-numeral inflection is intentionally left to A14.
            continue;
        }

        let governor = &tokens[seed.governor_index];
        let governor_surface = lower_ru(governor.text);
        if !expanded_group_has_measurement_or_technical_boundary(tokens, seed.governor_index, ctx.morph)
            && let Some((expected_case, expected_number)) = expanded_modifier_expectation(
                &governor_surface,
                seed.kind,
                marker_requires_genitive,
            )
            && let Some((modifier_index, expected, observed)) = expanded_modifier_conflict_after(
                tokens,
                seed.governor_index,
                ctx.morph,
                expected_case,
                expected_number,
            )
        {
            let modifier = &tokens[modifier_index];
            let span = Span::new(tokens[seed.start_index].span.start, modifier.span.end);
            if !ctx.analysis.span_overlaps_grammar_opaque(span)
                && reported.insert((span.start, span.end, seed.governor_index))
            {
                out.push(expanded_quantity_issue(
                    rule,
                    ctx,
                    span,
                    message,
                    (governor, modifier, 1, "quantified_modifier"),
                    (expected, observed),
                    "modifier-government",
                ));
            }
            continue;
        }

        let Some((head_index, modifier_count)) =
            expanded_quantified_head_after(tokens, seed.governor_index, ctx.morph)
        else {
            continue;
        };
        let head = &tokens[head_index];
        let span = Span::new(tokens[seed.start_index].span.start, head.span.end);
        if ctx.analysis.span_overlaps_grammar_opaque(span) {
            continue;
        }

        let noun_readings = ctx
            .morph
            .analyze(head.text)
            .into_iter()
            .filter(|analysis| analysis.pos == PartOfSpeech::Noun)
            .collect::<Vec<_>>();
        if noun_readings.is_empty()
            || expanded_quantity_head_is_measurement_unit(head.text, &noun_readings)
            || expanded_quantity_head_is_proper_name_only(&noun_readings)
        {
            continue;
        }

        if expanded_existing_numeral_conflict(ctx, head.span) {
            // Existing numeral_noun / nominal-group seeds already own this conflict.
            continue;
        }

        let numeral_readings = ctx
            .morph
            .analyze(governor.text)
            .into_iter()
            .filter(|analysis| analysis.pos == PartOfSpeech::Numeral)
            .collect::<Vec<_>>();

        if marker_requires_genitive {
            if expanded_surface_is_citation_simple_cardinal(&governor_surface) {
                let genitive_readings = numeral_readings
                    .iter()
                    .filter(|analysis| analysis.features.case == Some(crate::morph::Case::Genitive))
                    .cloned()
                    .collect::<Vec<_>>();
                if genitive_readings.is_empty() {
                    let observed = expanded_observed_cases(&numeral_readings);
                    if reported.insert((span.start, span.end, seed.governor_index)) {
                        out.push(expanded_quantity_issue(
                            rule,
                            ctx,
                            span,
                            message,
                            (governor, head, modifier_count, "quantified_head"),
                            (
                                vec!["case=Genitive".to_owned()],
                                if observed.is_empty() {
                                    vec![format!("surface={}", governor.text)]
                                } else {
                                    observed
                                },
                            ),
                            "quantitative-marker-case",
                        ));
                    }
                    continue;
                }
                if expanded_check_is_incompatible(&genitive_readings, &noun_readings) {
                    let (expected, observed) = expanded_expected_observed(&genitive_readings, &noun_readings);
                    if reported.insert((span.start, span.end, seed.governor_index)) {
                        out.push(expanded_quantity_issue(
                            rule,
                            ctx,
                            span,
                            message,
                            (governor, head, modifier_count, "quantified_head"),
                            (expected, observed),
                            "genitive-quantity-group",
                        ));
                    }
                }
                continue;
            }

            if expanded_surface_is_supported_genitive_cardinal(&governor_surface) {
                if expanded_noun_conflicts_with_case_number(
                    &noun_readings,
                    crate::morph::Case::Genitive,
                    crate::morph::Number::Plural,
                )
                    && reported.insert((span.start, span.end, seed.governor_index))
                {
                    out.push(expanded_quantity_issue(
                        rule,
                        ctx,
                        span,
                        message,
                        (governor, head, modifier_count, "quantified_head"),
                        (
                            vec!["case=Genitive".to_owned(), "number=Plural".to_owned()],
                            expanded_observed_case_number(&noun_readings),
                        ),
                        "genitive-quantity-group",
                    ));
                }
                continue;
            }
        }

        if !numeral_readings.is_empty() {
            if expanded_check_is_incompatible(&numeral_readings, &noun_readings) {
                let (expected, observed) = expanded_expected_observed(&numeral_readings, &noun_readings);
                if reported.insert((span.start, span.end, seed.governor_index)) {
                    out.push(expanded_quantity_issue(
                        rule,
                        ctx,
                        span,
                        message,
                        (governor, head, modifier_count, "quantified_head"),
                        (expected, observed),
                        "simple-cardinal-head",
                    ));
                }
            }
            continue;
        }

        let Some((expected_case, expected_number)) =
            expanded_surface_default_expectation(&governor_surface, seed.kind)
        else {
            continue;
        };
        if expanded_noun_conflicts_with_case_number(&noun_readings, expected_case, expected_number)
            && reported.insert((span.start, span.end, seed.governor_index))
        {
            out.push(expanded_quantity_issue(
                rule,
                ctx,
                span,
                message,
                (governor, head, modifier_count, "quantified_head"),
                (
                    vec![
                        format!("case={expected_case:?}"),
                        format!("number={expected_number:?}"),
                    ],
                    expanded_observed_case_number(&noun_readings),
                ),
                "surface-cardinal-fallback",
            ));
        }
    }

    Ok(out)
}

fn expanded_numeral_seed(tokens: &[Token<'_>], start_index: usize) -> Option<ExpandedNumeralSeed> {
    let token = tokens.get(start_index)?;
    if token.kind != TokenKind::Word {
        return None;
    }
    if expanded_preceded_by_range_separator(tokens, start_index) {
        return None;
    }
    if expanded_previous_plain_word(tokens, start_index).is_some_and(|previous| {
        numeral_component_class_for_surface(previous.text) != NumeralComponentClass::Unknown
    }) {
        return None;
    }

    let surface = lower_ru(token.text);
    if surface == "двадцать"
        && let Some(next_index) = expanded_next_plain_word(tokens, start_index)
        && expanded_surface_is_21_25_tail(&lower_ru(tokens[next_index].text))
    {
        return Some(ExpandedNumeralSeed {
            start_index,
            governor_index: next_index,
            kind: ExpandedNumeralSeedKind::TwentyOneToTwentyFive,
        });
    }

    (expanded_surface_is_citation_simple_cardinal(&surface)
        || expanded_surface_is_supported_genitive_cardinal(&surface))
    .then_some(ExpandedNumeralSeed {
        start_index,
        governor_index: start_index,
        kind: ExpandedNumeralSeedKind::Simple,
    })
}

fn expanded_quantified_head_after(
    tokens: &[Token<'_>],
    governor_index: usize,
    morph: &dyn MorphAnalyzer,
) -> Option<(usize, usize)> {
    let mut current = expanded_next_plain_word(tokens, governor_index)?;
    let first_surface = lower_ru(tokens[current].text);
    if expanded_fractional_cue(&first_surface) {
        return None;
    }

    for modifier_count in 0..=3 {
        let token = tokens.get(current)?;
        if token.kind != TokenKind::Word {
            return None;
        }
        let analyses = morph.analyze(token.text);
        let has_noun = analyses.iter().any(|analysis| analysis.pos == PartOfSpeech::Noun);
        let has_modifier = analyses.iter().any(|analysis| {
            matches!(
                analysis.pos,
                PartOfSpeech::Adjective | PartOfSpeech::Participle | PartOfSpeech::Pronoun
            )
        }) || (analyses.is_empty() && expanded_surface_modifier_number(token.text).is_some());
        if has_noun && !has_modifier {
            return Some((current, modifier_count));
        }
        if !has_modifier || modifier_count == 3 {
            return has_noun.then_some((current, modifier_count));
        }
        let Some(next) = expanded_next_plain_word(tokens, current) else {
            return has_noun.then_some((current, modifier_count));
        };
        current = next;
    }
    None
}

fn expanded_modifier_expectation(
    surface: &str,
    kind: ExpandedNumeralSeedKind,
    marker_requires_genitive: bool,
) -> Option<(Option<crate::morph::Case>, crate::morph::Number)> {
    use crate::morph::{Case, Number};

    if marker_requires_genitive
        && (expanded_surface_is_supported_genitive_cardinal(surface)
            || expanded_surface_is_citation_simple_cardinal(surface))
    {
        return Some((Some(Case::Genitive), Number::Plural));
    }

    if kind == ExpandedNumeralSeedKind::TwentyOneToTwentyFive {
        return match surface {
            "один" | "одна" | "одно" => Some((Some(Case::Nominative), Number::Singular)),
            "два" | "две" | "три" | "четыре" => Some((None, Number::Plural)),
            "пять" => Some((Some(Case::Genitive), Number::Plural)),
            _ => None,
        };
    }

    match surface {
        "два" | "две" | "три" | "четыре" => Some((None, Number::Plural)),
        "пять"
        | "шесть"
        | "семь"
        | "восемь"
        | "девять"
        | "десять"
        | "одиннадцать"
        | "двенадцать"
        | "тринадцать"
        | "четырнадцать"
        | "пятнадцать"
        | "шестнадцать"
        | "семнадцать"
        | "восемнадцать"
        | "девятнадцать"
        | "двадцать" => Some((Some(Case::Genitive), Number::Plural)),
        _ => None,
    }
}

fn expanded_modifier_conflict_after(
    tokens: &[Token<'_>],
    governor_index: usize,
    morph: &dyn MorphAnalyzer,
    expected_case: Option<crate::morph::Case>,
    expected_number: crate::morph::Number,
) -> Option<(usize, Vec<String>, Vec<String>)> {
    let mut current = expanded_next_plain_word(tokens, governor_index)?;

    for _ in 0..3 {
        let token = tokens.get(current)?;
        let analyses = morph.analyze(token.text);
        if analyses.iter().any(|analysis| analysis.pos == PartOfSpeech::Noun) {
            return None;
        }
        let modifier_readings = analyses
            .iter()
            .filter(|analysis| {
                matches!(
                    analysis.pos,
                    PartOfSpeech::Adjective | PartOfSpeech::Participle | PartOfSpeech::Pronoun
                )
            })
            .collect::<Vec<_>>();

        if !modifier_readings.is_empty() {
            let complete = modifier_readings.iter().all(|analysis| {
                analysis.features.number.is_some()
                    && expected_case.is_none_or(|_| analysis.features.case.is_some())
            });
            let compatible = modifier_readings.iter().any(|analysis| {
                analysis.features.number == Some(expected_number)
                    && expected_case.is_none_or(|case| analysis.features.case == Some(case))
            });
            if complete && !compatible {
                let observed_cases = modifier_readings
                    .iter()
                    .filter_map(|analysis| analysis.features.case)
                    .collect::<BTreeSet<_>>();
                let observed_numbers = modifier_readings
                    .iter()
                    .filter_map(|analysis| analysis.features.number)
                    .collect::<BTreeSet<_>>();
                let expected = expected_case
                    .into_iter()
                    .map(|case| format!("case={case:?}"))
                    .chain(std::iter::once(format!("number={expected_number:?}")))
                    .collect();
                let observed = observed_cases
                    .into_iter()
                    .map(|case| format!("case={case:?}"))
                    .chain(observed_numbers.into_iter().map(|number| format!("number={number:?}")))
                    .collect();
                return Some((current, expected, observed));
            }
        } else if analyses.is_empty() {
            let surface_number = expanded_surface_modifier_number(token.text)?;
            if surface_number != expected_number {
                let expected = expected_case
                    .into_iter()
                    .map(|case| format!("case={case:?}"))
                    .chain(std::iter::once(format!("number={expected_number:?}")))
                    .collect();
                return Some((
                    current,
                    expected,
                    vec![format!("surface={}", token.text), format!("number={surface_number:?}")],
                ));
            }
        } else {
            return None;
        }

        current = expanded_next_plain_word(tokens, current)?;
    }
    None
}

fn expanded_surface_modifier_number(surface: &str) -> Option<crate::morph::Number> {
    use crate::morph::Number;
    let surface = lower_ru(surface);
    let len = surface.chars().count();
    if len < 6 || !surface.chars().all(|ch| ('а'..='я').contains(&ch) || ch == 'ё') {
        return None;
    }
    if ["ого", "его", "ая", "яя", "ую", "юю"]
        .iter()
        .any(|ending| surface.ends_with(ending))
    {
        return Some(Number::Singular);
    }
    if ["ых", "их"].iter().any(|ending| surface.ends_with(ending)) {
        return Some(Number::Plural);
    }
    None
}

fn expanded_group_has_measurement_or_technical_boundary(
    tokens: &[Token<'_>],
    governor_index: usize,
    morph: &dyn MorphAnalyzer,
) -> bool {
    let mut current = governor_index;
    for _ in 0..4 {
        let Some(next) = expanded_next_plain_word(tokens, current) else {
            break;
        };
        let token = &tokens[next];
        if token
            .text
            .chars()
            .any(|ch| ch.is_ascii_digit() || ch.is_ascii_uppercase() || matches!(ch, '_' | '/' | '\\'))
        {
            return true;
        }
        let noun_readings = morph
            .analyze(token.text)
            .into_iter()
            .filter(|analysis| analysis.pos == PartOfSpeech::Noun)
            .collect::<Vec<_>>();
        if expanded_quantity_head_is_measurement_unit(token.text, &noun_readings)
            || expanded_surface_looks_like_inflected_measurement_unit(token.text)
        {
            return true;
        }
        current = next;
    }
    false
}

fn expanded_surface_looks_like_inflected_measurement_unit(surface: &str) -> bool {
    let surface = lower_ru(surface);
    [
        "килограмм", "миллиграмм", "грамм", "тонн", "сантиметр", "миллиметр",
        "километр", "метр", "миллилитр", "литр", "миллисекунд", "микросекунд",
        "наносекунд", "секунд", "минут", "час", "килобайт", "мегабайт", "гигабайт",
        "байт", "килобит", "мегабит", "гигабит", "бит", "киловатт", "ватт", "вольт",
        "ампер", "процент",
    ]
    .iter()
    .any(|stem| surface.starts_with(stem))
}

fn expanded_next_plain_word(tokens: &[Token<'_>], index: usize) -> Option<usize> {
    let gap = tokens.get(index + 1)?;
    let next = tokens.get(index + 2)?;
    (gap.kind == TokenKind::Whitespace
        && !gap.text.contains(['\n', '\r'])
        && next.kind == TokenKind::Word)
        .then_some(index + 2)
}

fn expanded_previous_plain_word<'a>(tokens: &'a [Token<'a>], index: usize) -> Option<&'a Token<'a>> {
    if index < 2 {
        return None;
    }
    let gap = &tokens[index - 1];
    let previous = &tokens[index - 2];
    (gap.kind == TokenKind::Whitespace
        && !gap.text.contains(['\n', '\r'])
        && previous.kind == TokenKind::Word)
        .then_some(previous)
}

fn expanded_preceded_by_range_separator(tokens: &[Token<'_>], index: usize) -> bool {
    let mut cursor = index;
    let separator = loop {
        if cursor == 0 {
            return false;
        }
        cursor -= 1;
        let token = &tokens[cursor];
        if token.kind == TokenKind::Whitespace {
            if token.text.contains(['\n', '\r']) {
                return false;
            }
            continue;
        }
        break token;
    };
    if !matches!(separator.text, "-" | "‑" | "–" | "—") {
        return false;
    }

    let left = loop {
        if cursor == 0 {
            return false;
        }
        cursor -= 1;
        let token = &tokens[cursor];
        if token.kind == TokenKind::Whitespace {
            if token.text.contains(['\n', '\r']) {
                return false;
            }
            continue;
        }
        break token;
    };
    let left_surface = lower_ru(left.text);
    numeral_component_class_for_surface(&left_surface) != NumeralComponentClass::Unknown
        || left_surface.chars().all(|ch| ch.is_ascii_digit())
}

fn expanded_genitive_marker_before(tokens: &[Token<'_>], start_index: usize) -> bool {
    let Some(previous) = expanded_previous_plain_word(tokens, start_index) else {
        return false;
    };
    let previous_surface = lower_ru(previous.text);
    if matches!(
        previous_surface.as_str(),
        "около" | "свыше" | "порядка" | "до" | "более" | "менее" | "больше" | "меньше"
    ) {
        return true;
    }
    false
}

fn expanded_surface_is_citation_simple_cardinal(surface: &str) -> bool {
    matches!(
        surface,
        "два"
            | "две"
            | "три"
            | "четыре"
            | "пять"
            | "шесть"
            | "семь"
            | "восемь"
            | "девять"
            | "десять"
            | "одиннадцать"
            | "двенадцать"
            | "тринадцать"
            | "четырнадцать"
            | "пятнадцать"
            | "шестнадцать"
            | "семнадцать"
            | "восемнадцать"
            | "девятнадцать"
            | "двадцать"
    )
}

fn expanded_surface_is_supported_genitive_cardinal(surface: &str) -> bool {
    matches!(
        surface,
        "двух"
            | "трёх"
            | "трех"
            | "четырёх"
            | "четырех"
            | "пяти"
            | "шести"
            | "семи"
            | "восьми"
            | "девяти"
            | "десяти"
            | "одиннадцати"
            | "двенадцати"
            | "тринадцати"
            | "четырнадцати"
            | "пятнадцати"
            | "шестнадцати"
            | "семнадцати"
            | "восемнадцати"
            | "девятнадцати"
            | "двадцати"
    )
}

fn expanded_surface_is_21_25_tail(surface: &str) -> bool {
    matches!(surface, "один" | "одна" | "одно" | "два" | "две" | "три" | "четыре" | "пять")
}

fn expanded_surface_default_expectation(
    surface: &str,
    kind: ExpandedNumeralSeedKind,
) -> Option<(crate::morph::Case, crate::morph::Number)> {
    if kind == ExpandedNumeralSeedKind::TwentyOneToTwentyFive {
        return match surface {
            "один" | "одна" | "одно" => {
                Some((crate::morph::Case::Nominative, crate::morph::Number::Singular))
            }
            "два" | "две" | "три" | "четыре" => {
                Some((crate::morph::Case::Genitive, crate::morph::Number::Singular))
            }
            "пять" => Some((crate::morph::Case::Genitive, crate::morph::Number::Plural)),
            _ => None,
        };
    }
    match surface {
        "два" | "две" | "три" | "четыре" => {
            Some((crate::morph::Case::Genitive, crate::morph::Number::Singular))
        }
        "пять"
        | "шесть"
        | "семь"
        | "восемь"
        | "девять"
        | "десять"
        | "одиннадцать"
        | "двенадцать"
        | "тринадцать"
        | "четырнадцать"
        | "пятнадцать"
        | "шестнадцать"
        | "семнадцать"
        | "восемнадцать"
        | "девятнадцать"
        | "двадцать" => Some((crate::morph::Case::Genitive, crate::morph::Number::Plural)),
        _ => None,
    }
}

fn expanded_fractional_cue(surface: &str) -> bool {
    matches!(
        surface,
        "целая"
            | "целое"
            | "целые"
            | "целых"
            | "десятая"
            | "десятых"
            | "сотая"
            | "сотых"
            | "тысячная"
            | "тысячных"
    )
}

fn expanded_existing_numeral_conflict(ctx: &DetectorContext<'_>, dependent_span: Span) -> bool {
    ctx.fact_store().government_frames().iter().any(|frame| {
        frame.kind == GovernmentFrameKind::Numeral
            && frame.dependent.token.span == dependent_span
            && frame.is_conflict()
    })
}

fn expanded_check_is_incompatible(
    numeral_readings: &[crate::morph::MorphAnalysis],
    noun_readings: &[crate::morph::MorphAnalysis],
) -> bool {
    crate::morph::numeral_noun_agreement_check(numeral_readings, noun_readings)
        .is_confident_rejection()
}

fn expanded_expected_observed(
    numeral_readings: &[crate::morph::MorphAnalysis],
    noun_readings: &[crate::morph::MorphAnalysis],
) -> (Vec<String>, Vec<String>) {
    let check = crate::morph::numeral_noun_agreement_check(numeral_readings, noun_readings);
    let Some(conflict) = check.conflict else {
        return (Vec::new(), expanded_observed_case_number(noun_readings));
    };
    let expected = conflict
        .expected_cases
        .iter()
        .map(|case| format!("case={case:?}"))
        .chain(
            conflict
                .expected_numbers
                .iter()
                .map(|number| format!("number={number:?}")),
        )
        .collect();
    let observed = conflict
        .observed_cases
        .iter()
        .map(|case| format!("case={case:?}"))
        .chain(
            conflict
                .observed_numbers
                .iter()
                .map(|number| format!("number={number:?}")),
        )
        .collect();
    (expected, observed)
}

fn expanded_noun_conflicts_with_case_number(
    noun_readings: &[crate::morph::MorphAnalysis],
    expected_case: crate::morph::Case,
    expected_number: crate::morph::Number,
) -> bool {
    let mut saw_complete = false;
    for reading in noun_readings {
        let (Some(case), Some(number)) = (reading.features.case, reading.features.number) else {
            return false;
        };
        saw_complete = true;
        if case == expected_case && number == expected_number {
            return false;
        }
    }
    saw_complete
}

fn expanded_observed_case_number(noun_readings: &[crate::morph::MorphAnalysis]) -> Vec<String> {
    let cases = noun_readings
        .iter()
        .filter_map(|analysis| analysis.features.case)
        .collect::<BTreeSet<_>>();
    let numbers = noun_readings
        .iter()
        .filter_map(|analysis| analysis.features.number)
        .collect::<BTreeSet<_>>();
    cases
        .into_iter()
        .map(|case| format!("case={case:?}"))
        .chain(numbers.into_iter().map(|number| format!("number={number:?}")))
        .collect()
}

fn expanded_observed_cases(numeral_readings: &[crate::morph::MorphAnalysis]) -> Vec<String> {
    numeral_readings
        .iter()
        .filter_map(|analysis| analysis.features.case)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(|case| format!("case={case:?}"))
        .collect()
}

fn expanded_quantity_head_is_proper_name_only(noun_readings: &[crate::morph::MorphAnalysis]) -> bool {
    noun_readings.iter().all(|analysis| {
        analysis
            .features
            .grammemes
            .contains(&crate::morph::Grammeme::ProperName)
    })
}

fn expanded_quantity_head_is_measurement_unit(
    surface: &str,
    noun_readings: &[crate::morph::MorphAnalysis],
) -> bool {
    fn is_unit(value: &str) -> bool {
        matches!(
            value,
            "кг"
                | "г"
                | "мг"
                | "т"
                | "м"
                | "см"
                | "мм"
                | "км"
                | "л"
                | "мл"
                | "с"
                | "мс"
                | "мкс"
                | "нс"
                | "мин"
                | "ч"
                | "кб"
                | "мб"
                | "гб"
                | "байт"
                | "бит"
                | "кбит"
                | "мбит"
                | "гбит"
                | "килограмм"
                | "грамм"
                | "миллиграмм"
                | "тонна"
                | "метр"
                | "сантиметр"
                | "миллиметр"
                | "километр"
                | "литр"
                | "миллилитр"
                | "секунда"
                | "миллисекунда"
                | "микросекунда"
                | "наносекунда"
                | "минута"
                | "час"
                | "килобайт"
                | "мегабайт"
                | "гигабайт"
                | "килобит"
                | "мегабит"
                | "гигабит"
                | "ватт"
                | "киловатт"
                | "вольт"
                | "ампер"
                | "ом"
                | "процент"
        )
    }
    is_unit(&lower_ru(surface))
        || noun_readings
            .iter()
            .any(|analysis| is_unit(&lower_ru(&analysis.lemma)))
}

fn expanded_quantity_issue(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    span: Span,
    message: &str,
    group: (&Token<'_>, &Token<'_>, usize, &str),
    conflict: (Vec<String>, Vec<String>),
    mode: &str,
) -> Issue {
    let (governor, head, modifier_count, dependent_fact_key) = group;
    let (expected, observed) = conflict;
    let proof = crate::syntax::DiagnosticProof::new(
        crate::syntax::DiagnosticProofKind::QuantityConflict,
        crate::syntax::SyntaxConfidence::Strong,
    )
    .with_fact(crate::syntax::DiagnosticFact::new(
        "numeral_token",
        governor.text,
        Some(governor.span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        dependent_fact_key,
        head.text,
        Some(head.span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "modifier_count",
        modifier_count.to_string(),
        Some(span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "expanded_mode",
        mode,
        Some(span),
    ))
    .with_conflict(crate::syntax::DiagnosticConflict {
        kind: "NumeralGovernmentExpanded".to_owned(),
        expected,
        observed,
        span,
    });
    let mut issue = mk_issue(rule, ctx, span, message.to_owned(), None);
    issue.proof = Some(proof);
    issue
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum ExpandedCompoundMode {
    DirectCanonical,
    ReliableOblique(crate::morph::Case),
}

#[derive(Debug, Clone)]
struct ExpandedCompoundSignature {
    classes: Vec<NumeralComponentClass>,
    mode: ExpandedCompoundMode,
}

fn compound_numeral_nominal_agreement_expanded_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let mut out = Vec::new();
    let mut reported = BTreeSet::new();

    for candidate in compound_numeral_nominal_group_candidates(ctx.tokens(), 3, 3) {
        if !candidate.is_actionable()
            || ctx.analysis.span_overlaps_grammar_opaque(candidate.span)
            || candidate.numeral_phrase.components.len() < 2
        {
            continue;
        }
        let Some(signature) = expanded_compound_signature(ctx, &candidate.numeral_phrase) else {
            if let Some(issue) =
                reliable_oblique_internal_compound_issue(rule, ctx, message, &candidate)
                && reported.insert((candidate.span.start, candidate.span.end))
            {
                out.push(issue);
            }
            continue;
        };
        if expanded_compound_has_left_extension(ctx, &candidate, &signature)
            || expanded_compound_has_right_extension(ctx, &candidate, &signature)
            || existing_compound_quantity_detector_reports(ctx, &candidate)
        {
            continue;
        }
        if !candidate.group.modifiers.iter().all(|modifier| {
            ctx.morph
                .analyze(modifier.token.text)
                .iter()
                .any(|analysis| {
                    matches!(
                        analysis.pos,
                        PartOfSpeech::Adjective | PartOfSpeech::Participle | PartOfSpeech::Pronoun
                    )
                })
        }) {
            continue;
        }

        let governing_class = *signature
            .classes
            .last()
            .expect("compound signature has components");
        let Some((expected_cases, expected_number)) =
            expanded_compound_nominal_expectation(governing_class, signature.mode)
        else {
            continue;
        };
        let noun_readings = ctx
            .morph
            .analyze(candidate.group.head.token.text)
            .into_iter()
            .filter(|analysis| analysis.pos == PartOfSpeech::Noun)
            .collect::<Vec<_>>();
        let surface_only_conflict = noun_readings.is_empty()
            && signature.mode == ExpandedCompoundMode::DirectCanonical
            && direct_compound_surface_head_conflict(
                governing_class,
                candidate.group.head.token.text,
            );
        if (noun_readings.is_empty() && !surface_only_conflict)
            || noun_readings.iter().any(|analysis| {
                analysis.features.case.is_none() || analysis.features.number.is_none()
            })
        {
            continue;
        }
        if !surface_only_conflict
            && noun_readings.iter().any(|analysis| {
                analysis.features.number == Some(expected_number)
                    && analysis
                        .features
                        .case
                        .is_some_and(|case| expected_cases.contains(&case))
            })
        {
            continue;
        }

        let observed_cases = noun_readings
            .iter()
            .filter_map(|analysis| analysis.features.case)
            .collect::<BTreeSet<_>>();
        let observed_numbers = noun_readings
            .iter()
            .filter_map(|analysis| analysis.features.number)
            .collect::<BTreeSet<_>>();
        if !reported.insert((candidate.span.start, candidate.span.end)) {
            continue;
        }

        let phrase_span = candidate.numeral_phrase.span;
        let head_span = candidate.group.head.token.span;
        let proof = crate::syntax::DiagnosticProof::new(
            crate::syntax::DiagnosticProofKind::QuantityConflict,
            crate::syntax::SyntaxConfidence::Strong,
        )
        .with_fact(crate::syntax::DiagnosticFact::new(
            "numeral_phrase",
            &ctx.text[phrase_span.start..phrase_span.end],
            Some(phrase_span),
        ))
        .with_fact(crate::syntax::DiagnosticFact::new(
            "nominal_head",
            candidate.group.head.token.text,
            Some(head_span),
        ))
        .with_fact(crate::syntax::DiagnosticFact::new(
            "compound_mode",
            format!("{:?}", signature.mode),
            Some(phrase_span),
        ))
        .with_conflict(crate::syntax::DiagnosticConflict {
            kind: "CompoundNumeralNominalAgreementExpanded".to_owned(),
            expected: expected_cases
                .iter()
                .map(|case| format!("case={case:?}"))
                .chain(std::iter::once(format!("number={expected_number:?}")))
                .collect(),
            observed: if surface_only_conflict {
                vec!["surface_shape=genitive_plural_suffix".to_owned()]
            } else {
                observed_cases
                    .iter()
                    .map(|case| format!("case={case:?}"))
                    .chain(
                        observed_numbers
                            .iter()
                            .map(|number| format!("number={number:?}")),
                    )
                    .collect()
            },
            span: candidate.span,
        });
        let mut issue = mk_issue(rule, ctx, candidate.span, message.to_owned(), None);
        issue.proof = Some(proof);
        out.push(issue);
    }

    Ok(out)
}

fn direct_compound_surface_head_conflict(
    governing_class: NumeralComponentClass,
    surface: &str,
) -> bool {
    if !matches!(
        governing_class,
        NumeralComponentClass::UnitOne | NumeralComponentClass::UnitPaucal
    ) || !surface.chars().next().is_some_and(char::is_lowercase)
    {
        return false;
    }

    let normalized = lower_ru(surface);
    normalized.ends_with("ов") || normalized.ends_with("ев") || normalized.ends_with("ёв")
}

fn reliable_oblique_internal_compound_issue(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
    candidate: &crate::syntax::QuantifiedNominalGroupCandidate<'_>,
) -> Option<Issue> {
    use crate::morph::Number;

    if !candidate.group.modifiers.iter().all(|modifier| {
        ctx.morph
            .analyze(modifier.token.text)
            .iter()
            .any(|analysis| {
                matches!(
                    analysis.pos,
                    PartOfSpeech::Adjective | PartOfSpeech::Participle | PartOfSpeech::Pronoun
                )
            })
    }) {
        return None;
    }

    let noun_readings = ctx
        .morph
        .analyze(candidate.group.head.token.text)
        .into_iter()
        .filter(|analysis| analysis.pos == PartOfSpeech::Noun)
        .collect::<Vec<_>>();
    let noun_cases = noun_readings
        .iter()
        .filter_map(|analysis| analysis.features.case)
        .collect::<BTreeSet<_>>();
    let noun_numbers = noun_readings
        .iter()
        .filter_map(|analysis| analysis.features.number)
        .collect::<BTreeSet<_>>();
    let noun_case_anchor = (noun_cases.len() == 1)
        .then(|| *noun_cases.iter().next().unwrap())
        .filter(|case| is_oblique_compound_case(*case));
    let preposition_case_anchor = preceding_unique_preposition_case(ctx, candidate);
    let anchor_case = match (noun_case_anchor, preposition_case_anchor) {
        (Some(noun_case), Some(preposition_case)) if noun_case != preposition_case => return None,
        (Some(case), _) | (_, Some(case)) => case,
        (None, None) => return None,
    };

    let (classes, component_cases) =
        reliable_compound_component_profile(ctx, &candidate.numeral_phrase)?;
    if expanded_reliable_profile_has_extension(ctx, candidate, &classes) {
        return None;
    }
    let governing_class = *classes.last()?;
    let expected_number = if governing_class == NumeralComponentClass::UnitOne {
        Number::Singular
    } else if governing_class.can_select_governed_nominal_form() {
        Number::Plural
    } else {
        return None;
    };
    if noun_numbers.len() == 1 && *noun_numbers.iter().next()? != expected_number {
        return None;
    }

    let matching_components = component_cases
        .iter()
        .filter(|cases| cases.contains(&anchor_case))
        .count();
    if matching_components == 0 || matching_components == component_cases.len() {
        return None;
    }

    let phrase_span = candidate.numeral_phrase.span;
    let observed = component_cases
        .iter()
        .enumerate()
        .map(|(index, cases)| {
            let values = cases
                .iter()
                .map(|case| format!("{case:?}"))
                .collect::<Vec<_>>()
                .join("|");
            format!("component{}={values}", index + 1)
        })
        .collect::<Vec<_>>();
    let anchor_span = if noun_case_anchor.is_some() {
        candidate.group.head.token.span
    } else {
        candidate.numeral_phrase.span
    };
    let proof = crate::syntax::DiagnosticProof::new(
        crate::syntax::DiagnosticProofKind::QuantityConflict,
        crate::syntax::SyntaxConfidence::Strong,
    )
    .with_fact(crate::syntax::DiagnosticFact::new(
        "numeral_phrase",
        &ctx.text[phrase_span.start..phrase_span.end],
        Some(phrase_span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "nominal_head",
        candidate.group.head.token.text,
        Some(candidate.group.head.token.span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        if noun_case_anchor.is_some() {
            "noun_case_anchor"
        } else {
            "preposition_case_anchor"
        },
        format!("{anchor_case:?}"),
        Some(anchor_span),
    ))
    .with_conflict(crate::syntax::DiagnosticConflict {
        kind: "CompoundNumeralInternalCaseAgreement".to_owned(),
        expected: vec![format!("all_components={anchor_case:?}")],
        observed,
        span: phrase_span,
    });
    let mut issue = mk_issue(rule, ctx, candidate.span, message.to_owned(), None);
    issue.proof = Some(proof);
    Some(issue)
}

fn is_oblique_compound_case(case: crate::morph::Case) -> bool {
    matches!(
        case,
        crate::morph::Case::Genitive
            | crate::morph::Case::Dative
            | crate::morph::Case::Instrumental
            | crate::morph::Case::Prepositional
    )
}

fn preceding_unique_preposition_case(
    ctx: &DetectorContext<'_>,
    candidate: &crate::syntax::QuantifiedNominalGroupCandidate<'_>,
) -> Option<crate::morph::Case> {
    let preposition = adjacent_word_across_plain_gap(
        ctx.tokens(),
        candidate.numeral_phrase.start_token(),
        false,
    )?;
    let registry = crate::morph::PrepositionGovernmentRegistry::russian_seed();
    let cases = registry
        .lookup(preposition.text)
        .iter()
        .flat_map(|entry| entry.allowed_cases.iter().copied())
        .filter(|case| is_oblique_compound_case(*case))
        .collect::<BTreeSet<_>>();
    (cases.len() == 1).then(|| *cases.iter().next().unwrap())
}

fn reliable_compound_component_profile(
    ctx: &DetectorContext<'_>,
    phrase: &crate::syntax::NumeralPhraseCandidate<'_>,
) -> Option<(
    Vec<NumeralComponentClass>,
    Vec<BTreeSet<crate::morph::Case>>,
)> {
    let mut classes = Vec::with_capacity(phrase.components.len());
    let mut cases = Vec::with_capacity(phrase.components.len());
    for component in &phrase.components {
        let (class, component_cases) = reliable_component_case_profile(ctx, &component.token)?;
        classes.push(class);
        cases.push(component_cases);
    }
    expanded_compound_classes_compose(&classes).then_some((classes, cases))
}

fn reliable_component_case_profile(
    ctx: &DetectorContext<'_>,
    token: &Token<'_>,
) -> Option<(NumeralComponentClass, BTreeSet<crate::morph::Case>)> {
    let readings = ctx.analysis.raw_surface_readings(token.text).into_owned();
    if !readings.is_empty() {
        if readings
            .iter()
            .any(|analysis| analysis.pos != PartOfSpeech::Numeral)
        {
            return None;
        }
        let classes = readings
            .iter()
            .map(|analysis| numeral_component_class_for_surface(&analysis.lemma))
            .collect::<BTreeSet<_>>();
        let cases = readings
            .iter()
            .filter_map(|analysis| analysis.features.case)
            .collect::<BTreeSet<_>>();
        if classes.len() == 1 && !cases.is_empty() {
            let class = *classes.iter().next()?;
            if class != NumeralComponentClass::Unknown {
                return Some((class, cases));
            }
        }
        return None;
    }

    reliable_numeral_surface_case_profile(token.text)
}

fn reliable_numeral_surface_case_profile(
    surface: &str,
) -> Option<(NumeralComponentClass, BTreeSet<crate::morph::Case>)> {
    use crate::morph::Case;
    use NumeralComponentClass::{Decade, Hundred, Teen, UnitMany, UnitPaucal};

    let direct_class = numeral_component_class_for_surface(surface);
    if direct_class != NumeralComponentClass::Unknown {
        return Some((
            direct_class,
            [Case::Nominative, Case::Accusative].into_iter().collect(),
        ));
    }

    let normalized = lower_ru(surface);
    let one = |case| [case].into_iter().collect::<BTreeSet<_>>();
    let shared_oblique = || {
        [Case::Genitive, Case::Dative, Case::Prepositional]
            .into_iter()
            .collect::<BTreeSet<_>>()
    };
    let all_oblique = || {
        [
            Case::Genitive,
            Case::Dative,
            Case::Instrumental,
            Case::Prepositional,
        ]
        .into_iter()
        .collect::<BTreeSet<_>>()
    };

    let profile = match normalized.as_str() {
        "двухсот"
        | "трёхсот"
        | "трехсот"
        | "четырёхсот"
        | "четырехсот"
        | "пятисот"
        | "шестисот"
        | "семисот"
        | "восьмисот"
        | "девятисот" => (Hundred, one(Case::Genitive)),
        "двумстам"
        | "трёмстам"
        | "тремстам"
        | "четырёмстам"
        | "четыремстам"
        | "пятистам"
        | "шестистам"
        | "семистам"
        | "восьмистам"
        | "девятистам" => (Hundred, one(Case::Dative)),
        "двумястами"
        | "тремястами"
        | "четырьмястами"
        | "пятьюстами"
        | "шестьюстами"
        | "семьюстами"
        | "восемьюстами"
        | "девятьюстами" => (Hundred, one(Case::Instrumental)),
        "двухстах"
        | "трёхстах"
        | "трехстах"
        | "четырёхстах"
        | "четырехстах"
        | "пятистах"
        | "шестистах"
        | "семистах"
        | "восьмистах"
        | "девятистах" => (Hundred, one(Case::Prepositional)),
        "двадцати" | "тридцати" | "пятидесяти" | "шестидесяти" | "семидесяти" | "восьмидесяти" => {
            (Decade, shared_oblique())
        }
        "двадцатью"
        | "тридцатью"
        | "пятьюдесятью"
        | "шестьюдесятью"
        | "семьюдесятью"
        | "восемьюдесятью" => (Decade, one(Case::Instrumental)),
        "сорока" | "девяноста" => (Decade, all_oblique()),
        "двух" | "трёх" | "трех" | "четырёх" | "четырех" => (
            UnitPaucal,
            [Case::Genitive, Case::Prepositional].into_iter().collect(),
        ),
        "двум" | "трём" | "трем" | "четырём" | "четырем" => {
            (UnitPaucal, one(Case::Dative))
        }
        "двумя" | "тремя" | "четырьмя" => (UnitPaucal, one(Case::Instrumental)),
        "пяти" | "шести" | "семи" | "восьми" | "девяти" => {
            (UnitMany, shared_oblique())
        }
        "пятью" | "шестью" | "семью" | "восемью" | "восьмью" | "девятью" => {
            (UnitMany, one(Case::Instrumental))
        }
        "одиннадцати"
        | "двенадцати"
        | "тринадцати"
        | "четырнадцати"
        | "пятнадцати"
        | "шестнадцати"
        | "семнадцати"
        | "восемнадцати"
        | "девятнадцати" => (Teen, shared_oblique()),
        "одиннадцатью"
        | "двенадцатью"
        | "тринадцатью"
        | "четырнадцатью"
        | "пятнадцатью"
        | "шестнадцатью"
        | "семнадцатью"
        | "восемнадцатью"
        | "девятнадцатью" => (Teen, one(Case::Instrumental)),
        _ => return None,
    };
    Some(profile)
}

fn expanded_reliable_profile_has_extension(
    ctx: &DetectorContext<'_>,
    candidate: &crate::syntax::QuantifiedNominalGroupCandidate<'_>,
    classes: &[NumeralComponentClass],
) -> bool {
    let left =
        adjacent_word_across_plain_gap(ctx.tokens(), candidate.numeral_phrase.start_token(), false)
            .and_then(|token| reliable_component_class_any_case(ctx, token))
            .is_some_and(|class| numeral_component_classes_can_compose(class, classes[0]));
    let right =
        adjacent_word_across_plain_gap(ctx.tokens(), candidate.numeral_phrase.end_token(), true)
            .and_then(|token| reliable_component_class_any_case(ctx, token))
            .is_some_and(|class| {
                numeral_component_classes_can_compose(*classes.last().unwrap(), class)
            });
    left || right
}

fn reliable_component_class_any_case(
    ctx: &DetectorContext<'_>,
    token: &Token<'_>,
) -> Option<NumeralComponentClass> {
    reliable_component_case_profile(ctx, token).map(|(class, _)| class)
}

fn expanded_compound_signature(
    ctx: &DetectorContext<'_>,
    phrase: &crate::syntax::NumeralPhraseCandidate<'_>,
) -> Option<ExpandedCompoundSignature> {
    let direct_classes = phrase
        .components
        .iter()
        .map(|component| numeral_component_class_for_surface(component.token.text))
        .collect::<Vec<_>>();
    if direct_classes
        .iter()
        .all(|class| *class != NumeralComponentClass::Unknown)
        && direct_classes.first() == Some(&NumeralComponentClass::Hundred)
        && expanded_compound_classes_compose(&direct_classes)
    {
        return Some(ExpandedCompoundSignature {
            classes: direct_classes,
            mode: ExpandedCompoundMode::DirectCanonical,
        });
    }

    let mut classes = Vec::with_capacity(phrase.components.len());
    let mut common_case = None;
    for component in &phrase.components {
        let readings = ctx.morph.analyze(component.token.text);
        if readings.is_empty()
            || readings
                .iter()
                .any(|analysis| analysis.pos != PartOfSpeech::Numeral)
        {
            return None;
        }
        let component_classes = readings
            .iter()
            .map(|analysis| numeral_component_class_for_surface(&analysis.lemma))
            .collect::<BTreeSet<_>>();
        if component_classes.len() != 1 {
            return None;
        }
        let class = *component_classes.iter().next()?;
        if class == NumeralComponentClass::Unknown {
            return None;
        }
        let cases = readings
            .iter()
            .filter_map(|analysis| analysis.features.case)
            .collect::<BTreeSet<_>>();
        if cases.len() != 1 {
            return None;
        }
        let case = *cases.iter().next()?;
        if !matches!(
            case,
            crate::morph::Case::Genitive
                | crate::morph::Case::Dative
                | crate::morph::Case::Instrumental
                | crate::morph::Case::Prepositional
        ) || common_case.is_some_and(|observed| observed != case)
        {
            return None;
        }
        common_case = Some(case);
        classes.push(class);
    }
    expanded_compound_classes_compose(&classes).then_some(ExpandedCompoundSignature {
        classes,
        mode: ExpandedCompoundMode::ReliableOblique(common_case?),
    })
}

fn expanded_compound_classes_compose(classes: &[NumeralComponentClass]) -> bool {
    classes.len() >= 2
        && classes
            .windows(2)
            .all(|pair| numeral_component_classes_can_compose(pair[0], pair[1]))
}

fn expanded_compound_nominal_expectation(
    governing_class: NumeralComponentClass,
    mode: ExpandedCompoundMode,
) -> Option<(BTreeSet<crate::morph::Case>, crate::morph::Number)> {
    use crate::morph::{Case, Number};
    match mode {
        ExpandedCompoundMode::DirectCanonical => match governing_class {
            NumeralComponentClass::UnitOne => Some((
                [Case::Nominative, Case::Accusative].into_iter().collect(),
                Number::Singular,
            )),
            NumeralComponentClass::UnitPaucal => {
                Some(([Case::Genitive].into_iter().collect(), Number::Singular))
            }
            NumeralComponentClass::UnitMany
            | NumeralComponentClass::Teen
            | NumeralComponentClass::Decade
            | NumeralComponentClass::Hundred => {
                Some(([Case::Genitive].into_iter().collect(), Number::Plural))
            }
            NumeralComponentClass::Thousand
            | NumeralComponentClass::Collective
            | NumeralComponentClass::Ordinal
            | NumeralComponentClass::Unknown => None,
        },
        ExpandedCompoundMode::ReliableOblique(case) => {
            let number = if governing_class == NumeralComponentClass::UnitOne {
                Number::Singular
            } else if governing_class.can_select_governed_nominal_form() {
                Number::Plural
            } else {
                return None;
            };
            Some(([case].into_iter().collect(), number))
        }
    }
}

fn existing_compound_quantity_detector_reports(
    ctx: &DetectorContext<'_>,
    candidate: &crate::syntax::QuantifiedNominalGroupCandidate<'_>,
) -> bool {
    ctx.fact_store().government_frames().iter().any(|frame| {
        frame.kind == GovernmentFrameKind::Numeral
            && frame.is_conflict()
            && frame.span == candidate.span
            && (quantity_frame_matches_shape(
                frame,
                ctx.tokens(),
                ctx.morph,
                QuantityFrameShape::CompoundNumeral(2),
            ) || quantity_frame_matches_shape(
                frame,
                ctx.tokens(),
                ctx.morph,
                QuantityFrameShape::CompoundNumeral(3),
            ))
    })
}

fn expanded_compound_has_left_extension(
    ctx: &DetectorContext<'_>,
    candidate: &crate::syntax::QuantifiedNominalGroupCandidate<'_>,
    signature: &ExpandedCompoundSignature,
) -> bool {
    let start = candidate.numeral_phrase.start_token();
    let Some(previous) = adjacent_word_across_plain_gap(ctx.tokens(), start, false) else {
        return false;
    };
    let Some(previous_class) = expanded_extension_component_class(ctx, previous, signature.mode)
    else {
        return false;
    };
    numeral_component_classes_can_compose(previous_class, signature.classes[0])
}

fn expanded_compound_has_right_extension(
    ctx: &DetectorContext<'_>,
    candidate: &crate::syntax::QuantifiedNominalGroupCandidate<'_>,
    signature: &ExpandedCompoundSignature,
) -> bool {
    let end = candidate.numeral_phrase.end_token();
    let Some(next) = adjacent_word_across_plain_gap(ctx.tokens(), end, true) else {
        return false;
    };
    let Some(next_class) = expanded_extension_component_class(ctx, next, signature.mode) else {
        return false;
    };
    numeral_component_classes_can_compose(*signature.classes.last().unwrap(), next_class)
}

fn adjacent_word_across_plain_gap<'a>(
    tokens: &'a [Token<'a>],
    word_index: usize,
    forward: bool,
) -> Option<&'a Token<'a>> {
    if forward {
        for token in tokens.get(word_index + 1..)? {
            match token.kind {
                TokenKind::Whitespace if !token.text.contains(['\n', '\r']) => continue,
                TokenKind::Word => return Some(token),
                _ => return None,
            }
        }
        None
    } else {
        for token in tokens.get(..word_index)?.iter().rev() {
            match token.kind {
                TokenKind::Whitespace if !token.text.contains(['\n', '\r']) => continue,
                TokenKind::Word => return Some(token),
                _ => return None,
            }
        }
        None
    }
}

fn expanded_extension_component_class(
    ctx: &DetectorContext<'_>,
    token: &Token<'_>,
    mode: ExpandedCompoundMode,
) -> Option<NumeralComponentClass> {
    match mode {
        ExpandedCompoundMode::DirectCanonical => {
            let class = numeral_component_class_for_surface(token.text);
            (class != NumeralComponentClass::Unknown).then_some(class)
        }
        ExpandedCompoundMode::ReliableOblique(expected_case) => {
            let readings = ctx.analysis.raw_surface_readings(token.text).into_owned();
            if readings.is_empty()
                || readings
                    .iter()
                    .any(|analysis| analysis.pos != PartOfSpeech::Numeral)
            {
                return None;
            }
            let classes = readings
                .iter()
                .map(|analysis| numeral_component_class_for_surface(&analysis.lemma))
                .collect::<BTreeSet<_>>();
            let cases = readings
                .iter()
                .filter_map(|analysis| analysis.features.case)
                .collect::<BTreeSet<_>>();
            if classes.len() != 1 || cases != [expected_case].into_iter().collect() {
                return None;
            }
            let class = *classes.iter().next()?;
            (class != NumeralComponentClass::Unknown).then_some(class)
        }
    }
}
