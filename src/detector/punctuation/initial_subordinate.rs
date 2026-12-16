fn initial_subordinate_instruction_comma_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    markers: &[String],
    message: &str,
) -> Result<Vec<Issue>> {
    let marker_set = markers.iter().map(|value| lower_ru(value)).collect::<HashSet<_>>();
    let words = ctx.word_tokens();
    let mut out = Vec::new();

    for sentence in ctx.analysis.sentences().iter().copied() {
        let sentence_words = words
            .iter()
            .filter(|token| sentence.start <= token.span.start && token.span.end <= sentence.end)
            .skip_while(|token| {
                matches!(token.text, "-" | "*" | "+")
                    && is_markdown_fragment_line_at(ctx.text, token.span.start)
            })
            .collect::<Vec<_>>();
        let Some(marker) = sentence_words.first() else { continue; };
        let canonical_marker = ctx
            .fact_store()
            .clause_dependency_graph()
            .link_for_marker_start(marker.span.start)
            .map(|link| lower_ru(&link.marker.canonical))
            .unwrap_or_else(|| lower_ru(marker.text));
        if !marker_set.contains(&canonical_marker)
            || ctx.analysis.span_overlaps_grammar_opaque(marker.span)
        {
            continue;
        }

        let explicit_then = (matches!(canonical_marker.as_str(), "если" | "в случае если")).then(|| {
            sentence_words.iter().enumerate().skip(2).take(14).find_map(|(index, token)| {
                if lower_ru(token.text) != "то" {
                    return None;
                }
                let next = sentence_words.get(index + 1)?;
                // "то письмо", "то правило": demonstrative adjective,
                // not a correlative conjunction. Leave the graph to
                // establish the actual boundary before the main subject.
                let readings = crate::morph::prefer_project_analyses(ctx.morph.analyze(next.text));
                if readings.is_empty() || readings.iter().any(|a| {
                    (a.pos == crate::morph::PartOfSpeech::Noun || a.pos.can_modify_noun())
                        && a.features.gender == Some(crate::morph::Gender::Neuter)
                        && a.features.number == Some(crate::morph::Number::Singular)
                }) {
                    return None;
                }
                let main = sentence_words.iter().skip(index + 1).take(10)
                    .find(|word| token_proves_predicate(ctx, word))?;
                let tail = &ctx.text[token.span.end..main.span.start];
                if tail.contains([',', ';', ':', '\n', '\r']) {
                    return None;
                }
                Some(token)
            })
        }).flatten();
        let (boundary_before, main_predicate, subordinate_predicate) =
            if let Some(then_token) = explicit_then {
                let Some(main_predicate) = sentence_words
                    .iter()
                    .filter(|token| token.span.start > then_token.span.end)
                    .take(10)
                    .find(|token| token_proves_predicate(ctx, token))
                else {
                    continue;
                };
                let Some(subordinate_predicate) = sentence_words
                    .iter()
                    .rev()
                    .find(|token| {
                        token.span.start < then_token.span.start
                            && token_is_proven_nonimperative_predicate(ctx, token)
                    })
                else {
                    continue;
                };
                (
                    (*then_token).clone(),
                    (*main_predicate).clone(),
                    (*subordinate_predicate).clone(),
                )
            } else if let Some(boundary) =
                proven_initial_subordinate_finite_boundary(ctx, &sentence_words)
                    .or_else(|| proven_initial_indefinite_personal_boundary(ctx, &sentence_words))
            {
                boundary
            } else {
                if matches!(canonical_marker.as_str(), "пока" | "после того как" | "в случае если")
                    || ctx.fact_store().clause_dependency_graph()
                        .link_for_marker_start(marker.span.start)
                        .is_some_and(|link| link.is_actionable()
                            && link.order == crate::syntax::ClauseDependencyOrder::DependentBeforeParent
                            && link.parent_predicate.as_ref().is_some_and(|parent| {
                                ctx.fact_store().clause_cores().iter()
                                    .any(|core| core.predicate.token_index == parent.token_index)
                            }))
                {
                    continue;
                }
                let Some(main_predicate) = sentence_words
                    .iter()
                    .skip(2)
                    .take(14)
                    .find(|token| token_is_proven_instruction_predicate(ctx, token))
                else {
                    continue;
                };
                let subordinate_words = sentence_words
                    .iter()
                    .skip(1)
                    .take_while(|token| token.span.start < main_predicate.span.start)
                    .collect::<Vec<_>>();
                let Some(subordinate_predicate) = subordinate_words
                    .iter()
                    .rev()
                    .find(|token| token_is_proven_nonimperative_predicate(ctx, token))
                else {
                    continue;
                };
                let Some(previous) = sentence_words
                    .iter()
                    .take_while(|token| token.span.start < main_predicate.span.start)
                    .last()
                else {
                    continue;
                };
                if previous.span != subordinate_predicate.span {
                    continue;
                }
                (
                    (*main_predicate).clone(),
                    (*main_predicate).clone(),
                    (**subordinate_predicate).clone(),
                )
            };

        // A clause core stores the predicate word, not its negation. A
        // predicate-first boundary must not split "не отвечает". Recover
        // the particle only when it directly follows the proven dependent
        // predicate; otherwise the intervening phrase may be a main subject
        // that was not resolved (e.g. an opaque foreign term).
        let boundary_before = if boundary_before.span == main_predicate.span
            && let Some(negation) = sentence_words.iter().rev()
                .find(|token| token.span.end <= main_predicate.span.start)
                .filter(|token| lower_ru(token.text) == "не"
                    && plain_same_line_gap(ctx.text, token.span.end, main_predicate.span.start))
        {
            if !plain_same_line_gap(ctx.text, subordinate_predicate.span.end, negation.span.start) {
                continue;
            }
            (**negation).clone()
        } else {
            boundary_before
        };

        let Some(previous) = sentence_words
            .iter()
            .take_while(|token| token.span.start < boundary_before.span.start)
            .last()
        else {
            continue;
        };
        let gap = &ctx.text[previous.span.end..boundary_before.span.start];
        if gap.is_empty() || gap.contains(['\n', '\r']) || !gap.chars().all(char::is_whitespace) {
            continue;
        }
        let covered = Span::new(marker.span.start, main_predicate.span.end);
        if matches!(canonical_marker.as_str(), "после того как" | "в случае если")
            && ctx.text[covered.start..covered.end].contains(['\n', '\r'])
        {
            continue;
        }
        if ctx.analysis.span_overlaps_grammar_opaque(covered) {
            // Only the bounded indefinite-personal proof may bridge a
            // plain foreign subject phrase. The punctuation edit itself
            // remains outside every protected range.
            let foreign_subject_proven = proven_initial_indefinite_personal_boundary(ctx, &sentence_words)
                .is_some_and(|(boundary, main, subordinate)| {
                    boundary.span == boundary_before.span
                        && main.span == main_predicate.span
                        && subordinate.span == subordinate_predicate.span
                });
            let Some(link) = ctx.fact_store().clause_dependency_graph()
                .link_for_marker_start(marker.span.start) else { continue; };
            if !foreign_subject_proven
                || !crate::technical::only_plain_foreign_overlaps(
                    ctx.text, ctx.analysis.technical_spans(), covered,
                    Span::new(link.marker.span.end, subordinate_predicate.span.start),
                )
            {
                continue;
            }
        }
        let candidate = Span::new(previous.span.end, boundary_before.span.start);
        let mut issue = mk_issue(rule, ctx, candidate, message.to_owned(), Some(", ".to_owned()));
        issue.proof = Some(
            crate::syntax::DiagnosticProof::new(
                crate::syntax::DiagnosticProofKind::PunctuationConflict,
                crate::syntax::SyntaxConfidence::Strong,
            )
            .with_fact(crate::syntax::DiagnosticFact::new(
                "subordinate_marker", marker.text, Some(marker.span),
            ))
            .with_fact(crate::syntax::DiagnosticFact::new(
                "subordinate_predicate", subordinate_predicate.text, Some(subordinate_predicate.span),
            ))
            .with_fact(crate::syntax::DiagnosticFact::new(
                "main_predicate", main_predicate.text, Some(main_predicate.span),
            ))
            .with_conflict(crate::syntax::DiagnosticConflict {
                kind: "missing_comma_after_initial_subordinate_clause".to_owned(),
                expected: vec!["comma before main clause".to_owned()],
                observed: vec!["whitespace only".to_owned()],
                span: candidate,
            }),
        );
        out.push(issue);
    }
    Ok(out)
}

