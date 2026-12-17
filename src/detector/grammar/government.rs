const ADJECTIVE_GOVERNMENT_LEGACY_SOURCE_ID: &str = "project.adjective_government_seed";
const ADJECTIVE_GOVERNMENT_EXPANDED_SOURCE_ID: &str = "project.adjective_government_expanded_seed";

fn preposition_government_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    government_frame_detector(
        rule,
        ctx,
        message,
        GovernmentFrameKind::Preposition,
        GovernmentSpanShape::Adjacent,
        None,
    )
}

fn after_event_po_case_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    forms: &[String],
    temporal_markers: &[String],
    message: &str,
) -> Result<Vec<Issue>> {
    let replacements = prepared_replacement_map(ctx, forms);
    let markers = temporal_markers
        .iter()
        .map(|marker| lower_ru(marker.trim()))
        .filter(|marker| !marker.is_empty())
        .collect::<HashSet<_>>();
    let words = ctx.word_tokens();
    let mut out = Vec::new();

    for index in 0..words.len().saturating_sub(1) {
        let preposition = &words[index];
        let event = &words[index + 1];
        if normalize_word(preposition.text) != "по" {
            continue;
        }
        let po_event_gap = &ctx.text[preposition.span.end..event.span.start];
        if po_event_gap.contains(['\n', '\r']) || !po_event_gap.chars().all(char::is_whitespace) {
            continue;
        }
        let event_key = normalize_word(event.text);
        let Some(replacement) = replacements.get(&event_key) else {
            continue;
        };
        if !after_event_po_has_strong_temporal_context(ctx, words, index, &markers) {
            continue;
        }
        let span = Span::new(preposition.span.start, event.span.end);
        if ctx.analysis.span_overlaps_technical(span)
            || ctx.analysis.is_metalinguistic_quote(span)
        {
            continue;
        }
        let corrected_phrase = format!(
            "{}{}",
            &ctx.text[preposition.span.start..event.span.start],
            match_case(event.text, replacement)
        );
        out.push(mk_issue(
            rule,
            ctx,
            span,
            message.to_owned(),
            Some(corrected_phrase),
        ));
    }

    Ok(out)
}

