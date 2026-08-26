detector_runner!(
    AdjNounAgreementDemoRunner,
    "adj_noun_agreement_demo",
    [Capability::Tokenization, Capability::Morphology],
    "Demo morphology-backed adjective-noun agreement detector.",
    |rule, ctx| Detector::AdjNounAgreementDemo { message } => adj_noun_agreement_demo_detector(rule, ctx, message)
);
detector_runner!(
    NominalGroupModifierAgreementBasicRunner,
    "nominal_group_modifier_agreement_basic",
    [Capability::Tokenization, Capability::Morphology, Capability::Syntax],
    "Conservative detector for non-adjacent modifier-head agreement inside short nominal groups.",
    |rule, ctx| Detector::NominalGroupModifierAgreementBasic { message } => {
        nominal_group_modifier_agreement_basic_detector(rule, ctx, message)
    }
);
detector_runner!(
    NominalModifierAgreementExpandedRunner,
    "nominal_modifier_agreement_expanded",
    [Capability::Tokenization, Capability::Morphology, Capability::Syntax],
    "Expanded proof-driven adjective/noun agreement for longer, technical-bridge, and high-confidence postposed nominal groups.",
    |rule, ctx| Detector::NominalModifierAgreementExpanded { message } => {
        nominal_modifier_agreement_expanded_detector(rule, ctx, message)
    }
);
detector_runner!(
    PostpositiveParticipleAgreementBasicRunner,
    "postpositive_participle_agreement_basic",
    [Capability::Tokenization, Capability::Morphology, Capability::Syntax],
    "Proof-driven agreement detector for comma-introduced postpositive full participles.",
    |rule, ctx| Detector::PostpositiveParticipleAgreementBasic { message } => {
        postpositive_participle_agreement_basic_detector(rule, ctx, message)
    }
);
detector_runner!(
    ParticipleAgreementExpandedRunner,
    "participle_agreement_expanded",
    [Capability::Tokenization, Capability::Morphology, Capability::Syntax],
    "Proof-driven agreement detector for expanded prepositive full participles with dependent words.",
    |rule, ctx| Detector::ParticipleAgreementExpanded { message } => {
        participle_agreement_expanded_detector(rule, ctx, message)
    }
);
detector_runner!(
    RelativePronounAntecedentAgreementBasicRunner,
    "relative_pronoun_antecedent_agreement_basic",
    [Capability::Tokenization, Capability::Morphology, Capability::Syntax],
    "Proof-driven number/gender agreement detector for который and a local nominal antecedent.",
    |rule, ctx| Detector::RelativePronounAntecedentAgreementBasic { message } => {
        relative_pronoun_antecedent_agreement_basic_detector(rule, ctx, message)
    }
);

detector_runner!(
    RelativePronounAntecedentAgreementExpandedRunner,
    "relative_pronoun_antecedent_agreement_expanded",
    [Capability::Tokenization, Capability::Morphology, Capability::Syntax],
    "Conservative number/gender agreement detector for nested fronted possessive relative clauses with a structurally unique antecedent.",
    |rule, ctx| Detector::RelativePronounAntecedentAgreementExpanded { message } => {
        relative_pronoun_antecedent_agreement_expanded_detector(rule, ctx, message)
    }
);

detector_runner!(
    RelativePronounCaseRoleBasicRunner,
    "relative_pronoun_case_role_basic",
    [Capability::Tokenization, Capability::Morphology, Capability::Syntax],
    "Proof-driven case-role detector for который when a relative-clause subject or direct-object role is proven.",
    |rule, ctx| Detector::RelativePronounCaseRoleBasic { message } => {
        relative_pronoun_case_role_basic_detector(rule, ctx, message)
    }
);

detector_runner!(
    RelativePronounCaseRoleExpandedRunner,
    "relative_pronoun_case_role_expanded",
    [Capability::Tokenization, Capability::Morphology, Capability::Syntax],
    "Conservative relative-pronoun case detector for uniquely governed prepositions not resolved by the basic role model.",
    |rule, ctx| Detector::RelativePronounCaseRoleExpanded { message } => {
        relative_pronoun_case_role_expanded_detector(rule, ctx, message)
    }
);

