fn expand_russian_adjective_case_syncretism(
    analyses: Vec<MorphAnalysis>,
) -> Vec<MorphAnalysis> {
    let mut out = analyses.clone();
    for analysis in analyses {
        if !matches!(analysis.pos, PartOfSpeech::Adjective | PartOfSpeech::Participle)
            || analysis.features.adjective_form != Some(AdjectiveForm::Full)
        {
            continue;
        }

        let case = analysis.features.case;
        match (analysis.features.number, analysis.features.gender, case) {
            (Some(Number::Singular), Some(Gender::Masculine), Some(Case::Nominative | Case::Genitive)) => {
                push_case_variant(&mut out, &analysis, Case::Accusative);
            }
            (Some(Number::Singular), Some(Gender::Neuter), Some(Case::Nominative)) => {
                push_case_variant(&mut out, &analysis, Case::Accusative);
            }
            (Some(Number::Plural), _, Some(Case::Nominative | Case::Genitive)) => {
                push_case_variant(&mut out, &analysis, Case::Accusative);
            }
            _ => {}
        }

        if analysis.features.number == Some(Number::Plural)
            && case == Some(Case::Genitive)
        {
            push_case_variant(&mut out, &analysis, Case::Prepositional);
        }
        if analysis.features.number == Some(Number::Singular)
            && analysis.features.gender == Some(Gender::Feminine)
            && case == Some(Case::Genitive)
        {
            for target in [Case::Dative, Case::Instrumental, Case::Prepositional] {
                push_case_variant(&mut out, &analysis, target);
            }
        }
        if analysis.features.number == Some(Number::Singular)
            && matches!(case, Some(Case::Genitive | Case::Dative | Case::Instrumental | Case::Prepositional))
        {
            match analysis.features.gender {
                Some(Gender::Masculine) => {
                    push_gender_variant(&mut out, &analysis, Gender::Neuter);
                }
                Some(Gender::Neuter) => {
                    push_gender_variant(&mut out, &analysis, Gender::Masculine);
                }
                _ => {}
            }
        }
    }
    out
}

fn push_case_variant(out: &mut Vec<MorphAnalysis>, analysis: &MorphAnalysis, case: Case) {
    let mut variant = analysis.clone();
    replace_analysis_case(&mut variant, case);
    if !out.contains(&variant) {
        out.push(variant);
    }
}

fn push_gender_variant(out: &mut Vec<MorphAnalysis>, analysis: &MorphAnalysis, gender: Gender) {
    let mut variant = analysis.clone();
    replace_analysis_gender(&mut variant, gender);
    if !out.contains(&variant) {
        out.push(variant);
    }
}

fn replace_analysis_case(analysis: &mut MorphAnalysis, case: Case) {
    analysis.features.case = Some(case);
    analysis.features.raw_tags.retain(|tag| !tag_encodes_case(tag));
    analysis.features.normalized_tags.retain(|tag| !tag_encodes_case(tag));
    let canonical = format!("case={}", case_tag(case));
    analysis.features.raw_tags.insert(canonical.clone());
    analysis.features.normalized_tags.insert(canonical);
}

fn replace_analysis_gender(analysis: &mut MorphAnalysis, gender: Gender) {
    analysis.features.gender = Some(gender);
    analysis.features.raw_tags.retain(|tag| !tag_encodes_gender(tag));
    analysis.features.normalized_tags.retain(|tag| !tag_encodes_gender(tag));
    let canonical = format!("gender={}", gender_tag(gender));
    analysis.features.raw_tags.insert(canonical.clone());
    analysis.features.normalized_tags.insert(canonical);
}

fn tag_encodes_case(tag: &str) -> bool {
    if let Some((key, value)) = tag.split_once('=') {
        return key.eq_ignore_ascii_case("case") && Case::parse(value).is_some();
    }
    Case::parse(tag).is_some()
}

fn tag_encodes_gender(tag: &str) -> bool {
    if let Some((key, value)) = tag.split_once('=') {
        return key.eq_ignore_ascii_case("gender") && Gender::parse(value).is_some();
    }
    Gender::parse(tag).is_some()
}

fn case_tag(case: Case) -> &'static str {
    match case {
        Case::Nominative => "nom",
        Case::Genitive => "gen",
        Case::Dative => "dat",
        Case::Accusative => "acc",
        Case::Instrumental => "ins",
        Case::Prepositional => "prep",
        Case::Locative => "loc",
        Case::Partitive => "part",
        Case::Vocative => "voc",
    }
}

fn gender_tag(gender: Gender) -> &'static str {
    match gender {
        Gender::Masculine => "masc",
        Gender::Feminine => "fem",
        Gender::Neuter => "neut",
        Gender::Common => "common",
    }
}
