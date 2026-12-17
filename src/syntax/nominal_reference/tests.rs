#[cfg(test)]
mod nominal_attachment_tests {
    use super::*;
    use crate::morph::MorphLexicon;

    fn morph() -> MorphLexicon {
        MorphLexicon::parse_tsv(
            "проект\tпроект\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             и\tи\tCONJ\tindecl\n\
             или\tили\tCONJ\tindecl\n\
             система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             которая\tкоторый\tADJF\tgender=fem|number=sing|case=nom|adj_form=full\n\
             которые\tкоторый\tADJF\tnumber=plur|case=nom|adj_form=full\n\
             которых\tкоторый\tADJF\tnumber=plur|case=gen|adj_form=full\n\
             работающие\tработать\tPRTF\tnumber=plur|case=nom|adj_form=full|voice=act\n\
             работающим\tработать\tPRTF\tnumber=plur|case=dat|adj_form=full|voice=act\n\
             работают\tработать\tVERB\tVERB|intr|number=plur|person=3|tense=pres|mood=ind\n",
        )
    }

    fn evidence(text: &str) -> NominalAttachmentEvidence {
        let facts = LinguisticFactStore::new(text, &morph());
        assert!(facts.nominal_references.get().is_none());
        let edge = facts
            .agreement_graph()
            .edges()
            .iter()
            .find(|edge| edge.kind.is_nominal_attachment())
            .expect(text);
        let result = facts.nominal_attachment_evidence(edge);
        assert_eq!(result.decision, facts.nominal_attachment_decision(edge));
        assert!(std::ptr::eq(
            facts.nominal_references(),
            facts.nominal_references()
        ));
        result
    }

    #[test]
    fn lexical_and_group_attachments_do_not_overwrite_one_another() {
        use NominalAttachmentDecision::{Accept, ReportAndRepair};
        use NominalReferenceKind::{Additive, Lexical};
        for (text, decision, source, alternatives) in [
            ("Проект и система, которая работает", Accept, Lexical, 1),
            ("Проект и система, которые работают", Accept, Additive, 1),
            ("Проект и система, работающие вместе", Accept, Additive, 1),
            ("Система, которые работают", ReportAndRepair, Lexical, 0),
        ] {
            let result = evidence(text);
            assert_eq!(
                (result.decision, result.source, result.alternatives),
                (decision, source, alternatives),
                "{text}: {result:?}"
            );
        }
    }

    #[test]
    fn unresolved_number_does_not_manufacture_plural_support() {
        let result = evidence("Проект или система, которые работают");
        assert_eq!(result.decision, NominalAttachmentDecision::Abstain);
        assert_eq!(result.reason, NominalAttachmentReason::AmbiguousGroup);
        assert_eq!(result.source, NominalReferenceKind::Disjunctive);
    }

    #[test]
    fn wrong_participle_case_cannot_authorize_a_change_to_singular() {
        let result = evidence("Проект и система, работающим вместе");
        assert_eq!(result.decision, NominalAttachmentDecision::ReportOnly);
        assert_eq!(result.reason, NominalAttachmentReason::AmbiguousTarget);
        assert_eq!(result.source, NominalReferenceKind::Additive);
    }

    #[test]
    fn group_number_requires_a_live_reading_of_the_same_head() {
        use crate::morph::MorphCompatibility::{Compatible, Incompatible, Unknown};
        for (text, expected) in [
            ("Проект и система, которые работают", Compatible),
            ("Проект или система, которые работают", Unknown),
            ("Система, которые работают", Incompatible),
        ] {
            let facts = LinguisticFactStore::new(text, &morph());
            let edge = facts
                .agreement_graph()
                .edges()
                .iter()
                .find(|edge| edge.kind.is_nominal_attachment())
                .expect(text);
            let index = facts.nominal_references();
            let head = &edge.right;
            assert_eq!(
                index.plural_support(head.token_index, &head.analyses),
                expected
            );
            let mut unrelated = head.analyses.clone();
            unrelated[0].lemma = "омоним".to_owned();
            assert_eq!(
                index.plural_support(head.token_index, &unrelated),
                Incompatible
            );
        }
    }

    #[test]
    fn ledger_distinguishes_raw_conflicts_from_document_verdicts() {
        use DiagnosticLedgerStatus::{EmittedCandidate, Suppressed};
        for (text, status) in [
            ("Проект и система, которые работают", Suppressed),
            ("Проект или система, которые работают", Suppressed),
            ("Проект и система, работающим вместе", EmittedCandidate),
            ("Система, которые работают", EmittedCandidate),
        ] {
            let facts = LinguisticFactStore::new(text, &morph());
            let raw = facts
                .agreement_graph()
                .conflicts()
                .find(|edge| edge.kind.is_nominal_attachment())
                .expect(text);
            let entry = facts
                .diagnostic_ledger()
                .entries_by_kind(DiagnosticLedgerKind::Agreement)
                .find(|entry| entry.span == raw.span)
                .expect(text);
            assert_eq!(entry.status(), status, "{text}: {entry:?}");
            assert_eq!(
                entry
                    .proof
                    .blockers()
                    .contains(&SuppressionReason::Coordination),
                status == Suppressed,
                "{text}"
            );
            // Keep the lexical proof inspectable even when another
            // interpretation vetoes the nearest-noun diagnostic.
            assert!(entry.proof.conflict().is_some());
            if facts.nominal_attachment_decision(raw) == NominalAttachmentDecision::ReportOnly {
                assert!(entry.proof.facts().iter().any(|fact|
                    fact.key == "nominal_attachment" && fact.value == "report_only"));
            }
        }
    }

    #[test]
    fn a_modifier_homonym_is_not_the_head_of_the_detached_phrase() {
        let text = "Первый и второй документ, подготовленным вчера, подписаны.";
        let lexicon = MorphLexicon::parse_tsv(
            "первый\tпервый\tADJF\tgender=masc|number=sing|case=nom|adj_form=full\n\
             и\tи\tCONJ\tindecl\n\
             второй\tвторой\tADJF\tgender=masc|number=sing|case=nom|adj_form=full\n\
             второй\tвтора\tNOUN\tgender=fem|number=sing|case=ins|animacy=inan\n\
             документ\tдокумент\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             подготовленным\tподготовить\tPRTF\tnumber=plur|case=dat|adj_form=full|voice=pass\n\
             подготовленным\tподготовить\tPRTF\tgender=masc|number=sing|case=ins|adj_form=full|voice=pass\n\
             подготовленной\tподготовить\tPRTF\tgender=fem|number=sing|case=ins|adj_form=full|voice=pass\n",
        );
        let facts = LinguisticFactStore::new(text, &lexicon);
        let edge = facts
            .agreement_graph()
            .conflicts_by_kind(AgreementGraphEdgeKind::PostpositiveParticipleHead)
            .next()
            .expect("the wrong case remains reportable");
        assert_eq!(edge.right.token.text, "документ");
        assert_eq!(
            &text[edge.span.start..edge.span.end],
            "документ, подготовленным"
        );
        assert_eq!(
            facts.nominal_attachment_decision(edge),
            NominalAttachmentDecision::ReportOnly
        );
        assert_eq!(
            facts.nominal_attachment_evidence(edge).source,
            NominalReferenceKind::SharedHead
        );
        let head = facts
            .morphosyntax()
            .relations_by_kind(MorphosyntacticRelationKind::PostpositiveParticipleAgreement)
            .next()
            .unwrap();
        assert_eq!(head.dependent, edge.right);
        assert_eq!(head.constraint, edge.constraint);
    }
}