detector_runner!(
    SubjectPredicateAgreementBasicRunner,
    "subject_predicate_agreement_basic",
    [Capability::Tokenization, Capability::Morphology, Capability::Syntax],
    "Conservative morphology-backed detector for adjacent subject-predicate agreement.",
    |rule, ctx| Detector::SubjectPredicateAgreementBasic { message } => {
        subject_predicate_agreement_basic_detector(rule, ctx, message)
    }
);
detector_runner!(
    SubjectPredicateAgreementExpandedRunner,
    "subject_predicate_agreement_expanded",
    [Capability::Tokenization, Capability::Morphology, Capability::Syntax],
    "Conservative local fallback for subject-predicate agreement when the typed syntax graph cannot prove a relation.",
    |rule, ctx| Detector::SubjectPredicateAgreementExpanded { message } => {
        subject_predicate_agreement_expanded_detector(rule, ctx, message)
    }
);
detector_runner!(
    CoordinatedSubjectPredicateAgreementPreciseRunner,
    "coordinated_subject_predicate_agreement_precise",
    [Capability::Tokenization, Capability::Morphology, Capability::Syntax],
    "Proof-driven plural agreement detector for additive coordinated subjects.",
    |rule, ctx| Detector::CoordinatedSubjectPredicateAgreementPrecise { message } => {
        coordinated_subject_predicate_agreement_precise_detector(rule, ctx, message)
    }
);

detector_runner!(
    SubjectPredicateOrderExpandedRunner,
    "subject_predicate_order_expanded",
    [Capability::Tokenization, Capability::Morphology, Capability::Syntax],
    "Precision-first detector for proven subject-predicate agreement across noncanonical word order.",
    |rule, ctx| Detector::SubjectPredicateOrderExpanded { message } => {
        subject_predicate_order_expanded_detector(rule, ctx, message)
    }
);
detector_runner!(
    NumeralNounAgreementBasicRunner,
    "numeral_noun_agreement_basic",
    [Capability::Tokenization, Capability::Morphology, Capability::Syntax],
    "Conservative morphology-backed detector for adjacent numeral-noun government.",
    |rule, ctx| Detector::NumeralNounAgreementBasic { message } => {
        numeral_noun_agreement_basic_detector(rule, ctx, message)
    }
);
detector_runner!(
    NumeralGovernmentExpandedRunner,
    "numeral_government_expanded",
    [Capability::Tokenization, Capability::Morphology, Capability::Syntax],
    "Conservative expansion for simple numeral government across short modifier groups and 21–25 endings.",
    |rule, ctx| Detector::NumeralGovernmentExpanded { message } => {
        numeral_government_expanded_detector(rule, ctx, message)
    }
);
detector_runner!(
    ObaObeGenderAgreementBasicRunner,
    "oba_obe_gender_agreement_basic",
    [Capability::Tokenization, Capability::Morphology, Capability::Syntax],
    "Conservative gender agreement detector for adjacent оба/обе + noun pairs.",
    |rule, ctx| Detector::ObaObeGenderAgreementBasic { message } => {
        oba_obe_gender_agreement_basic_detector(rule, ctx, message)
    }
);
detector_runner!(
    PoltoraAgreementBasicRunner,
    "poltora_agreement_basic",
    [Capability::Tokenization, Capability::Morphology, Capability::Syntax],
    "Conservative gender and count-form detector for adjacent полтора/полторы + noun pairs.",
    |rule, ctx| Detector::PoltoraAgreementBasic { message } => {
        poltora_agreement_basic_detector(rule, ctx, message)
    }
);
detector_runner!(
    CollectiveFeminineNounBasicRunner,
    "collective_feminine_noun_basic",
    [Capability::Tokenization, Capability::Morphology, Capability::Syntax],
    "Conservative detector for direct collective numerals with feminine animate nouns.",
    |rule, ctx| Detector::CollectiveFeminineNounBasic { message } => {
        collective_feminine_noun_basic_detector(rule, ctx, message)
    }
);
detector_runner!(
    NumeralNominalGroupAgreementBasicRunner,
    "numeral_nominal_group_agreement_basic",
    [Capability::Tokenization, Capability::Morphology, Capability::Syntax],
    "Conservative morphology-backed detector for numeral + modifier + noun groups.",
    |rule, ctx| Detector::NumeralNominalGroupAgreementBasic { message } => {
        numeral_nominal_group_agreement_basic_detector(rule, ctx, message)
    }
);

detector_runner!(
    CompoundNumeralNominalGroupAgreementBasicRunner,
    "compound_numeral_nominal_group_agreement_basic",
    [Capability::Tokenization, Capability::Morphology, Capability::Syntax],
    "Conservative detector for compound numeral + short nominal groups.",
    |rule, ctx| Detector::CompoundNumeralNominalGroupAgreementBasic { message } => {
        compound_numeral_nominal_group_agreement_basic_detector(rule, ctx, message)
    }
);


