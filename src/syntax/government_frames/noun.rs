fn noun_government_frames_from_tokens<'a>(
    tokens: &[Token<'a>],
    ambiguity: &AmbiguityModel<'a>,
    islands: &SyntacticIslandMap,
    clause_boundaries: &ClauseBoundaryMap,
) -> Vec<GovernmentFrame<'a>> {
    let registry = &*SYNTAX_NOUN_GOVERNMENT;
    let mut frames = Vec::new();

    for governor_index in 0..tokens.len() {
        let Some(governor) = tokens.get(governor_index) else {
            continue;
        };
        if governor.kind != TokenKind::Word {
            continue;
        }
        let governor_analyses = ambiguity
            .analyses_for_token(crate::analysis::TokenIndex::new(governor_index))
            .to_vec();
        let entries = reliable_noun_government_entries(governor.text, &governor_analyses, registry);
        if entries.is_empty() {
            continue;
        }
        let Some(first_after_governor) = following_word_after_plain_gap(tokens, governor_index)
        else {
            continue;
        };

        let direct_entries = entries
            .iter()
            .copied()
            .filter(|entry| {
                entry.complement_kind == crate::morph::NounGovernmentComplementKind::DirectObject
            })
            .collect::<Vec<_>>();
        if !direct_entries.is_empty() {
            let groups = maximal_plausible_nominal_groups(tokens, ambiguity, first_after_governor);
            for entry in direct_entries {
                let expected_cases = sorted_cases(entry.allowed_cases.iter().copied());
                for group in &groups {
                    frames.push(case_government_frame(
                        tokens,
                        islands,
                        clause_boundaries,
                        governor_index,
                        &governor_analyses,
                        group.clone(),
                        expected_cases.clone(),
                        GovernmentFrameKind::Noun,
                        GovernmentFrameSource::NounValencySeed,
                        None,
                    ));
                }
                if groups.is_empty()
                    && !noun_surface_governor_is_preposition_dependent(
                        tokens,
                        ambiguity,
                        governor_index,
                    )
                    && let Some(group) = noun_surface_nominal_group(
                        tokens,
                        ambiguity,
                        first_after_governor,
                        true,
                    )
                    && group
                        .observed_cases
                        .iter()
                        .all(|case| !expected_cases.iter().any(|&expected| crate::morph::government_case_is_allowed(expected, *case)))
                {
                    frames.push(noun_surface_government_frame(
                        tokens,
                        ambiguity,
                        islands,
                        clause_boundaries,
                        governor_index,
                        &governor_analyses,
                        &group,
                        expected_cases,
                        GovernmentFrameSource::NounSurfaceValencySeed,
                    ));
                }
            }
        }

        let prepositional_entries = entries
            .iter()
            .copied()
            .filter(|entry| {
                entry.complement_kind
                    == crate::morph::NounGovernmentComplementKind::PrepositionalObject
            })
            .collect::<Vec<_>>();
        if prepositional_entries.is_empty() {
            continue;
        }

        let owner_bridge = noun_genitive_owner_bridge(tokens, ambiguity, first_after_governor);
        let mut preposition_candidates = BTreeMap::from([(first_after_governor, false)]);
        if let Some((after_owner, evidence)) = owner_bridge {
            preposition_candidates
                .entry(after_owner)
                .and_modify(|strong| *strong |= evidence.is_high_confidence())
                .or_insert_with(|| evidence.is_high_confidence());
        }

        if prepositional_entries.len() == 1
            && prepositional_entries[0].lemma == "потребность"
            && let Some((dependent_start, evidence)) = owner_bridge
            && evidence.is_high_confidence()
            && tokens.get(dependent_start).is_some_and(|token| {
                token.kind == TokenKind::Word
                    && !is_noun_government_preposition_surface(token.text)
            })
        {
            let entry = prepositional_entries[0];
            let expected_cases = sorted_cases(entry.allowed_cases.iter().copied());
            let groups = maximal_plausible_nominal_groups(tokens, ambiguity, dependent_start);
            if let Some(group) = groups.first() {
                let mut frame = case_government_frame(
                    tokens,
                    islands,
                    clause_boundaries,
                    governor_index,
                    &governor_analyses,
                    group.clone(),
                    expected_cases,
                    GovernmentFrameKind::Noun,
                    GovernmentFrameSource::NounMissingPrepositionSeed,
                    None,
                );
                frame.compatibility = crate::morph::MorphCompatibility::Incompatible;
                frames.push(frame);
            } else if let Some(group) =
                noun_surface_nominal_group(tokens, ambiguity, dependent_start, false)
            {
                frames.push(noun_surface_government_frame(
                    tokens,
                    ambiguity,
                    islands,
                    clause_boundaries,
                    governor_index,
                    &governor_analyses,
                    &group,
                    expected_cases,
                    GovernmentFrameSource::NounMissingPrepositionSeed,
                ));
            }
        }

        for (preposition_index, has_genitive_owner) in preposition_candidates {
            let Some(preposition) = tokens.get(preposition_index) else {
                continue;
            };
            if preposition.kind != TokenKind::Word
                || !is_noun_government_preposition_surface(preposition.text)
            {
                continue;
            }
            let actual_preposition = morph_lookup_key(preposition.text);
            let Some(group_start) = following_word_after_plain_gap(tokens, preposition_index) else {
                continue;
            };
            let groups = maximal_plausible_nominal_groups(tokens, ambiguity, group_start);

            let matching_entries = prepositional_entries
                .iter()
                .copied()
                .filter(|entry| entry.preposition.as_deref() == Some(actual_preposition.as_str()))
                .collect::<Vec<_>>();
            if !matching_entries.is_empty() {
                for entry in matching_entries {
                    let expected_cases = sorted_cases(entry.allowed_cases.iter().copied());
                    for group in &groups {
                        if entry.lemma == "переход"
                            && actual_preposition == "на"
                            && !unambiguous_transition_na_target(group)
                        {
                            continue;
                        }
                        frames.push(case_government_frame(
                            tokens,
                            islands,
                            clause_boundaries,
                            governor_index,
                            &governor_analyses,
                            group.clone(),
                            expected_cases.clone(),
                            GovernmentFrameKind::Noun,
                            GovernmentFrameSource::NounValencySeed,
                            None,
                        ));
                    }
                    if groups.is_empty()
                        && let Some(group) = noun_surface_nominal_group(
                            tokens,
                            ambiguity,
                            group_start,
                            true,
                        )
                        && (entry.lemma != "переход"
                            || actual_preposition != "на"
                            || noun_transition_na_surface_target(tokens[group.head_index].text))
                        && group
                            .observed_cases
                            .iter()
                            .all(|case| !expected_cases.iter().any(|&expected| crate::morph::government_case_is_allowed(expected, *case)))
                    {
                        frames.push(noun_surface_government_frame(
                            tokens,
                            ambiguity,
                            islands,
                            clause_boundaries,
                            governor_index,
                            &governor_analyses,
                            &group,
                            expected_cases,
                            GovernmentFrameSource::NounSurfaceValencySeed,
                        ));
                    }
                }
                continue;
            }

            if !has_genitive_owner
                || prepositional_entries.len() != 1
                || !noun_wrong_preposition_context_is_high_confidence(
                    prepositional_entries[0].lemma.as_str(),
                )
            {
                continue;
            }
            let entry = prepositional_entries[0];
            let expected_cases = sorted_cases(entry.allowed_cases.iter().copied());
            if groups.is_empty() {
                if let Some(group) = noun_surface_nominal_group(tokens, ambiguity, group_start, false) {
                    frames.push(noun_surface_government_frame(
                        tokens,
                        ambiguity,
                        islands,
                        clause_boundaries,
                        governor_index,
                        &governor_analyses,
                        &group,
                        expected_cases,
                        GovernmentFrameSource::NounPrepositionMismatchSeed,
                    ));
                }
            } else {
                for group in &groups {
                    let mut frame = case_government_frame(
                        tokens,
                        islands,
                        clause_boundaries,
                        governor_index,
                        &governor_analyses,
                        group.clone(),
                        expected_cases.clone(),
                        GovernmentFrameKind::Noun,
                        GovernmentFrameSource::NounPrepositionMismatchSeed,
                        None,
                    );
                    frame.compatibility = crate::morph::MorphCompatibility::Incompatible;
                    frames.push(frame);
                }
            }
        }
    }
    frames
}

