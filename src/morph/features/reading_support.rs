/// Agreement quantifies over whole analyses, not the product of independently
/// projected feature sets. Counts refer to role-eligible, non-dominated pairs.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub(crate) struct AgreementReadingSupport {
    pub(crate) compatibility: MorphCompatibility,
    pub(crate) compatible_pairs: usize,
    pub(crate) unknown_pairs: usize,
    pub(crate) conflicting_pairs: usize,
    pub(crate) role_ambiguous: bool,
}

impl AgreementReadingSupport {
    fn empty(role_ambiguous: bool) -> Self {
        Self {
            compatibility: MorphCompatibility::Unknown,
            compatible_pairs: 0,
            unknown_pairs: 0,
            conflicting_pairs: 0,
            role_ambiguous,
        }
    }
}

/// The syntax layer only needs support, not a rendered proof. Stream pairs
/// without cloning analyses, materializing a matrix or formatting strings.
pub(crate) fn agreement_reading_support(
    relation: AgreementRelationKind,
    left: &[MorphAnalysis],
    right: &[MorphAnalysis],
) -> AgreementReadingSupport {
    evaluate_agreement_readings(relation, left, right, |_, _| {})
}

fn evaluate_agreement_readings(
    relation: AgreementRelationKind,
    left: &[MorphAnalysis],
    right: &[MorphAnalysis],
    mut observe: impl FnMut(MorphCompatibility, ReadingPair),
) -> AgreementReadingSupport {
    use AgreementRelationKind::*;
    use MorphCompatibility::*;

    // A relative relation has already selected the noun and который roles.
    // Other relations cannot throw away competing syntactic roles here.
    let role_ambiguous = match relation {
        AdjectiveNoun => {
            left.iter().any(|a| !can_unify_as_nominal_modifier(a))
                || right.iter().any(|a| a.pos != PartOfSpeech::Noun)
        }
        SubjectPredicate => {
            left.iter().any(|a| !can_be_subject(a))
                || right
                    .iter()
                    .any(|a| !a.supports_subject_predicate_agreement())
        }
        RelativePronounAntecedent => false,
    };
    let mut support = AgreementReadingSupport::empty(role_ambiguous);
    if role_ambiguous || left.is_empty() || right.is_empty() {
        return support;
    }

    let eligible = |a: &MorphAnalysis, side: &[MorphAnalysis], is_left: bool| match relation {
        AdjectiveNoun => !inflection_is_dominated(a, side),
        SubjectPredicate => true,
        RelativePronounAntecedent if is_left => a.pos == PartOfSpeech::Noun,
        RelativePronounAntecedent => a.lemma == "который" && a.pos.can_modify_noun(),
    };
    // Dominance is a same-side scan. Do it at most once per reading, not
    // once per pair. A single candidate cannot have a dominating sibling.
    let right_mask = (relation == AdjectiveNoun && right.len() > 1 && left.len() > 1).then(|| {
        right
            .iter()
            .map(|a| eligible(a, right, false))
            .collect::<Vec<_>>()
    });
    for lhs in left.iter().filter(|a| eligible(a, left, true)) {
        for (i, rhs) in right.iter().enumerate() {
            if !right_mask
                .as_ref()
                .map_or_else(|| eligible(rhs, right, false), |mask| mask[i])
            {
                continue;
            }
            let pair = ReadingPair::new(relation, lhs, rhs);
            let verdict = pair.compatibility();
            match verdict {
                Compatible => support.compatible_pairs += 1,
                Unknown => support.unknown_pairs += 1,
                Incompatible => support.conflicting_pairs += 1,
            }
            observe(verdict, pair);
        }
    }
    support.compatibility = if support.compatible_pairs > 0 {
        Compatible
    } else if support.unknown_pairs > 0 || support.conflicting_pairs == 0 {
        Unknown
    } else {
        Incompatible
    };
    support
}

// There are at most five typed constraints, always in the same proof slots.
// None means the constraint does not apply to *this pair*, not that a feature
// value is missing. A missing value in an applicable constraint yields Unknown.
#[derive(Debug, Copy, Clone)]
struct ReadingPair([Option<ReadingConstraint>; 5]);

#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum ReadingConstraint {
    Case(Option<Case>, Option<Case>),
    Number(Option<Number>, Option<Number>),
    Person(Option<Person>, Option<Person>),
    Gender(Option<Gender>, Option<Gender>),
    Animacy(Option<Animacy>, Option<Animacy>),
}

impl ReadingPair {
    fn new(relation: AgreementRelationKind, lhs: &MorphAnalysis, rhs: &MorphAnalysis) -> Self {
        use AgreementRelationKind::*;
        use ReadingConstraint as C;
        let l = &lhs.features;
        let r = &rhs.features;
        let number = Some(C::Number(l.number, r.number));
        let gender = Some(C::Gender(l.gender, r.gender));
        let plural = l.number == Some(Number::Plural) || r.number == Some(Number::Plural);
        match relation {
            AdjectiveNoun => {
                let accusative =
                    l.case == Some(Case::Accusative) && r.case == Some(Case::Accusative);
                // Missing animacy is meaningful only when the modifier can
                // inflect for it. Preserve explicit dictionary contrasts.
                let checks_animacy = l.number == Some(Number::Plural)
                    || (l.number == Some(Number::Singular) && l.gender == Some(Gender::Masculine))
                    || (l.animacy.is_some() && r.animacy.is_some());
                Self([
                    Some(C::Case(l.case, r.case)),
                    number,
                    None,
                    if plural { None } else { gender },
                    (accusative && checks_animacy).then_some(C::Animacy(l.animacy, r.animacy)),
                ])
            }
            RelativePronounAntecedent => {
                // The pronoun gets its case from inside the subordinate clause.
                let singular =
                    l.number == Some(Number::Singular) && r.number == Some(Number::Singular);
                Self([
                    None,
                    number,
                    None,
                    if singular { gender } else { None },
                    None,
                ])
            }
            SubjectPredicate => {
                let subject = subject_agreement_signature(lhs);
                let predicate = predicate_agreement_signature(rhs);
                Self([
                    None,
                    number,
                    predicate
                        .person
                        .map(|person| C::Person(subject.person, Some(person))),
                    if rhs.requires_subject_gender_agreement() && !plural {
                        gender
                    } else {
                        None
                    },
                    None,
                ])
            }
        }
    }

    fn compatibility(self) -> MorphCompatibility {
        use MorphCompatibility::*;
        let mut verdict = Compatible;
        for constraint in self.0.into_iter().flatten() {
            match constraint.compatibility() {
                Incompatible => return Incompatible,
                Unknown => verdict = Unknown,
                Compatible => {}
            }
        }
        verdict
    }
}

impl ReadingConstraint {
    fn compatibility(self) -> MorphCompatibility {
        match self {
            Self::Case(a, b) => case_compatibility(a, b),
            Self::Number(a, b) => number_compatibility(a, b),
            Self::Person(a, b) => optional_value_compatibility(a, b),
            Self::Gender(a, b) => gender_compatibility(None, None, a, b),
            Self::Animacy(a, b) => optional_value_compatibility(a, b),
        }
    }
}
