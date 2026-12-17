// Review-only constraints. They must not prune readings during disambiguation:
// the ordinary document rules can authorize automatic edits on those facts.
pub(crate) mod relative_review {
    use super::*;
    use crate::analysis::{AnalysisContext, TokenIndex};
    use crate::morph::{
        Animacy, Case, Gender, Grammeme, MorphAnalysis, Number, PartOfSpeech as Pos,
    };

    include!("review_subject.rs");

    pub(crate) struct Target {
        pub head: usize,
        pub governor: usize,
        pub predicate: usize,
        pub subject: Option<usize>,
        pub auxiliary: Option<usize>,
        pub clause_tail: Option<usize>,
        pub role: &'static str,
        pub case: Case,
        pub number: Number,
        pub gender: Option<Gender>,
        pub animacy: Option<Animacy>,
        pub scope: Span,
    }

    pub(crate) fn resolve(ctx: &AnalysisContext<'_>, index: usize) -> Option<Target> {
        let tokens = ctx.tokens();
        let raw = |i| ctx.analyses_for_token_index(TokenIndex::new(i));
        let previous = previous_non_whitespace_index(tokens, index)?;
        let prep =
            crate::morph::is_known_russian_preposition(tokens[previous].text).then_some(previous);
        let before = prep.unwrap_or(index);
        let left = previous_non_whitespace_index(tokens, before)?;
        let (comma, front) = if tokens[left].text == "," {
            (left, None)
        } else {
            let (comma, noun) = fronted_nominal_before(tokens, before, raw)?;
            (comma, Some(noun))
        };
        let head = previous_non_whitespace_index(tokens, comma)?;
        let facts = ctx.fact_store();
        if tokens[head].kind != TokenKind::Word
            || !facts
                .nominal_references()
                .for_head(TokenIndex::new(head))
                .is_empty()
        {
            return None;
        }

        let (first, head_reading) = unique_head(ctx, head, index)?;
        let auxiliary = if prep.is_none() && front.is_none() {
            passive_auxiliary(ctx, index, head_reading)
        } else {
            None
        };
        let predicate = bounded_relative_predicate(tokens, auxiliary.unwrap_or(index), raw)?;
        let number = head_reading.features.number?;
        let gender = (number == Number::Singular)
            .then_some(head_reading.features.gender)
            .flatten();
        if number == Number::Singular && gender.is_none() {
            return None;
        }
        let animacy = head_reading.features.animacy;
        // Never jump past an intervening preposition, conjunction, negation or
        // nested predicate to find a nominative in a different argument slot.
        for i in (index + 2..predicate).step_by(2) {
            if raw(i).is_empty()
                || crate::morph::is_known_russian_preposition(tokens[i].text)
                || raw(i)
                    .iter()
                    .any(|a| matches!(a.pos, Pos::Preposition | Pos::Conjunction))
                || matches!(tokens[i].text, "не" | "ни")
            {
                return None;
            }
        }

        let mut clause_tail = None;
        let (case, governor, role, subject) = if let Some(preposition) = prep {
            let case = prepositional_case(ctx, index, predicate, preposition, front, head_reading)?;
            (case, preposition, "prepositional_object", None)
        } else if let Some(front) = front {
            let subject = possessive_subject(ctx, index, predicate, comma, front)?;
            (Case::Genitive, front, "possessive_relative", subject)
        } else if let Some(end) = subject_clause_end(ctx, index, auxiliary, predicate, head_reading)
        {
            clause_tail = (end != predicate).then_some(end);
            (
                Case::Nominative,
                predicate,
                RelativePronounClauseRole::Subject.as_str(),
                None,
            )
        } else {
            let (role, subject) = bare_object(ctx, index, predicate)?;
            (role.expected_case()?, predicate, role.as_str(), subject)
        };
        // A preceding comma may begin a new finite matrix clause. Only
        // use this wider window for the positively identified subject.
        if previous_non_whitespace_index(tokens, first).is_some_and(|i| tokens[i].text == ",")
            && (case != Case::Nominative || !starts_finite_clause(ctx, first, head))
        {
            return None;
        }
        let last = predicate.max(subject.or(clause_tail).unwrap_or(predicate));
        if !facts.islands().can_link_tokens(head, last) || gap_has_newline(tokens, first, last) {
            return None;
        }
        Some(Target {
            head,
            governor,
            predicate,
            subject,
            auxiliary,
            clause_tail,
            role,
            case,
            number,
            gender,
            animacy,
            scope: Span::new(tokens[first].span.start, tokens[last].span.end),
        })
    }

