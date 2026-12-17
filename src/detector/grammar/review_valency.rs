// A missing/wrong preposition cannot be inferred just because a governor
// licenses another one. Match *both* a modeled target and a known contrast.
// Keep these local contrasts out of the automatic document frame builder.
mod review_valency {
    use super::*;
    use crate::analysis::TokenIndex;
    use crate::morph::{Animacy, Case, Grammeme, MorphAnalysis, Number, VerbGovernmentRegistry};
    use crate::syntax::{
        DiagnosticConflict, DiagnosticFact, DiagnosticProof, DiagnosticProofKind, SyntaxConfidence,
    };

    static VERBS: Lazy<VerbGovernmentRegistry> = Lazy::new(|| {
        let mut verbs = VerbGovernmentRegistry::russian_seed();
        let extra = VerbGovernmentRegistry::parse_seed_tsv(include_str!(
            "../../../data/grammar/verb_government.review.tsv"
        ))
        .expect("reviewed valency seed");
        for entry in extra.entries() {
            verbs.insert(entry.clone());
        }
        verbs
    });

    #[derive(Clone, Copy, PartialEq)]
    enum Contrast {
        Payment,
        Topic,
        Attention,
        Understanding,
        Notification,
        Instrumental,
    }

    impl Contrast {
        fn accepts(self, lemma: &str) -> bool {
            // «за» may mark duration, a deadline, a beneficiary or an
            // expense source. A payment object must name a billable service.
            match self {
                Self::Payment => matches!(
                    lemma,
                    "проезд"
                        | "перевозка"
                        | "доставка"
                        | "связь"
                        | "интернет"
                        | "телефония"
                        | "электроэнергия"
                        | "отопление"
                        | "водоснабжение"
                        | "аренда"
                        | "обучение"
                        | "проживание"
                        | "поездка"
                        | "подписка"
                        | "услуга"
                        | "парковка"
                        | "стоянка"
                        | "заказ"
                        | "покупка"
                        | "ремонт"
                        | "билет"
                        | "обслуживание"
                        | "такси"
                        | "доступ"
                        | "багаж"
                        | "перелёт"
                ),
                Self::Notification => matches!(
                    lemma,
                    "перенос"
                        | "изменение"
                        | "отмена"
                        | "отъезд"
                        | "визит"
                        | "опоздание"
                        | "задержка"
                        | "встреча"
                        | "отключение"
                        | "проверка"
                        | "закрытие"
                        | "авария"
                        | "опасность"
                        | "угроза"
                ),
                Self::Understanding => matches!(
                    lemma,
                    "вопрос"
                        | "проблема"
                        | "ситуация"
                        | "тема"
                        | "дело"
                        | "задача"
                        | "нюанс"
                        | "причина"
                        | "правило"
                        | "ошибка"
                        | "тонкость"
                        | "устройство"
                        | "обстоятельство"
                        | "инструкция"
                        | "документ"
                        | "деталь"
                        | "материал"
                ),
                Self::Attention | Self::Instrumental => !matches!(
                    lemma,
                    "день"
                        | "ночь"
                        | "вечер"
                        | "утро"
                        | "минута"
                        | "секунда"
                        | "час"
                        | "месяц"
                        | "год"
                        | "неделя"
                        | "сутки"
                        | "вечность"
                        | "эпоха"
                        | "жизнь"
                        | "смена"
                        | "вахта"
                        | "дорога"
                        | "пора"
                        | "половина"
                        | "четверть"
                        | "время"
                        | "весна"
                        | "осень"
                        | "зима"
                        | "лето"
                        | "среда"
                        | "пятница"
                        | "суббота"
                        | "понедельник"
                        | "вторник"
                        | "четверг"
                        | "воскресенье"
                        | "конец"
                        | "начало"
                        | "срок"
                        | "дедлайн"
                        | "завтрак"
                        | "обед"
                        | "полдник"
                        | "ужин"
                        | "выходной"
                        | "праздник"
                        | "отпуск"
                        | "каникулы"
                        | "полночь"
                        | "полдень"
                        | "январь"
                        | "февраль"
                        | "март"
                        | "апрель"
                        | "май"
                        | "июнь"
                        | "июль"
                        | "август"
                        | "сентябрь"
                        | "октябрь"
                        | "ноябрь"
                        | "декабрь"
                ),
                Self::Topic => true,
            }
        }

