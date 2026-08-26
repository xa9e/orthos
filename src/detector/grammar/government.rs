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
    let model_source_id = match rule.id.as_str() {
        "ru.grammar.verb_government_basic" => Some("project.verb_government_seed"),
        "ru.grammar.verb_government_expanded" => Some("project.verb_government_expanded"),
        _ => None,
    };
    government_frame_detector(
        rule,
        ctx,
        message,
        GovernmentFrameKind::Verb,
        GovernmentSpanShape::Any,
        model_source_id,
        None,
    )
}

fn noun_government_expanded_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    government_frame_detector(
        rule,
        ctx,
        message,
        GovernmentFrameKind::Noun,
        GovernmentSpanShape::Any,
    )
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
        None,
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

    for frame in ctx
        .fact_store()
        .government_frames()
        .iter()
        .filter(|frame| frame.kind == kind)
    {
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
        if model_source_id.is_some_and(|expected_source_id| {
            frame
                .model_ref
                .as_ref()
                .and_then(|model_ref| model_ref.source_id())
                .map(crate::morph::SourceId::as_str)
                != Some(expected_source_id)
        }) {
            continue;
        }
        if !frame.is_conflict() {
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
        "а" | "у" | "е" | "ы" | "ом" | "ем" | "ой" | "ей" | "ов" | "ам" | "ах" | "ами" | "ям" | "ях" | "ями"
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