    fn prepositional_case(
        ctx: &AnalysisContext<'_>,
        index: usize,
        predicate: usize,
        preposition: usize,
        front: Option<usize>,
        head: &MorphAnalysis,
    ) -> Option<Case> {
        let tokens = ctx.tokens();
        let raw = |i| ctx.analyses_for_token_index(TokenIndex::new(i));
        let predicates = raw(predicate);
        let verb = predicates
            .iter()
            .find(|a| a.is_opencorpora() && a.pos == Pos::Verb);
        let number = head.features.number?;
        let gender = (number == Number::Singular)
            .then_some(head.features.gender)
            .flatten();
        let animacy = head.features.animacy;
        let word = tokens[preposition].text;
        let case = if let Some(front) = front {
            // "доступ к которому": the noun owns the preposition.
            let case = relative_pronoun_unique_preposition_government_case(tokens, index)?.0;
            if !raw(front).iter().any(|a| {
                a.pos == Pos::Noun
                    && SYNTAX_NOUN_GOVERNMENT.lookup(&a.lemma).iter().any(|f| {
                        f.preposition.as_deref() == Some(word) && f.allowed_cases.contains(&case)
                    })
            }) {
                return None;
            }
            case
        } else if let Some((case, _, _)) =
            relative_pronoun_unique_preposition_government_case(tokens, index)
        {
            case
        } else {
            let lemma = &verb?.lemma;
            if predicates.iter().any(|a| a.lemma != *lemma) {
                return None;
            }
            // A verb can license both a selected complement and another
            // PP adjunct: работать на заводе / на завод, с понедельника.
            // Keep an existing matching source, goal or time reading.
            let competing = matches!(word, "в" | "во" | "на" | "с" | "со")
                && raw(index).iter().any(|r| {
                    r.features.number == Some(number)
                        && gender.is_none_or(|g| r.features.gender == Some(g))
                        && r.features.case.is_some_and(|c| {
                            SYNTAX_PREPOSITION_GOVERNMENT.allows_case(word, c)
                                == crate::morph::MorphCompatibility::Compatible
                        })
                });
            match (word, lemma.as_str()) {
                ("в" | "на", "храниться" | "располагаться" | "жить") if !competing => {
                    Case::Prepositional
                }
                ("по", "сверять" | "сверить" | "сверяться" | "ориентироваться") => {
                    Case::Dative
                }
                ("с" | "со", "дружить" | "беседовать" | "разговаривать" | "общаться")
                    if !competing || animacy == Some(Animacy::Animate) =>
                {
                    Case::Instrumental
                }
                // Animate companions, not a location of origin ("горы,
                // с которых мы шли"). No inference for generic "с".
                ("с" | "со", "ходить" | "гулять" | "путешествовать")
                    if animacy == Some(Animacy::Animate)
                        && number == Number::Plural
                        && overt_subject(ctx, index, predicate).is_some() =>
                {
                    Case::Instrumental
                }
                _ if competing => return None,
                _ => relative_prepositional_object_case(
                    tokens,
                    preposition,
                    predicates,
                    &SYNTAX_VERB_GOVERNMENT,
                )?,
            }
        };
        Some(case)
    }

    // Outer Option means that the possessive role was established; the
    // subject may be implicit in an indefinite-personal construction.
    fn possessive_subject(
        ctx: &AnalysisContext<'_>,
        index: usize,
        predicate: usize,
        comma: usize,
        front: usize,
    ) -> Option<Option<usize>> {
        let tokens = ctx.tokens();
        let raw = |i| ctx.analyses_for_token_index(TokenIndex::new(i));
        let predicates = raw(predicate);
        // Recover the nominal slot even if the observed relative has no
        // genitive reading. Do not assume the verb governs the relative.
        let front_readings = raw(front);
        if !front_readings.iter().all(|a| {
            a.pos == Pos::Noun
                && SYNTAX_NOUN_GOVERNMENT.lookup(&a.lemma).iter().all(|f| {
                    f.preposition.is_some() || f.allowed_cases.iter().all(|c| *c == Case::Genitive)
                })
        }) {
            return None;
        }
        let (role, witness) = fronted_nominal_role(
            tokens,
            next_non_whitespace_index(tokens, comma)?,
            front,
            index,
            predicate,
            // A following PP starts a new slot. Single letters such as
            // «в» also have nominal initial readings in OpenCorpora.
            |i| {
                if i > predicate && crate::morph::is_known_russian_preposition(tokens[i].text) {
                    &[] as &[MorphAnalysis]
                } else {
                    raw(i)
                }
            },
        );
        let implicit_object = relative_predicate_is_reliable_transitive(predicates)
            && predicates
                .iter()
                .all(|p| p.features.number == Some(Number::Plural))
            && front_readings
                .iter()
                .any(|a| a.features.case == Some(Case::Accusative))
            && !front_readings.iter().any(is_subject_reading)
            && (index + 2..predicate)
                .step_by(2)
                .all(|i| raw(i).iter().all(|a| a.pos == Pos::Adverb));
        if role == FrontedNominalRole::Unresolved && !implicit_object {
            return None;
        }
        Some(witness)
    }