fn token_is_proven_nonimperative_predicate(ctx: &DetectorContext<'_>, token: &Token<'_>) -> bool {
    let analyses = crate::morph::prefer_project_analyses(ctx.analysis.raw_surface_readings(token.text).into_owned());
    !analyses.is_empty() && analyses.iter().all(|analysis| {
        analysis.supports_subject_predicate_agreement()
            && analysis.features.mood != Some(crate::morph::Mood::Imperative)
    })
}

fn proven_initial_subordinate_finite_boundary<'a>(
    ctx: &DetectorContext<'a>,
    words: &[&Token<'a>],
) -> Option<(Token<'a>, Token<'a>, Token<'a>)> {
    let marker = *words.first()?;
    let facts = ctx.fact_store();
    let link = facts
        .clause_dependency_graph()
        .link_for_marker_start(marker.span.start)?;
    if !link.is_actionable()
        || link.order != crate::syntax::ClauseDependencyOrder::DependentBeforeParent
    {
        return None;
    }
    let subordinate_predicate = link.dependent_predicate.as_ref()?;
    let main_predicate = link.parent_predicate.as_ref()?;
    // A direct inner complement can make the nearest-predicate link
    // reciprocal. Never treat that embedded predicate as the main one.
    let nested = facts.clause_dependency_graph().links().iter().find(|inner| {
        inner.order == crate::syntax::ClauseDependencyOrder::ParentBeforeDependent
            && inner.parent_predicate.as_ref().is_some_and(|p| p.token_index == subordinate_predicate.token_index)
            && inner.dependent_predicate.as_ref().is_some_and(|p| p.token_index == main_predicate.token_index)
    });
    if let Some(inner) = nested {
        return proven_initial_embedded_complement_boundary(ctx, words, link, inner);
    }
    let main_core = facts
        .clause_cores()
        .iter()
        .find(|core| core.predicate.token_index == main_predicate.token_index)?;
    // ClauseCore can carry a genuine agreement conflict, rather than an
    // agreeing subject. In this bounded pattern the supposed main subject
    // can also be a fronted object; defer to the stricter role proof below.
    if supports_initial_indefinite_personal_marker(&link.marker.canonical)
        && words.iter().position(|w| w.span == subordinate_predicate.token.span)
            .zip(words.iter().position(|w| w.span == main_predicate.token.span))
            .is_some_and(|(left, right)| right == left + 2
                && words[left + 1].span == main_core.subject.token.span)
        && initial_indefinite_personal_object(ctx, &main_core.subject.token)
        && initial_indefinite_personal_predicate(ctx, &main_predicate.token)
    {
        return None;
    }
    if matches!(link.marker.canonical.as_str(), "если" | "в случае если")
        && let Some(correlative) = proven_initial_correlative(ctx, words, subordinate_predicate, main_core)
    {
        return Some((correlative, main_predicate.token.clone(), subordinate_predicate.token.clone()));
    }
    let mut boundary_before = if main_core.subject.token.span.start < main_core.predicate.token.span.start {
        // ClauseCore stores the subject head for ordinary agreement. Recover
        // a proven attributive group before choosing the comma position.
        let head = &main_core.subject;
        let analyses_for = |index: usize| crate::morph::prefer_project_analyses(
            facts.ambiguity().analyses_for_token(crate::analysis::TokenIndex::new(index)).to_vec()
        );
        let start = facts.nominal_groups().iter()
            .filter(|group| group.head.token_index == head.token_index
                && group.is_actionable()
                && group.span.start >= subordinate_predicate.token.span.end
                && !ctx.text[group.span.start..group.span.end].contains(['\n', '\r'])
                && crate::syntax::nominal_group_roles_are_plausible(group, &analyses_for)
                && head.analyses.iter().any(|noun| {
                    noun.pos == crate::morph::PartOfSpeech::Noun
                        && noun.features.case == Some(crate::morph::Case::Nominative)
                        && group.modifiers.iter().all(|modifier| {
                            let readings = analyses_for(modifier.token_index.get());
                            !readings.is_empty() && readings.iter().all(|a| {
                                a.pos.can_modify_noun()
                                    && a.features.adjective_form == Some(crate::morph::AdjectiveForm::Full)
                            }) && readings.iter().any(|a| {
                                a.features.case == Some(crate::morph::Case::Nominative)
                                    && crate::morph::can_agree_as_adj_noun(a, noun)
                            })
                        })
                }))
            .map(|group| group.span.start)
            .chain(std::iter::once(main_core.subject_span.start))
            .min()?;
        (*words.iter().find(|token| token.span.start == start)?).clone()
    } else {
        main_core.predicate.token.clone()
    };

    // If a potential correlative precedes the proven main group, a comma
    // after "то" is unsafe: the token may be a demonstrative object instead.
    // Resolve the correlative only with a proven intransitive subordinate
    // verb; otherwise abstain rather than choose between two attachments.
    if matches!(link.marker.canonical.as_str(), "если" | "в случае если") {
        if let Some(previous) = words.iter().rev()
            .find(|token| token.span.end <= boundary_before.span.start)
            .filter(|token| lower_ru(token.text) == "то"
                && plain_same_line_gap(ctx.text, token.span.end, boundary_before.span.start))
        {
            let readings = crate::morph::prefer_project_analyses(ctx.morph.analyze(subordinate_predicate.token.text));
            let Some(first) = readings.first() else { return None; };
            if !readings.iter().all(|a| a.pos == crate::morph::PartOfSpeech::Verb
                && a.lemma == first.lemma
                && a.features.grammemes.contains(&crate::morph::Grammeme::Intransitive)
                && !a.features.grammemes.contains(&crate::morph::Grammeme::Transitive))
            {
                return None;
            }
            boundary_before = (**previous).clone();
        }
    }
    Some((
        boundary_before,
        main_predicate.token.clone(),
        subordinate_predicate.token.clone(),
    ))
}

