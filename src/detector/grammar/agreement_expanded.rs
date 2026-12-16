#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct ExpandedAgreementSignature {
    number: crate::morph::Number,
    gender: Option<crate::morph::Gender>,
    person: Option<crate::morph::Person>,
    past: bool,
}

fn subject_predicate_agreement_expanded_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let tokens = ctx.tokens();
    let mut out = Vec::new();
    let mut reported_predicates = BTreeSet::new();

    for (subject_index, subject) in tokens.iter().enumerate() {
        if subject.kind != TokenKind::Word
            || !crate::syntax::is_sentence_initial(tokens, subject_index)
            || ctx.analysis.span_overlaps_grammar_opaque(subject.span)
            || expanded_subject_is_exception(subject.text)
        {
            continue;
        }
        let Some(subject_signature) = expanded_subject_signature(ctx, subject_index, true) else {
            continue;
        };

        let mut following_words = Vec::new();
        for (index, token) in tokens.iter().enumerate().skip(subject_index + 1) {
            if expanded_hard_boundary(token) {
                break;
            }
            if token.kind == TokenKind::Word {
                following_words.push(index);
                if following_words.len() == 3 {
                    break;
                }
            }
        }

        for (offset, predicate_index) in following_words.iter().copied().enumerate() {
            // For an explicit personal pronoun, extending the surface fallback beyond the
            // first following word is too ambiguous. An unknown past-tense verb such as
            // `повторили` can otherwise be misclassified as a genitive-like intervener by
            // its final `-и`, after which a noun like `серию` looks like a 1sg verb by
            // suffix alone. Typed syntax handles longer reliable relations; this fallback
            // deliberately stays adjacent for personal pronouns.
            if offset > 0 && expanded_pronoun_signature(&lower_ru(subject.text)).is_some() {
                break;
            }
            let predicate = &tokens[predicate_index];
            if crate::syntax::is_coordination_conjunction(predicate.text)
                || crate::morph::is_known_russian_preposition(predicate.text)
            {
                break;
            }
            let Some(predicate_signature) =
                expanded_predicate_signature(ctx, predicate_index, subject_signature.person.is_some())
            else {
                continue;
            };
            if !following_words[..offset]
                .iter()
                .copied()
                .all(|index| expanded_intervening_genitive_is_safe(ctx, index))
            {
                break;
            }
            if expanded_pair_has_typed_agreement_edge(ctx, subject.span, predicate.span) {
                break;
            }
            // The surface fallback cannot prove that a sentence-initial noun-like token is
            // the subject of a first/second-person predicate. It may instead be a fronted
            // object (`Воркеры вижу ...`) or an unknown adverb before an imperative
            // (`Затем выполните ...`). Typed agreement edges and explicit personal pronouns
            // remain eligible, but this ambiguous fallback must abstain.
            if expanded_pronoun_signature(&lower_ru(subject.text)).is_none()
                && matches!(
                    predicate_signature.person,
                    Some(crate::morph::Person::First | crate::morph::Person::Second)
                )
            {
                break;
            }
            if plural_transitive_predicate_allows_fronted_object(
                ctx, subject_index, predicate_index,
            ) {
                break;
            }
            if expanded_postposed_subject_can_agree(ctx, predicate_index, predicate_signature) {
                break;
            }
            if !expanded_signatures_conflict(subject_signature, predicate_signature) {
                break;
            }
            if expanded_semantic_gender_is_allowed(
                ctx,
                subject_index,
                subject_signature,
                predicate_signature,
            ) {
                break;
            }

            let span = Span::new(subject.span.start, predicate.span.end);
            if ctx.analysis.span_overlaps_grammar_opaque(span)
                || !reported_predicates.insert((predicate.span.start, predicate.span.end))
            {
                break;
            }
            // Surface fallback proves a mismatch but cannot safely reconstruct
            // an arbitrary Russian finite form, so it intentionally has no fix.
            out.push(mk_issue(rule, ctx, span, message.to_owned(), None));
            break;
        }
    }

    Ok(out)
}

