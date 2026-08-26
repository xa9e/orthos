detector_runner!(
    MissingCommaAfterRelativeClauseBasicRunner,
    "missing_comma_after_relative_clause_basic",
    [
        Capability::Tokenization,
        Capability::SentenceBoundaries,
        Capability::Morphology,
        Capability::Syntax,
    ],
    "Proof-driven closing-comma detector for an embedded relative clause before a proven main predicate.",
    |rule, ctx| Detector::MissingCommaAfterRelativeClauseBasic { message } => {
        missing_comma_after_relative_clause_basic_detector(rule, ctx, message)
    }
);

detector_runner!(
    MissingCommaBeforeRelativeClauseBasicRunner,
    "missing_comma_before_relative_clause_basic",
    [
        Capability::Tokenization,
        Capability::SentenceBoundaries,
        Capability::Morphology,
        Capability::Syntax,
    ],
    "Proof-driven comma detector for a local noun antecedent followed by который and a predicate.",
    |rule, ctx| Detector::MissingCommaBeforeRelativeClauseBasic { message } => {
        missing_comma_before_relative_clause_basic_detector(rule, ctx, message)
    }
);

detector_runner!(
    MissingCommaAfterRelativeClauseExpandedRunner,
    "missing_comma_after_relative_clause_expanded",
    [
        Capability::Tokenization,
        Capability::SentenceBoundaries,
        Capability::Morphology,
        Capability::Syntax,
    ],
    "Conservative fallback closing-comma detector for parse-proven Russian relative clauses with reliable simple boundaries.",
    |rule, ctx| Detector::MissingCommaAfterRelativeClauseExpanded { message } => {
        missing_comma_after_relative_clause_expanded_detector(rule, ctx, message)
    }
);

detector_runner!(
    MissingCommaBeforeRelativeClauseExpandedRunner,
    "missing_comma_before_relative_clause_expanded",
    [
        Capability::Tokenization,
        Capability::SentenceBoundaries,
        Capability::Morphology,
        Capability::Syntax,
    ],
    "Conservative fallback opening-comma detector for morphology-proven Russian relative pronouns and bounded predicates.",
    |rule, ctx| Detector::MissingCommaBeforeRelativeClauseExpanded { message } => {
        missing_comma_before_relative_clause_expanded_detector(rule, ctx, message)
    }
);

detector_runner!(
    MissingCommaBeforePostpositiveParticipleBasicRunner,
    "missing_comma_before_postpositive_participle_basic",
    [
        Capability::Tokenization,
        Capability::SentenceBoundaries,
        Capability::Morphology,
        Capability::Syntax,
    ],
    "Proof-driven opening-comma detector for a bounded postpositive full-participle phrase.",
    |rule, ctx| Detector::MissingCommaBeforePostpositiveParticipleBasic { message } => {
        missing_comma_before_postpositive_participle_basic_detector(rule, ctx, message)
    }
);

detector_runner!(
    MissingCommaAfterPostpositiveParticipleBasicRunner,
    "missing_comma_after_postpositive_participle_basic",
    [
        Capability::Tokenization,
        Capability::SentenceBoundaries,
        Capability::Morphology,
        Capability::Syntax,
    ],
    "Proof-driven closing-comma detector for a bounded postpositive full-participle phrase before a compatible main predicate.",
    |rule, ctx| Detector::MissingCommaAfterPostpositiveParticipleBasic { message } => {
        missing_comma_after_postpositive_participle_basic_detector(rule, ctx, message)
    }
);

detector_runner!(
    MissingCommaBeforePostpositiveParticipleExpandedRunner,
    "missing_comma_before_postpositive_participle_expanded",
    [
        Capability::Tokenization,
        Capability::SentenceBoundaries,
        Capability::Morphology,
        Capability::Syntax,
    ],
    "Expanded opening-comma detector for proof-bounded postpositive participle phrases with pre-participle adverbial dependents, coordinated modifiers, or clear nested prepositive participles.",
    |rule, ctx| Detector::MissingCommaBeforePostpositiveParticipleExpanded { message } => {
        missing_comma_before_postpositive_participle_expanded_detector(rule, ctx, message)
    }
);

detector_runner!(
    MissingCommaAfterPostpositiveParticipleExpandedRunner,
    "missing_comma_after_postpositive_participle_expanded",
    [
        Capability::Tokenization,
        Capability::SentenceBoundaries,
        Capability::Morphology,
        Capability::Syntax,
    ],
    "Expanded closing-comma detector for proof-bounded postpositive participle phrases with pre-participle adverbial dependents, coordinated modifiers, or clear nested prepositive participles.",
    |rule, ctx| Detector::MissingCommaAfterPostpositiveParticipleExpanded { message } => {
        missing_comma_after_postpositive_participle_expanded_detector(rule, ctx, message)
    }
);

detector_runner!(
    AdversativeConjunctionCommaBasicRunner,
    "adversative_conjunction_comma_basic",
    [Capability::Tokenization, Capability::SentenceBoundaries, Capability::Morphology],
    "Conservative comma insertion before configured unambiguous adversative conjunctions.",
    |rule, ctx| Detector::AdversativeConjunctionCommaBasic { conjunctions, message } => {
        adversative_conjunction_comma_basic_detector(rule, ctx, conjunctions, message)
    }
);

detector_runner!(
    CompoundSentenceCommaBasicRunner,
    "compound_sentence_comma_basic",
    [
        Capability::Tokenization,
        Capability::SentenceBoundaries,
        Capability::Morphology,
        Capability::Syntax
    ],
    "Conservative comma insertion between explicitly proven coordinated clauses.",
    |rule, ctx| Detector::CompoundSentenceCommaBasic { conjunctions, message } => {
        compound_sentence_comma_basic_detector(rule, ctx, conjunctions, message)
    }
);