/// A bounded initial subordinate followed by an overt accusative object
/// and a plural transitive predicate may introduce an indefinite-personal
/// main clause without a subject core. Do not guess across a possible
/// object of the first verb, an unknown phrase, or another clause marker.
fn proven_initial_indefinite_personal_boundary<'a>(
    ctx: &DetectorContext<'a>,
    words: &[&Token<'a>],
) -> Option<(Token<'a>, Token<'a>, Token<'a>)> {
    use crate::morph::{Grammeme, Mood, Number, PartOfSpeech};
    let facts = ctx.fact_store();
    let link = facts.clause_dependency_graph().link_for_marker_start(words.first()?.span.start)?;
    if !link.is_actionable()
        || !supports_initial_indefinite_personal_marker(&link.marker.canonical)
        || link.order != crate::syntax::ClauseDependencyOrder::DependentBeforeParent
    {
        return None;
    }
    let left = link.dependent_predicate.as_ref()?;
    let right = link.parent_predicate.as_ref()?;
    let left_index = words.iter().position(|w| w.span == left.token.span)?;
    let right_index = words.iter().position(|w| w.span == right.token.span)?;
    if right_index != left_index + 2 {
        return None;
    }
    let object = *words.get(left_index + 1)?;
    let prefix = words.iter().copied().filter(|word| {
        word.span.start >= link.marker.span.end && word.span.end <= left.token.span.start
    }).collect::<Vec<_>>();
    let readings = |token: &Token<'_>| crate::morph::prefer_project_analyses(ctx.analysis.raw_surface_readings(token.text).into_owned());
    let left_readings = readings(&left.token);
    if left_readings.is_empty() || !left_readings.iter().all(|a| {
        a.pos == PartOfSpeech::Verb
            && a.supports_subject_predicate_agreement()
            && a.features.mood != Some(Mood::Imperative)
            && a.has_grammeme(Grammeme::Intransitive)
            && !a.has_grammeme(Grammeme::Transitive)
    }) || !initial_indefinite_personal_predicate(ctx, &right.token) {
        return None;
    }
    // Accept a proven Russian preposed subject, or a short unknown
    // alphabetic Latin term directly before a singular finite predicate.
    let russian_subject = facts.clause_cores().iter().any(|core| {
        core.is_actionable()
            && core.predicate.token_index == left.token_index
            && core.subject.token.span.start >= link.marker.span.end
            && core.subject.token.span.end <= left.token.span.start
            && prefix.iter().all(|word| {
                (core.subject_span.start <= word.span.start && word.span.end <= core.subject_span.end)
                    || lower_ru(word.text) == "не"
            })
    });
    // An arbitrary Latin phrase can be an adverbial or discourse marker,
    // not a subject ("of course"). Use a reviewed nominal vocabulary.
    let latin_subject = link.marker.canonical == "несмотря на то что"
        && prefix.len() == 2
        && prefix.iter().all(|word| readings(word).is_empty())
        && matches!((
            prefix[0].text.to_ascii_lowercase().as_str(),
            prefix[1].text.to_ascii_lowercase().as_str(),
        ), ("health", "check") | ("load", "balancer") | ("worker", "pool")
            | ("message", "broker") | ("rate", "limiter"))
        && left_readings.iter().all(|a| a.features.number == Some(Number::Singular));
    if !russian_subject && !latin_subject {
        return None;
    }
    if !initial_indefinite_personal_object(ctx, object) {
        return None;
    }
    let sentence_end = words.last()?.span.end;
    if facts.predicate_cores().iter().any(|core| {
        core.is_actionable()
            && core.predicate.token.span.start > right.token.span.start
            && core.predicate.token.span.start < sentence_end
    }) {
        return None;
    }
    let covered = &ctx.text[link.marker.span.end..right.token.span.start];
    if covered.contains(['\r', '\n']) || !covered.chars().all(|c| c.is_alphabetic() || c.is_whitespace())
        || !plain_same_line_gap(ctx.text, left.token.span.end, object.span.start)
        || !plain_same_line_gap(ctx.text, object.span.end, right.token.span.start)
    {
        return None;
    }
    Some((object.clone(), right.token.clone(), left.token.clone()))
}

