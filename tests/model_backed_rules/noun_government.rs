const NOUN_GOVERNMENT_TEST_MORPH: &str = "\
доступ\tдоступ\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
соответствие\tсоответствие\tNOUN\tgender=neut|number=sing|case=nom|animacy=inan\n\
управление\tуправление\tNOUN\tgender=neut|number=sing|case=nom|animacy=inan\n\
причина\tпричина\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
влияние\tвлияние\tNOUN\tgender=neut|number=sing|case=nom|animacy=inan\n\
переход\tпереход\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
обращение\tобращение\tNOUN\tgender=neut|number=sing|case=nom|animacy=inan\n\
зависимость\tзависимость\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
совместимость\tсовместимость\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
серверу\tсервер\tNOUN\tgender=masc|number=sing|case=dat|animacy=inan\n\
сервером\tсервер\tNOUN\tgender=masc|number=sing|case=ins|animacy=inan\n\
сервере\tсервер\tNOUN\tgender=masc|number=sing|case=prep|animacy=inan\n\
стандарту\tстандарт\tNOUN\tgender=masc|number=sing|case=dat|animacy=inan\n\
стандартом\tстандарт\tNOUN\tgender=masc|number=sing|case=ins|animacy=inan\n\
проекта\tпроект\tNOUN\tgender=masc|number=sing|case=gen|animacy=inan\n\
проектом\tпроект\tNOUN\tgender=masc|number=sing|case=ins|animacy=inan\n\
сбоя\tсбой\tNOUN\tgender=masc|number=sing|case=gen|animacy=inan\n\
сбоем\tсбой\tNOUN\tgender=masc|number=sing|case=ins|animacy=inan\n\
производительность\tпроизводительность\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan\n\
производительности\tпроизводительность\tNOUN\tgender=fem|number=sing|case=gen|animacy=inan\n\
версию\tверсия\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan\n\
версии\tверсия\tNOUN\tgender=fem|number=sing|case=prep|animacy=inan\n\
новую\tновый\tADJ\tgender=fem|number=sing|case=acc|adj_form=full\n\
новой\tновый\tADJ\tgender=fem|number=sing|case=prep|adj_form=full\n\
улице\tулица\tNOUN\tgender=fem|number=sing|case=prep|animacy=inan\n\
сервиса\tсервис\tNOUN\tgender=masc|number=sing|case=gen|animacy=inan\n\
времени\tвремя\tNOUN\tgender=neut|number=sing|case=dat|animacy=inan\n\
драйвера\tдрайвер\tNOUN\tgender=masc|number=sing|case=gen|animacy=inan\n\
версией\tверсия\tNOUN\tgender=fem|number=sing|case=ins|animacy=inan\n\
системы\tсистема\tNOUN\tgender=fem|number=sing|case=gen|animacy=inan\n\
схеме\tсхема\tNOUN\tgender=fem|number=sing|case=prep|animacy=inan\n\
схему\tсхема\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan\n";

#[test]
fn noun_government_expanded_detects_seeded_direct_and_prepositional_conflicts() {
    let checker = checker_with_morph(NOUN_GOVERNMENT_TEST_MORPH);
    let text = "Доступ к серверу. Доступ к сервером. Соответствие стандарту. Соответствие стандартом. Управление проектом. Управление проекта. Причина сбоя. Причина сбоем. Влияние на производительность. Влияние на производительности.";
    let issues = checker
        .check_with_options(text, &strict_options())
        .unwrap()
        .into_issues();
    let noun_issues = issues
        .iter()
        .filter(|issue| issue.rule_id == "ru.grammar.noun_government_expanded")
        .collect::<Vec<_>>();
    let excerpts = noun_issues.iter().map(|issue| issue.excerpt.as_str()).collect::<Vec<_>>();
    assert_eq!(noun_issues.len(), 5, "unexpected noun issue excerpts: {excerpts:?}");
    for expected in [
        "Доступ к сервером",
        "Соответствие стандартом",
        "Управление проекта",
        "Причина сбоем",
        "Влияние на производительности",
    ] {
        assert!(noun_issues.iter().any(|issue| issue.excerpt.contains(expected)));
    }
    assert!(
        !issues.iter().any(|issue| {
            issue.rule_id == "ru.grammar.preposition_government_basic"
                && issue.excerpt.contains("Доступ к сервером")
        }),
        "specific noun frame should shadow duplicate generic preposition issue"
    );
}

#[test]
fn noun_government_transition_na_requires_unambiguous_change_target() {
    let checker = checker_with_morph(NOUN_GOVERNMENT_TEST_MORPH);
    let issues = checker
        .check_with_options(
            "Переход на новую версию. Переход на новой версии. Переход на улице закрыт.",
            &strict_options(),
        )
        .unwrap()
        .into_issues();
    let noun_issues = issues
        .iter()
        .filter(|issue| issue.rule_id == "ru.grammar.noun_government_expanded")
        .collect::<Vec<_>>();
    let excerpts = noun_issues.iter().map(|issue| issue.excerpt.as_str()).collect::<Vec<_>>();
    assert_eq!(noun_issues.len(), 1, "unexpected noun issue excerpts: {excerpts:?}");
    assert!(noun_issues[0].excerpt.contains("Переход на новой версии"));
    assert_eq!(noun_issues[0].replacement.as_deref(), Some("Переход на новую версию"));
}