        fn observed_case(self) -> Case {
            match self {
                Self::Attention => Case::Dative,
                Self::Topic => Case::Prepositional,
                _ => Case::Accusative,
            }
        }

        fn has_preposition(self) -> bool {
            !matches!(self, Self::Instrumental | Self::Understanding)
        }
    }

    // Bound work to a single contiguous group: one governor, an optional
    // licensed bridge, an optional preposition, one modifier and a noun.
    fn complement(
        ctx: &DetectorContext<'_>,
        start: usize,
        lemma: &str,
    ) -> Option<(Contrast, usize)> {
        let tokens = ctx.tokens();
        let next = |i| expanded_next_plain_word(tokens, i);
        let mut i = next(start)?;
        let contrast = match lemma {
            "оплатить" | "оплачивать" | "оплата" if tokens[i].text == "за" => {
                Contrast::Payment
            }
            "сослаться"
            | "ссылаться"
            | "опираться"
            | "описать"
            | "описывать"
            | "обсудить"
            | "обсуждать"
            | "затронуть"
            | "затрагивать"
                if matches!(tokens[i].text, "о" | "об") =>
            {
                Contrast::Topic
            }
            "уделять" | "уделить" => {
                let quantifier = matches!(
                    tokens[i].text,
                    "много" | "мало" | "немало" | "больше" | "меньше" | "достаточно" | "столько"
                );
                if quantifier
                    || matches!(
                        tokens[i].text,
                        "особое" | "большое" | "должное" | "пристальное"
                    )
                {
                    i = next(i)?;
                }
                if tokens[i].text
                    != if quantifier {
                        "внимания"
                    } else {
                        "внимание"
                    }
                    || !readings(ctx, i).iter().any(|a| {
                        a.is_opencorpora() && a.lemma == "внимание" && a.pos == PartOfSpeech::Noun
                    })
                {
                    return None;
                }
                i = next(i)?;
                if tokens[i].text != "к" {
                    return None;
                }
                Contrast::Attention
            }
            "предупредить" | "предупреждать" => {
                if readings(ctx, i).iter().any(|a| {
                    a.is_opencorpora()
                        && a.features.case == Some(Case::Accusative)
                        && ((a.pos == PartOfSpeech::Noun
                            && a.features.animacy == Some(Animacy::Animate))
                            || a.pos == PartOfSpeech::Pronoun)
                }) {
                    i = next(i)?;
                }
                if tokens[i].text != "за" {
                    return None;
                }
                Contrast::Notification
            }
            "разобраться" | "разбираться" => Contrast::Understanding,
            "заведовать" => Contrast::Instrumental,
            // Document mode already has the native case-government frame.
            // Never shadow or duplicate its diagnostics there.
            "руководить"
            | "управлять"
            | "дорожить"
            | "гордиться"
            | "пользоваться"
            | "интересоваться"
            | "любоваться"
            | "обладать"
            | "владеть"
            | "наслаждаться"
                if ctx.analysis.is_chat_profile =>
            {
                Contrast::Instrumental
            }
            _ => return None,
        };
        Some((contrast, i))
    }

    fn readings<'a>(ctx: &'a DetectorContext<'_>, index: usize) -> &'a [MorphAnalysis] {
        ctx.analysis
            .analyses_for_token_index(TokenIndex::new(index))
    }

