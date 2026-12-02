#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum NumeralGovernmentClass {
    One,
    Paucal,
    Many,
    Collective,
    Ordinal,
    Unknown,
}

pub fn numeral_government_class(numeral: &MorphAnalysis) -> NumeralGovernmentClass {
    // OpenCorpora's Anum tag describes an adjectival numeral, not
    // necessarily an ordinal. A contextually projected cardinal one
    // must retain its singular/agreeing quantity semantics.
    if numeral.pos == PartOfSpeech::Numeral && lower_ru(&numeral.lemma) == "один" {
        return NumeralGovernmentClass::One;
    }
    if numeral.has_grammeme(Grammeme::Ordinal) || has_normalized_tag(&numeral.features, "num_class=ordinal") {
        return NumeralGovernmentClass::Ordinal;
    }
    if numeral.has_grammeme(Grammeme::Collective) || has_normalized_tag(&numeral.features, "num_class=collective") {
        return NumeralGovernmentClass::Collective;
    }
    if has_normalized_tag(&numeral.features, "num_class=one") {
        return NumeralGovernmentClass::One;
    }
    if has_normalized_tag(&numeral.features, "num_class=paucal") {
        return NumeralGovernmentClass::Paucal;
    }
    if has_normalized_tag(&numeral.features, "num_class=many") {
        return NumeralGovernmentClass::Many;
    }

    match lower_ru(&numeral.lemma).as_str() {
        "один" | "одна" | "одно" => NumeralGovernmentClass::One,
        "два" | "две" | "три" | "четыре" => NumeralGovernmentClass::Paucal,
        "пять" | "шесть" | "семь" | "восемь" | "девять" | "десять" | "одиннадцать"
        | "двенадцать" | "тринадцать" | "четырнадцать" | "пятнадцать" | "шестнадцать"
        | "семнадцать" | "восемнадцать" | "девятнадцать" | "двадцать"
        | "тридцать" | "сорок" | "пятьдесят" | "шестьдесят" | "семьдесят"
        | "восемьдесят" | "девяносто" | "сто" | "двести" | "триста" | "четыреста"
        | "пятьсот" | "шестьсот" | "семьсот" | "восемьсот" | "девятьсот" => {
            NumeralGovernmentClass::Many
        }
        _ => NumeralGovernmentClass::Unknown,
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NumeralGovernmentExpectation {
    pub case: Case,
    pub number: Number,
}

pub fn numeral_government_expectation(
    numeral: &MorphAnalysis,
) -> Option<NumeralGovernmentExpectation> {
    if numeral.pos != PartOfSpeech::Numeral {
        return None;
    }
    let class = numeral_government_class(numeral);
    match class {
        NumeralGovernmentClass::One | NumeralGovernmentClass::Ordinal => {
            Some(NumeralGovernmentExpectation {
                case: numeral.features.case?,
                number: numeral.features.number?,
            })
        }
        NumeralGovernmentClass::Paucal
        | NumeralGovernmentClass::Many
        | NumeralGovernmentClass::Collective => {
            let numeral_case = numeral.features.case?;
            let (case, number) = match (class, numeral_case) {
                (NumeralGovernmentClass::Paucal, Case::Nominative) => {
                    (Case::Genitive, Number::Singular)
                }
                (NumeralGovernmentClass::Paucal, Case::Accusative) => {
                    match numeral.features.animacy {
                        Some(Animacy::Animate) => (Case::Genitive, Number::Plural),
                        Some(Animacy::Inanimate) => (Case::Genitive, Number::Singular),
                        None => return None,
                    }
                }
                (NumeralGovernmentClass::Paucal, Case::Genitive) => {
                    (Case::Genitive, Number::Plural)
                }
                (
                    NumeralGovernmentClass::Many | NumeralGovernmentClass::Collective,
                    Case::Nominative | Case::Accusative | Case::Genitive,
                ) => (Case::Genitive, Number::Plural),
                (
                    NumeralGovernmentClass::Paucal
                    | NumeralGovernmentClass::Many
                    | NumeralGovernmentClass::Collective,
                    Case::Dative | Case::Instrumental | Case::Prepositional,
                ) => (numeral_case, Number::Plural),
                (
                    NumeralGovernmentClass::Paucal
                    | NumeralGovernmentClass::Many
                    | NumeralGovernmentClass::Collective,
                    Case::Partitive | Case::Locative | Case::Vocative,
                ) => return None,
                _ => unreachable!(),
            };
            Some(NumeralGovernmentExpectation { case, number })
        }
        NumeralGovernmentClass::Unknown => None,
    }
}

pub fn numeral_government_compatibility(
    numeral: &MorphAnalysis,
    noun: &MorphAnalysis,
) -> MorphCompatibility {
    if numeral.pos != PartOfSpeech::Numeral || noun.pos != PartOfSpeech::Noun {
        return MorphCompatibility::Unknown;
    }

    match numeral_government_class(numeral) {
        NumeralGovernmentClass::Unknown => MorphCompatibility::Unknown,
        NumeralGovernmentClass::Ordinal | NumeralGovernmentClass::One => {
            agreement_compatibility(numeral.agreement_signature(), noun.agreement_signature())
        }
        NumeralGovernmentClass::Paucal
        | NumeralGovernmentClass::Many
        | NumeralGovernmentClass::Collective => {
            let Some(expectation) = numeral_government_expectation(numeral) else {
                return MorphCompatibility::Unknown;
            };
            expected_case_number_compatibility(
                noun.features.case,
                noun.features.number,
                expectation.case,
                expectation.number,
            )
        }
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum NumeralNounCompatibility {
    Compatible,
    Incompatible,
    Unknown,
    Unsupported,
}

pub fn numeral_noun_compatibility(
    numeral: &MorphAnalysis,
    noun: &MorphAnalysis,
) -> NumeralNounCompatibility {
    if numeral.pos != PartOfSpeech::Numeral || noun.pos != PartOfSpeech::Noun {
        return NumeralNounCompatibility::Unsupported;
    }

    match numeral_government_compatibility(numeral, noun) {
        MorphCompatibility::Compatible => NumeralNounCompatibility::Compatible,
        MorphCompatibility::Incompatible => NumeralNounCompatibility::Incompatible,
        MorphCompatibility::Unknown => NumeralNounCompatibility::Unknown,
    }
}

pub fn animacy_aware_accusative_compatibility(analysis: &MorphAnalysis) -> MorphCompatibility {
    match analysis.features.case {
        Some(Case::Accusative) => MorphCompatibility::Compatible,
        Some(Case::Genitive) => match (analysis.features.animacy, analysis.features.number, analysis.features.gender) {
            (Some(Animacy::Animate), Some(Number::Plural), _) => MorphCompatibility::Compatible,
            (Some(Animacy::Animate), Some(Number::Singular), Some(Gender::Masculine)) => {
                MorphCompatibility::Compatible
            }
            (Some(Animacy::Inanimate), _, _) => MorphCompatibility::Incompatible,
            (Some(Animacy::Animate), Some(Number::Singular), Some(_)) => MorphCompatibility::Unknown,
            _ => MorphCompatibility::Unknown,
        },
        Some(Case::Nominative) => match analysis.features.animacy {
            Some(Animacy::Inanimate) => MorphCompatibility::Compatible,
            Some(Animacy::Animate) => MorphCompatibility::Incompatible,
            None => MorphCompatibility::Unknown,
        },
        Some(_) => MorphCompatibility::Incompatible,
        None => MorphCompatibility::Unknown,
    }
}
