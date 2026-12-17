fn coordinated_subject_predicate_edge_is_reportable(
    ctx: &DetectorContext<'_>,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
) -> bool {
    !syncretic_inanimate_object_order_is_plausible(ctx, edge)
        && !syncretic_preverbal_object_has_postposed_subject(ctx, edge)
}

fn legacy_coordinated_subject_predicate_edge_is_reportable(
    ctx: &DetectorContext<'_>,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
) -> bool {
    coordinated_subject_predicate_edge_is_reportable(ctx, edge)
        && !coordinated_subject_group_has_internal_modifier(ctx, edge)
}

fn modified_coordinated_subject_predicate_edge_is_reportable(
    ctx: &DetectorContext<'_>,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
) -> bool {
    coordinated_subject_predicate_edge_is_reportable(ctx, edge)
        && coordinated_subject_group_has_internal_modifier(ctx, edge)
}

fn coordinated_subject_group_has_internal_modifier(
    ctx: &DetectorContext<'_>,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
) -> bool {
    ctx.fact_store().coordination_groups().iter().any(|group| {
        group.kind == crate::syntax::CoordinationGroupKind::NominalSubject
            && group.members.first().is_some_and(|member| member.token.span == edge.left.token.span)
            && group.head_context.as_ref().is_some_and(|head| head.token.span == edge.right.token.span)
            && {
                let member_indices = group
                    .members
                    .iter()
                    .map(|member| member.token_index.get())
                    .collect::<BTreeSet<_>>();
                let connector_indices = group
                    .connectors
                    .iter()
                    .map(|connector| connector.token_index.get())
                    .collect::<BTreeSet<_>>();
                (group.start_token()..=group.end_token()).any(|index| {
                    ctx.tokens().get(index).is_some_and(|token| {
                        token.kind == TokenKind::Word
                            && !member_indices.contains(&index)
                            && !connector_indices.contains(&index)
                    })
                })
            }
    })
}

fn subject_predicate_edge_is_reportable(
    ctx: &DetectorContext<'_>,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
) -> bool {
    !subject_has_competing_role(ctx, edge)
        && !intervening_predicate_licenses_reflexive_infinitive(ctx, edge)
        && !competing_accusative_group(ctx, edge)
        && !manner_before_agreeing_participle(
            ctx, edge.right.token_index.get(), edge.left.token_index.get(),
        )
        && !infinitive_licenses_object(ctx, edge)
        && !earlier_head_allows_genitive_tail(ctx, edge)
        && !negative_existential_allows_genitive(ctx, edge)
        && !subject_token_is_structural_conjunction(edge)
        && !crate::syntax::subject_candidate_has_prepositional_homonym(
            ctx.tokens(), edge.left.token_index.get(), edge.right.token_index.get(),
            &edge.left.analyses, &|index| ctx.morph.analyze(ctx.tokens()[index].text),
        )
        && !predicate_has_impersonal_predicative_reading(ctx, edge)
        && !subject_is_member_of_actionable_coordination(ctx, edge)
        && !plural_predicate_has_preposed_coordination_tail(ctx, edge)
        && !postposed_subject_begins_nominal_list(ctx, edge)
        && !postposed_candidate_has_preverbal_nominative_subject(ctx, edge)
        && !semantic_gender_predicate_is_allowed(edge)
        && !syncretic_inanimate_object_order_is_plausible(ctx, edge)
        && !plural_transitive_predicate_allows_fronted_object(
            ctx, edge.left.token_index.get(), edge.right.token_index.get(),
        )
        && !syncretic_preverbal_object_has_postposed_subject(ctx, edge)
        && !transitive_predicate_has_postposed_subject(ctx, edge)
        && !subject_is_quantity_group_head(ctx, edge)
}

fn subject_token_is_structural_conjunction(edge: &crate::syntax::AgreementGraphEdge<'_>) -> bool {
    matches!(
        lower_ru(edge.left.token.text).as_str(),
        "и" | "или" | "либо" | "да" | "ни" | "а" | "но"
    )
}

fn predicate_has_impersonal_predicative_reading(
    ctx: &DetectorContext<'_>,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
) -> bool {
    ctx.morph
        .analyze(edge.right.token.text)
        .iter()
        .any(|analysis| analysis.pos == PartOfSpeech::Predicative)
}

