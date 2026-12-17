fn semantic_gender_predicate_is_allowed(edge: &crate::syntax::AgreementGraphEdge<'_>) -> bool {
    if edge.right.analyses.is_empty() {
        return false;
    }
    let predicate_genders = edge
        .right
        .analyses
        .iter()
        .filter(|analysis| {
            matches!(
                analysis.pos,
                crate::morph::PartOfSpeech::Verb | crate::morph::PartOfSpeech::Participle
            ) && analysis.features.tense == Some(crate::morph::Tense::Past)
                && analysis.features.number == Some(crate::morph::Number::Singular)
        })
        .filter_map(|analysis| analysis.features.gender)
        .collect::<BTreeSet<_>>();
    let mut predicate_genders = predicate_genders.into_iter();
    let Some(predicate_gender) = predicate_genders.next() else {
        return false;
    };
    if predicate_genders.next().is_some() {
        return false;
    }

    edge.left.analyses.iter().any(|analysis| {
        crate::morph::subject_allows_semantic_gender_agreement(analysis, predicate_gender)
    })
}

/// A nominal projection need not be the token's role in the sentence.
/// This is grammatical evidence, independent of the proofreading profile.
/// Reject only the spurious subject edge, not a competing real subject.
fn subject_has_competing_role(
    ctx: &DetectorContext<'_>,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
) -> bool {
    use crate::morph::{Case, MorphCompatibility, subject_predicate_agreement_check};

    let word = edge.left.token.text;
    let index = edge.left.token_index.get();
    if crate::syntax::modal_li_at(ctx.tokens(), index) {
        return true;
    }
    if !matches!(word, "это" | "ЭТО" | "куда") {
        return false;
    }
    let Some(mut previous) = expanded_previous_plain_word(ctx.tokens(), index) else {
        return false;
    };
    if word == "куда" {
        use crate::morph::Person;
        // In «ты куда пропал?» the admissible adverb is not the
        // proper-name homograph Куда. A first/second-person pronoun
        // fixes number and person, but does not fix past-tense gender.
        return edge.left.token_index < edge.right.token_index
            && ctx.analysis.raw_surface_readings(word).iter().any(|a| a.pos == PartOfSpeech::Adverb)
            && ctx.analysis.raw_surface_readings(previous.text).iter().any(|a| {
                let person = a.features.person;
                a.pos == PartOfSpeech::Pronoun
                    && a.features.case == Some(Case::Nominative)
                    && matches!(person, Some(Person::First | Person::Second))
                    && a.features.number.is_some()
                    && edge.right.analyses.iter().any(|verb| {
                        verb.pos == PartOfSpeech::Verb
                            && a.features.number == verb.features.number
                            && verb.features.person.is_none_or(|p| Some(p) == person)
                    })
            });
    }

    // «Вы это [уже] видели?» has a personal subject compatible with the
    // predicate and an accusative object. The same applies to «вы уже это…».
    if edge.left.token_index >= edge.right.token_index
        || !ctx.analysis.raw_surface_readings(word).iter().any(|a| {
            matches!(a.pos, PartOfSpeech::Pronoun | PartOfSpeech::Adjective)
                && a.features.case == Some(Case::Accusative)
        })
    {
        return false;
    }
    if previous.text == "уже" {
        let Some(pronoun) = expanded_previous_plain_word(ctx.tokens(), index - 2) else {
            return false;
        };
        previous = pronoun;
    }
    ctx.analysis.raw_surface_readings(previous.text).iter().any(|a| {
        a.pos == PartOfSpeech::Pronoun
            && a.features.case == Some(Case::Nominative)
            && a.features.person.is_some()
            && edge.right.analyses.iter().any(|verb| {
                verb.pos == PartOfSpeech::Verb
                    && subject_predicate_agreement_check(a, verb).compatibility
                        == MorphCompatibility::Compatible
            })
    })
}

