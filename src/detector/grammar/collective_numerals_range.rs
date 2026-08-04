#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum DirectCollectiveNounTarget {
    GenitiveSingular,
    PreserveGenitivePlural,
}

#[derive(Debug, Copy, Clone)]
struct DirectCollectiveRangeSeed {
    collective_lemma: &'static str,
    cardinal_lemma: &'static str,
    cardinal_form: &'static str,
    noun_target: DirectCollectiveNounTarget,
}

fn collective_feminine_range_issues(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Vec<Issue> {
    let mut out = Vec::new();

    for window in ctx.tokens().windows(3) {
        let [collective, gap, noun] = window else { continue; };
        if collective.kind != TokenKind::Word
            || gap.kind != TokenKind::Whitespace
            || noun.kind != TokenKind::Word
            || gap.text.contains(['\n', '\r'])
        {
            continue;
        }

        let collective_readings = ctx.morph.analyze(collective.text);
        let Some(seed) = direct_collective_range_seed(&collective_readings) else {
            continue;
        };
        let noun_readings = ctx
            .morph
            .analyze(noun.text)
            .into_iter()
            .filter(|analysis| analysis.pos == PartOfSpeech::Noun)
            .collect::<Vec<_>>();
        if !feminine_animate_collective_shape(&noun_readings) {
            continue;
        }

        let noun_form = match seed.noun_target {
            DirectCollectiveNounTarget::GenitiveSingular => {
                let Some(target) = unique_collective_cardinal_target(
                    ctx,
                    seed.cardinal_lemma,
                    &noun_readings,
                ) else {
                    continue;
                };
                match_case(noun.text, &target.noun_form)
            }
            DirectCollectiveNounTarget::PreserveGenitivePlural => noun.text.to_string(),
        };
        let span = Span::new(collective.span.start, noun.span.end);
        let replacement = Some(format!(
            "{}{}{}",
            match_case(collective.text, seed.cardinal_form),
            gap.text,
            noun_form
        ));
        let proof = crate::syntax::DiagnosticProof::new(
            crate::syntax::DiagnosticProofKind::QuantityConflict,
            crate::syntax::SyntaxConfidence::Strong,
        )
        .with_fact(crate::syntax::DiagnosticFact::new(
            "collective_token",
            collective.text,
            Some(collective.span),
        ))
        .with_fact(crate::syntax::DiagnosticFact::new(
            "noun_token",
            noun.text,
            Some(noun.span),
        ))
        .with_fact(crate::syntax::DiagnosticFact::new(
            "collective_lemma",
            seed.collective_lemma,
            Some(collective.span),
        ))
        .with_fact(crate::syntax::DiagnosticFact::new(
            "target_cardinal_lemma",
            seed.cardinal_lemma,
            Some(collective.span),
        ))
        .with_fact(crate::syntax::DiagnosticFact::new(
            "noun_target",
            match seed.noun_target {
                DirectCollectiveNounTarget::GenitiveSingular => "GenitiveSingular",
                DirectCollectiveNounTarget::PreserveGenitivePlural => "GenitivePlural",
            },
            Some(noun.span),
        ))
        .with_conflict(crate::syntax::DiagnosticConflict {
            kind: "CollectiveNumeralFeminineNoun".to_string(),
            expected: vec![
                "CardinalNumeral".to_string(),
                "FeminineAnimateNoun".to_string(),
            ],
            observed: vec![
                "CollectiveNumeral".to_string(),
                "FeminineAnimateNoun".to_string(),
            ],
            span,
        });
        let mut issue = mk_issue(rule, ctx, span, message.to_owned(), replacement);
        issue.proof = Some(proof);
        out.push(issue);
    }

    out
}

fn direct_collective_range_seed(
    analyses: &[crate::morph::MorphAnalysis],
) -> Option<DirectCollectiveRangeSeed> {
    if analyses.is_empty()
        || analyses.iter().any(|analysis| {
            analysis.pos != PartOfSpeech::Numeral
                || !analysis.features.normalized_tags.contains("coll")
                || !matches!(
                    analysis.features.case,
                    Some(crate::morph::Case::Nominative | crate::morph::Case::Accusative)
                )
        })
    {
        return None;
    }
    let lemmas = analyses
        .iter()
        .map(|analysis| lower_ru(&analysis.lemma))
        .collect::<BTreeSet<_>>();
    if lemmas.len() != 1 {
        return None;
    }

    let (collective_lemma, cardinal_lemma, cardinal_form, noun_target) =
        match lemmas.iter().next()?.as_str() {
            "четверо" => (
                "четверо",
                "четыре",
                "четыре",
                DirectCollectiveNounTarget::GenitiveSingular,
            ),
            "пятеро" => (
                "пятеро",
                "пять",
                "пять",
                DirectCollectiveNounTarget::PreserveGenitivePlural,
            ),
            "шестеро" => (
                "шестеро",
                "шесть",
                "шесть",
                DirectCollectiveNounTarget::PreserveGenitivePlural,
            ),
            "семеро" => (
                "семеро",
                "семь",
                "семь",
                DirectCollectiveNounTarget::PreserveGenitivePlural,
            ),
            "восьмеро" => (
                "восьмеро",
                "восемь",
                "восемь",
                DirectCollectiveNounTarget::PreserveGenitivePlural,
            ),
            "девятеро" => (
                "девятеро",
                "девять",
                "девять",
                DirectCollectiveNounTarget::PreserveGenitivePlural,
            ),
            "десятеро" => (
                "десятеро",
                "десять",
                "десять",
                DirectCollectiveNounTarget::PreserveGenitivePlural,
            ),
            _ => return None,
        };
    Some(DirectCollectiveRangeSeed {
        collective_lemma,
        cardinal_lemma,
        cardinal_form,
        noun_target,
    })
}