    fn bare_object(
        ctx: &AnalysisContext<'_>,
        index: usize,
        predicate: usize,
    ) -> Option<(RelativePronounClauseRole, Option<usize>)> {
        let tokens = ctx.tokens();
        let raw = |i| ctx.analyses_for_token_index(TokenIndex::new(i));
        let predicates = raw(predicate);
        let verb = predicates
            .iter()
            .find(|a| a.is_opencorpora() && a.pos == Pos::Verb);
        let lemma = &verb?.lemma;
        let subject = overt_subject(ctx, index, predicate);
        // An independent plural subject can rule out a singular short
        // adjective/participle homonym of the finite predicate.
        if predicates.iter().any(|a| {
            if a.pos == Pos::Verb {
                return a.lemma != *lemma;
            }
            subject.is_none_or(|i| {
                raw(i)
                    .iter()
                    .any(|s| subject_predicate_pair_is_compatible(s, a))
            })
        }) {
            return None;
        }
        // In «книгу, которую я помог купить» the infinitive owns the
        // object. An independent subject is not sufficient in a chain.
        let mut tail = predicate;
        for _ in 0..4 {
            let Some(i) = following_word_after_plain_gap(tokens, tail) else {
                break;
            };
            if raw(i)
                .iter()
                .any(|a| a.features.verb_form == Some(crate::morph::VerbForm::Infinitive))
            {
                return None;
            }
            tail = i;
        }
        let frame = relative_bare_frame(predicates, &SYNTAX_VERB_GOVERNMENT);
        let case = match frame {
            RelativeBareFrame::Governed(case) if subject.is_some() => case,
            RelativeBareFrame::Default
                if subject.is_some() && matches!(lemma.as_str(), "заведовать" | "восхищаться") =>
            {
                Case::Instrumental
            }
            RelativeBareFrame::Default
                if subject.is_some()
                    && relative_predicate_is_reliable_transitive(predicates)
                    && raw(index).iter().any(|a| {
                        is_relative_pronoun_reading(a)
                            && matches!(a.features.case, Some(Case::Nominative | Case::Accusative))
                    })
                    && following_word_after_plain_gap(tokens, predicate.max(subject?))
                        .is_none() =>
            {
                Case::Accusative
            }
            _ => return None,
        };
        let role = match case {
            Case::Accusative => RelativePronounClauseRole::DirectObject,
            Case::Nominative => RelativePronounClauseRole::Subject,
            _ => RelativePronounClauseRole::GovernedObject(case),
        };
        Some((role, subject))
    }

