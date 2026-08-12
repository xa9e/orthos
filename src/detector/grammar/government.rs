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
    )
}

fn verb_government_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    government_frame_detector(
        rule,
        ctx,
        message,
        GovernmentFrameKind::Verb,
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
) -> Result<Vec<Issue>> {
    let mut out = Vec::new();
    let mut reported = BTreeSet::new();

    for frame in ctx
        .fact_store()
        .government_frames()
        .iter()
        .filter(|frame| frame.kind == kind)
    {
        if !frame.is_conflict() {
            continue;
        }
        if !government_frame_matches_span_shape(frame, ctx.tokens(), shape) {
            continue;
        }
        if !has_nominal_analysis(&frame.dependent.analyses) {
            continue;
        }
        if !reported.insert((frame.span.start, frame.span.end, frame.kind)) {
            continue;
        }
        let mut issue = mk_issue(rule, ctx, frame.span, message.to_owned(), None);
        issue.proof = Some(government_frame_proof(frame));
        issue.replacement = government_frame_replacement(ctx, frame);
        out.push(issue);
    }

    Ok(out)
}