fn plural_predicate_has_preposed_coordination_tail(
    ctx: &DetectorContext<'_>,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
) -> bool {
    let predicate = crate::morph::prefer_project_analyses(ctx.morph.analyze(edge.right.token.text));
    if !predicate
        .iter()
        .any(|analysis| analysis.features.number == Some(crate::morph::Number::Plural))
    {
        return false;
    }
    let Some(subject_index) = ctx
        .tokens()
        .iter()
        .position(|token| token.span == edge.left.token.span)
    else {
        return false;
    };
    let mut word_indices = Vec::new();
    for (index, token) in ctx.tokens()[..subject_index].iter().enumerate().rev() {
        if token.kind != TokenKind::Word {
            if token.text.chars().any(|ch| matches!(ch, '.' | '!' | '?' | ';' | ':' | '—')) {
                break;
            }
            continue;
        }
        word_indices.push(index);
        if word_indices.len() >= 6 {
            break;
        }
    }
    for (offset, index) in word_indices.iter().enumerate() {
        if !matches!(lower_ru(ctx.tokens()[*index].text).as_str(), "и" | "или" | "либо") {
            continue;
        }
        let Some(previous_index) = word_indices.get(offset + 1) else {
            continue;
        };
        let previous = crate::morph::prefer_project_analyses(
            ctx.morph.analyze(ctx.tokens()[*previous_index].text),
        );
        if previous.iter().any(|analysis| {
            matches!(analysis.pos, PartOfSpeech::Noun | PartOfSpeech::Pronoun)
                || analysis.pos.can_modify_noun()
        }) {
            return true;
        }
    }
    false
}

fn postposed_subject_begins_nominal_list(
    ctx: &DetectorContext<'_>,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
) -> bool {
    if edge.left.token.span.start < edge.right.token.span.start {
        return false;
    }
    let predicate = crate::morph::prefer_project_analyses(ctx.morph.analyze(edge.right.token.text));
    if !predicate
        .iter()
        .any(|analysis| analysis.features.number == Some(crate::morph::Number::Plural))
    {
        return false;
    }
    let tail = &ctx.text[edge.left.token.span.end..];
    let Some(comma) = tail.find(',') else {
        return false;
    };
    if tail[..comma].chars().any(|ch| matches!(ch, '.' | '!' | '?' | ';' | ':')) {
        return false;
    }
    ctx.word_tokens()
        .iter()
        .filter(|token| token.span.start >= edge.left.token.span.end + comma)
        .take(3)
        .any(|token| {
            crate::morph::prefer_project_analyses(ctx.analysis.raw_surface_readings(token.text).into_owned())
                .iter()
                .any(|analysis| {
                    matches!(analysis.pos, PartOfSpeech::Noun | PartOfSpeech::Pronoun)
                        && analysis.features.case == Some(crate::morph::Case::Nominative)
                })
        })
}

fn subject_is_member_of_actionable_coordination(
    ctx: &DetectorContext<'_>,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
) -> bool {
    ctx.fact_store().coordination_groups().iter().any(|group| {
        group.kind == crate::syntax::CoordinationGroupKind::NominalSubject
            && group.is_actionable()
            && group.agreement_number == Some(crate::morph::Number::Plural)
            && group
                .members
                .iter()
                .any(|member| member.token.span == edge.left.token.span)
    })
}

fn postposed_candidate_has_preverbal_nominative_subject(
    ctx: &DetectorContext<'_>,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
) -> bool {
    if edge.left.token.span.start < edge.right.token.span.start {
        return false;
    }
    let Some(predicate_index) = ctx
        .tokens()
        .iter()
        .position(|token| token.span == edge.right.token.span)
    else {
        return false;
    };
    let mut inspected_words = 0usize;
    for (token_index, token) in ctx.tokens()[..predicate_index].iter().enumerate().rev() {
        if token.kind != TokenKind::Word {
            if token.text.chars().any(|ch| matches!(ch, '.' | '!' | '?' | ';' | ':')) {
                break;
            }
            continue;
        }
        inspected_words += 1;
        if inspected_words > 3 {
            break;
        }
        if crate::morph::is_known_russian_preposition(token.text)
            || token_is_inside_actionable_prepositional_scope(ctx, token)
            || (crate::syntax::is_coordination_conjunction(token.text)
                && crate::syntax::is_sentence_initial(ctx.tokens(), token_index))
        {
            continue;
        }
        let readings = crate::morph::prefer_project_analyses(ctx.analysis.raw_surface_readings(token.text).into_owned());
        if readings.iter().any(|analysis| {
            matches!(analysis.pos, PartOfSpeech::Noun | PartOfSpeech::Pronoun)
                && analysis.features.case == Some(crate::morph::Case::Nominative)
        }) {
            return true;
        }
    }
    false
}

fn token_is_inside_actionable_prepositional_scope(
    ctx: &DetectorContext<'_>,
    token: &Token<'_>,
) -> bool {
    ctx.fact_store().prepositional_scope_groups().iter().any(|scope| {
        scope.is_actionable()
            && scope.span.start <= token.span.start
            && token.span.end <= scope.span.end
    })
}