    // No attachment based on the gender of a possibly erroneous relative.
    // Exclude coordination, possessive chains and competing bare nominals.
    // A pre-verbal PP cannot supply the post-verbal core argument.
    fn unique_head<'a>(
        ctx: &'a AnalysisContext<'_>,
        head: usize,
        relative: usize,
    ) -> Option<(usize, &'a MorphAnalysis)> {
        let tokens = ctx.tokens();
        let raw = |i| ctx.analyses_for_token_index(TokenIndex::new(i));
        let mut first = head;
        let mut has_predicate = false;
        for _ in 0..6 {
            let Some(i) = previous_adjacent_word_index(tokens, first) else {
                break;
            };
            first = i;
            if is_coordination_conjunction(tokens[i].text)
                || raw(i).iter().any(|a| a.pos == Pos::Numeral)
            {
                return None;
            }
            if crate::morph::is_known_russian_preposition(tokens[i].text) {
                continue;
            }
            if raw(i).iter().any(|a| a.pos == Pos::Noun)
                && !matches!(tokens[i].text, "Я" | "я")
                && !(has_predicate
                    && previous_adjacent_word_index(tokens, i).is_some_and(|p| {
                        crate::morph::is_known_russian_preposition(tokens[p].text)
                    }))
            {
                return None;
            }
            has_predicate |= analyses_prove_predicate(raw(i));
        }
        if previous_non_whitespace_index(tokens, first)
            .is_some_and(|i| tokens[i].kind == TokenKind::Number)
        {
            return None;
        }
        let previous = previous_adjacent_word_index(tokens, head);
        // Only a locally proved core position can exclude singular genitive
        // homonyms of plural nominative/accusative (e.g. "прислали открытки").
        let nominative = previous.is_some_and(|i| matches!(tokens[i].text, "это" | "Это"));
        let core = previous.is_some_and(|i| {
            !verb_is_immediately_negated(tokens, i)
                && raw(i).iter().any(|a| {
                    a.is_opencorpora()
                        && a.pos == Pos::Verb
                        && a.has_grammeme(Grammeme::Transitive)
                        && a.features.tense.is_some()
                })
                && raw(i).iter().all(|a| a.pos == Pos::Verb)
                && relative_bare_frame(raw(i), &SYNTAX_VERB_GOVERNMENT)
                    == RelativeBareFrame::Default
        });
        // A transfer/consumption verb may license a partitive even in
        // an affirmative clause (купил рыбы, которую...). Preserve a
        // supported singular unless a reviewed non-partitive frame rules
        // it out. Never prefer a plural based on transitivity alone.
        if core
            && raw(head).iter().any(|h| {
                h.pos == Pos::Noun
                    && h.features.case == Some(Case::Genitive)
                    && h.features.number == Some(Number::Singular)
                    && raw(relative).iter().any(|r| {
                        r.features.number == h.features.number
                            && r.features.gender == h.features.gender
                    })
            })
            && !raw(previous?)
                .iter()
                .filter(|a| a.features.tense.is_some())
                .all(|a| {
                    matches!(
                        a.lemma.as_str(),
                        "найти"
                            | "обнаружить"
                            | "выявить"
                            | "заметить"
                            | "проверить"
                            | "осмотреть"
                            | "прочитать"
                            | "исправить"
                    )
                })
        {
            return None;
        }
        let mut heads = raw(head).iter().filter(|a| {
            a.is_opencorpora()
                && a.pos == Pos::Noun
                && (!nominative || a.features.case == Some(Case::Nominative))
                && (!core || matches!(a.features.case, Some(Case::Nominative | Case::Accusative)))
        });
        let selected = heads.next()?;
        if selected.has_grammeme(Grammeme::ProperName)
            || crate::morph::is_common_gender_person(selected)
            || heads.any(|a| {
                a.lemma != selected.lemma
                    || a.features.number != selected.features.number
                    || a.features.gender != selected.features.gender
                    || a.features.animacy != selected.features.animacy
            })
        {
            return None;
        }
        Some((first, selected))
    }

    // Independent nominative only. An object homonym (книги), a noun in
    // a prepositional island or an implicit subject cannot prove a case.
    fn overt_subject(ctx: &AnalysisContext<'_>, index: usize, predicate: usize) -> Option<usize> {
        let tokens = ctx.tokens();
        let raw = |i| ctx.analyses_for_token_index(TokenIndex::new(i));
        let mut subject = following_word_after_plain_gap(
            tokens,
            if index + 2 == predicate {
                predicate
            } else {
                index
            },
        )?;
        if is_reliable_modifier(raw(subject)) {
            subject = following_word_after_plain_gap(tokens, subject)?;
        }
        if subject < predicate && subject + 2 != predicate {
            return None;
        }
        let readings = raw(subject);
        let personal = readings.iter().any(|a| {
            a.pos == Pos::Pronoun
                && a.features.case == Some(Case::Nominative)
                && a.features.person.is_some()
        });
        let mut candidates = readings
            .iter()
            .filter(|a| !personal || a.pos == Pos::Pronoun)
            .peekable();
        (candidates.peek().is_some()
            && candidates.all(|a| {
                a.features.case == Some(Case::Nominative)
                    && raw(predicate).iter().any(|p| {
                        subject_predicate_pair_is_compatible(a, p)
                            || (a.pos == Pos::Pronoun
                                && matches!(
                                    a.features.person,
                                    Some(
                                        crate::morph::Person::First | crate::morph::Person::Second
                                    )
                                )
                                && a.features.number == p.features.number
                                && p.features.tense == Some(crate::morph::Tense::Past))
                    })
            }))
        .then_some(subject)
    }
}