fn supports_initial_indefinite_personal_marker(marker: &str) -> bool {
    matches!(marker, "несмотря на то что" | "поскольку" | "хотя" | "так как")
}

fn initial_indefinite_personal_predicate(ctx: &DetectorContext<'_>, token: &Token<'_>) -> bool {
    use crate::morph::{Grammeme, Mood, Number, PartOfSpeech, Person, Tense};
    let readings = crate::morph::prefer_project_analyses(ctx.analysis.raw_surface_readings(token.text).into_owned());
    !readings.is_empty() && readings.iter().all(|a| {
        a.pos == PartOfSpeech::Verb
            && a.supports_subject_predicate_agreement()
            && a.features.number == Some(Number::Plural)
            && a.features.mood != Some(Mood::Imperative)
            && (a.features.tense == Some(Tense::Past) || a.features.person == Some(Person::Third))
            && a.has_grammeme(Grammeme::Transitive)
            && !a.has_grammeme(Grammeme::Intransitive)
    })
}

// Nominative/accusative syncretism is allowed only for inanimate nouns.
fn initial_indefinite_personal_object(ctx: &DetectorContext<'_>, token: &Token<'_>) -> bool {
    use crate::morph::{Animacy, Case, Number, PartOfSpeech};
    let readings = crate::morph::prefer_project_analyses(ctx.analysis.raw_surface_readings(token.text).into_owned());
    !readings.is_empty()
        && readings.iter().any(|a| a.pos == PartOfSpeech::Noun && a.features.case == Some(Case::Accusative))
        && readings.iter().all(|a| {
            a.pos == PartOfSpeech::Noun && a.features.number == Some(Number::Singular)
                && matches!(a.features.case, Some(Case::Accusative | Case::Nominative))
                && (a.features.case != Some(Case::Nominative) || a.features.animacy == Some(Animacy::Inanimate))
        })
}