fn noun_surface_governor_is_preposition_dependent(
    tokens: &[Token<'_>],
    ambiguity: &AmbiguityModel<'_>,
    governor_index: usize,
) -> bool {
    // Surface noun-valency fallback is intentionally conservative: a noun that is
    // itself the head of a short prepositional group (`после проверки`,
    // `для ручной проверки`) must not be reinterpreted as governing the following
    // finite predicate. Walk left only across a bounded chain of adjective-like
    // modifiers separated by plain whitespace.
    let mut cursor = governor_index;
    for _ in 0..=3 {
        let Some(previous_index) = previous_word_token(tokens, cursor) else {
            return false;
        };
        if following_word_after_plain_gap(tokens, previous_index) != Some(cursor) {
            return false;
        }
        let Some(previous) = tokens.get(previous_index) else {
            return false;
        };
        if crate::morph::is_known_russian_preposition(previous.text)
            || ambiguity
                .analyses_for_token(crate::analysis::TokenIndex::new(previous_index))
                .iter()
                .any(|analysis| analysis.pos == crate::morph::PartOfSpeech::Preposition)
        {
            return true;
        }
        let analyses = ambiguity
            .analyses_for_token(crate::analysis::TokenIndex::new(previous_index));
        let surface = lower_ru(previous.text);
        let surface_modifier_like = surface.ends_with("ый")
            || surface.ends_with("ий")
            || surface.ends_with("ой")
            || surface.ends_with("ая")
            || surface.ends_with("яя")
            || surface.ends_with("ое")
            || surface.ends_with("ее")
            || surface.ends_with("ого")
            || surface.ends_with("его")
            || surface.ends_with("ому")
            || surface.ends_with("ему")
            || surface.ends_with("ым")
            || surface.ends_with("им")
            || surface.ends_with("ую")
            || surface.ends_with("юю")
            || surface.ends_with("ых")
            || surface.ends_with("их")
            || surface.ends_with("ой")
            || surface.ends_with("ей");
        if !analyses.iter().any(|analysis| analysis.pos.can_modify_noun())
            && !surface_modifier_like
        {
            return false;
        }
        cursor = previous_index;
    }
    false
}

fn reliable_noun_government_entries<'a>(
    surface: &str,
    analyses: &[crate::morph::MorphAnalysis],
    registry: &'a crate::morph::NounGovernmentRegistry,
) -> Vec<&'a crate::morph::NounGovernment> {
    if analyses.is_empty() {
        return noun_governor_surface_fallback_entries(surface, registry);
    }
    if analyses
        .iter()
        .any(|analysis| analysis.pos != crate::morph::PartOfSpeech::Noun)
    {
        return Vec::new();
    }
    let lemma = morph_lookup_key(&analyses[0].lemma);
    if analyses
        .iter()
        .any(|analysis| morph_lookup_key(&analysis.lemma) != lemma)
    {
        return Vec::new();
    }
    registry.lookup(&lemma).iter().collect()
}