fn subject_is_quantity_group_head(
    ctx: &DetectorContext<'_>,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
) -> bool {
    ctx.fact_store().government_frames().iter().any(|frame| {
        frame.kind == GovernmentFrameKind::Numeral
            && frame.dependent.token.span == edge.left.token.span
    })
}

/// «Звонок в дверь услышала только младшая дочь». Both nouns can
/// surface in the nominative or accusative. An agreeing postposed group plus
/// a transitive predicate is enough to veto, but not to rewrite, the fronted
/// candidate. Read the unprojected dictionary evidence for both slots.
fn transitive_predicate_has_postposed_subject(
    ctx: &DetectorContext<'_>,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
) -> bool {
    use crate::morph::{
        AdjectiveForm, Case, Grammeme, MorphCompatibility, Number, Tense,
        gender_compatibility, subject_predicate_compatibility,
    };

    if edge.left.token_index >= edge.right.token_index || !ctx.morph.has_large_opencorpora() {
        return false;
    }
    let readings = |text| ctx.analysis.raw_surface_readings(text);
    let predicate = readings(edge.right.token.text);
    let transitive = |a: &&crate::morph::MorphAnalysis| {
        a.is_opencorpora()
            && is_finite_agreeing_verb(a)
            && a.features.tense == Some(Tense::Past)
            && a.features.number == Some(Number::Singular)
            && a.has_grammeme(Grammeme::Transitive)
            && !a.has_grammeme(Grammeme::Impersonal)
    };
    if !predicate.iter().any(|a| transitive(&a)) {
        return false;
    }
    let fronted = readings(edge.left.token.text);
    if !fronted.iter().any(|a| {
        a.is_opencorpora()
            && a.pos == PartOfSpeech::Noun
            && a.features.case == Some(Case::Accusative)
            && edge.left.analyses.iter().any(|b| a.lemma == b.lemma)
    }) {
        return false;
    }
    let tokens = ctx.tokens();
    let Some(mut n) = expanded_next_plain_word(tokens, edge.right.token_index.get()) else {
        return false;
    };
    if matches!(tokens[n].text, "только" | "даже" | "именно") {
        let Some(next) = expanded_next_plain_word(tokens, n) else {
            return false;
        };
        n = next;
    }
    let agrees = |subject: &crate::morph::MorphAnalysis| {
        subject.is_opencorpora()
            && subject.pos == PartOfSpeech::Noun
            && subject.features.case == Some(Case::Nominative)
            && predicate.iter().filter(transitive).any(|v| {
                subject_predicate_compatibility(subject, v) == MorphCompatibility::Compatible
            })
    };
    if readings(tokens[n].text).iter().any(agrees) {
        return true;
    }

    let Some(head) = expanded_next_plain_word(tokens, n) else {
        return false;
    };
    let modifier = readings(tokens[n].text);
    readings(tokens[head].text).iter().any(|s| {
        agrees(s) && modifier.iter().any(|a| {
            a.is_opencorpora()
                && a.pos == PartOfSpeech::Adjective
                && a.features.adjective_form == Some(AdjectiveForm::Full)
                && a.features.case == Some(Case::Nominative)
                && a.features.number == s.features.number
                && gender_compatibility(a.features.number, s.features.number,
                                        a.features.gender, s.features.gender)
                    == MorphCompatibility::Compatible
        })
    })
}

fn syncretic_preverbal_object_has_postposed_subject(
    ctx: &DetectorContext<'_>,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
) -> bool {
    let subject = ctx.morph.analyze(edge.left.token.text);
    let nominal = subject
        .iter()
        .filter(|analysis| analysis.pos == PartOfSpeech::Noun)
        .collect::<Vec<_>>();
    let has_nominative = nominal
        .iter()
        .any(|analysis| analysis.features.case == Some(crate::morph::Case::Nominative));
    let has_accusative = nominal
        .iter()
        .any(|analysis| analysis.features.case == Some(crate::morph::Case::Accusative));
    if !(has_nominative && has_accusative) {
        return false;
    }
    let Some(sentence) = ctx.analysis.sentence_containing(Span::new(edge.left.token.span.start, edge.right.token.span.end))
    else {
        return false;
    };
    ctx.word_tokens()
        .iter()
        .filter(|token| {
            token.span.start >= edge.right.token.span.end && token.span.end <= sentence.end
        })
        .take(4)
        .any(|token| {
            let between = &ctx.text[edge.right.token.span.end..token.span.start];
            if between
                .chars()
                .any(|ch| matches!(ch, ',' | ';' | ':' | '—'))
            {
                return false;
            }
            if ctx.analysis.span_overlaps_technical(token.span) {
                return true;
            }
            let analyses = ctx.analysis.raw_surface_readings(token.text).into_owned();
            let nominal = analyses
                .iter()
                .filter(|analysis| {
                    matches!(analysis.pos, PartOfSpeech::Noun | PartOfSpeech::Pronoun)
                })
                .collect::<Vec<_>>();
            !nominal.is_empty()
                && nominal.iter().all(|analysis| {
                    analysis.features.case == Some(crate::morph::Case::Nominative)
                })
        })
}