/// In «надежды не было» the singular genitive shares a surface with a
/// nominative plural. The projected subject only contains the latter. Check
/// the readings left by contextual disambiguation, not a fresh dictionary
/// lookup: «новые встречи» can already exclude the genitive.
fn negative_existential_allows_genitive(
    ctx: &DetectorContext<'_>,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
) -> bool {
    use crate::morph::{Case, Gender, Number, Person, Tense};

    if !edge.right.analyses.iter().any(|verb| {
        verb.pos == PartOfSpeech::Verb
            && verb.lemma == "быть"
            && verb.features.number == Some(Number::Singular)
            && match verb.features.tense {
                Some(Tense::Past) => verb.features.gender == Some(Gender::Neuter),
                Some(Tense::Future) => verb.features.person == Some(Person::Third),
                _ => false,
            }
    }) || !expanded_previous_plain_word(ctx.tokens(), edge.right.token_index.get())
        .is_some_and(|previous| lower_ru(previous.text) == "не")
    {
        return false;
    }

    let facts = ctx.fact_store().ambiguity();
    let head = edge.left.token_index;
    let genitive = |a: &&crate::morph::MorphAnalysis| {
        matches!(a.pos, PartOfSpeech::Noun | PartOfSpeech::Pronoun)
            && matches!(a.features.case, Some(Case::Genitive | Case::Partitive))
    };
    let mut alternatives = facts.analyses_for_token(head).iter().filter(genitive).peekable();
    if alternatives.peek().is_none() {
        return false;
    }

    // A plural short predicate in «встречи не было назначены» points
    // back to the nominative, unlike e.g. «встречи не было видно».
    if expanded_next_plain_word(ctx.tokens(), edge.right.token_index.get()).is_some_and(|i| {
        let next = facts.analyses_for_token(crate::analysis::TokenIndex::new(i));
        !next.is_empty() && next.iter().all(|a| {
            is_inflectable_short_predicate(a)
                && a.features.number == Some(Number::Plural)
                && edge.left.analyses.iter().any(|n| same_known_number_and_gender(n, a))
        })
    }) {
        return false;
    }

    // Substantivized adjectives (e.g. «новые») may have blocked a
    // modifier edge. Keep a matching nominative adjective as evidence
    // unless some reading still licenses the genitive.
    let previous = preceding_subject_readings(ctx, edge);
    !previous.iter().any(|a| {
        a.pos.can_modify_noun() && a.features.case == Some(Case::Nominative)
            && edge.left.analyses.iter().any(|n| crate::morph::can_agree_as_adj_noun(a, n))
    }) || alternatives.any(|n| previous.iter().any(|a| {
        a.pos.can_modify_noun() && crate::morph::can_agree_as_adj_noun(a, n)
    }))
}

fn preceding_subject_readings<'a>(
    ctx: &'a DetectorContext<'_>,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
) -> &'a [crate::morph::MorphAnalysis] {
    let index = edge.left.token_index.get();
    if expanded_previous_plain_word(ctx.tokens(), index).is_none() {
        return &[];
    }
    ctx.fact_store().ambiguity().analyses_for_token(crate::analysis::TokenIndex::new(index - 2))
}

/// A local nominative can be the accusative object of a transitive
/// infinitive instead: «закончить отчёт удалось» / «отчёт удалось закончить».
/// Use one finite reading with impersonal number/person (or past neuter),
/// and only cross a matching object modifier or a single adverb.
fn infinitive_licenses_object(
    ctx: &DetectorContext<'_>,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
) -> bool {
    use crate::morph::{Case, Gender, Grammeme, Number, Person, Tense, VerbForm};

    let noun = edge.left.token_index.get();
    let verb = edge.right.token_index.get();
    if noun >= verb || !ctx.analysis.raw_surface_readings(edge.right.token.text).iter().any(|v| {
        is_finite_agreeing_verb(v)
            && (v.has_grammeme(Grammeme::Intransitive) || v.has_grammeme(Grammeme::Impersonal))
            && v.features.number == Some(Number::Singular)
            && match v.features.tense {
                Some(Tense::Past) => v.features.gender == Some(Gender::Neuter),
                Some(Tense::Present | Tense::Future) => v.features.person == Some(Person::Third),
                _ => false,
            }
    }) {
        return false;
    }
    let object = ctx.analysis.raw_surface_readings(edge.left.token.text);
    let mut accusatives = object.iter().filter(|n| {
        n.pos == PartOfSpeech::Noun && n.features.case == Some(Case::Accusative)
            && edge.left.analyses.iter().any(|s| s.pos == n.pos && s.lemma == n.lemma)
    }).peekable();
    if accusatives.peek().is_none() {
        return false;
    }

    let tokens = ctx.tokens();
    let governs = |word: &Token<'_>| {
        ctx.analysis.raw_surface_readings(word.text).iter().any(|a| {
            a.pos == PartOfSpeech::Verb && a.features.verb_form == Some(VerbForm::Infinitive)
                && a.has_grammeme(Grammeme::Transitive)
        })
    };
    if expanded_previous_plain_word(tokens, noun).is_some_and(|word| {
        governs(word) || (ctx.analysis.raw_surface_readings(word.text).iter().any(|adj| {
            adj.pos.can_modify_noun() && adj.features.case == Some(Case::Accusative)
                && accusatives.clone().any(|n| crate::morph::can_agree_as_adj_noun(adj, n))
        }) && expanded_previous_plain_word(tokens, noun - 2).is_some_and(governs))
    }) {
        return true;
    }
    expanded_next_plain_word(tokens, verb).is_some_and(|next| {
        governs(&tokens[next]) || (ctx.analysis.raw_surface_readings(tokens[next].text).iter()
            .any(|a| a.pos == PartOfSpeech::Adverb)
            && expanded_next_plain_word(tokens, next).is_some_and(|i| governs(&tokens[i])))
    })
}

