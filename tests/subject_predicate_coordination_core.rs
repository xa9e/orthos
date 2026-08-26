use orthos::MorphLexicon;
use orthos::syntax::{
    AgreementGraphEdgeKind, ClauseCoordinationKind, ClauseCoreSource, ClausePredicateKind,
    ClauseSubjectPosition, CoordinationGroupKind, LinguisticFactStore, MorphosyntacticConstraint,
};

fn lexicon() -> MorphLexicon {
    MorphLexicon::parse_tsv(
        "маша\tмаша\tNOUN\tgender=fem|number=sing|case=nom|animacy=anim\n\
         петя\tпетя\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
         он\tон\tNPRO\tgender=masc|number=sing|case=nom|person=3\n\
         она\tона\tNPRO\tgender=fem|number=sing|case=nom|person=3\n\
         я\tя\tNPRO\tnumber=sing|case=nom|person=1\n\
         ты\tты\tNPRO\tnumber=sing|case=nom|person=2\n\
         и\tи\tCONJ\tindecl\n\
         или\tили\tCONJ\tindecl\n\
         пришла\tприйти\tVERB\tgender=fem|number=sing|tense=past|mood=ind|verb_form=finite|aspect=perf\n\
         пришёл\tприйти\tVERB\tgender=masc|number=sing|tense=past|mood=ind|verb_form=finite|aspect=perf\n\
         пришли\tприйти\tVERB\tnumber=plur|tense=past|mood=ind|verb_form=finite|aspect=perf\n\
         читает\tчитать\tVERB\ttran|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n\
         читают\tчитать\tVERB\ttran|number=plur|person=3|tense=pres|mood=ind|verb_form=finite\n\
         идёт\tидти\tVERB\tintr|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n",
    )
}

#[test]
fn additive_coordinated_subject_projects_clause_core_with_group_provenance() {
    let morph = lexicon();
    let text = "Маша и Петя пришли.";
    let facts = LinguisticFactStore::new(text, &morph);
    let group = facts
        .coordination_groups()
        .iter()
        .find(|group| group.kind == CoordinationGroupKind::NominalSubject)
        .expect("nominal subject coordination");
    let core = facts
        .clause_cores()
        .iter()
        .find(|core| core.source == ClauseCoreSource::CoordinatedSubjectPredicateAgreement)
        .expect("coordinated subject clause core");

    assert_eq!(core.subject.token.text, "Маша");
    assert_eq!(core.subject_span, group.span);
    assert_eq!(core.coordination_group_id, Some(group.id));
    assert_eq!(core.predicate.token.text, "пришли");
    assert_eq!(core.subject_position, ClauseSubjectPosition::Preposed);
    assert_eq!(core.predicate_kind, ClausePredicateKind::FiniteVerb);
    assert!(core.is_actionable());

    let edge = facts
        .agreement_graph()
        .edges()
        .iter()
        .find(|edge| edge.kind == AgreementGraphEdgeKind::CoordinatedSubjectPredicate)
        .expect("shared coordinated agreement proof");
    assert!(!edge.is_conflict());
    assert_eq!(edge.span, core.span);
}

#[test]
fn coordinated_agreement_conflict_keeps_structural_clause_core() {
    let morph = lexicon();
    let facts = LinguisticFactStore::new("Маша и Петя пришёл.", &morph);
    let core = facts
        .clause_cores()
        .iter()
        .find(|core| core.source == ClauseCoreSource::CoordinatedSubjectPredicateAgreement)
        .expect("agreement error must not erase clause structure");
    let edge = facts
        .agreement_graph()
        .edges()
        .iter()
        .find(|edge| edge.kind == AgreementGraphEdgeKind::CoordinatedSubjectPredicate)
        .expect("coordinated agreement edge");

    assert!(core.is_actionable());
    assert_eq!(core.predicate.token.text, "пришёл");
    assert!(edge.is_conflict());
    let MorphosyntacticConstraint::Agreement(check) = &edge.constraint else {
        panic!("agreement proof");
    };
    assert_eq!(check.conflicts.len(), 1);
    assert_eq!(check.conflicts[0].left, "Plural");
    assert_eq!(check.conflicts[0].right, "Singular");
}

#[test]
fn third_person_pronoun_coordination_can_project_clause_core() {
    let morph = lexicon();
    let facts = LinguisticFactStore::new("Он и она пришли.", &morph);
    let core = facts
        .clause_cores()
        .iter()
        .find(|core| core.source == ClauseCoreSource::CoordinatedSubjectPredicateAgreement)
        .expect("third-person coordinated pronoun subject");

    assert_eq!(core.subject.token.text, "Он");
    assert_eq!(core.predicate.token.text, "пришли");
    assert!(core.is_actionable());
}

#[test]
fn disjunctive_and_person_ambiguous_coordination_stay_suppressed() {
    let morph = lexicon();
    for text in ["Маша или Петя пришёл.", "Я и ты идёт."] {
        let facts = LinguisticFactStore::new(text, &morph);
        assert!(
            facts.clause_cores().iter().all(|core| {
                core.source != ClauseCoreSource::CoordinatedSubjectPredicateAgreement
            }),
            "ambiguous coordination must not become a clause core: {text}"
        );
        assert!(
            facts
                .agreement_graph()
                .edges()
                .iter()
                .all(|edge| { edge.kind != AgreementGraphEdgeKind::CoordinatedSubjectPredicate }),
            "ambiguous coordination must not produce agreement proof: {text}"
        );
    }
}