/// Recognize "если <intransitive predicate>, то <subject group> <verb>".
/// Substantivized adjectives can also have a nominal reading in OpenCorpora.
/// An agreeing full adjective reading is sufficient here because the
/// intransitive predicate and explicit correlative constrain attachment.
fn proven_initial_correlative<'a>(
    ctx: &DetectorContext<'a>,
    words: &[&Token<'a>],
    subordinate: &crate::syntax::ClauseTerm<'a>,
    main: &crate::syntax::ClauseCore<'a>,
) -> Option<Token<'a>> {
    use crate::morph::{AdjectiveForm, Case, Grammeme, PartOfSpeech};
    if !main.is_actionable() || main.subject_position != crate::syntax::ClauseSubjectPosition::Preposed {
        return None;
    }
    let i = words.iter().position(|w| w.span == subordinate.token.span)?;
    let j = words.iter().position(|w| w.span == main.subject.token.span)?;
    if !(i + 2..=i + 5).contains(&j) {
        return None;
    }
    let then = *words.get(i + 1)?;
    if lower_ru(then.text) != "то" || !same_line_optional_comma_gap(ctx.text, subordinate.token.span.end, then.span.start) {
        return None;
    }
    let readings = crate::morph::prefer_project_analyses(ctx.morph.analyze(subordinate.token.text));
    if readings.is_empty() || !readings.iter().all(|a| a.pos == PartOfSpeech::Verb
        && a.has_grammeme(Grammeme::Intransitive) && !a.has_grammeme(Grammeme::Transitive)) {
        return None;
    }
    if !words[i+1..=j].windows(2).all(|pair| plain_same_line_gap(ctx.text, pair[0].span.end, pair[1].span.start)) {
        return None;
    }
    let modifiers = &words[i+2..j];
    if !main.subject.analyses.iter().any(|noun| {
        noun.pos == PartOfSpeech::Noun && noun.features.case == Some(Case::Nominative)
            && modifiers.iter().all(|word| {
                let analyses = crate::morph::prefer_project_analyses(ctx.morph.analyze(word.text));
                analyses.iter().all(|a| a.pos == PartOfSpeech::Noun ||
                    (a.pos.can_modify_noun() && a.features.adjective_form == Some(AdjectiveForm::Full)))
                    && analyses.iter().any(|a| a.pos.can_modify_noun()
                        && a.features.adjective_form == Some(AdjectiveForm::Full)
                        && a.features.case == Some(Case::Nominative)
                        && crate::morph::can_agree_as_adj_noun(a, noun))
            })
    }) {
        return None;
    }
    Some(then.clone())
}