fn expanded_subject_signature(
    ctx: &DetectorContext<'_>,
    token_index: usize,
    allow_surface_fallback: bool,
) -> Option<ExpandedAgreementSignature> {
    let token = ctx.tokens().get(token_index)?;
    let lower = lower_ru(token.text);
    if let Some(signature) = expanded_pronoun_signature(&lower) {
        return Some(signature);
    }

    let analyses = crate::morph::prefer_project_analyses(ctx.analysis.raw_surface_readings(token.text).into_owned());
    if !analyses.is_empty() {
        let subjects = analyses
            .iter()
            .filter(|analysis| {
                matches!(analysis.pos, PartOfSpeech::Noun | PartOfSpeech::Pronoun)
                    && !matches!(analysis.features.case, Some(case) if case != crate::morph::Case::Nominative)
            })
            .collect::<Vec<_>>();
        if subjects.is_empty() {
            return None;
        }
        let number = expanded_consensus(subjects.iter().map(|analysis| analysis.features.number))?;
        let gender = expanded_consensus(subjects.iter().map(|analysis| analysis.features.gender));
        return Some(ExpandedAgreementSignature {
            number,
            gender,
            person: Some(crate::morph::Person::Third),
            past: false,
        });
    }

    if !allow_surface_fallback || !expanded_surface_nominal_is_safe(token.text) {
        return None;
    }
    Some(ExpandedAgreementSignature {
        number: expanded_surface_subject_number(&lower)?,
        // Gender-only diagnostics from an unknown noun would be unsafe because
        // profession nouns and semantic gender permit legitimate variation.
        gender: None,
        person: Some(crate::morph::Person::Third),
        past: false,
    })
}

fn expanded_predicate_signature(
    ctx: &DetectorContext<'_>,
    token_index: usize,
    allow_personal_suffix: bool,
) -> Option<ExpandedAgreementSignature> {
    let token = ctx.tokens().get(token_index)?;
    let analyses = crate::morph::prefer_project_analyses(ctx.analysis.raw_surface_readings(token.text).into_owned());
    if !analyses.is_empty() {
        if analyses.iter().any(|analysis| {
            analysis.pos != PartOfSpeech::Verb
                || analysis.features.verb_form != Some(crate::morph::VerbForm::Finite)
        }) {
            return None;
        }
        return Some(ExpandedAgreementSignature {
            number: expanded_consensus(analyses.iter().map(|analysis| analysis.features.number))?,
            gender: expanded_consensus(analyses.iter().map(|analysis| analysis.features.gender)),
            person: expanded_consensus(analyses.iter().map(|analysis| analysis.features.person)),
            past: analyses
                .iter()
                .all(|analysis| analysis.features.tense == Some(crate::morph::Tense::Past)),
        });
    }

    expanded_surface_predicate_signature(&lower_ru(token.text), allow_personal_suffix)
}

fn expanded_surface_predicate_signature(
    lower: &str,
    allow_personal_suffix: bool,
) -> Option<ExpandedAgreementSignature> {
    use crate::morph::{Gender, Number, Person};
    let signature = match lower {
        "был" => (Number::Singular, Some(Gender::Masculine), None, true),
        "была" => (Number::Singular, Some(Gender::Feminine), None, true),
        "было" => (Number::Singular, Some(Gender::Neuter), None, true),
        "были" => (Number::Plural, None, None, true),
        "буду" => (Number::Singular, None, Some(Person::First), false),
        "будешь" => (Number::Singular, None, Some(Person::Second), false),
        "будет" => (Number::Singular, None, Some(Person::Third), false),
        "будем" => (Number::Plural, None, Some(Person::First), false),
        "будете" => (Number::Plural, None, Some(Person::Second), false),
        "будут" => (Number::Plural, None, Some(Person::Third), false),
        _ if lower.ends_with("лись") => (Number::Plural, None, None, true),
        _ if lower.ends_with("лась") => (Number::Singular, Some(Gender::Feminine), None, true),
        _ if lower.ends_with("лось") => (Number::Singular, Some(Gender::Neuter), None, true),
        _ if lower.ends_with("лся") => (Number::Singular, Some(Gender::Masculine), None, true),
        // Bare -ли is too ambiguous with plural nouns (`детали`, `рубли`) for a
        // morphology-missing fallback. Reflexive -лись above is sufficiently distinctive.
        _ if lower.chars().count() > 4 && lower.ends_with("ла") => (Number::Singular, Some(Gender::Feminine), None, true),
        _ if lower.chars().count() > 4 && lower.ends_with("ло") => (Number::Singular, Some(Gender::Neuter), None, true),
        _ if lower.chars().count() > 4 && lower.ends_with('л') => (Number::Singular, Some(Gender::Masculine), None, true),
        _ if expanded_ends_with_any(lower, &["ются", "утся", "атся", "ятся"]) => (Number::Plural, None, Some(Person::Third), false),
        _ if expanded_ends_with_any(lower, &["ется", "ётся", "ится"]) => (Number::Singular, None, Some(Person::Third), false),
        _ if expanded_ends_with_any(lower, &["ют", "ут", "ат", "ят"]) => (Number::Plural, None, Some(Person::Third), false),
        _ if expanded_ends_with_any(lower, &["ет", "ёт", "ит"]) => (Number::Singular, None, Some(Person::Third), false),
        _ if allow_personal_suffix && expanded_ends_with_any(lower, &["ешь", "ёшь", "ишь"]) => (Number::Singular, None, Some(Person::Second), false),
        _ if allow_personal_suffix && expanded_ends_with_any(lower, &["ем", "ём", "им"]) => (Number::Plural, None, Some(Person::First), false),
        _ if allow_personal_suffix && expanded_ends_with_any(lower, &["ете", "ёте", "ите"]) => (Number::Plural, None, Some(Person::Second), false),
        _ if allow_personal_suffix && lower.len() > 4 && (lower.ends_with('у') || lower.ends_with('ю')) => (Number::Singular, None, Some(Person::First), false),
        _ => return None,
    };
    Some(ExpandedAgreementSignature {
        number: signature.0,
        gender: signature.1,
        person: signature.2,
        past: signature.3,
    })
}