#[test]
fn shared_genitive_ambiguity_does_not_become_coordinated_subject_proof() {
    let morph = MorphLexicon::parse_tsv(
        "мамы\tмама\tNOUN\tgender=fem|number=plur|case=nom|animacy=anim\n\
         мамы\tмама\tNOUN\tgender=fem|number=sing|case=gen|animacy=anim\n\
         папы\tпапа\tNOUN\tgender=masc|number=plur|case=nom|animacy=anim\n\
         папы\tпапа\tNOUN\tgender=masc|number=sing|case=gen|animacy=anim\n\
         и\tи\tCONJ\tindecl\n\
         пришли\tприйти\tVERB\tnumber=plur|tense=past|mood=ind|verb_form=finite|aspect=perf\n",
    );
    let facts = LinguisticFactStore::new("Мамы и папы пришли.", &morph);
    let group = facts
        .coordination_groups()
        .iter()
        .find(|group| group.kind == CoordinationGroupKind::NominalSubject)
        .expect("surface coordination remains inspectable");

    assert!(group.shared_cases.contains(&orthos::Case::Nominative));
    assert!(group.shared_cases.contains(&orthos::Case::Genitive));
    assert!(
        facts
            .clause_cores()
            .iter()
            .all(|core| { core.source != ClauseCoreSource::CoordinatedSubjectPredicateAgreement })
    );
    assert!(
        facts
            .agreement_graph()
            .edges()
            .iter()
            .all(|edge| { edge.kind != AgreementGraphEdgeKind::CoordinatedSubjectPredicate })
    );
}

#[test]
fn competing_postposed_clause_subject_suppresses_coordination_reanalysis() {
    let morph = lexicon();
    let facts = LinguisticFactStore::new("Пришла Маша и Петя пришёл.", &morph);

    assert!(facts.clause_cores().iter().any(|core| {
        core.source == ClauseCoreSource::SubjectPredicateAgreement
            && core.subject.token.text == "Маша"
            && core.predicate.token.text == "Пришла"
            && core.subject_position == ClauseSubjectPosition::Postposed
    }));
    assert!(
        facts
            .clause_cores()
            .iter()
            .all(|core| { core.source != ClauseCoreSource::CoordinatedSubjectPredicateAgreement })
    );
    assert!(
        facts
            .agreement_graph()
            .edges()
            .iter()
            .all(|edge| { edge.kind != AgreementGraphEdgeKind::CoordinatedSubjectPredicate })
    );
}

#[test]
fn coordinated_core_does_not_degrade_to_first_member_as_shared_subject() {
    let morph = lexicon();
    let facts = LinguisticFactStore::new("Маша и Петя пришли и читает.", &morph);
    let link = facts
        .clause_coordination_links()
        .iter()
        .find(|link| {
            link.left_predicate.token.text == "пришли"
                && link.right_predicate.token.text == "читает"
        })
        .expect("predicate coordination link");

    assert_eq!(link.kind, ClauseCoordinationKind::Unresolved);
    assert!(link.shared_subject.is_none());
}

#[test]
fn sentence_boundary_prevents_coordinated_subject_predicate_projection() {
    let morph = lexicon();
    let facts = LinguisticFactStore::new("Маша и Петя. Пришли.", &morph);

    assert!(
        facts
            .clause_cores()
            .iter()
            .all(|core| { core.source != ClauseCoreSource::CoordinatedSubjectPredicateAgreement })
    );
    assert!(
        facts
            .agreement_graph()
            .edges()
            .iter()
            .all(|edge| { edge.kind != AgreementGraphEdgeKind::CoordinatedSubjectPredicate })
    );
}

#[test]
fn additive_subject_coordination_accepts_resolved_modified_later_member() {
    let morph = MorphLexicon::parse_tsv(
        "модуль\tмодуль\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
         резервный\tрезервный\tADJF\tgender=masc|number=sing|case=nom\n\
         сервис\tсервис\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
         и\tи\tCONJ\tindecl\n\
         работает\tработать\tVERB\tnumber=sing|person=3|tense=pres|mood=ind|verb_form=finite|aspect=impf\n",
    );
    let facts = LinguisticFactStore::new("Модуль и резервный сервис работает.", &morph);
    let group = facts
        .coordination_groups()
        .iter()
        .find(|group| group.kind == CoordinationGroupKind::NominalSubject)
        .expect("modifier-aware nominal subject coordination");
    let edge = facts
        .agreement_graph()
        .conflicts_by_kind(AgreementGraphEdgeKind::CoordinatedSubjectPredicate)
        .next()
        .expect("modifier-aware coordinated subject conflict");

    assert_eq!(group.members.len(), 2);
    assert_eq!(group.members[0].token.text, "Модуль");
    assert_eq!(group.members[1].token.text, "сервис");
    assert_eq!(group.agreement_number, Some(orthos::morph::Number::Plural));
    assert_eq!(edge.right.token.text, "работает");
}
