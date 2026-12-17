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

fn forced_adverbial_frame_owns_subject_candidate(
    ctx: &DetectorContext<'_>,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
) -> bool {
    use crate::morph::Case;
    let tokens = ctx.tokens();
    let index = edge.left.token_index.get();
    let predicate = edge.right.token_index.get();
    if index >= predicate {
        return false;
    }
    let word = edge.left.token.text;
    let raws = |word| ctx.analysis.raw_surface_readings(word);
    if matches!(word, "Справа" | "справа" | "Слева" | "слева")
        && let Some(prep) = expanded_next_plain_word(tokens, index).filter(|&n| tokens[n].text == "от")
        && let Some(head) = expanded_next_plain_word(tokens, prep).filter(|&n| n < predicate)
    {
        return raws(word).iter().any(|a| a.pos == PartOfSpeech::Adverb)
            && raws(tokens[head].text).iter().any(|a| {
                a.pos == PartOfSpeech::Noun && a.features.case == Some(Case::Genitive)
            });
    }
    // Restrict nested temporal attachments to «к началу/концу + period»:
    // a word such as «зимы» has a plural nominative reading in isolation.
    if index < 4
        || expanded_previous_plain_word(tokens, index)
            .is_none_or(|head| !matches!(head.text, "началу" | "концу"))
        || expanded_previous_plain_word(tokens, index - 2)
            .is_none_or(|prep| !matches!(prep.text, "к" | "К"))
    {
        return false;
    }
    raws(word).iter().any(|a| {
        a.pos == PartOfSpeech::Noun
            && a.features.case == Some(Case::Genitive)
            && matches!(
                a.lemma.as_str(),
                "зима" | "весна" | "лето" | "осень" | "неделя" | "месяц" | "год" | "день"
            )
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
    if forced_adverbial_frame_owns_subject_candidate(ctx, edge) {
        return true;
    }
    if !matches!(word, "это" | "ЭТО" | "куда" | "правда") {
        return false;
    }
    let Some(mut previous) = expanded_previous_plain_word(ctx.tokens(), index) else {
        return false;
    };
    if word == "правда" {
        use crate::morph::Person;
        // An adjacent first/second-person pronoun owns this slot before
        // agreement is checked. Requiring agreement here would produce two
        // competing fixes on «Мы правда приехал»: one for «мы», one for a
        // noun reading of «правда» that cannot act as a second subject.
        let tokens = ctx.tokens();
        let next = expanded_next_plain_word(tokens, index).and_then(|n| {
            if tokens[n].text == "не" {
                expanded_next_plain_word(tokens, n)
            } else {
                Some(n)
            }
        });
        return next == Some(edge.right.token_index.get())
            && ctx.analysis.raw_surface_readings(word).iter().any(|a| {
                matches!(a.pos, PartOfSpeech::Adverb | PartOfSpeech::Particle)
            })
            && ctx.analysis.raw_surface_readings(previous.text).iter().any(|a| {
                a.pos == PartOfSpeech::Pronoun
                    && a.features.case == Some(Case::Nominative)
                    && matches!(a.features.person, Some(Person::First | Person::Second))
            })
            && edge.right.analyses.iter().any(is_finite_agreeing_verb);
    }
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

/// A projected nominative may be an object before or after its verb.
/// A role veto uses unpruned forms: project preference can hide the
/// accusative, the verb's transitivity or the noun in «поселение готов».
/// It cannot create a replacement for a different edge.
fn competing_accusative_group(
    ctx: &DetectorContext<'_>,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
) -> bool {
    use crate::morph::{Case, Grammeme};

    let tokens = ctx.tokens();
    let noun = edge.left.token_index.get();
    let predicate = edge.right.token_index.get();
    if noun >= predicate {
        return false;
    }
    let transitive = |v: &crate::morph::MorphAnalysis| {
        is_finite_agreeing_verb(v)
            && v.has_grammeme(Grammeme::Transitive)
            && !v.has_grammeme(Grammeme::Intransitive)
    };
    let right = ctx.analysis.raw_surface_readings(edge.right.token.text);
    let verb = right.iter().any(transitive);
    // After an accusative object, a putative short predicate can
    // instead be a genitive dependent of that noun.
    let genitive_tail = !verb
        && edge.right.analyses.iter().any(is_inflectable_short_predicate)
        && expanded_next_plain_word(tokens, noun) == Some(predicate)
        && right.iter().any(|a| {
            a.pos == PartOfSpeech::Noun && a.features.case == Some(Case::Genitive)
                && !a.has_grammeme(Grammeme::Abbreviation)
        });
    if !verb && !genitive_tail {
        return false;
    }

    let left = ctx.analysis.raw_surface_readings(edge.left.token.text);
    // The negative pronoun has its own genitive alternant. «Ничего
    // не добавил» permits an implicit personal subject as well.
    if verb && noun + 4 == predicate
        && expanded_next_plain_word(tokens, noun) == Some(noun + 2)
        && expanded_previous_plain_word(tokens, predicate).is_some_and(|t| lower_ru(t.text) == "не")
        && left.iter().any(|a| {
            a.pos == PartOfSpeech::Pronoun && a.lemma == "ничто"
                && a.features.case == Some(Case::Genitive)
        })
    {
        return true;
    }

    left.iter().any(|object| {
        if object.pos != PartOfSpeech::Noun
            || object.features.case != Some(Case::Accusative)
            || object.has_grammeme(Grammeme::Abbreviation)
            || !edge.left.analyses.iter().any(|a| a.pos == object.pos && a.lemma == object.lemma)
        {
            return false;
        }
        // Cross at most two modifiers, each agreeing with this same
        // accusative reading. Punctuation and newlines stop the walk.
        let mut start = noun;
        for _ in 0..=2 {
            let Some(previous) = expanded_previous_plain_word(tokens, start) else {
                return false;
            };
            let prior = ctx.analysis.raw_surface_readings(previous.text);
            if genitive_tail && prior.iter().any(transitive) {
                return true;
            }
            if verb && !crate::morph::is_known_russian_preposition(previous.text)
                && !token_is_inside_actionable_prepositional_scope(ctx, previous)
                && prior.iter().any(|subject| {
                    right.iter().any(|v| transitive(v) && personal_subject_matches(subject, v))
                })
            {
                return true;
            }
            if !prior.iter().any(|a| {
                a.pos.can_modify_noun() && a.features.case == Some(Case::Accusative)
                    && crate::morph::can_agree_as_adj_noun(a, object)
            }) {
                return false;
            }
            start -= 2;
        }
        false
    })
}

/// «Я это письмо отправила» has a personal subject but no dictionary
/// gender on «я». In the past, first/second-person pronouns constrain
/// number only. An animate nominative can also support this reading.
fn personal_subject_matches(
    subject: &crate::morph::MorphAnalysis,
    verb: &crate::morph::MorphAnalysis,
) -> bool {
    use crate::morph::{Animacy, Case, Grammeme, MorphCompatibility, Person, Tense};
    if subject.features.case != Some(Case::Nominative)
        || subject.features.number.is_none()
        || subject.features.number != verb.features.number
    {
        return false;
    }
    match subject.pos {
        PartOfSpeech::Pronoun if subject.features.person.is_some() => {
            (verb.features.tense == Some(Tense::Past)
                && matches!(subject.features.person, Some(Person::First | Person::Second)))
                || crate::morph::subject_predicate_compatibility(subject, verb)
                    == MorphCompatibility::Compatible
        }
        PartOfSpeech::Noun if subject.features.animacy == Some(Animacy::Animate)
            && !subject.has_grammeme(Grammeme::Abbreviation) => {
            crate::morph::subject_predicate_compatibility(subject, verb)
                == MorphCompatibility::Compatible
                || verb.features.gender.is_some_and(|gender| {
                    crate::morph::subject_allows_semantic_gender_agreement(subject, gender)
                })
        }
        _ => false,
    }
}

/// «Доступно изложенная теория помогает»: the first word can describe
/// the participle rather than govern the noun or agree with it. Even a
/// productive -о form without its own dictionary adverb must not take
/// over if the same nominative already agrees with a finite predicate.
fn manner_before_agreeing_participle(
    ctx: &DetectorContext<'_>,
    candidate: usize,
    head: usize,
) -> bool {
    use crate::morph::{AdjectiveForm, Case, Gender, MorphCompatibility};

    let tokens = ctx.tokens();
    if candidate + 4 != head
        || expanded_next_plain_word(tokens, candidate) != Some(candidate + 2)
        || expanded_next_plain_word(tokens, candidate + 2) != Some(head)
        || !tokens[candidate].text.ends_with(['о', 'О'])
    {
        return false;
    }
    let readings = ctx.analysis.raw_surface_readings(tokens[candidate].text);
    if !readings.iter().any(|a| {
        a.pos == PartOfSpeech::Adjective
            && a.features.adjective_form == Some(AdjectiveForm::Short)
            && a.features.gender == Some(Gender::Neuter)
    }) {
        return false;
    }
    let modifiers = ctx.analysis.raw_surface_readings(tokens[candidate + 2].text);
    let nouns = ctx.analysis.raw_surface_readings(tokens[head].text);
    nouns.iter().any(|n| {
        n.pos == PartOfSpeech::Noun && n.features.case == Some(Case::Nominative)
            && modifiers.iter().any(|m| {
                m.pos == PartOfSpeech::Participle
                    && m.features.adjective_form == Some(AdjectiveForm::Full)
                    && crate::morph::adj_noun_agreement_check(m, n).compatibility
                        == MorphCompatibility::Compatible
            })
            && (readings.iter().any(|a| a.pos == PartOfSpeech::Adverb)
                || expanded_next_plain_word(tokens, head).is_some_and(|next| {
                    ctx.analysis.raw_surface_readings(tokens[next].text).iter().any(|v| {
                        is_finite_agreeing_verb(v)
                            && crate::morph::subject_predicate_compatibility(n, v)
                                == MorphCompatibility::Compatible
                    })
                }))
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
    }) || expanded_previous_plain_word(ctx.tokens(), edge.right.token_index.get())
        .is_none_or(|previous| lower_ru(previous.text) != "не")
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