fn noun_governor_surface_fallback_entries<'a>(
    surface: &str,
    registry: &'a crate::morph::NounGovernmentRegistry,
) -> Vec<&'a crate::morph::NounGovernment> {
    let surface = morph_lookup_key(surface);
    let mut candidates = BTreeSet::from([surface.clone()]);
    if let Some(stem) = surface.strip_suffix("ия") {
        candidates.insert(format!("{stem}ие"));
    }
    if let Some(stem) = surface.strip_suffix("ии") {
        candidates.insert(format!("{stem}ия"));
    }
    if let Some(stem) = surface.strip_suffix("ости") {
        candidates.insert(format!("{stem}ость"));
    }
    if let Some(stem) = surface.strip_suffix('а') {
        candidates.insert(stem.to_owned());
    }
    if let Some(stem) = surface.strip_suffix('ы') {
        candidates.insert(format!("{stem}а"));
    }
    if let Some(stem) = surface.strip_suffix('и') {
        candidates.insert(format!("{stem}а"));
    }

    let matched = candidates
        .into_iter()
        .filter(|candidate| !registry.lookup(candidate).is_empty())
        .collect::<Vec<_>>();
    if matched.len() != 1 {
        return Vec::new();
    }
    registry.lookup(&matched[0]).iter().collect()
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum NounOwnerEvidence {
    MorphologyPossible,
    MorphologyCertain,
    MorphologyContextual,
    SurfaceHighConfidence,
}

impl NounOwnerEvidence {
    fn is_high_confidence(self) -> bool {
        matches!(
            self,
            Self::MorphologyCertain | Self::MorphologyContextual | Self::SurfaceHighConfidence
        )
    }
}

