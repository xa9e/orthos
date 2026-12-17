/// Role of the fronted **noun**, not the genitive relative that depends on it.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub(crate) enum FrontedNominalRole {
    Subject,
    DirectObject,
    Unresolved,
}

impl FrontedNominalRole {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Subject => "subject",
            Self::DirectObject => "direct_object",
            Self::Unresolved => "unresolved",
        }
    }
}

/// A local possessive-relative reading, independent of antecedent selection.
/// Even an unresolved front (e.g. a case-syncretic object with an omitted
/// subject) makes it unsafe to discard the relative's genitive reading.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub(crate) struct FrontedRelativeWitness {
    pub(crate) comma_index: usize,
    pub(crate) front_index: usize,
    pub(crate) relative_index: usize,
    pub(crate) predicate_index: usize,
    pub(crate) front_role: FrontedNominalRole,
    pub(crate) subject_index: Option<usize>,
}

impl LinguisticFactStore<'_> {
    /// Document order, one record per relative. No dependency on the
    /// agreement graph or the diagnostics that consume these facts.
    pub(crate) fn fronted_relative_witnesses(&self) -> &[FrontedRelativeWitness] {
        self.fronted_relatives.get_or_init(|| {
            self.ambiguity
                .token_ambiguities()
                .iter()
                .filter(|word| word.analyses.iter().any(is_relative_pronoun_reading))
                .filter_map(|word| {
                    contextual_fronted_relative(
                        &self.tokens,
                        &self.ambiguity,
                        &self.islands,
                        word.token_index.get(),
                    )
                })
                .collect()
        })
    }

    pub(crate) fn fronted_relative_witness(
        &self,
        relative_index: usize,
    ) -> Option<FrontedRelativeWitness> {
        let witnesses = self.fronted_relative_witnesses();
        let index = witnesses
            .binary_search_by_key(&relative_index, |w| w.relative_index)
            .ok()?;
        Some(witnesses[index])
    }
}