fn after_event_po_has_strong_temporal_context(
    ctx: &DetectorContext<'_>,
    words: &[Token<'_>],
    po_index: usize,
    temporal_markers: &HashSet<String>,
) -> bool {
    if after_event_po_has_temporal_marker_before(ctx, words, po_index, temporal_markers) {
        return true;
    }
    after_event_po_is_fronted_temporal_group(ctx, words, po_index)
}

fn after_event_po_has_temporal_marker_before(
    ctx: &DetectorContext<'_>,
    words: &[Token<'_>],
    po_index: usize,
    temporal_markers: &HashSet<String>,
) -> bool {
    let marker_index =
        if po_index >= 1 && temporal_markers.contains(&normalize_word(words[po_index - 1].text)) {
            Some(po_index - 1)
        } else if po_index >= 2
            && normalize_word(words[po_index - 1].text) == "же"
            && temporal_markers.contains(&normalize_word(words[po_index - 2].text))
        {
            Some(po_index - 2)
        } else {
            None
        };
    let Some(marker_index) = marker_index else {
        return false;
    };
    let gap = &ctx.text[words[marker_index].span.end..words[po_index].span.start];
    !gap.contains(['\n', '\r', '.', '!', '?', ';', ':'])
}

fn after_event_po_is_fronted_temporal_group(
    ctx: &DetectorContext<'_>,
    words: &[Token<'_>],
    po_index: usize,
) -> bool {
    let preposition = &words[po_index];
    let event = &words[po_index + 1];
    let Some(sentence) = ctx.analysis.sentence_containing(Span::new(preposition.span.start, preposition.span.end))
    else {
        return false;
    };
    if !ctx.text[sentence.start..preposition.span.start]
        .chars()
        .all(|ch| ch.is_whitespace() || matches!(ch, '«' | '“' | '„' | '"' | '(' | '['))
    {
        return false;
    }

    let Some(predicate) = ctx
        .fact_store()
        .predicate_cores()
        .iter()
        .filter(|predicate| predicate.is_actionable() && predicate.is_finite_verbal())
        .filter(|predicate| {
            let span = predicate.predicate.token.span;
            event.span.end < span.start && span.end <= sentence.end
        })
        .min_by_key(|predicate| predicate.predicate.token.span.start)
    else {
        return false;
    };

    let predicate_start = predicate.predicate.token.span.start;
    let between = &ctx.text[event.span.end..predicate_start];
    if between.contains(',') {
        return true;
    }

    words
        .iter()
        .skip(po_index + 2)
        .take_while(|token| token.span.start < predicate_start)
        .any(|token| after_event_po_likely_preposed_subject(token, ctx.morph))
}

fn after_event_po_likely_preposed_subject(token: &Token<'_>, morph: &dyn MorphAnalyzer) -> bool {
    let analyses = crate::morph::prefer_project_analyses(morph.analyze(token.text));
    let nominal = analyses
        .iter()
        .filter(|analysis| matches!(analysis.pos, PartOfSpeech::Noun | PartOfSpeech::Pronoun))
        .collect::<Vec<_>>();
    if nominal.is_empty()
        || !nominal
            .iter()
            .any(|analysis| analysis.features.case == Some(crate::morph::Case::Nominative))
    {
        return false;
    }
    nominal.iter().all(|analysis| {
        matches!(
            analysis.features.case,
            Some(crate::morph::Case::Nominative | crate::morph::Case::Accusative) | None
        )
    })
}

fn preposition_nominal_group_government_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    government_frame_detector(
        rule,
        ctx,
        message,
        GovernmentFrameKind::Preposition,
        GovernmentSpanShape::GovernedGroup,
        None,
    )
}

fn verb_government_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let reviewed = rule.id == "ru.grammar.verb_government_basic";
    if ctx.analysis.is_chat_profile {
        return Ok(if reviewed {
            review_valency::issues(rule, ctx, GovernmentFrameKind::Verb)
        } else {
            Vec::new()
        });
    }
    let model_source_id = match rule.id.as_str() {
        "ru.grammar.verb_government_basic" => Some("project.verb_government_seed"),
        "ru.grammar.verb_government_expanded" => Some("project.verb_government_expanded"),
        _ => None,
    };
    let mut issues = government_frame_detector(
        rule,
        ctx,
        message,
        GovernmentFrameKind::Verb,
        GovernmentSpanShape::Any,
        model_source_id,
    )?;
    if reviewed {
        issues.extend(review_valency::issues(rule, ctx, GovernmentFrameKind::Verb));
    }
    Ok(issues)
}

fn noun_government_expanded_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let mut issues = if ctx.analysis.is_chat_profile {
        Vec::new()
    } else {
        government_frame_detector(
            rule,
            ctx,
            message,
            GovernmentFrameKind::Noun,
            GovernmentSpanShape::Any,
            None,
        )?
    };
    if rule.id == "ru.grammar.noun_government_expanded" {
        issues.extend(review_valency::issues(rule, ctx, GovernmentFrameKind::Noun));
    }
    Ok(issues)
}

fn short_adjective_government_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    government_frame_detector(
        rule,
        ctx,
        message,
        GovernmentFrameKind::Adjective,
        GovernmentSpanShape::Any,
        Some(ADJECTIVE_GOVERNMENT_LEGACY_SOURCE_ID),
    )
}

fn adjective_government_expanded_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    government_frame_detector(
        rule,
        ctx,
        message,
        GovernmentFrameKind::Adjective,
        GovernmentSpanShape::Any,
        Some(ADJECTIVE_GOVERNMENT_EXPANDED_SOURCE_ID),
    )
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum GovernmentSpanShape {
    Adjacent,
    GovernedGroup,
    Any,
}

include!("review_dative.rs");
include!("review_valency.rs");

fn government_frame_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
    kind: GovernmentFrameKind,
    shape: GovernmentSpanShape,
    model_source_id: Option<&str>,
) -> Result<Vec<Issue>> {
    let mut out = Vec::new();
    let mut reported = BTreeSet::new();
    let review_dative = kind == GovernmentFrameKind::Preposition && ctx.analysis.chat_guards;
    if review_dative && !ctx.morph.has_large_opencorpora() {
        return Ok(out);
    }

    for frame in ctx
        .fact_store()
        .government_frames()
        .iter()
        .filter(|frame| frame.kind == kind)
    {
        if review_dative && !reviewed_dative_frame(frame) {
            continue;
        }
        if let Some(expected_source_id) = model_source_id
            && frame
                .model_ref
                .as_ref()
                .and_then(|model_ref| model_ref.source_id())
                .map(|source_id| source_id.as_str())
                != Some(expected_source_id)
        {
            continue;
        }
        if ctx.analysis.span_overlaps_grammar_opaque(frame.span) {
            continue;
        }
        if !frame.is_conflict() {
            continue;
        }
        if kind == GovernmentFrameKind::Adjective
            && manner_before_agreeing_participle(
                ctx, frame.governor.token_index.get(), frame.dependent.token_index.get(),
            )
        {
            continue;
        }
        if !government_frame_matches_span_shape(frame, ctx.tokens(), shape) {
            continue;
        }
        if !has_nominal_analysis(&frame.dependent.analyses)
            && !is_surface_evidence_noun_frame(frame)
        {
            continue;
        }
        if kind == GovernmentFrameKind::Preposition
            && is_latin_stem_with_cyrillic_case_suffix(frame.dependent.token.text)
        {
            continue;
        }
        if kind == GovernmentFrameKind::Preposition
            && (is_letter_range_preposition_frame(ctx, frame)
                || is_shadowed_by_specific_verb_prepositional_frame(ctx, frame)
                || is_shadowed_by_specific_noun_prepositional_frame(ctx, frame))
        {
            continue;
        }
        if !reported.insert((frame.span.start, frame.span.end, frame.kind)) {
            continue;
        }
        if review_dative {
            out.extend(review_dative_noun(rule, ctx, frame));
            continue;
        }
        let mut issue = mk_issue(rule, ctx, frame.span, message.to_owned(), None);
        issue.proof = Some(government_frame_proof(frame));
        if rule.id != "ru.grammar.verb_government_expanded" {
            issue.replacement = government_frame_replacement(ctx, frame);
        }
        out.push(issue);
    }

    Ok(out)
}


