detector_runner!(
    PhraseologicalCoordinationCommaRunner,
    "phraseological_coordination_comma",
    [Capability::Tokenization],
    "Inventory-backed detector for commas inside phraseological repeated-conjunction pairs.",
    |rule, ctx| Detector::PhraseologicalCoordinationComma { message } => {
        phraseological_coordination_comma_detector(rule, ctx, message)
    }
);

detector_runner!(
    RepeatedCoordinationCommaRunner,
    "repeated_coordination_comma",
    [Capability::Tokenization, Capability::Morphology, Capability::Syntax],
    "CoordinationSeries-backed comma insertion before repeated conjunctions in proven homogeneous series.",
    |rule, ctx| Detector::RepeatedCoordinationComma { conjunctions, message } => {
        repeated_coordination_comma_detector(rule, ctx, conjunctions, message)
    }
);

detector_runner!(
    CoordinationCommaBasicRunner,
    "coordination_comma_basic",
    [Capability::Tokenization, Capability::Syntax],
    "PunctuationSlot-backed detector for commas between homogeneous modifier candidates.",
    |rule, ctx| Detector::CoordinationCommaBasic { message } => {
        coordination_comma_basic_detector(rule, ctx, message)
    }
);