detector_runner!(
    CommonElementCompoundCommaRunner,
    "common_element_compound_comma",
    [
        Capability::Tokenization,
        Capability::SentenceBoundaries,
        Capability::Morphology,
        Capability::Syntax
    ],
    "ClauseCoordinationLink-backed removal of a comma when coordinated predications share a proven initial adverbial.",
    |rule, ctx| Detector::CommonElementCompoundComma { conjunctions, message } => {
        common_element_compound_comma_detector(rule, ctx, conjunctions, message)
    }
);

detector_runner!(
    HomogeneousSubordinateCoordinationCommaRunner,
    "homogeneous_subordinate_coordination_comma",
    [
        Capability::Tokenization,
        Capability::SentenceBoundaries,
        Capability::Morphology,
        Capability::Syntax
    ],
    "ClauseDependencyGraph-backed removal of a comma before a single conjunction joining homogeneous subordinate clauses.",
    |rule, ctx| Detector::HomogeneousSubordinateCoordinationComma { message } => {
        homogeneous_subordinate_coordination_comma_detector(rule, ctx, message)
    }
);

detector_runner!(
    ConjunctionJunctionCommaGraphRunner,
    "conjunction_junction_comma_graph",
    [
        Capability::Tokenization,
        Capability::SentenceBoundaries,
        Capability::Morphology,
        Capability::Syntax
    ],
    "ClauseJunction-backed comma insertion between nested subordinators when no tightening correlative follows.",
    |rule, ctx| Detector::ConjunctionJunctionCommaGraph { message } => {
        conjunction_junction_comma_graph_detector(rule, ctx, message)
    }
);

detector_runner!(
    InitialGerundCommaBasicRunner,
    "initial_gerund_comma_basic",
    [Capability::Tokenization, Capability::SentenceBoundaries, Capability::Morphology, Capability::Syntax],
    "Comma after a proven sentence-initial gerund phrase before an imperative instruction predicate.",
    |rule, ctx| Detector::InitialGerundCommaBasic { message } => {
        initial_gerund_comma_basic_detector(rule, ctx, message)
    }
);

detector_runner!(
    GerundClauseCommaExpandedRunner,
    "gerund_clause_comma_expanded",
    [Capability::Tokenization, Capability::SentenceBoundaries, Capability::Morphology, Capability::Syntax],
    "Proof-driven comma insertion for high-confidence postposed and anchored medial gerund constructions.",
    |rule, ctx| Detector::GerundClauseCommaExpanded { message } => {
        gerund_clause_comma_expanded_detector(rule, ctx, message)
    }
);

detector_runner!(
    InitialSubordinateInstructionCommaBasicRunner,
    "initial_subordinate_instruction_comma_basic",
    [Capability::Tokenization, Capability::SentenceBoundaries, Capability::Morphology, Capability::Syntax],
    "Comma after a proven sentence-initial conditional clause before an imperative instruction predicate.",
    |rule, ctx| Detector::InitialSubordinateInstructionCommaBasic { markers, message } => {
        initial_subordinate_instruction_comma_basic_detector(rule, ctx, markers, message)
    }
);

detector_runner!(
    InanimateProperNominalDashBasicRunner,
    "inanimate_proper_nominal_dash_basic",
    [Capability::Tokenization, Capability::SentenceBoundaries, Capability::Morphology, Capability::Syntax],
    "Dash between an inanimate proper-name subject and a common nominative nominal predicate.",
    |rule, ctx| Detector::InanimateProperNominalDashBasic { message } => {
        inanimate_proper_nominal_dash_basic_detector(rule, ctx, message)
    }
);

detector_runner!(
    DirectSpeechColonBasicRunner,
    "direct_speech_colon_basic",
    [Capability::Tokenization, Capability::SentenceBoundaries, Capability::Morphology, Capability::Syntax],
    "Colon before question/exclamation direct speech after a proven subject and speech verb.",
    |rule, ctx| Detector::DirectSpeechColonBasic { speech_verbs, message } => {
        direct_speech_colon_basic_detector(rule, ctx, speech_verbs, message)
    }
);

detector_runner!(
    ResultativeConnectorCommaBasicRunner,
    "resultative_connector_comma_basic",
    [Capability::Tokenization, Capability::SentenceBoundaries, Capability::Morphology, Capability::Syntax],
    "Comma before a resultative connector when predicates are proven on both sides.",
    |rule, ctx| Detector::ResultativeConnectorCommaBasic { connectors, message } => {
        resultative_connector_comma_basic_detector(rule, ctx, connectors, message)
    }
);

detector_runner!(
    ExplanatoryConnectorCommaBasicRunner,
    "explanatory_connector_comma_basic",
    [Capability::Tokenization, Capability::SentenceBoundaries, Capability::Morphology, Capability::Syntax],
    "Comma before a proven explanatory connector phrase between predicative parts.",
    |rule, ctx| Detector::ExplanatoryConnectorCommaBasic { phrases, message } => {
        explanatory_connector_comma_basic_detector(rule, ctx, phrases, message)
    }
);

detector_runner!(
    KakTakICommaBasicRunner,
    "kak_tak_i_comma_basic",
    [Capability::Tokenization, Capability::SentenceBoundaries, Capability::Syntax],
    "Comma between the paired conjunction parts как ... так и.",
    |rule, ctx| Detector::KakTakICommaBasic { message } => {
        kak_tak_i_comma_basic_detector(rule, ctx, message)
    }
);