fn is_surface_evidence_noun_frame(frame: &GovernmentFrame<'_>) -> bool {
    frame.kind == GovernmentFrameKind::Noun
        && matches!(
            frame.source,
            crate::syntax::GovernmentFrameSource::NounSurfaceValencySeed
                | crate::syntax::GovernmentFrameSource::NounPrepositionMismatchSeed
                | crate::syntax::GovernmentFrameSource::NounMissingPrepositionSeed
        )
}

fn is_latin_stem_with_cyrillic_case_suffix(value: &str) -> bool {
    let Some((stem, suffix)) = value.rsplit_once(['-', '‑', '–']) else {
        return false;
    };
    if stem.is_empty()
        || !stem.chars().any(|ch| ch.is_ascii_alphabetic())
        || stem.chars().any(|ch| matches!(ch, '\u{0400}'..='\u{052F}'))
    {
        return false;
    }
    matches!(
        lower_ru(suffix).as_str(),
        "а" | "у"
            | "е"
            | "ы"
            | "ом"
            | "ем"
            | "ой"
            | "ей"
            | "ов"
            | "ам"
            | "ах"
            | "ами"
            | "ям"
            | "ях"
            | "ями"
    )
}

fn is_shadowed_by_specific_noun_prepositional_frame(
    ctx: &DetectorContext<'_>,
    generic: &GovernmentFrame<'_>,
) -> bool {
    ctx.fact_store().government_frames().iter().any(|specific| {
        specific.kind == GovernmentFrameKind::Noun
            && matches!(
                specific.source,
                crate::syntax::GovernmentFrameSource::NounValencySeed
                    | crate::syntax::GovernmentFrameSource::NounSurfaceValencySeed
                    | crate::syntax::GovernmentFrameSource::NounPrepositionMismatchSeed
                    | crate::syntax::GovernmentFrameSource::NounMissingPrepositionSeed
            )
            && specific.dependent.token.span == generic.dependent.token.span
            && specific.is_conflict()
    })
}

fn is_shadowed_by_specific_verb_prepositional_frame(
    ctx: &DetectorContext<'_>,
    generic: &GovernmentFrame<'_>,
) -> bool {
    ctx.fact_store().government_frames().iter().any(|specific| {
        specific.kind == GovernmentFrameKind::Verb
            && specific.source == crate::syntax::GovernmentFrameSource::VerbPrepositionalValencySeed
            && specific.dependent.token.span == generic.dependent.token.span
            && specific.is_conflict()
    })
}

fn is_letter_range_preposition_frame(
    ctx: &DetectorContext<'_>,
    frame: &GovernmentFrame<'_>,
) -> bool {
    if lower_ru(frame.governor.token.text) != "до"
        || !is_single_cyrillic_letter(frame.dependent.token.text)
    {
        return false;
    }
    let words = ctx.word_tokens();
    let Some(governor_index) = words
        .iter()
        .position(|token| token.span == frame.governor.token.span)
    else {
        return false;
    };
    if governor_index < 2 {
        return false;
    }
    let range_start = &words[governor_index - 1];
    let from = &words[governor_index - 2];
    lower_ru(from.text) == "от" && is_single_cyrillic_letter(range_start.text)
}

fn is_single_cyrillic_letter(value: &str) -> bool {
    let mut chars = value.chars();
    let Some(ch) = chars.next() else {
        return false;
    };
    chars.next().is_none() && has_cyrillic(&ch.to_string()) && !has_latin(&ch.to_string())
}