detector_runner!(
    TypedCompoundNumeralNominalGroupAgreementBasicRunner,
    "typed_compound_numeral_nominal_group_agreement_basic",
    [Capability::Tokenization, Capability::Morphology, Capability::Syntax],
    "Typed-component detector for long compound numeral + short nominal groups.",
    |rule, ctx| Detector::TypedCompoundNumeralNominalGroupAgreementBasic { message } => {
        typed_compound_numeral_nominal_group_agreement_basic_detector(rule, ctx, message)
    }
);

detector_runner!(
    CompoundNumeralNominalAgreementExpandedRunner,
    "compound_numeral_nominal_agreement_expanded",
    [Capability::Tokenization, Capability::Morphology, Capability::Syntax],
    "Expanded typed compound-numeral nominal agreement with conservative oblique support.",
    |rule, ctx| Detector::CompoundNumeralNominalAgreementExpanded { message } => {
        compound_numeral_nominal_agreement_expanded_detector(rule, ctx, message)
    }
);

detector_runner!(
    PrepositionGovernmentBasicRunner,
    "preposition_government_basic",
    [Capability::Tokenization, Capability::Morphology, Capability::Syntax],
    "Conservative morphology-backed detector for adjacent preposition case government.",
    |rule, ctx| Detector::PrepositionGovernmentBasic { message } => {
        preposition_government_basic_detector(rule, ctx, message)
    }
);
detector_runner!(
    PrepositionGovernmentExpandedRunner,
    "preposition_government_expanded",
    [Capability::Tokenization, Capability::Morphology, Capability::Syntax],
    "Precision-first morphology-backed detector for unambiguous derived and compound preposition government.",
    |rule, ctx| Detector::PrepositionGovernmentExpanded { forms, message } => {
        preposition_government_expanded_detector(rule, ctx, forms, message)
    }
);

detector_runner!(
    AfterEventPoCaseBasicRunner,
    "after_event_po_case_basic",
    [Capability::Tokenization, Capability::Lexicon, Capability::Morphology, Capability::Syntax],
    "Context-sensitive detector for temporal Russian `по` + event noun case government.",
    |rule, ctx| Detector::AfterEventPoCaseBasic { forms, temporal_markers, message } => {
        after_event_po_case_basic_detector(rule, ctx, forms, temporal_markers, message)
    }
);

detector_runner!(
    PrepositionNominalGroupGovernmentBasicRunner,
    "preposition_nominal_group_government_basic",
    [Capability::Tokenization, Capability::Morphology, Capability::Syntax],
    "Conservative morphology-backed detector for preposition + modifier + nominal groups.",
    |rule, ctx| Detector::PrepositionNominalGroupGovernmentBasic { message } => {
        preposition_nominal_group_government_basic_detector(rule, ctx, message)
    }
);

detector_runner!(
    VerbGovernmentBasicRunner,
    "verb_government_basic",
    [Capability::Tokenization, Capability::Lexicon, Capability::Morphology, Capability::Syntax],
    "Seed valency detector for verb case government frames.",
    |rule, ctx| Detector::VerbGovernmentBasic { message } => {
        verb_government_basic_detector(rule, ctx, message)
    }
);

detector_runner!(
    ShortAdjectiveGovernmentBasicRunner,
    "short_adjective_government_basic",
    [Capability::Tokenization, Capability::Lexicon, Capability::Morphology, Capability::Syntax],
    "Seed valency detector for direct case government by reliable short adjectives.",
    |rule, ctx| Detector::ShortAdjectiveGovernmentBasic { message } => {
        short_adjective_government_basic_detector(rule, ctx, message)
    }
);

detector_runner!(
    AdjectiveGovernmentExpandedBasicRunner,
    "adjective_government_expanded_basic",
    [Capability::Tokenization, Capability::Lexicon, Capability::Morphology, Capability::Syntax],
    "Expanded high-confidence valency detector for reliable short predicative adjectives.",
    |rule, ctx| Detector::AdjectiveGovernmentExpandedBasic { message } => {
        adjective_government_expanded_basic_detector(rule, ctx, message)
    }
);

detector_runner!(
    NounGovernmentExpandedRunner,
    "noun_government_expanded",
    [Capability::Tokenization, Capability::Lexicon, Capability::Morphology, Capability::Syntax],
    "Conservative seed valency detector for noun-governed nominal complements.",
    |rule, ctx| Detector::NounGovernmentExpanded { message } => {
        noun_government_expanded_detector(rule, ctx, message)
    }
);