fn expanded_pronoun_signature(lower: &str) -> Option<ExpandedAgreementSignature> {
    use crate::morph::{Gender, Number, Person};
    let (number, gender, person) = match lower {
        "я" => (Number::Singular, None, Person::First),
        "ты" => (Number::Singular, None, Person::Second),
        "он" => (Number::Singular, Some(Gender::Masculine), Person::Third),
        "она" => (Number::Singular, Some(Gender::Feminine), Person::Third),
        "оно" => (Number::Singular, Some(Gender::Neuter), Person::Third),
        "мы" => (Number::Plural, None, Person::First),
        "вы" => (Number::Plural, None, Person::Second),
        "они" => (Number::Plural, None, Person::Third),
        _ => return None,
    };
    Some(ExpandedAgreementSignature {
        number,
        gender,
        person: Some(person),
        past: false,
    })
}

fn expanded_signatures_conflict(
    subject: ExpandedAgreementSignature,
    predicate: ExpandedAgreementSignature,
) -> bool {
    if subject.number != predicate.number {
        return true;
    }
    if let (Some(subject_person), Some(predicate_person)) = (subject.person, predicate.person)
        && subject_person != predicate_person
    {
        return true;
    }
    predicate.past
        && predicate.number == crate::morph::Number::Singular
        && matches!((subject.gender, predicate.gender), (Some(left), Some(right)) if left != right)
}

fn expanded_semantic_gender_is_allowed(
    ctx: &DetectorContext<'_>,
    subject_index: usize,
    subject: ExpandedAgreementSignature,
    predicate: ExpandedAgreementSignature,
) -> bool {
    if subject.number != crate::morph::Number::Singular
        || predicate.number != crate::morph::Number::Singular
        || !predicate.past
        || !matches!((subject.gender, predicate.gender), (Some(left), Some(right)) if left != right)
    {
        return false;
    }
    let Some(predicate_gender) = predicate.gender else {
        return false;
    };
    crate::morph::prefer_project_analyses(ctx.morph.analyze(ctx.tokens()[subject_index].text))
        .iter()
        .any(|analysis| {
            analysis.pos == PartOfSpeech::Noun
                && analysis.features.animacy == Some(crate::morph::Animacy::Animate)
                || crate::morph::subject_allows_semantic_gender_agreement(analysis, predicate_gender)
        })
}

fn expanded_intervening_genitive_is_safe(ctx: &DetectorContext<'_>, token_index: usize) -> bool {
    let token = &ctx.tokens()[token_index];
    if crate::morph::is_known_russian_preposition(token.text)
        || crate::syntax::is_coordination_conjunction(token.text)
        || token.text.chars().next().is_some_and(|ch| ch.is_uppercase())
    {
        return false;
    }
    let analyses = crate::morph::prefer_project_analyses(ctx.analysis.raw_surface_readings(token.text).into_owned());
    if !analyses.is_empty() {
        return analyses.iter().any(|analysis| {
            (matches!(analysis.pos, PartOfSpeech::Noun | PartOfSpeech::Pronoun)
                || analysis.pos.can_modify_noun())
                && analysis.features.case == Some(crate::morph::Case::Genitive)
        });
    }
    expanded_surface_genitive_like(&lower_ru(token.text))
}

