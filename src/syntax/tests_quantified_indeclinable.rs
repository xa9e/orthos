#[test]
fn quantified_indeclinable_relation_encodes_semantic_group_number() {
    let morph = crate::morph::MorphLexicon::demo();
    let document = MorphosyntaxDocument::new("Два ревью готово.", &morph);
    let relations = document
        .relations()
        .iter()
        .filter(|relation| {
            relation.kind == MorphosyntacticRelationKind::QuantifiedSubjectPredicateAgreement
        })
        .collect::<Vec<_>>();
    assert_eq!(relations.len(), 1, "relations: {:?}", document.relations());
    assert!(relations[0].is_confident_rejection(), "relation: {:?}", relations[0]);
    assert!(relations[0].governor.analyses.iter().all(|analysis| {
        analysis.features.number == Some(crate::morph::Number::Plural)
            && analysis.features.case == Some(crate::morph::Case::Nominative)
    }));
}

#[test]
fn quantified_indeclinable_relation_becomes_agreement_graph_conflict() {
    let morph = crate::morph::MorphLexicon::demo();
    let document = MorphosyntaxDocument::new("Два ревью готово.", &morph);
    let graph = AgreementGraph::from_morphosyntax(&document);
    let conflicts = graph
        .conflicts_by_kind(AgreementGraphEdgeKind::QuantifiedSubjectPredicate)
        .collect::<Vec<_>>();
    assert_eq!(conflicts.len(), 1, "edges: {:?}", graph.edges());
    assert!(conflicts[0].constraint.is_confident_rejection());
}

#[test]
fn quantified_indeclinable_fact_store_keeps_specialized_conflict() {
    let morph = crate::morph::MorphLexicon::demo();
    let facts = LinguisticFactStore::new("Два ревью готово.", &morph);
    let conflicts = facts
        .agreement_graph()
        .conflicts_by_kind(AgreementGraphEdgeKind::QuantifiedSubjectPredicate)
        .collect::<Vec<_>>();
    assert_eq!(conflicts.len(), 1, "edges: {:?}", facts.agreement_graph().edges());
    assert!(conflicts[0].constraint.is_confident_rejection());
}