#[test]
fn noun_government_expanded_does_not_guess_unseeded_alternative_frames() {
    let checker = checker_with_morph(NOUN_GOVERNMENT_TEST_MORPH);
    let issues = checker
        .check_with_options(
            "Обращение с сервером. Доступ в сервере. Управление — проект.",
            &strict_options(),
        )
        .unwrap()
        .into_issues();
    assert!(
        issues
            .iter()
            .all(|issue| issue.rule_id != "ru.grammar.noun_government_expanded"),
        "noun detector must stay silent on alternative or boundary-separated frames: {issues:#?}"
    );
}


#[test]
fn noun_government_owner_bridge_enables_only_contextual_preposition_selection() {
    let checker = checker_with_morph(NOUN_GOVERNMENT_TEST_MORPH);
    let issues = checker
        .check_with_options(
            "Зависимость сервиса к времени. Совместимость драйвера к версией. Переход системы на новой схеме. Зависимость между переменными.",
            &strict_options(),
        )
        .unwrap()
        .into_issues();
    let noun_issues = issues
        .iter()
        .filter(|issue| issue.rule_id == "ru.grammar.noun_government_expanded")
        .collect::<Vec<_>>();
    let excerpts = noun_issues
        .iter()
        .map(|issue| issue.excerpt.as_str())
        .collect::<Vec<_>>();
    assert_eq!(noun_issues.len(), 3, "unexpected noun issue excerpts: {excerpts:?}");
    assert!(noun_issues.iter().any(|issue| issue.excerpt.contains("Зависимость сервиса к времени")));
    assert!(noun_issues.iter().any(|issue| issue.excerpt.contains("Совместимость драйвера к версией")));
    let transition = noun_issues
        .iter()
        .find(|issue| issue.excerpt.contains("Переход системы на новой схеме"))
        .expect("owner-bridged transition issue");
    assert_eq!(transition.replacement.as_deref(), Some("Переход системы на новую схему"));
    for issue in noun_issues.iter().filter(|issue| {
        issue.excerpt.contains("Зависимость сервиса") || issue.excerpt.contains("Совместимость драйвера")
    }) {
        assert_eq!(issue.replacement, None, "wrong-preposition diagnostics must not offer a case-only fix");
        let proof = issue.proof.as_ref().expect("government proof");
        assert!(proof.facts().iter().any(|fact| {
            fact.key == "frame_source" && fact.value == "NounPrepositionMismatchSeed"
        }));
    }
    assert!(noun_issues.iter().all(|issue| !issue.excerpt.contains("между переменными")));
}


#[test]
fn noun_government_surface_fallback_is_seed_bounded_when_governor_morphology_is_absent() {
    let morph = "проекта\tпроект\tNOUN\tgender=masc|number=sing|case=gen|animacy=inan\n\
                 проектом\tпроект\tNOUN\tgender=masc|number=sing|case=ins|animacy=inan\n";
    let issues = checker_with_morph(morph)
        .check_with_options("Управление проектом. Управления проекта.", &strict_options())
        .unwrap()
        .into_issues();
    let noun_issues = issues
        .iter()
        .filter(|issue| issue.rule_id == "ru.grammar.noun_government_expanded")
        .collect::<Vec<_>>();
    assert_eq!(noun_issues.len(), 1);
    assert!(noun_issues[0].excerpt.contains("Управления проекта"));
}

#[test]
fn noun_government_sparse_project_morph_bridge_stays_bounded() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let demo_morph = std::fs::read_to_string(root.join("data/lexicon/demo_morph.tsv"))
        .expect("demo morph lexicon loads");
    let checker = checker_with_morph(&demo_morph);

    let dirty = checker
        .check_with_options(
            "Доступ к журнал. Влияние метрики к задержке. Потребность процесса памяти. Переход платформы на старой схеме. Совместимость драйвера к новой версией.",
            &strict_options(),
        )
        .unwrap()
        .into_issues();
    let noun_dirty = dirty
        .iter()
        .filter(|issue| issue.rule_id == "ru.grammar.noun_government_expanded")
        .collect::<Vec<_>>();
    assert_eq!(
        noun_dirty.len(),
        5,
        "sparse-morph bridge missed bounded noun conflicts: {noun_dirty:#?}"
    );

    let clean = checker
        .check_with_options(
            "Доступ к журналу. Влияние метрики на задержку. Потребность процесса в памяти. Переход платформы на старую схему. Совместимость драйвера с новой версией. Права доступа к журналу.",
            &strict_options(),
        )
        .unwrap()
        .into_issues();
    assert!(
        clean
            .iter()
            .all(|issue| issue.rule_id != "ru.grammar.noun_government_expanded"),
        "sparse-morph bridge must stay quiet on clean counterparts: {clean:#?}"
    );
}