fn noun_genitive_owner_bridge(
    tokens: &[Token<'_>],
    ambiguity: &AmbiguityModel<'_>,
    group_start: usize,
) -> Option<(usize, NounOwnerEvidence)> {
    for group in maximal_plausible_nominal_groups(tokens, ambiguity, group_start) {
        let analyses = group.head().analyses();
        let evidence = if unambiguous_genitive_owner(&group) {
            Some(NounOwnerEvidence::MorphologyCertain)
        } else if analyses.iter().any(|analysis| {
            analysis.pos == crate::morph::PartOfSpeech::Noun
                && analysis.features.case == Some(crate::morph::Case::Genitive)
        }) {
            Some(NounOwnerEvidence::MorphologyPossible)
        } else {
            None
        };
        if let Some(mut evidence) = evidence
            && let Some(after_owner) =
                following_word_after_plain_gap(tokens, group.structural().end_token())
        {
            if evidence == NounOwnerEvidence::MorphologyPossible
                && tokens.get(after_owner).is_some_and(|token| {
                    token.kind == TokenKind::Word
                        && is_noun_government_preposition_surface(token.text)
                })
            {
                evidence = NounOwnerEvidence::MorphologyContextual;
            }
            return Some((after_owner, evidence));
        }
    }

    let owner = tokens.get(group_start)?;
    let analyses = ambiguity
        .analyses_for_token(crate::analysis::TokenIndex::new(group_start));
    if !analyses.is_empty() {
        return None;
    }
    let after_owner = following_word_after_plain_gap(tokens, group_start)?;
    let next_is_government_preposition = tokens.get(after_owner).is_some_and(|token| {
        token.kind == TokenKind::Word && is_noun_government_preposition_surface(token.text)
    });
    if !noun_surface_genitive_owner_is_high_confidence(owner.text, next_is_government_preposition)
    {
        return None;
    }
    Some((after_owner, NounOwnerEvidence::SurfaceHighConfidence))
}

fn unambiguous_genitive_owner(group: &ResolvedNominalGroupCandidate<'_>) -> bool {
    let analyses = group.head().analyses();
    !analyses.is_empty()
        && analyses.iter().all(|analysis| {
            analysis.pos == crate::morph::PartOfSpeech::Noun
                && analysis.features.case == Some(crate::morph::Case::Genitive)
        })
}

fn noun_surface_genitive_owner_is_high_confidence(
    surface: &str,
    next_is_government_preposition: bool,
) -> bool {
    let lower = morph_lookup_key(surface);
    noun_surface_is_plain_cyrillic(&lower)
        && !noun_surface_looks_like_modifier(&lower)
        && (matches!(lower.chars().last(), Some('а' | 'я'))
            || (next_is_government_preposition
                && matches!(lower.chars().last(), Some('ы' | 'и'))))
}

#[derive(Debug, Clone, Eq, PartialEq)]
struct NounSurfaceNominalGroup {
    head_index: usize,
    observed_cases: Vec<crate::morph::Case>,
}

fn noun_surface_nominal_group(
    tokens: &[Token<'_>],
    ambiguity: &AmbiguityModel<'_>,
    start: usize,
    require_cases: bool,
) -> Option<NounSurfaceNominalGroup> {
    let mut best = None;
    for modifier_count in 0..=2 {
        let mut index = start;
        let mut modifiers_ok = true;
        for _ in 0..modifier_count {
            let Some(token) = tokens.get(index) else {
                modifiers_ok = false;
                break;
            };
            if token.kind != TokenKind::Word
                || !noun_surface_modifier_is_plausible(token.text, ambiguity, index)
            {
                modifiers_ok = false;
                break;
            }
            let Some(next) = following_word_after_plain_gap(tokens, index) else {
                modifiers_ok = false;
                break;
            };
            index = next;
        }
        if !modifiers_ok {
            continue;
        }
        let Some(head) = tokens.get(index) else {
            continue;
        };
        if head.kind != TokenKind::Word {
            continue;
        }
        let observed_cases = noun_surface_head_cases(head.text, ambiguity, index);
        if require_cases && observed_cases.is_empty() {
            continue;
        }
        if observed_cases.is_empty()
            && (!noun_surface_is_plain_cyrillic(head.text)
                || noun_surface_looks_like_modifier(head.text))
        {
            continue;
        }
        best = Some(NounSurfaceNominalGroup {
            head_index: index,
            observed_cases,
        });
    }
    best
}

fn noun_surface_modifier_is_plausible(
    surface: &str,
    ambiguity: &AmbiguityModel<'_>,
    index: usize,
) -> bool {
    let analyses = ambiguity.analyses_for_token(crate::analysis::TokenIndex::new(index));
    if !analyses.is_empty() {
        return analyses.iter().all(|analysis| {
            matches!(
                analysis.pos,
                crate::morph::PartOfSpeech::Adjective
                    | crate::morph::PartOfSpeech::Participle
                    | crate::morph::PartOfSpeech::Numeral
            )
        });
    }
    noun_surface_looks_like_modifier(surface)
}

fn noun_surface_head_cases(
    surface: &str,
    ambiguity: &AmbiguityModel<'_>,
    index: usize,
) -> Vec<crate::morph::Case> {
    let analyses = ambiguity.analyses_for_token(crate::analysis::TokenIndex::new(index));
    if !analyses.is_empty() {
        let cases = analyses
            .iter()
            .filter(|analysis| {
                matches!(
                    analysis.pos,
                    crate::morph::PartOfSpeech::Noun
                        | crate::morph::PartOfSpeech::Pronoun
                        | crate::morph::PartOfSpeech::Numeral
                )
            })
            .filter_map(|analysis| analysis.features.case)
            .collect::<BTreeSet<_>>();
        if !cases.is_empty() {
            return cases.into_iter().collect();
        }
        return Vec::new();
    }
    noun_surface_case_hints(surface).into_iter().collect()
}

fn noun_surface_case_hints(surface: &str) -> BTreeSet<crate::morph::Case> {
    use crate::morph::Case::{Accusative, Dative, Genitive, Instrumental, Nominative, Prepositional};

    let lower = morph_lookup_key(surface);
    if !noun_surface_is_plain_cyrillic(&lower) || noun_surface_looks_like_modifier(&lower) {
        return BTreeSet::new();
    }
    let cases = if lower.ends_with("ами") || lower.ends_with("ями") {
        &[Instrumental][..]
    } else if lower.ends_with("ах") || lower.ends_with("ях") {
        &[Prepositional][..]
    } else if lower.ends_with("ам") || lower.ends_with("ям") {
        &[Dative][..]
    } else if lower.ends_with("ов") || lower.ends_with("ев") || lower.ends_with("ёв") {
        &[Genitive][..]
    } else if lower.ends_with("ом") || lower.ends_with("ем") {
        &[Instrumental][..]
    } else if lower.ends_with("ей") {
        &[Instrumental, Genitive][..]
    } else if lower.ends_with("ии") {
        &[Genitive, Dative, Prepositional][..]
    } else if lower.ends_with('е') {
        &[Dative, Prepositional][..]
    } else if lower.ends_with('у') || lower.ends_with('ю') {
        &[Dative, Accusative][..]
    } else if lower.ends_with('а') || lower.ends_with('я') {
        &[Genitive, Nominative, Accusative][..]
    } else if lower.ends_with('ы') || lower.ends_with('и') {
        &[Genitive, Nominative, Accusative, Prepositional][..]
    } else if lower.ends_with('ь') {
        &[Nominative, Accusative, Genitive, Dative, Prepositional][..]
    } else if lower
        .chars()
        .last()
        .is_some_and(|ch| matches!(ch, 'б'..='д' | 'ж' | 'з' | 'к'..='н' | 'п'..='т' | 'ф'..='щ' | 'й'))
    {
        &[Nominative, Accusative, Genitive][..]
    } else {
        &[][..]
    };
    cases.iter().copied().collect()
}

fn noun_surface_looks_like_modifier(surface: &str) -> bool {
    let lower = morph_lookup_key(surface);
    [
        "ого", "его", "ому", "ему", "ыми", "ими", "ым", "им", "ую", "юю", "ая", "яя",
        "ое", "ее", "ые", "ие", "ый", "ий", "ой", "ых", "их",
    ]
    .iter()
    .any(|ending| lower.ends_with(ending))
}

fn noun_surface_is_plain_cyrillic(surface: &str) -> bool {
    !surface.is_empty()
        && surface.chars().all(|ch| {
            matches!(ch, 'а'..='я' | 'А'..='Я' | 'ё' | 'Ё')
        })
}

#[allow(clippy::too_many_arguments)]
fn noun_surface_government_frame<'a>(
    tokens: &[Token<'a>],
    ambiguity: &AmbiguityModel<'a>,
    islands: &SyntacticIslandMap,
    clause_boundaries: &ClauseBoundaryMap,
    governor_index: usize,
    governor_analyses: &[crate::morph::MorphAnalysis],
    group: &NounSurfaceNominalGroup,
    expected_cases: Vec<crate::morph::Case>,
    source: GovernmentFrameSource,
) -> GovernmentFrame<'a> {
    let dependent = tokens[group.head_index].clone();
    let blockers = government_boundary_blockers_for_link(
        governor_index,
        group.head_index,
        islands,
        clause_boundaries,
    );
    GovernmentFrame {
        kind: GovernmentFrameKind::Noun,
        source,
        governor: MorphosyntacticTerm {
            token_index: crate::analysis::TokenIndex::new(governor_index),
            token: tokens[governor_index].clone(),
            role: MorphosyntacticRole::CaseGovernor,
            analyses: governor_analyses.to_vec(),
        },
        dependent: MorphosyntacticTerm {
            token_index: crate::analysis::TokenIndex::new(group.head_index),
            token: dependent.clone(),
            role: MorphosyntacticRole::GovernedNominal,
            analyses: ambiguity
                .analyses_for_token(crate::analysis::TokenIndex::new(group.head_index))
                .to_vec(),
        },
        span: Span::new(tokens[governor_index].span.start, dependent.span.end),
        dependent_group_span: None,
        expected_cases,
        observed_cases: group.observed_cases.clone(),
        expected_numbers: Vec::new(),
        observed_numbers: Vec::new(),
        compatibility: crate::morph::MorphCompatibility::Incompatible,
        confidence: confidence_for_case_frame(&blockers),
        blockers,
        model_ref: None,
    }
}

fn is_noun_government_preposition_surface(surface: &str) -> bool {
    matches!(
        morph_lookup_key(surface).as_str(),
        "к" | "от" | "на" | "в" | "с" | "за" | "для" | "по" | "о" | "об" | "про" | "между"
    )
}

fn noun_wrong_preposition_context_is_high_confidence(lemma: &str) -> bool {
    matches!(
        lemma,
        "зависимость"
            | "влияние"
            | "готовность"
            | "устойчивость"
            | "совместимость"
            | "право"
            | "способность"
            | "подписка"
    )
}

fn unambiguous_transition_na_target(group: &ResolvedNominalGroupCandidate<'_>) -> bool {
    group.head().analyses().iter().any(|analysis| {
        if analysis.pos != crate::morph::PartOfSpeech::Noun {
            return false;
        }
        matches!(
            morph_lookup_key(&analysis.lemma).as_str(),
            "версия"
                | "формат"
                | "протокол"
                | "режим"
                | "система"
                | "платформа"
                | "стандарт"
                | "модель"
                | "схема"
                | "уровень"
                | "этап"
                | "метод"
                | "технология"
                | "архитектура"
                | "алгоритм"
                | "интерфейс"
        )
    })
}

fn noun_transition_na_surface_target(surface: &str) -> bool {
    let lower = morph_lookup_key(surface);
    let mut candidates = BTreeSet::from([lower.clone()]);
    if let Some(stem) = lower.strip_suffix("ии") {
        candidates.insert(format!("{stem}ия"));
    }
    if let Some(stem) = lower.strip_suffix('е') {
        candidates.insert(stem.to_owned());
        candidates.insert(format!("{stem}а"));
        candidates.insert(format!("{stem}я"));
    }
    if let Some(stem) = lower.strip_suffix('у') {
        candidates.insert(format!("{stem}а"));
    }
    if let Some(stem) = lower.strip_suffix('ю') {
        candidates.insert(format!("{stem}я"));
    }
    candidates.into_iter().any(|candidate| {
        matches!(
            candidate.as_str(),
            "версия"
                | "формат"
                | "протокол"
                | "режим"
                | "система"
                | "платформа"
                | "стандарт"
                | "модель"
                | "схема"
                | "уровень"
                | "этап"
                | "метод"
                | "технология"
                | "архитектура"
                | "алгоритм"
                | "интерфейс"
        )
    })
}