fn same_line_optional_comma_gap(text: &str, start: usize, end: usize) -> bool {
    let Some(gap) = text.get(start..end) else { return false; };
    !gap.is_empty() && !gap.contains(['\r', '\n'])
        && gap.chars().all(|c| c.is_whitespace() || c == ',')
        && gap.chars().filter(|&c| c == ',').count() <= 1
}

/// A deliberately narrow escape from a reciprocal nearest-predicate
/// link: "когда X замечает, что Y переполнена, он снижает ...".
/// The embedded clause must already have its opening comma; its core
/// must end directly before an independent preposed pronoun and verb.
fn proven_initial_embedded_complement_boundary<'a>(
    ctx: &DetectorContext<'a>,
    words: &[&Token<'a>],
    outer: &crate::syntax::ClauseDependencyLink<'a>,
    inner: &crate::syntax::ClauseDependencyLink<'a>,
) -> Option<(Token<'a>, Token<'a>, Token<'a>)> {
    use crate::syntax::{ClausePredicateKind, ClauseSubjectPosition};
    if !inner.is_actionable() || inner.marker.canonical != "что" {
        return None;
    }
    let subordinate = outer.dependent_predicate.as_ref()?;
    let embedded = inner.dependent_predicate.as_ref()?;
    let facts = ctx.fact_store();
    let opening = ctx.text.get(subordinate.token.span.end..inner.marker.span.start)?;
    if !opening.contains(',') || !same_line_optional_comma_gap(ctx.text, subordinate.token.span.end, inner.marker.span.start) {
        return None;
    }
    let core = facts.clause_cores().iter().find(|c| c.is_actionable()
        && c.predicate.token_index == embedded.token_index
        && c.subject_position == ClauseSubjectPosition::Preposed
        && matches!(c.predicate_kind, ClausePredicateKind::ShortParticiple | ClausePredicateKind::ShortAdjective)
        && c.subject_span.start >= inner.marker.span.end)?;
    let end = words.last()?.span.end;
    let candidates = facts.clause_cores().iter().filter(|c| c.is_actionable()
        && c.predicate.token.span.start > core.span.end && c.predicate.token.span.end <= end).collect::<Vec<_>>();
    let [main] = candidates.as_slice() else { return None; };
    if main.island_id != core.island_id || main.subject_position != ClauseSubjectPosition::Preposed
        || !main.is_finite_verbal()
        || !matches!(lower_ru(main.subject.token.text).as_str(), "он" | "она" | "оно" | "они" | "мы" | "вы" | "я" | "ты")
        || !same_line_optional_comma_gap(ctx.text, embedded.token.span.end, main.subject.token.span.start)
        || !plain_same_line_gap(ctx.text, main.subject.token.span.end, main.predicate.token.span.start)
        || !plain_same_line_gap(ctx.text, inner.marker.span.end, core.subject_span.start)
    {
        return None;
    }
    Some((main.subject.token.clone(), main.predicate.token.clone(), embedded.token.clone()))
}
