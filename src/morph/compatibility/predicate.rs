#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum SubjectPredicateRole {
    Subject,
    Predicate,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct SubjectAgreementSignature {
    pub person: Option<Person>,
    pub number: Option<Number>,
    pub gender: Option<Gender>,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct PredicateAgreementSignature {
    pub person: Option<Person>,
    pub number: Option<Number>,
    pub gender: Option<Gender>,
    pub tense: Option<Tense>,
}

pub fn subject_agreement_signature(analysis: &MorphAnalysis) -> SubjectAgreementSignature {
    let person = match analysis.pos {
        PartOfSpeech::Noun => Some(Person::Third),
        PartOfSpeech::Pronoun | PartOfSpeech::Numeral => analysis.features.person,
        _ => None,
    };
    SubjectAgreementSignature {
        person,
        number: analysis.features.number,
        gender: analysis.features.gender,
    }
}

pub fn predicate_agreement_signature(analysis: &MorphAnalysis) -> PredicateAgreementSignature {
    PredicateAgreementSignature {
        person: analysis.features.person,
        number: analysis.features.number,
        gender: analysis.features.gender,
        tense: analysis.features.tense,
    }
}

pub fn subject_predicate_compatibility(
    subject: &MorphAnalysis,
    predicate: &MorphAnalysis,
) -> MorphCompatibility {
    if !matches!(subject.pos, PartOfSpeech::Noun | PartOfSpeech::Pronoun | PartOfSpeech::Numeral)
        || !matches!(
            predicate.pos,
            PartOfSpeech::Verb | PartOfSpeech::Participle | PartOfSpeech::Predicative
        )
    {
        return MorphCompatibility::Unknown;
    }

    let subject = subject_agreement_signature(subject);
    let predicate = predicate_agreement_signature(predicate);
    let mut saw_unknown = false;

    match number_compatibility(subject.number, predicate.number) {
        MorphCompatibility::Incompatible => return MorphCompatibility::Incompatible,
        MorphCompatibility::Unknown => saw_unknown = true,
        MorphCompatibility::Compatible => {}
    }

    if predicate.person.is_some() {
        match optional_value_compatibility(subject.person, predicate.person) {
            MorphCompatibility::Incompatible => return MorphCompatibility::Incompatible,
            MorphCompatibility::Unknown => saw_unknown = true,
            MorphCompatibility::Compatible => {}
        }
    }

    let needs_gender = matches!(predicate.tense, Some(Tense::Past))
        && matches!(predicate.number, Some(Number::Singular));
    if needs_gender {
        match gender_compatibility(subject.number, predicate.number, subject.gender, predicate.gender) {
            MorphCompatibility::Incompatible => return MorphCompatibility::Incompatible,
            MorphCompatibility::Unknown => saw_unknown = true,
            MorphCompatibility::Compatible => {}
        }
    }

    if saw_unknown {
        MorphCompatibility::Unknown
    } else {
        MorphCompatibility::Compatible
    }
}

pub fn subject_allows_semantic_gender_agreement(
    analysis: &MorphAnalysis,
    predicate_gender: Gender,
) -> bool {
    if analysis.pos != PartOfSpeech::Noun
        || analysis.features.number != Some(Number::Singular)
        || analysis.features.animacy != Some(Animacy::Animate)
    {
        return false;
    }

    let common_gender = analysis.features.gender == Some(Gender::Common)
        || analysis.features.normalized_tags.contains("ms_f");
    if common_gender {
        return matches!(predicate_gender, Gender::Masculine | Gender::Feminine);
    }

    predicate_gender == Gender::Feminine
        && analysis.features.gender == Some(Gender::Masculine)
        && semantic_gender_flexible_subject_lemmas().contains(&morph_lookup_key(&analysis.lemma))
}

pub fn subject_allows_feminine_semantic_agreement(analysis: &MorphAnalysis) -> bool {
    subject_allows_semantic_gender_agreement(analysis, Gender::Feminine)
}

fn semantic_gender_flexible_subject_lemmas() -> &'static BTreeSet<String> {
    static LEMMAS: std::sync::OnceLock<BTreeSet<String>> = std::sync::OnceLock::new();
    LEMMAS.get_or_init(|| {
        parse_semantic_gender_flexible_subjects(include_str!(
            "../../../data/grammar/semantic_gender_flexible_subjects.seed.tsv"
        ))
        .expect("built-in semantic-gender subject seed must be valid")
    })
}

fn parse_semantic_gender_flexible_subjects(content: &str) -> Result<BTreeSet<String>, String> {
    let mut lemmas = BTreeSet::new();
    for (line_index, raw_line) in content.lines().enumerate() {
        let line_number = line_index + 1;
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let columns = line.split('\t').collect::<Vec<_>>();
        if columns.len() != 2 {
            return Err(format!(
                "line {line_number}: expected lemma and class separated by one tab"
            ));
        }
        let lemma = morph_lookup_key(columns[0].trim());
        if lemma.is_empty()
            || !lemma
                .chars()
                .all(|character| character.is_alphabetic() || character == '-')
        {
            return Err(format!("line {line_number}: invalid lemma"));
        }
        if columns[1].trim().is_empty() {
            return Err(format!("line {line_number}: empty semantic class"));
        }
        if !lemmas.insert(lemma.clone()) {
            return Err(format!("line {line_number}: duplicate lemma {lemma}"));
        }
    }
    if lemmas.is_empty() {
        return Err("semantic-gender subject seed is empty".to_owned());
    }
    Ok(lemmas)
}