fn expanded_surface_genitive_like(lower: &str) -> bool {
    lower.len() > 3
        && expanded_ends_with_any(
            lower,
            &["а", "я", "ы", "и", "ов", "ев", "ёв", "ей", "ий", "ого", "его", "ой", "ых", "их"],
        )
}

fn expanded_pair_has_typed_agreement_edge(ctx: &DetectorContext<'_>, left: Span, right: Span) -> bool {
    ctx.fact_store().agreement_graph().edges().iter().any(|edge| {
        matches!(
            edge.kind,
            AgreementGraphEdgeKind::SubjectPredicate
                | AgreementGraphEdgeKind::QuantifiedSubjectPredicate
                | AgreementGraphEdgeKind::CoordinatedSubjectPredicate
        ) && edge.left.token.span == left
            && edge.right.token.span == right
    })
}

fn expanded_postposed_subject_can_agree(
    ctx: &DetectorContext<'_>,
    predicate_index: usize,
    predicate: ExpandedAgreementSignature,
) -> bool {
    let mut words = 0usize;
    for (index, token) in ctx.tokens().iter().enumerate().skip(predicate_index + 1) {
        if expanded_hard_boundary(token) {
            break;
        }
        if token.kind != TokenKind::Word {
            continue;
        }
        words += 1;
        if words > 3 || crate::morph::is_known_russian_preposition(token.text) {
            break;
        }
        if let Some(candidate) = expanded_subject_signature(ctx, index, true)
            && !expanded_signatures_conflict(candidate, predicate)
        {
            return true;
        }
    }
    false
}

fn expanded_surface_nominal_is_safe(text: &str) -> bool {
    let lower = lower_ru(text);
    text.chars().any(|ch| matches!(ch, 'А'..='я' | 'Ё' | 'ё'))
        && text.chars().all(|ch| matches!(ch, 'А'..='я' | 'Ё' | 'ё'))
        && !expanded_subject_is_exception(&lower)
        && !expanded_ends_with_any(&lower, &["ый", "ой", "ая", "яя", "ое", "ее", "ые"])
        && !expanded_ends_with_any(&lower, &["вши", "ши"])
        && !lower.ends_with('в')
        && expanded_surface_subject_number(&lower).is_some()
}

fn expanded_surface_subject_number(lower: &str) -> Option<crate::morph::Number> {
    use crate::morph::Number;
    if lower.len() < 3 {
        return None;
    }
    if (lower.ends_with('ы') || lower.ends_with('и')) && !lower.ends_with("ий") {
        return Some(Number::Plural);
    }
    if lower.ends_with("ция")
        || matches!(lower.chars().next_back(), Some('о' | 'е' | 'ё' | 'ь' | 'й'))
        || lower.chars().next_back().is_some_and(|ch| {
            matches!(ch, 'б'..='д' | 'ж' | 'з' | 'к'..='п' | 'р'..='т' | 'ф'..='ч' | 'ш' | 'щ')
        })
    {
        return Some(Number::Singular);
    }
    None
}

fn expanded_subject_is_exception(text: &str) -> bool {
    matches!(
        lower_ru(text).as_str(),
        "большинство" | "меньшинство" | "множество" | "ряд" | "часть" | "половина" | "треть"
            | "четверть" | "десяток" | "сотня" | "тысяча" | "миллион" | "миллиард" | "пара"
            | "группа" | "несколько" | "много" | "мало" | "это" | "что" | "кто" | "когда"
            | "если" | "хотя" | "поскольку" | "чтобы" | "где" | "пока"
    ) || crate::morph::is_known_russian_preposition(text)
        || crate::syntax::is_coordination_conjunction(text)
}

fn expanded_hard_boundary(token: &Token<'_>) -> bool {
    token.kind != TokenKind::Whitespace && token.kind != TokenKind::Word
}

fn expanded_ends_with_any(value: &str, suffixes: &[&str]) -> bool {
    suffixes.iter().any(|suffix| value.ends_with(suffix))
}

fn expanded_consensus<T: Copy + Eq>(values: impl Iterator<Item = Option<T>>) -> Option<T> {
    let mut consensus = None;
    for value in values.flatten() {
        match consensus {
            None => consensus = Some(value),
            Some(previous) if previous == value => {}
            Some(_) => return None,
        }
    }
    consensus
}
