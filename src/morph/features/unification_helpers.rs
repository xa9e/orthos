fn unknown_step(feature: AgreementFeatureKind, note: &str) -> FeatureUnificationStep {
    FeatureUnificationStep {
        feature,
        left_values: Vec::new(),
        right_values: Vec::new(),
        intersection: Vec::new(),
        status: FeatureUnificationStatus::Unknown,
        note: Some(note.to_owned()),
    }
}

fn not_applicable_step(feature: AgreementFeatureKind, note: &str) -> FeatureUnificationStep {
    FeatureUnificationStep {
        feature,
        left_values: Vec::new(),
        right_values: Vec::new(),
        intersection: Vec::new(),
        status: FeatureUnificationStatus::NotApplicable,
        note: Some(note.to_owned()),
    }
}

fn describe_values(values: &[String]) -> String {
    if values.is_empty() {
        "∅".to_owned()
    } else {
        values.join(" | ")
    }
}

fn can_unify_as_nominal_modifier(analysis: &MorphAnalysis) -> bool {
    analysis.pos.can_modify_noun()
        && !matches!(analysis.features.degree, Some(Degree::Comparative))
        && !matches!(analysis.features.adjective_form, Some(AdjectiveForm::Short))
}

impl ReadingConstraint {
    fn step(self) -> FeatureUnificationStep {
        use AgreementFeatureKind as F;
        let mut step = match self {
            Self::Case(a, b) => self.typed_step(F::Case, a, b),
            Self::Number(a, b) => self.typed_step(F::Number, a, b),
            Self::Gender(a, b) => self.typed_step(F::Gender, a, b),
            Self::Person(a, b) => self.typed_step(F::Person, a, b),
            Self::Animacy(a, b) => self.typed_step(F::Animacy, a, b),
        };
        if step.status == FeatureUnificationStatus::Compatible {
            match self {
                Self::Case(Some(a), Some(b)) if a != b => {
                    step.intersection = vec![format!("{a:?} ~ {b:?}")];
                    step.note = Some(
                        "secondary case inherits primary agreement (loc2→loct, gen2→gent)"
                            .to_owned(),
                    );
                }
                Self::Gender(Some(Gender::Common), _) => {
                    step.intersection.clone_from(&step.right_values)
                }
                _ => step.intersection.clone_from(&step.left_values),
            }
        }
        step
    }

    fn typed_step<T: std::fmt::Debug>(
        self,
        feature: AgreementFeatureKind,
        left: Option<T>,
        right: Option<T>,
    ) -> FeatureUnificationStep {
        let describe = |value: Option<T>| value.into_iter().map(|v| format!("{v:?}")).collect();
        FeatureUnificationStep {
            feature,
            left_values: describe(left),
            right_values: describe(right),
            intersection: Vec::new(),
            status: match self.compatibility() {
                MorphCompatibility::Compatible => FeatureUnificationStatus::Compatible,
                MorphCompatibility::Incompatible => FeatureUnificationStatus::Conflict,
                MorphCompatibility::Unknown => FeatureUnificationStatus::Unknown,
            },
            note: None,
        }
    }
}