    fn unique<'a>(
        mut candidates: impl Iterator<Item = &'a MorphAnalysis>,
    ) -> Option<&'a MorphAnalysis> {
        let first = candidates.next()?;
        first.lemma_id.as_ref()?;
        first.paradigm_id.as_ref()?;
        candidates
            .all(|a| {
                a.lemma_id == first.lemma_id
                    && a.paradigm_id == first.paradigm_id
                    && a.features.number == first.features.number
                    && a.features.gender == first.features.gender
            })
            .then_some(first)
    }

    fn inflect(
        ctx: &DetectorContext<'_>,
        token: &Token<'_>,
        observed: &MorphAnalysis,
        target: Case,
    ) -> Option<String> {
        if observed.features.case == Some(target) {
            return Some(token.text.to_owned());
        }
        let fits = |candidate: &MorphAnalysis| {
            candidate.is_opencorpora()
                && candidate.lemma_id == observed.lemma_id
                && candidate.paradigm_id == observed.paradigm_id
                && candidate.features.number == observed.features.number
                && candidate.features.gender == observed.features.gender
                && candidate.features.degree == observed.features.degree
                && candidate.features.animacy != Some(Animacy::Animate)
                && analysis_matches_government_target(candidate, observed, &[target], &[])
        };
        let forms = ctx.morph.analyses_for_lemma(&observed.lemma);
        let mut candidates = forms.iter().filter(|a| fits(a));
        let first = &candidates.next()?.form;
        if !candidates.all(|a| &a.form == first) {
            return None;
        }
        let surface = if token.text.contains('ё') {
            first.clone()
        } else {
            first.replace('ё', "е")
        };
        ctx.morph
            .analyze(&surface)
            .iter()
            .any(fits)
            .then_some(surface)
    }

    fn safe_scope(ctx: &DetectorContext<'_>, start: usize, end: usize, scope: Span) -> bool {
        let tokens = ctx.tokens();
        if scope.end - scope.start > 256
            || ctx.text[scope.start..scope.end]
                .chars()
                .any(|c| c.is_whitespace() && !matches!(c, ' ' | '\t' | '\u{a0}' | '\u{202f}'))
            || ctx.text[..scope.start].ends_with(['«', '“', '„', '"', '‘'])
            || ctx.text[scope.end..]
                .trim_start_matches([' ', '\t'])
                .starts_with(['%', '~', '×', ',', '/', ':'])
            || negation_protected(ctx, scope)
            || crate::engine::chat_unsafe_word_edges(ctx.text, scope)
            || ctx.analysis.span_overlaps_grammar_opaque(scope)
            || !ctx.fact_store().islands().can_link_tokens(start, end)
            || !ctx
                .fact_store()
                .clause_boundaries()
                .blockers_between_tokens(start, end)
                .is_empty()
        {
            return false;
        }
        // Do not change just the first item of a coordinated object, or
        // mistake an adjective before another noun for the head itself.
        if let Some(i) = expanded_next_plain_word(tokens, end) {
            if crate::syntax::is_coordination_conjunction(tokens[i].text) {
                return false;
            }
            if readings(ctx, i).iter().any(|a| {
                a.is_opencorpora()
                    && (a.pos == PartOfSpeech::Preposition
                        || a.pos == PartOfSpeech::Adverb
                        || (a.pos == PartOfSpeech::Noun && a.features.case == Some(Case::Genitive)))
            }) {
                return true;
            }
            // A genitive owner can have its own modifier. Do not change either.
            return expanded_next_plain_word(tokens, i).is_some_and(|j| {
                readings(ctx, j).iter().any(|n| {
                    n.is_opencorpora()
                        && n.pos == PartOfSpeech::Noun
                        && n.features.case == Some(Case::Genitive)
                        && readings(ctx, i)
                            .iter()
                            .any(|a| agrees(a, n, Case::Genitive))
                })
            });
        }
        true
    }

    fn agrees(a: &MorphAnalysis, n: &MorphAnalysis, case: Case) -> bool {
        a.is_opencorpora()
            && a.pos == PartOfSpeech::Adjective
            && government_full_modifier(a)
            && a.features.case == Some(case)
            && a.features.number == n.features.number
            && (n.features.number == Some(Number::Plural) || a.features.gender == n.features.gender)
            && a.features.animacy != Some(Animacy::Animate)
    }

    fn review(
        rule: &Rule,
        ctx: &DetectorContext<'_>,
        kind: GovernmentFrameKind,
        start: usize,
        governor: &MorphAnalysis,
    ) -> Option<Issue> {
        let tokens = ctx.tokens();
        let lemma = governor.lemma.as_str();
        let (contrast, first) = complement(ctx, start, lemma)?;
        let (prep, case, source) = if kind == GovernmentFrameKind::Noun {
            // «оплата чего» vs «плата за что». This is a noun complement,
            // not the accusative frame of the related verb.
            ("", Case::Genitive, "project.noun_government_review")
        } else {
            let [entry] = VERBS.lookup(lemma) else {
                return None;
            };
            if entry.allowed_cases.len() != 1 {
                return None;
            }
            (
                entry.preposition.as_deref().unwrap_or(""),
                *entry.allowed_cases.first()?,
                entry.source_id.as_ref()?.as_str(),
            )
        };
        let observed_case = contrast.observed_case();
        let group = if contrast.has_preposition() {
            expanded_next_plain_word(tokens, first)?
        } else {
            first
        };
        let modifier = |a: &MorphAnalysis| {
            a.is_opencorpora()
                && a.pos == PartOfSpeech::Adjective
                && government_full_modifier(a)
                && a.features.case == Some(observed_case)
        };
        let noun = |a: &MorphAnalysis| {
            a.is_opencorpora()
                && a.pos == PartOfSpeech::Noun
                && a.features.case == Some(observed_case)
        };
        let end = if readings(ctx, group).iter().any(modifier)
            && let Some(next) = expanded_next_plain_word(tokens, group)
            && readings(ctx, next).iter().any(noun)
        {
            next
        } else if readings(ctx, group).iter().any(noun) {
            group
        } else {
            return None;
        };
        let head = &tokens[end];
        let scope = Span::new(tokens[start].span.start, head.span.end);
        let span = Span::new(tokens[first].span.start, head.span.end);
        if !safe_scope(ctx, start, end, scope)
            || tokens[first..=end].iter().any(|t| {
                t.kind == TokenKind::Word && !t.text.chars().all(|c| matches!(c, 'а'..='я' | 'ё'))
            })
        {
            return None;
        }
        let analyses = readings(ctx, end);
        let observed = unique(analyses.iter().filter(|a| noun(a)))?;
        observed.features.number?;
        if observed.features.animacy != Some(Animacy::Inanimate)
            || !contrast.accepts(&observed.lemma)
            || analyses.iter().any(|a| {
                a.has_grammeme(Grammeme::ProperName)
                    || (a.pos == PartOfSpeech::Noun && a.lemma != observed.lemma)
                    || (!contrast.has_preposition()
                        && matches!(a.features.case, Some(Case::Instrumental | Case::Dative)))
            })
        {
            return None;
        }
        // A syncretic nominative after a finite verb may be its subject
        // (e.g. «так и разобрался вопрос»), not a bare object at all.
        if contrast == Contrast::Understanding
            && governor.supports_subject_predicate_agreement()
            && analyses.iter().any(|a| {
                a.features.case == Some(Case::Nominative)
                    && crate::morph::subject_predicate_compatibility(a, governor)
                        != crate::morph::MorphCompatibility::Incompatible
            })
            && !expanded_previous_plain_word(tokens, start).is_some_and(|prev| {
                matches!(
                    lower_ru(prev.text).as_str(),
                    "я" | "мы" | "ты" | "вы" | "он" | "она" | "они"
                )
            })
        {
            return None;
        }
        if contrast == Contrast::Instrumental {
            // A mobile group that could be a subject or an already valid
            // object is not evidence. For an existing frame, honor blockers.
            if analyses
                .iter()
                .any(|a| a.features.case != Some(Case::Accusative))
                || (lemma != "заведовать"
                    && !ctx.fact_store().government_frames().iter().any(|f| {
                        f.kind == GovernmentFrameKind::Verb
                            && f.governor.token_index.get() == start
                            && f.dependent.token_index.get() == end
                            && f.is_conflict()
                            && f.expected_cases == [Case::Instrumental]
                    }))
            {
                return None;
            }
        }
        let mut edits = vec![(head.span, inflect(ctx, head, observed, case)?)];
        if end != group {
            let adjective = unique(
                readings(ctx, group)
                    .iter()
                    .filter(|a| agrees(a, observed, observed_case)),
            )?;
            if matches!(contrast, Contrast::Attention | Contrast::Instrumental)
                && matches!(
                    adjective.lemma.as_str(),
                    "весь" | "целый" | "каждый" | "прошлый" | "следующий"
                )
            {
                return None;
            }
            edits.push((
                tokens[group].span,
                inflect(ctx, &tokens[group], adjective, case)?,
            ));
        }
        let phrase = replace_tokens_inside_span(
            ctx.text,
            Span::new(tokens[group].span.start, head.span.end),
            edits,
        );
        let replacement = match prep {
            "" => phrase,
            "о" if phrase.starts_with(['а', 'и', 'о', 'у', 'э']) => format!("об {phrase}"),
            _ => format!("{prep} {phrase}"),
        };
        let original = &ctx.text[span.start..span.end];
        if original == replacement {
            return None;
        }
        let explanation = match contrast {
            Contrast::Payment if kind == GovernmentFrameKind::Noun => {
                "Оплата чего? Но: плата за что?"
            }
            Contrast::Payment => "Оплатить что? Но: заплатить за что?",
            Contrast::Attention => {
                "Уделять внимание кому или чему? Но: проявлять внимание к кому или к чему?"
            }
            Contrast::Notification => "Предупредить кого о чём?",
            Contrast::Understanding => "Разобраться в чём?",
            Contrast::Instrumental => "Глагол требует творительного падежа: кем или чем?",
            Contrast::Topic if prep == "на" => {
                "Здесь нужен предлог «на» с винительным падежом: на что?"
            }
            Contrast::Topic => "Глагол требует прямого дополнения без предлога: что?",
        };
        let mut issue = mk_issue(
            rule,
            ctx,
            span,
            format!("Проверьте управление: «{replacement}»."),
            Some(replacement.clone()),
        );
        issue.explanation = Some(explanation.to_owned());
        issue.suggestion = Some(format!("Заменить «{original}» на «{replacement}»."));
        let proof = DiagnosticProof::new(
            DiagnosticProofKind::GovernmentConflict,
            SyntaxConfidence::Strong,
        );
        // A few payment collocations already have a trusted phrase-level rule.
        // Prefer that existing edit rather than presenting overlapping choices.
        let proof = if contrast == Contrast::Payment {
            proof.for_fallback_review(scope, ctx.text)
        } else {
            proof.for_editor_review(scope, ctx.text)
        };
        issue.proof = Some(
            proof
                .with_fact(DiagnosticFact::new(
                    "governor",
                    tokens[start].text,
                    Some(tokens[start].span),
                ))
                .with_fact(DiagnosticFact::new(
                    "model_lemma",
                    lemma,
                    Some(tokens[start].span),
                ))
                .with_fact(DiagnosticFact::new("model_source_id", source, Some(scope)))
                .with_fact(DiagnosticFact::new("model_preposition", prep, Some(span)))
                .with_fact(DiagnosticFact::new(
                    "opencorpora_lemma_id",
                    observed.lemma_id.as_ref()?.as_str(),
                    Some(head.span),
                ))
                .with_fact(DiagnosticFact::new(
                    "opencorpora_paradigm_id",
                    observed.paradigm_id.as_ref()?.as_str(),
                    Some(head.span),
                ))
                .with_fact(DiagnosticFact::new(
                    "case_change",
                    format!("{observed_case:?} -> {case:?}"),
                    Some(head.span),
                ))
                .with_conflict(DiagnosticConflict {
                    kind: DiagnosticProof::REVIEW_VALENCY_FORM.into(),
                    expected: vec![replacement],
                    observed: vec![original.to_owned()],
                    span,
                }),
        );
        Some(issue)
    }

    pub(super) fn issues(
        rule: &Rule,
        ctx: &DetectorContext<'_>,
        kind: GovernmentFrameKind,
    ) -> Vec<Issue> {
        if !ctx.morph.has_large_opencorpora() {
            return Vec::new();
        }
        ctx.tokens()
            .iter()
            .enumerate()
            .filter(|(_, t)| t.kind == TokenKind::Word)
            .filter_map(|(i, _)| {
                let all = readings(ctx, i);
                let governor = all.iter().find(|a| {
                    a.is_opencorpora()
                        && match kind {
                            GovernmentFrameKind::Verb => a.pos == PartOfSpeech::Verb,
                            GovernmentFrameKind::Noun => {
                                a.pos == PartOfSpeech::Noun && a.lemma == "оплата"
                            }
                            _ => false,
                        }
                })?;
                if all
                    .iter()
                    .any(|a| a.pos != governor.pos || a.lemma != governor.lemma)
                {
                    return None;
                }
                review(rule, ctx, kind, i, governor)
            })
            .collect()
    }
}
