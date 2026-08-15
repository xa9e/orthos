fn compound_sentence_comma_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    conjunctions: &[String],
    message: &str,
) -> Result<Vec<Issue>> {
    let conjunctions = conjunctions
        .iter()
        .map(|value| lower_ru(value))
        .collect::<HashSet<_>>();
    let sentences = sentence_spans(ctx.text);
    let words = ctx.word_tokens();
    let mut out = Vec::new();

    for token in words {
        if !conjunctions.contains(&lower_ru(token.text))
            || ctx.analysis.span_overlaps_technical(token.span)
            || is_inside_visible_markdown_punctuation_safe_zone(ctx.text, token.span.start)
        {
            continue;
        }
        let Some(sentence) = sentences
            .iter()
            .find(|sentence| sentence.start <= token.span.start && token.span.end <= sentence.end)
        else {
            continue;
        };
        let left = words
            .iter()
            .filter(|word| word.span.start >= sentence.start && word.span.end <= token.span.start)
            .collect::<Vec<_>>();
        let right = words
            .iter()
            .filter(|word| word.span.start >= token.span.end && word.span.end <= sentence.end)
            .collect::<Vec<_>>();
        if !explicit_clause_from_start(ctx, &left) || !explicit_clause_from_start(ctx, &right) {
            continue;
        }

        let left_text = &ctx.text[sentence.start..token.span.start];
        let trimmed_left = left_text.trim_end_matches([' ', '\t']);
        let Some(previous_char) = trimmed_left.chars().next_back() else {
            continue;
        };
        if !previous_char.is_alphanumeric() && !matches!(previous_char, ')' | ']' | '}' | '»' | '”') {
            continue;
        }
        let content_end = sentence.start + trimmed_left.len();
        let candidate = Span::new(content_end, token.span.start);
        if candidate.start >= candidate.end || ctx.text[candidate.start..candidate.end].contains(['\n', '\r']) {
            continue;
        }
        out.push(mk_issue(
            rule,
            ctx,
            candidate,
            message.to_owned(),
            Some(", ".to_owned()),
        ));
    }
    Ok(out)
}

fn explicit_clause_from_start(ctx: &DetectorContext<'_>, words: &[&Token<'_>]) -> bool {
    let words = words
        .iter()
        .copied()
        .skip_while(|token| {
            matches!(token.text, "-" | "*" | "+")
                && is_markdown_fragment_line_at(ctx.text, token.span.start)
        })
        .collect::<Vec<_>>();
    let Some(subject) = words.first() else {
        return false;
    };
    let subject_analyses = ctx.morph.analyze(subject.text);
    if !strong_subject_surface(&subject_analyses) {
        return false;
    }

    words.iter().skip(1).take(4).any(|predicate| {
        let between = &ctx.text[subject.span.end..predicate.span.start];
        if between
            .chars()
            .any(|ch| matches!(ch, ',' | ';' | ':' | '—' | '–'))
        {
            return false;
        }
        let predicate_analyses = ctx.morph.analyze(predicate.text);
        !predicate_analyses.is_empty()
            && predicate_analyses
                .iter()
                .all(|analysis| analysis.supports_subject_predicate_agreement())
            && subject_analyses.iter().any(|subject_analysis| {
                subject_analysis.features.case == Some(crate::morph::Case::Nominative)
                    && predicate_analyses.iter().any(|predicate_analysis| {
                        crate::morph::subject_predicate_compatibility(
                            subject_analysis,
                            predicate_analysis,
                        ) == crate::morph::MorphCompatibility::Compatible
                    })
            })
    })
}

fn strong_subject_surface(analyses: &[crate::morph::MorphAnalysis]) -> bool {
    !analyses.is_empty()
        && analyses.iter().all(|analysis| {
            matches!(
                analysis.pos,
                PartOfSpeech::Noun | PartOfSpeech::Pronoun | PartOfSpeech::Numeral
            )
        })
        && analyses
            .iter()
            .any(|analysis| analysis.features.case == Some(crate::morph::Case::Nominative))
}
