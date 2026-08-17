use super::{checker, strict_options};

#[test]
fn detects_basic_numeral_noun_agreement() {
    let issues = checker()
        .check_with_options(
            "Два дом стояли рядом. Пять домов снесли.",
            &strict_options(),
        )
        .unwrap()
        .into_issues();
    let issue = issues
        .iter()
        .find(|i| i.rule_id == "ru.grammar.numeral_noun_agreement")
        .expect("numeral-noun agreement issue");
    assert_eq!(issue.replacement.as_deref(), Some("Два дома"));
}

#[test]
fn detects_hyphenated_preposition_and_koe_seed_rules() {
    let issues = checker()
        .check_with_options("Из за дождя кое кто опоздал.", &strict_options())
        .unwrap()
        .into_issues();
    assert!(
        issues
            .iter()
            .any(|i| i.rule_id == "ru.orthography.compound_preposition_hyphen_seed")
    );
    assert!(
        issues
            .iter()
            .any(|i| i.rule_id == "ru.orthography.koe_indefinite_hyphen_seed")
    );
}

#[test]
fn detects_model_backed_clitic_and_negation_rules() {
    let issues = checker()
        .check_with_options(
            "Я то понял. Ну ка проверь. Он нехочет спорить.",
            &strict_options(),
        )
        .unwrap()
        .into_issues();
    assert!(
        issues
            .iter()
            .any(|i| i.rule_id == "ru.orthography.emphatic_to_particle_hyphen_seed")
    );
    assert!(
        issues
            .iter()
            .any(|i| i.rule_id == "ru.orthography.ka_particle_hyphen_seed")
    );
    assert!(
        issues
            .iter()
            .any(|i| i.rule_id == "ru.orthography.ne_with_common_verbs")
    );
}

#[test]
fn detects_short_nominal_group_government_and_quantity() {
    let issues = checker()
        .check_with_options(
            "Согласно новому приказа, встреча перенесена. Два новых дом стояли рядом.",
            &strict_options(),
        )
        .unwrap()
        .into_issues();
    assert!(
        issues
            .iter()
            .any(|i| i.rule_id == "ru.grammar.preposition_nominal_group_government_basic")
    );
    let quantity = issues
        .iter()
        .find(|i| i.rule_id == "ru.grammar.numeral_nominal_group_agreement_basic")
        .expect("numeral nominal group agreement issue");
    assert_eq!(quantity.replacement.as_deref(), Some("Два новых дома"));
    assert!(
        !issues
            .iter()
            .any(|i| i.rule_id == "ru.grammar.adj_noun_agreement_demo"),
        "quantity error should not be duplicated by adjacent demo agreement"
    );
}

#[test]
fn detects_adjacent_modifier_agreement_in_nominal_group() {
    let issues = checker()
        .check_with_options("Новый приказу присвоили номер.", &strict_options())
        .unwrap()
        .into_issues();
    let issue = issues
        .iter()
        .find(|issue| issue.rule_id == "ru.grammar.nominal_group_modifier_agreement_basic")
        .expect("nominal group modifier agreement issue");

    assert_eq!(issue.replacement.as_deref(), Some("Новому приказу"));
}

#[test]
fn detects_compound_numeral_nominal_group_agreement() {
    let issues = checker()
        .check_with_options(
            "Двадцать два новых дом стояли рядом. Двадцать пять домов снесли.",
            &strict_options(),
        )
        .unwrap()
        .into_issues();
    let issue = issues
        .iter()
        .find(|i| i.rule_id == "ru.grammar.compound_numeral_nominal_group_agreement_basic")
        .expect("compound numeral nominal group agreement issue");
    assert_eq!(
        issue.replacement.as_deref(),
        Some("Двадцать два новых дома")
    );
}

#[test]
fn detects_typed_compound_numeral_component_agreement() {
    let issues = checker()
        .check_with_options(
            "Сто двадцать два новых дом стояли рядом. Сто двадцать пять домов снесли.",
            &strict_options(),
        )
        .unwrap()
        .into_issues();
    let issue = issues
        .iter()
        .find(|i| i.rule_id == "ru.grammar.typed_compound_numeral_nominal_group_agreement_basic")
        .expect("typed compound numeral nominal group agreement issue");
    assert_eq!(
        issue.replacement.as_deref(),
        Some("Сто двадцать два новых дома")
    );
}

#[test]
fn demonstrative_pronominal_boundary_does_not_extend_preposition_government() {
    let checker = checker();
    let options = strict_options();

    let discourse = checker
        .check_with_options(
            "Технический текст, при этом каждое срабатывание остаётся детерминированным.",
            &options,
        )
        .unwrap()
        .into_issues();
    assert!(
        discourse
            .iter()
            .all(|issue| issue.rule_id != "ru.grammar.preposition_nominal_group_government_basic"),
        "the standalone 'при этом' phrase must not govern the following nominal group: {discourse:?}"
    );

    let invalid = checker
        .check_with_options("При этот дом был сад.", &options)
        .unwrap()
        .into_issues();
    assert!(
        invalid
            .iter()
            .any(|issue| issue.rule_id == "ru.grammar.preposition_nominal_group_government_basic"),
        "tagging demonstratives as pronominal must not hide real preposition government errors"
    );
}
