pub fn zero_copula_nominal_cores_from_facts<'a>(
    text: &str,
    tokens: &[Token<'a>],
    ambiguity: &AmbiguityModel<'a>,
    boundaries: &ClauseBoundaryMap,
    lexical_predicates: &[PredicateCore<'a>],
    islands: &SyntacticIslandMap,
) -> Vec<ZeroCopulaNominalCore<'a>> {
    zero_copula_nominal_cores_for_sentences(tokens, ambiguity, boundaries, lexical_predicates, islands, &sentence_spans(text))
}

fn zero_copula_nominal_cores_for_sentences<'a>(
    tokens: &[Token<'a>],
    ambiguity: &AmbiguityModel<'a>,
    boundaries: &ClauseBoundaryMap,
    lexical_predicates: &[PredicateCore<'a>],
    islands: &SyntacticIslandMap,
    sentences: &[SentenceSpan],
) -> Vec<ZeroCopulaNominalCore<'a>> {
    let mut out = Vec::new();
    for &sentence in sentences {
        let first = tokens.partition_point(|token| token.span.start < sentence.start);
        let words = tokens
            .iter()
            .enumerate()
            .skip(first)
            .take_while(|(_, token)| token.span.start < sentence.end)
            .filter(|(_, token)| {
                token.kind == TokenKind::Word
                    && sentence.start <= token.span.start
                    && token.span.end <= sentence.end
            })
            .collect::<Vec<_>>();
        if words.len() < 2 {
            continue;
        }
        for pair in words.windows(2) {
            let [(subject_index, subject), (predicate_index, predicate)] = pair else {
                continue;
            };
            let Some(clause_start) = zero_copula_clause_start(
                sentence,
                *subject_index,
                subject,
                tokens,
                boundaries,
            ) else {
                continue;
            };
            let subject_readings = ambiguity
                .analyses_for_token(crate::analysis::TokenIndex::new(*subject_index))
                .to_vec();
            let predicate_readings = ambiguity
                .analyses_for_token(crate::analysis::TokenIndex::new(*predicate_index))
                .to_vec();
            let Some((evidence, dash_policy)) = zero_copula_subject_evidence(
                subject.text,
                &subject_readings,
            ) else {
                continue;
            };
            if !readings_prove_common_nominative_noun(&predicate_readings) {
                continue;
            }
            let Some((separator_kind, separator_span)) =
                zero_copula_separator(tokens, *subject_index, *predicate_index)
            else {
                continue;
            };
            let Some(island) = islands
                .island_for_token(*subject_index)
                .filter(|island| island.is_actionable())
            else {
                continue;
            };
            let mut blockers = Vec::new();
            if islands
                .island_for_token(*predicate_index)
                .is_none_or(|candidate| !candidate.is_actionable() || candidate.id != island.id)
            {
                blockers.push(ZeroCopulaNominalBlocker::CrossIsland);
            }
            let next_boundary_start = boundaries
                .boundaries()
                .iter()
                .filter(|boundary| {
                    predicate.span.end < boundary.marker.span.start
                        && sentence.contains(boundary.marker.span.start)
                })
                .map(|boundary| boundary.marker.span.start)
                .min()
                .unwrap_or(sentence.end);
            if lexical_predicates.iter().any(|core| {
                predicate.span.end < core.predicate.token.span.start
                    && core.predicate.token.span.start < next_boundary_start
            }) {
                blockers.push(ZeroCopulaNominalBlocker::AdditionalPredicate);
            }
            if tokens.iter().any(|token| {
                token.kind == TokenKind::Word
                    && predicate.span.end < token.span.start
                    && token.span.start < next_boundary_start
                    && is_coordination_conjunction(token.text)
            }) {
                blockers.push(ZeroCopulaNominalBlocker::ComplexCoordination);
            }
            let tail_words = tokens
                .iter()
                .filter(|token| {
                    token.kind == TokenKind::Word
                        && predicate.span.end < token.span.start
                        && token.span.start < next_boundary_start
                })
                .count();
            if tail_words > 3 {
                blockers.push(ZeroCopulaNominalBlocker::UnsupportedLongTail);
            }
            blockers.sort_unstable();
            blockers.dedup();
            let confidence = if blockers.is_empty() {
                SyntaxConfidence::Strong
            } else {
                SyntaxConfidence::Ambiguous
            };
            out.push(ZeroCopulaNominalCore {
                id: out.len(),
                island_id: island.id,
                subject: ClauseTerm {
                    token_index: crate::analysis::TokenIndex::new(*subject_index),
                    token: (*subject).clone(),
                    role: ClauseTermRole::SubjectCandidate,
                    analyses: subject_readings,
                },
                predicate: ClauseTerm {
                    token_index: crate::analysis::TokenIndex::new(*predicate_index),
                    token: (*predicate).clone(),
                    role: ClauseTermRole::Predicate,
                    analyses: predicate_readings,
                },
                evidence,
                clause_start,
                separator_kind,
                dash_policy,
                separator_span,
                span: Span::new(subject.span.start, predicate.span.end),
                confidence,
                blockers,
            });
        }
    }
    out
}

