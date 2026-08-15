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
    InitialGerundCommaBasicRunner,
    "initial_gerund_comma_basic",
    [Capability::Tokenization, Capability::SentenceBoundaries, Capability::Morphology, Capability::Syntax],
    "Comma after a proven sentence-initial gerund phrase before an imperative instruction predicate.",
    |rule, ctx| Detector::InitialGerundCommaBasic { message } => {
        initial_gerund_comma_basic_detector(rule, ctx, message)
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
