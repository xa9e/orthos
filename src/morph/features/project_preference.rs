pub fn prefer_project_analyses(analyses: Vec<MorphAnalysis>) -> Vec<MorphAnalysis> {
    if !analyses.iter().any(analysis_is_project_curated) {
        return analyses;
    }

    let external_by_lemma_and_pos = analyses
        .iter()
        .filter(|analysis| !analysis_is_project_curated(analysis))
        .fold(
            std::collections::BTreeMap::<
                (String, PartOfSpeech),
                Vec<BTreeSet<Grammeme>>,
            >::new(),
            |mut grouped, analysis| {
                grouped
                    .entry((analysis.lemma.clone(), analysis.pos))
                    .or_default()
                    .push(analysis.features.grammemes.clone());
                grouped
            },
        );

    analyses
        .into_iter()
        .filter(analysis_is_project_curated)
        .map(|mut analysis| {
            if let Some(external) =
                external_by_lemma_and_pos.get(&(analysis.lemma.clone(), analysis.pos))
            {
                for grammeme in [
                    Grammeme::Transitive,
                    Grammeme::Intransitive,
                    Grammeme::Reflexive,
                    Grammeme::Impersonal,
                ] {
                    if external
                        .iter()
                        .all(|candidate| candidate.contains(&grammeme))
                    {
                        analysis.features.grammemes.insert(grammeme);
                    }
                }
            }
            analysis
        })
        .collect()
}


/// Remove only analyses that are strictly less informative copies of the same
/// dictionary inflection.  The first use is accusative animacy: some imported
/// OpenCorpora paradigms contain both `accs+anim/inan` and a normalized
/// `case=acc` duplicate with no animacy.  The latter must not mask the former.
pub fn prefer_specific_inflection_analyses(
    analyses: Vec<MorphAnalysis>,
) -> Vec<MorphAnalysis> {
    let dominated = analyses
        .iter()
        .map(|candidate| inflection_is_dominated(candidate, &analyses))
        .collect::<Vec<_>>();
    analyses
        .into_iter()
        .zip(dominated)
        .filter_map(|(analysis, dominated)| (!dominated).then_some(analysis))
        .collect()
}

fn inflection_is_dominated(candidate: &MorphAnalysis, analyses: &[MorphAnalysis]) -> bool {
    candidate.features.animacy.is_none()
        && analyses.iter().any(|specific| {
            specific.features.animacy.is_some() && same_inflection_except_animacy(candidate, specific)
        })
}

fn same_inflection_except_animacy(left: &MorphAnalysis, right: &MorphAnalysis) -> bool {
    left.form == right.form
        && left.lemma == right.lemma
        && left.pos == right.pos
        && left.lemma_id == right.lemma_id
        && left.paradigm_id == right.paradigm_id
        && left.source_id == right.source_id
        && left.features.case == right.features.case
        && left.features.number == right.features.number
        && left.features.gender == right.features.gender
        && left.features.aspect == right.features.aspect
        && left.features.tense == right.features.tense
        && left.features.person == right.features.person
        && left.features.adjective_form == right.features.adjective_form
        && left.features.degree == right.features.degree
        && left.features.verb_form == right.features.verb_form
        && left.features.mood == right.features.mood
        && left.features.voice == right.features.voice
        && left.features.grammemes == right.features.grammemes
}