fn syncretic_inanimate_object_order_is_plausible(
    ctx: &DetectorContext<'_>,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
) -> bool {
    let subject = ctx.morph.analyze(edge.left.token.text);
    let predicate = ctx.morph.analyze(edge.right.token.text);
    let nominal = subject
        .iter()
        .filter(|analysis| analysis.pos == PartOfSpeech::Noun)
        .collect::<Vec<_>>();
    let has_nominative = nominal
        .iter()
        .any(|analysis| analysis.features.case == Some(crate::morph::Case::Nominative));
    let has_inanimate_accusative = nominal.iter().any(|analysis| {
        analysis.features.case == Some(crate::morph::Case::Accusative)
            && analysis.features.animacy == Some(crate::morph::Animacy::Inanimate)
    });
    let predicate_has_first_or_second_person = predicate.iter().any(|analysis| {
        matches!(
            analysis.features.person,
            Some(crate::morph::Person::First | crate::morph::Person::Second)
        )
    });
    has_nominative && has_inanimate_accusative && predicate_has_first_or_second_person
}

/// In a Russian indefinite-personal clause a plural finite verb may have no
/// overt subject: "Срок перенесли". Do not label the fronted object a subject
/// when both accusative morphology and transitive predicate evidence exist.
fn plural_transitive_predicate_allows_fronted_object(
    ctx: &DetectorContext<'_>,
    nominal_index: usize,
    predicate_index: usize,
) -> bool {
    use crate::morph::{Case, Grammeme, Number, Person, Tense, VerbForm};
    if nominal_index >= predicate_index {
        return false;
    }
    let nominal = ctx.analysis.raw_surface_readings(ctx.tokens()[nominal_index].text);
    // In «Я писали» the indeclinable initial must not displace
    // the subject pronoun. Real abbreviations still take accusative:
    // «МЧС вызвали», «НДС изменили».
    let personal = nominal.iter().any(|a| {
        a.pos == PartOfSpeech::Pronoun && a.features.case == Some(Case::Nominative)
            && a.features.person.is_some()
    });
    if !nominal.iter().any(|a| {
        a.pos == PartOfSpeech::Noun && a.features.case == Some(Case::Accusative)
            && !(personal && a.has_grammeme(Grammeme::Abbreviation))
    }) {
        return false;
    }
    // «Изменили» and «писали» have both transitive and intransitive
    // readings. One complete transitive reading is enough to veto a
    // correction, not to prove a new subject. Project preference can drop
    // exactly this distinction, so read the original dictionary analyses.
    let predicate = ctx.analysis.raw_surface_readings(ctx.tokens()[predicate_index].text);
    let licenses_object = |a: &crate::morph::MorphAnalysis| {
        a.pos == PartOfSpeech::Verb
            && (a.features.verb_form == Some(VerbForm::Finite)
                || (a.features.verb_form.is_none() && a.features.tense.is_some()))
            && a.features.mood != Some(crate::morph::Mood::Imperative)
            && a.features.number == Some(Number::Plural)
            && (a.features.tense == Some(Tense::Past)
                || a.features.person == Some(Person::Third))
            && a.has_grammeme(Grammeme::Transitive)
            && !a.has_grammeme(Grammeme::Intransitive)
    };
    predicate.iter().any(licenses_object)
        && (predicate.iter().all(licenses_object)
            || !predicate_has_unambiguous_accusative(ctx, predicate_index))
}

/// Don't extend the ambiguous-verb veto to «ветер изменили погоду»:
/// the object slot is already filled. An accusative of duration is not
/// such a witness («письмо писали неделю»).
fn predicate_has_unambiguous_accusative(ctx: &DetectorContext<'_>, predicate: usize) -> bool {
    let Some(next) = expanded_next_plain_word(ctx.tokens(), predicate) else {
        return false;
    };
    let readings = ctx.analysis.analyses_for_token_index(crate::analysis::TokenIndex::new(next));
    !readings.is_empty() && readings.iter().all(|a| {
        a.pos == PartOfSpeech::Noun
            && a.features.case == Some(crate::morph::Case::Accusative)
            && !matches!(a.lemma.as_str(), "секунда" | "минута" | "неделя" | "весна" | "зима")
    })
}
