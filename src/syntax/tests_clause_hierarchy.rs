#[cfg(test)]
mod clause_hierarchy_tests {
    use super::*;
    use crate::morph::MorphLexicon;

    #[test]
    fn simple_subordinate_dependency_creates_root_and_depth_one_child() {
        let morph = MorphLexicon::parse_tsv(
            "он\tон\tNPRO\tgender=masc|number=sing|case=nom|person=3\n\
             ушёл\tуйти\tVERB\tgender=masc|number=sing|tense=past|mood=ind|verb_form=finite\n\
             устал\tустать\tVERB\tgender=masc|number=sing|tense=past|mood=ind|verb_form=finite\n",
        );
        let facts = LinguisticFactStore::new("Он ушёл потому что устал.", &morph);
        let hierarchy = facts.clause_dependency_graph().hierarchy();

        assert_eq!(hierarchy.root_nodes().count(), 1);
        let root = hierarchy.root_nodes().next().unwrap();
        assert_eq!(root.predicate.token.text, "ушёл");
        assert_eq!(root.depth, Some(0));
        assert!(root.is_root());
        let child = hierarchy
            .nodes()
            .iter()
            .find(|node| node.predicate.token.text == "устал")
            .expect("subordinate hierarchy node");
        assert_eq!(child.depth, Some(1));
        assert_eq!(child.incoming_links.len(), 1);
        assert!(child.is_actionable());
        assert_eq!(hierarchy.max_depth(), Some(1));
    }

    #[test]
    fn refined_nested_junction_creates_three_level_hierarchy() {
        let morph = MorphLexicon::demo();
        let facts = LinguisticFactStore::new(
            "Он сказал что если будет дождь, то останется.",
            &morph,
        );
        let hierarchy = facts.clause_dependency_graph().hierarchy();

        let depths = hierarchy
            .nodes()
            .iter()
            .map(|node| (node.predicate.token.text, node.depth))
            .collect::<BTreeMap<_, _>>();
        assert_eq!(depths.get("сказал"), Some(&Some(0)));
        assert_eq!(depths.get("останется"), Some(&Some(1)));
        assert_eq!(depths.get("будет"), Some(&Some(2)));
        assert_eq!(hierarchy.max_depth(), Some(2));
        assert_eq!(hierarchy.root_nodes().count(), 1);
        let said = hierarchy
            .nodes()
            .iter()
            .find(|node| node.predicate.token.text == "сказал")
            .unwrap();
        let remains = hierarchy
            .nodes()
            .iter()
            .find(|node| node.predicate.token.text == "останется")
            .unwrap();
        let will_be = hierarchy
            .nodes()
            .iter()
            .find(|node| node.predicate.token.text == "будет")
            .unwrap();
        assert_eq!(hierarchy.parent_node(will_be.id).unwrap().id, remains.id);
        assert!(hierarchy.is_ancestor(said.id, will_be.id));
        assert_eq!(hierarchy.ancestor_ids(will_be.id), vec![remains.id, said.id]);
    }

    #[test]
    fn coordinated_subordinates_are_sibling_nodes_under_one_parent() {
        let morph = MorphLexicon::parse_tsv(
            "я\tя\tNPRO\tnumber=sing|case=nom|person=1\n\
             знаю\tзнать\tVERB\ttran|number=sing|person=1|tense=pres|mood=ind|verb_form=finite\n\
             он\tон\tNPRO\tgender=masc|number=sing|case=nom|person=3\n\
             придёт\tприйти\tVERB\tnumber=sing|person=3|tense=futr|mood=ind|verb_form=finite\n\
             встреча\tвстреча\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             состоится\tсостояться\tVERB\tnumber=sing|person=3|tense=futr|mood=ind|verb_form=finite\n",
        );
        let facts = LinguisticFactStore::new(
            "Я знаю что он придёт и что встреча состоится.",
            &morph,
        );
        let hierarchy = facts.clause_dependency_graph().hierarchy();
        let root = hierarchy.root_nodes().next().expect("root predicate");
        assert_eq!(root.predicate.token.text, "знаю");
        assert_eq!(root.outgoing_links.len(), 2);
        let mut children = Vec::new();
        for predicate in ["придёт", "состоится"] {
            let node = hierarchy
                .nodes()
                .iter()
                .find(|node| node.predicate.token.text == predicate)
                .expect("coordinated dependent node");
            assert_eq!(node.depth, Some(1));
            assert_eq!(node.incoming_links.len(), 1);
            children.push(node.id);
        }
        assert_eq!(
            hierarchy
                .lowest_common_ancestor(children[0], children[1])
                .unwrap()
                .id,
            root.id
        );
        assert_eq!(hierarchy.child_nodes(root.id).count(), 2);
    }

    #[test]
    fn independent_predications_remain_separate_roots() {
        let morph = MorphLexicon::parse_tsv(
            "сервис\tсервис\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             отвечает\tотвечать\tVERB\tintr|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n\
             воркер\tворкер\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
             читает\tчитать\tVERB\ttran|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n",
        );
        let facts = LinguisticFactStore::new("Сервис отвечает и воркер читает.", &morph);
        let hierarchy = facts.clause_dependency_graph().hierarchy();
        let roots = hierarchy
            .root_nodes()
            .map(|node| node.predicate.token.text)
            .collect::<BTreeSet<_>>();

        assert_eq!(roots, BTreeSet::from(["отвечает", "читает"]));
        assert_eq!(hierarchy.max_depth(), Some(0));
    }
}
