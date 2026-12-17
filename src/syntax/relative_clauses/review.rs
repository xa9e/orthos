// Review-only constraints. They must not prune readings during disambiguation:
// the ordinary document rules can authorize automatic edits on those facts.
pub(crate) mod relative_review {
    use super::*;
    use crate::analysis::{AnalysisContext, TokenIndex};
    use crate::morph::{
        Animacy, Case, Gender, Grammeme, MorphAnalysis, Number, PartOfSpeech as Pos,
    };

    include!("review_subject.rs");
    include!("review_head.rs");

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

        let Antecedent {
            first,
            reading: head_reading,
            matrix,
        } = unique_head(ctx, head, index)?;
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
        // The dictionary cannot enumerate all titles usable for a woman
        // («логопед, которая …»). A biologically possible feminine reading
        // is a reason to abstain, not evidence for changing the gender.
        if number == Number::Singular
            && gender == Some(Gender::Masculine)
            && animacy == Some(Animacy::Animate)
            && raw(index)
                .iter()
                .any(|r| r.features.gender == Some(Gender::Feminine))
        {
            return None;
        }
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
            let start = predicate.max(subject?);
            let end = complete_relative_tail(ctx, start, false)?;
            // A parenthesis can defer the controlling infinitive past
            // the comma («которую я помог, пока ты спал, написать»).
            if matches!(role, RelativePronounClauseRole::GovernedObject(_))
                && raw(predicate)
                    .iter()
                    .any(|p| matches!(p.lemma.as_str(), "помочь" | "помогать"))
                && next_non_whitespace_index(tokens, end).is_some_and(|i| tokens[i].text == ",")
            {
                return None;
            }
            clause_tail = (end != start).then_some(end);
            (role.expected_case()?, predicate, role.as_str(), subject)
        };
        // A comma before the matrix can no longer turn into a list of
        // antecedents. Do not make the same assumption for a bare noun.
        if !matrix
            && previous_non_whitespace_index(tokens, first).is_some_and(|i| tokens[i].text == ",")
            && (case != Case::Nominative || !starts_finite_clause(ctx, first, head))
        {
            return None;
        }
        let last = predicate
            .max(subject.unwrap_or(predicate))
            .max(clause_tail.unwrap_or(predicate));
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
                    }) =>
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

    fn subject_agrees(s: &MorphAnalysis, p: &MorphAnalysis) -> bool {
        subject_predicate_pair_is_compatible(s, p)
            || (s.pos == Pos::Pronoun
                && s.features.case == Some(Case::Nominative)
                && matches!(
                    s.features.person,
                    Some(crate::morph::Person::First | crate::morph::Person::Second)
                )
                && s.features.number == p.features.number
                && p.features.tense == Some(crate::morph::Tense::Past))
    }

    // Independent nominative only. An object homonym (книги), a noun in
    // a prepositional island or an implicit subject cannot prove a case.
    // Adverbs may occur on either side of the subject, but the words
    // between it and the predicate may not introduce another argument.
    fn overt_subject(ctx: &AnalysisContext<'_>, index: usize, predicate: usize) -> Option<usize> {
        let tokens = ctx.tokens();
        let raw = |i| ctx.analyses_for_token_index(TokenIndex::new(i));
        let mut subject = following_word_after_plain_gap(tokens, index)?;
        for _ in 0..3 {
            if subject == predicate || !adjunct_adverb(raw(subject)) {
                break;
            }
            subject = following_word_after_plain_gap(tokens, subject)?;
        }
        if subject == predicate {
            subject = following_word_after_plain_gap(tokens, predicate)?;
        }
        let start = subject;
        if is_reliable_modifier(raw(subject)) {
            subject = following_word_after_plain_gap(tokens, subject)?;
        }
        if subject < predicate
            && !(subject + 2..predicate)
                .step_by(2)
                .all(|i| adjunct_adverb(raw(i)))
        {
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
                    && raw(predicate).iter().any(|p| subject_agrees(a, p))
                    && (subject == start
                        || (a.pos == Pos::Noun
                            && raw(start)
                                .iter()
                                .any(|m| crate::morph::can_agree_as_adj_noun(m, a))))
            }))
        .then_some(subject)
    }
}