fn zero_copula_clause_start(
    sentence: SentenceSpan,
    subject_index: usize,
    subject: &Token<'_>,
    tokens: &[Token<'_>],
    boundaries: &ClauseBoundaryMap,
) -> Option<ZeroCopulaClauseStart> {
    let first_word = tokens.iter().enumerate().find(|(_, token)| {
        token.kind == TokenKind::Word && sentence.contains(token.span.start)
    })?;
    if first_word.0 == subject_index {
        return Some(ZeroCopulaClauseStart::SentenceInitial);
    }
    boundaries
        .boundaries()
        .iter()
        .filter(|boundary| {
            matches!(
                boundary.marker.kind,
                ClauseMarkerKind::Subordinator | ClauseMarkerKind::MultiwordSubordinator
            ) && boundary.marker.span.end <= subject.span.start
                && sentence.contains(boundary.marker.span.start)
        })
        .max_by_key(|boundary| boundary.marker.span.end)
        .filter(|boundary| {
            !tokens.iter().any(|token| {
                token.kind == TokenKind::Word
                    && boundary.marker.span.end <= token.span.start
                    && token.span.end <= subject.span.start
            })
        })
        .map(|_| ZeroCopulaClauseStart::AfterSubordinator)
}

fn zero_copula_separator(
    tokens: &[Token<'_>],
    subject_index: usize,
    predicate_index: usize,
) -> Option<(ZeroCopulaSeparatorKind, Span)> {
    let subject = &tokens[subject_index];
    let predicate = &tokens[predicate_index];
    let between = &tokens[(subject_index + 1)..predicate_index];
    if between.iter().all(|token| token.kind == TokenKind::Whitespace) {
        return Some((
            ZeroCopulaSeparatorKind::MissingDash,
            Span::new(subject.span.end, predicate.span.start),
        ));
    }
    let punctuation = between
        .iter()
        .filter(|token| token.kind == TokenKind::Punctuation)
        .collect::<Vec<_>>();
    if punctuation.len() == 1
        && matches!(punctuation[0].text, "—" | "–" | "-")
        && between.iter().all(|token| {
            token.kind == TokenKind::Whitespace
                || (token.kind == TokenKind::Punctuation
                    && token.span == punctuation[0].span)
        })
    {
        return Some((ZeroCopulaSeparatorKind::Dash, punctuation[0].span));
    }
    None
}


fn zero_copula_subject_evidence(
    surface: &str,
    analyses: &[crate::morph::MorphAnalysis],
) -> Option<(ZeroCopulaNominalEvidence, ZeroCopulaDashPolicy)> {
    if readings_prove_inanimate_proper_nominative(analyses) {
        return Some((
            ZeroCopulaNominalEvidence::InanimateProperSubjectCommonNominativePredicate,
            ZeroCopulaDashPolicy::Required,
        ));
    }
    if lower_ru(surface) == "это"
        && analyses.iter().any(|analysis| {
            analysis.pos == crate::morph::PartOfSpeech::Pronoun
                && analysis.features.case == Some(crate::morph::Case::Nominative)
        })
    {
        return Some((
            ZeroCopulaNominalEvidence::DemonstrativePronounSubjectCommonNominativePredicate,
            ZeroCopulaDashPolicy::NotRequired,
        ));
    }
    None
}

fn readings_prove_inanimate_proper_nominative(
    analyses: &[crate::morph::MorphAnalysis],
) -> bool {
    !analyses.is_empty()
        && analyses.iter().all(|analysis| {
            analysis.pos == crate::morph::PartOfSpeech::Noun
                && analysis.features.case == Some(crate::morph::Case::Nominative)
                && analysis.features.animacy == Some(crate::morph::Animacy::Inanimate)
        })
        && analyses.iter().any(|analysis| {
            analysis
                .features
                .grammemes
                .contains(&crate::morph::Grammeme::ProperName)
        })
}

fn readings_prove_common_nominative_noun(
    analyses: &[crate::morph::MorphAnalysis],
) -> bool {
    !analyses.is_empty()
        && analyses.iter().all(|analysis| {
            analysis.pos == crate::morph::PartOfSpeech::Noun
                && analysis.features.case == Some(crate::morph::Case::Nominative)
                && !analysis
                    .features
                    .grammemes
                    .contains(&crate::morph::Grammeme::ProperName)
        })
}