fn contextual_fronted_relative(
    tokens: &[Token<'_>],
    ambiguity: &AmbiguityModel<'_>,
    islands: &SyntacticIslandMap,
    relative_index: usize,
) -> Option<FrontedRelativeWitness> {
    let witness = fronted_relative_witness(tokens, relative_index, |index| {
        ambiguity.analyses_for_token(crate::analysis::TokenIndex::new(index))
    })?;
    islands
        .can_link_tokens(witness.comma_index, witness.predicate_index)
        .then_some(witness)
}

/// Use the same evidence before projection (borrowed reading buckets) and
/// afterwards (contextual ambiguity). A genitive reading must actually exist;
/// neither gender nor number of the relative participates in the proof.
pub(crate) fn fronted_relative_witness<R: AsRef<[crate::morph::MorphAnalysis]>>(
    tokens: &[Token<'_>],
    relative_index: usize,
    readings: impl Fn(usize) -> R,
) -> Option<FrontedRelativeWitness> {
    if tokens.get(relative_index)?.kind != TokenKind::Word
        || !readings(relative_index).as_ref().iter().any(|a| {
            is_relative_pronoun_reading(a) && a.features.case == Some(crate::morph::Case::Genitive)
        })
    {
        return None;
    }
    let (comma_index, front_index) = fronted_nominal_before(tokens, relative_index, &readings)?;
    let predicate_index = bounded_relative_predicate(tokens, relative_index, &readings)?;
    let (front_role, subject_index) = fronted_nominal_role(
        tokens,
        next_non_whitespace_index(tokens, comma_index)?,
        front_index,
        relative_index,
        predicate_index,
        &readings,
    );
    Some(FrontedRelativeWitness {
        comma_index,
        front_index,
        relative_index,
        predicate_index,
        front_role,
        subject_index,
    })
}

/// Find the head of a short comma-delimited nominal front, e.g. "исходный
/// код" or "срок действия". Do not read the next relative or choose its
/// antecedent here. A verb homonym ("вести которых поручили") is a competing
/// infinitival construction, not sufficient evidence of a nominal front.
pub(crate) fn fronted_nominal_before<R: AsRef<[crate::morph::MorphAnalysis]>>(
    tokens: &[Token<'_>],
    before: usize,
    readings: impl Fn(usize) -> R,
) -> Option<(usize, usize)> {
    use crate::morph::{Case, PartOfSpeech};
    if tokens.get(before)?.kind != TokenKind::Word {
        return None;
    }
    let mut first = before;
    for _ in 0..3 {
        let previous = previous_non_whitespace_index(tokens, first)?;
        if tokens[previous].kind != TokenKind::Word {
            break;
        }
        if following_word_after_plain_gap(tokens, previous) != Some(first) {
            return None;
        }
        first = previous;
    }
    let comma = previous_non_whitespace_index(tokens, first)?;
    if first == before || tokens[comma].kind != TokenKind::Punctuation || tokens[comma].text != ","
    {
        return None;
    }
    let left = previous_non_whitespace_index(tokens, comma)?;
    if tokens[left].kind != TokenKind::Word || gap_has_newline(tokens, left, before) {
        return None;
    }
    let mut head = None;
    for index in (first..before).step_by(2) {
        let bucket = readings(index);
        let analyses = bucket.as_ref();
        if crate::morph::is_known_russian_preposition(tokens[index].text)
            || analyses.iter().any(|a| {
                matches!(
                    a.pos,
                    PartOfSpeech::Verb | PartOfSpeech::Gerund | PartOfSpeech::Preposition
                ) || is_relative_pronoun_reading(a)
            })
        {
            return None;
        }
        if analyses.iter().any(|a| {
            a.pos == PartOfSpeech::Noun && a.features.case.is_some() && a.features.number.is_some()
        }) {
            if head.is_none() {
                head = Some(index);
            } else if !analyses
                .iter()
                .any(|a| a.pos == PartOfSpeech::Noun && a.features.case == Some(Case::Genitive))
            {
                return None;
            }
        } else if !analyses.iter().any(is_full_modifier) || index + 2 == before {
            return None;
        }
    }
    Some((comma, head?))
}

/// A predicate must belong to this clause, not one after punctuation, a
/// line break, another relative or a competing finite reading.
pub(crate) fn bounded_relative_predicate<R: AsRef<[crate::morph::MorphAnalysis]>>(
    tokens: &[Token<'_>],
    relative_index: usize,
    readings: impl Fn(usize) -> R,
) -> Option<usize> {
    let mut index = relative_index;
    for _ in 0..6 {
        let next = following_word_after_plain_gap(tokens, index)?;
        if gap_has_newline(tokens, index, next) {
            return None;
        }
        let bucket = readings(next);
        let analyses = bucket.as_ref();
        if analyses_prove_predicate(analyses) {
            return Some(next);
        }
        if analyses
            .iter()
            .any(|a| is_predicate_analysis(a) || is_relative_pronoun_reading(a))
            || is_coordination_conjunction(tokens[next].text)
        {
            return None;
        }
        index = next;
    }
    None
}

fn fronted_nominal_role<R: AsRef<[crate::morph::MorphAnalysis]>>(
    tokens: &[Token<'_>],
    first: usize,
    front: usize,
    relative: usize,
    predicate: usize,
    readings: impl Fn(usize) -> R,
) -> (FrontedNominalRole, Option<usize>) {
    use crate::morph::{Case, PartOfSpeech};
    use FrontedNominalRole::{DirectObject, Subject, Unresolved};
    let front_readings = readings(front);
    let predicates = readings(predicate);
    let predicates = predicates.as_ref();
    let agrees = |a: &crate::morph::MorphAnalysis| {
        a.features.case == Some(Case::Nominative)
            && predicates
                .iter()
                .any(|p| subject_predicate_pair_is_compatible(a, p))
    };
    // The very same noun reading must fill the clause role and agree
    // with every preceding modifier. Do not borrow accusative from a
    // different reading after establishing modifier agreement.
    let licenses_front = |a: &crate::morph::MorphAnalysis| {
        a.pos == PartOfSpeech::Noun
            && a.features.number.is_some()
            && (first..front).step_by(2).all(|index| {
                readings(index).as_ref().iter().any(|m| {
                    is_full_modifier(m)
                        && crate::morph::adj_noun_agreement_check(m, a).compatibility
                            == crate::morph::MorphCompatibility::Compatible
                })
            })
    };
    let mut subject = None;
    let postposed = following_word_after_plain_gap(tokens, predicate)
        .filter(|&index| !gap_has_newline(tokens, predicate, index));
    for index in (relative + 2..predicate).step_by(2).chain(postposed) {
        let bucket = readings(index);
        let analyses = bucket.as_ref();
        if !analyses.is_empty()
            && analyses.iter().all(|a| {
                matches!(a.pos, PartOfSpeech::Adverb | PartOfSpeech::Particle)
                    || is_full_modifier(a)
            })
        {
            continue;
        }
        // Only a distinct, overt, unambiguously nominative subject licenses
        // object ownership. A second syncretic noun is not such a proof.
        if is_reliable_subject(analyses) && analyses.iter().all(agrees) {
            if subject.replace(index).is_some() {
                return (Unresolved, None);
            }
        } else if index < predicate || analyses.iter().any(is_subject_reading) {
            return (Unresolved, None);
        }
    }
    if let Some(index) = subject {
        if relative_predicate_is_reliable_transitive(predicates)
            && relative_bare_frame(predicates, &SYNTAX_VERB_GOVERNMENT)
                == RelativeBareFrame::Default
            && front_readings
                .as_ref()
                .iter()
                .any(|a| a.features.case == Some(Case::Accusative) && licenses_front(a))
        {
            return (DirectObject, Some(index));
        }
    } else if front_readings
        .as_ref()
        .iter()
        .any(|a| agrees(a) && licenses_front(a))
        && (relative_subject_predicate_is_reliable(predicates)
            || predicates.iter().all(|a| a.pos.can_modify_noun())
            || front_readings.as_ref().iter().all(agrees))
    {
        return (Subject, Some(front));
    }
    (Unresolved, None)
}