/// «Звук сирены быстро исчез»: an earlier nominal already agrees with
/// the intransitive verb. Do not inflect it to match the projected
/// nominative plural of a possible genitive tail. This is a veto, not a
/// new subject edge, and never authorizes a replacement.
fn earlier_head_allows_genitive_tail(
    ctx: &DetectorContext<'_>,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
) -> bool {
    use crate::morph::{Case, Grammeme, MorphCompatibility};

    let tail = edge.left.token_index.get();
    if tail >= edge.right.token_index.get() || !edge.left.token.text.chars().all(char::is_lowercase) {
        return false;
    }
    let Some(head) = expanded_previous_plain_word(ctx.tokens(), tail) else {
        return false;
    };
    if crate::morph::is_known_russian_preposition(head.text)
        || token_is_inside_actionable_prepositional_scope(ctx, head)
        || expanded_previous_plain_word(ctx.tokens(), tail - 2)
            .is_some_and(|p| crate::morph::is_known_russian_preposition(p.text))
    {
        return false;
    }
    let alternatives = ctx.analysis.raw_surface_readings(edge.left.token.text);
    if !alternatives.iter().any(|n| {
        n.pos == PartOfSpeech::Noun && !n.has_grammeme(Grammeme::ProperName)
            && edge.left.analyses.iter().any(|s| s.pos == n.pos && s.lemma == n.lemma)
            && n.features.case == Some(Case::Genitive)
    }) {
        return false;
    }

    let predicates = ctx.analysis.raw_surface_readings(edge.right.token.text);
    preceding_subject_readings(ctx, edge).iter().any(|n| {
        n.pos == PartOfSpeech::Noun && n.features.case == Some(Case::Nominative)
            && !n.has_grammeme(Grammeme::ProperName)
            && predicates.iter().any(|v| {
                is_finite_agreeing_verb(v)
                    && v.has_grammeme(Grammeme::Intransitive)
                    && !v.has_grammeme(Grammeme::Impersonal)
                    && (crate::morph::subject_predicate_agreement_check(n, v).compatibility
                        == MorphCompatibility::Compatible
                        || v.features.gender.is_some_and(|g| {
                            crate::morph::subject_allows_semantic_gender_agreement(n, g)
                        }))
            })
    })
}

/// A phase verb may also look like an oblique noun («начал» / «начало»).
/// The pronoun edge can then skip the real predicate and reach «учится».
/// Veto that edge only if a local agreeing controller and a dictionary
/// infinitive exist. The spelling rule alone decides whether to suggest it.
fn intervening_predicate_licenses_reflexive_infinitive(
    ctx: &DetectorContext<'_>,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
) -> bool {
    let subject = &edge.left.token;
    let verb = &edge.right.token;
    if edge.left.token_index.get() + 2 >= edge.right.token_index.get()
        || !edge.left.analyses.iter().any(|a| a.pos == PartOfSpeech::Pronoun)
        || !lower_ru(verb.text).ends_with("тся")
    {
        return false;
    }
    let words = ctx.word_tokens();
    let target = words.partition_point(|word| word.span.start < verb.span.start);
    let Some(controller) = tsya_controller_index(ctx, words, target) else {
        return false;
    };
    let word = &words[controller];
    if word.span.start <= subject.span.end
        || crate::morph::is_known_russian_preposition(words[controller - 1].text)
    {
        return false;
    }
    ctx.analysis.raw_surface_readings(word.text).iter().any(|v| {
        let governs = (is_finite_agreeing_verb(v)
            && matches!(v.lemma.as_str(), "начать" | "начинать" | "продолжать" | "продолжить"
                | "перестать" | "переставать" | "мочь" | "смочь"))
            || (is_inflectable_short_predicate(v)
                && matches!(v.lemma.as_str(), "рад" | "готовый" | "способный" | "должный"
                    | "вынужденный" | "вынудить"));
        governs && edge.left.analyses.iter().any(|s| {
            s.pos == PartOfSpeech::Pronoun
                && s.features.person.is_some()
                && s.features.number == v.features.number
                && v.features.person.is_none_or(|p| Some(p) == s.features.person)
                && s.features.gender.zip(v.features.gender).is_none_or(|(a, b)| a == b)
        })
    }) && tsya_candidate_is_infinitive(&replace_suffix(verb.text, "тся", "ться"), ctx.morph)
}
