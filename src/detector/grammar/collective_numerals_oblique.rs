#[derive(Debug, Copy, Clone)]
struct ObliqueCollectiveCardinalSeed {
    collective_lemma: &'static str,
    cardinal_lemma: &'static str,
    cardinal_form: &'static str,
}

fn collective_feminine_oblique_issues(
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
        let Some(seed) = oblique_collective_cardinal_seed(collective.text, &collective_readings)
        else {
            continue;
        };
        let collective_cases = collective_readings
            .iter()
            .filter_map(|analysis| analysis.features.case)
            .collect::<BTreeSet<_>>();
        let noun_readings = ctx
            .morph
            .analyze(noun.text)
            .into_iter()
            .filter(|analysis| analysis.pos == PartOfSpeech::Noun)
            .collect::<Vec<_>>();
        if !oblique_feminine_animate_shape(&noun_readings, &collective_cases) {
            continue;
        }

        let span = Span::new(collective.span.start, noun.span.end);
        let replacement = Some(format!(
            "{}{}{}",
            match_case(collective.text, seed.cardinal_form),
            gap.text,
            noun.text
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
            "collective_cases",
            format_case_set(&collective_cases),
            Some(collective.span),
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

fn oblique_collective_cardinal_seed(
    surface: &str,
    analyses: &[crate::morph::MorphAnalysis],
) -> Option<ObliqueCollectiveCardinalSeed> {
    if analyses.is_empty()
        || analyses.iter().any(|analysis| {
            analysis.pos != PartOfSpeech::Numeral
                || !analysis.features.normalized_tags.contains("coll")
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

    match (lower_ru(surface).as_str(), lemmas.iter().next()?.as_str()) {
        ("двоих", "двое") => Some(ObliqueCollectiveCardinalSeed {
            collective_lemma: "двое",
            cardinal_lemma: "два",
            cardinal_form: "двух",
        }),
        ("троих", "трое") => Some(ObliqueCollectiveCardinalSeed {
            collective_lemma: "трое",
            cardinal_lemma: "три",
            cardinal_form: "трёх",
        }),
        ("двоими", "двое") => Some(ObliqueCollectiveCardinalSeed {
            collective_lemma: "двое",
            cardinal_lemma: "два",
            cardinal_form: "двумя",
        }),
        ("троими", "трое") => Some(ObliqueCollectiveCardinalSeed {
            collective_lemma: "трое",
            cardinal_lemma: "три",
            cardinal_form: "тремя",
        }),
        ("четверых", "четверо") => Some(ObliqueCollectiveCardinalSeed {
            collective_lemma: "четверо",
            cardinal_lemma: "четыре",
            cardinal_form: "четырёх",
        }),
        ("четверым", "четверо") => Some(ObliqueCollectiveCardinalSeed {
            collective_lemma: "четверо",
            cardinal_lemma: "четыре",
            cardinal_form: "четырём",
        }),
        ("четверыми", "четверо") => Some(ObliqueCollectiveCardinalSeed {
            collective_lemma: "четверо",
            cardinal_lemma: "четыре",
            cardinal_form: "четырьмя",
        }),
        ("пятерым", "пятеро") => Some(ObliqueCollectiveCardinalSeed {
            collective_lemma: "пятеро",
            cardinal_lemma: "пять",
            cardinal_form: "пяти",
        }),
        ("пятерыми", "пятеро") => Some(ObliqueCollectiveCardinalSeed {
            collective_lemma: "пятеро",
            cardinal_lemma: "пять",
            cardinal_form: "пятью",
        }),
        ("шестерым", "шестеро") => Some(ObliqueCollectiveCardinalSeed {
            collective_lemma: "шестеро",
            cardinal_lemma: "шесть",
            cardinal_form: "шести",
        }),
        ("шестерыми", "шестеро") => Some(ObliqueCollectiveCardinalSeed {
            collective_lemma: "шестеро",
            cardinal_lemma: "шесть",
            cardinal_form: "шестью",
        }),
        ("семерым", "семеро") => Some(ObliqueCollectiveCardinalSeed {
            collective_lemma: "семеро",
            cardinal_lemma: "семь",
            cardinal_form: "семи",
        }),
        ("семерыми", "семеро") => Some(ObliqueCollectiveCardinalSeed {
            collective_lemma: "семеро",
            cardinal_lemma: "семь",
            cardinal_form: "семью",
        }),
        ("восьмерым", "восьмеро") => Some(ObliqueCollectiveCardinalSeed {
            collective_lemma: "восьмеро",
            cardinal_lemma: "восемь",
            cardinal_form: "восьми",
        }),
        ("восьмерыми", "восьмеро") => Some(ObliqueCollectiveCardinalSeed {
            collective_lemma: "восьмеро",
            cardinal_lemma: "восемь",
            cardinal_form: "восемью",
        }),
        ("девятерым", "девятеро") => Some(ObliqueCollectiveCardinalSeed {
            collective_lemma: "девятеро",
            cardinal_lemma: "девять",
            cardinal_form: "девяти",
        }),
        ("девятерыми", "девятеро") => Some(ObliqueCollectiveCardinalSeed {
            collective_lemma: "девятеро",
            cardinal_lemma: "девять",
            cardinal_form: "девятью",
        }),
        ("десятерым", "десятеро") => Some(ObliqueCollectiveCardinalSeed {
            collective_lemma: "десятеро",
            cardinal_lemma: "десять",
            cardinal_form: "десяти",
        }),
        ("десятерыми", "десятеро") => Some(ObliqueCollectiveCardinalSeed {
            collective_lemma: "десятеро",
            cardinal_lemma: "десять",
            cardinal_form: "десятью",
        }),
        _ => None,
    }
}

fn oblique_feminine_animate_shape(
    analyses: &[crate::morph::MorphAnalysis],
    collective_cases: &BTreeSet<crate::morph::Case>,
) -> bool {
    let relevant = analyses
        .iter()
        .filter(|analysis| {
            !analysis.features.normalized_tags.contains("ms_f")
                && analysis.features.animacy == Some(crate::morph::Animacy::Animate)
                && analysis.features.number == Some(crate::morph::Number::Plural)
                && analysis.features.case.is_some_and(|case| {
                    collective_cases.iter().any(|expected| {
                        crate::morph::case_compatibility(Some(*expected), Some(case))
                            == crate::morph::MorphCompatibility::Compatible
                    })
                })
        })
        .collect::<Vec<_>>();
    !relevant.is_empty()
        && relevant
            .iter()
            .all(|analysis| analysis.features.gender == Some(crate::morph::Gender::Feminine))
}
