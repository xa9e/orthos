/// Convenience check using the small demo lexicon. For production use
/// [`Checker::with_morph_analyzer`] with [`crate::morph::IndexedMorphAnalyzer`].
pub fn check_text(corpus: Corpus, text: &str) -> Result<Vec<Issue>> {
    Checker::new(corpus).check(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corpus::Corpus;
    use std::path::PathBuf;

    fn checker() -> Checker {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let corpus = Corpus::load_dir(root.join("rules")).expect("corpus loads");
        Checker::new(corpus)
    }

    fn proven_quantity_issue(rule_id: &str, replacement: Option<&str>) -> Issue {
        let span = crate::issue::Span::new(0, 6);
        Issue {
            rule_id: crate::corpus::RuleId::new(rule_id).unwrap(),
            severity: Severity::Error,
            message: "quantity conflict".to_owned(),
            span,
            start: crate::issue::Position { line: 1, column: 1 },
            end: crate::issue::Position { line: 1, column: 7 },
            replacement: replacement.map(str::to_owned),
            suggestion: None,
            explanation: None,
            source_refs: Vec::new(),
            excerpt: "два дом".to_owned(),
            proof: Some(
                crate::syntax::DiagnosticProof::new(
                    crate::syntax::DiagnosticProofKind::QuantityConflict,
                    crate::syntax::SyntaxConfidence::Certain,
                )
                .with_conflict(crate::syntax::DiagnosticConflict {
                    kind: "quantity_case_number".to_owned(),
                    expected: vec!["genitive:singular".to_owned()],
                    observed: vec!["nominative:singular".to_owned()],
                    span,
                }),
            ),
        }
    }

    #[test]
    fn consolidation_prefers_unique_fix_for_same_proven_conflict() {
        let mut issues = vec![
            proven_quantity_issue("ru.test.diagnostic_only", None),
            proven_quantity_issue("ru.test.actionable", Some("два дома")),
        ];

        let consolidated = consolidate_equivalent_issues(&mut issues);

        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].rule_id, "ru.test.actionable");
        assert_eq!(issues[0].replacement.as_deref(), Some("два дома"));
        assert_eq!(consolidated.get("ru.test.diagnostic_only"), Some(&1));
    }

    #[test]
    fn specific_corrections_own_their_span_even_when_fallback_has_a_proof() {
        let text = "тест строка текст";
        let target = crate::issue::Span::new("тест ".len(), "тест строка".len());
        let mut fallback = proven_quantity_issue("ru.test.fallback", Some("замена"));
        fallback.span = target;
        fallback.proof = Some(crate::syntax::DiagnosticProof::new(
            crate::syntax::DiagnosticProofKind::LexicalConflict,
            crate::syntax::SyntaxConfidence::Strong,
        ).for_fallback_review(target, text));
        for (start, end, blocked) in [
            (0, target.start, false), (target.end, text.len(), false),
            (0, target.end, true), (target.start + 2, text.len(), true),
            (target.start, target.end, true), (0, text.len(), true),
        ] {
            let mut exact = proven_quantity_issue("ru.test.specific", Some("другая замена"));
            exact.span = crate::issue::Span::new(start, end);
            exact.proof = None;
            let mut issues = vec![fallback.clone(), exact];
            let counts = consolidate_equivalent_issues(&mut issues);
            assert_eq!(issues.iter().any(|i| i.rule_id == "ru.test.fallback"), !blocked);
            assert_eq!(counts.get("ru.test.fallback").copied().unwrap_or(0), usize::from(blocked));
        }
    }

    #[test]
    fn default_profile_skips_heuristic_style_and_advanced_rules() {
        let issues = checker()
            .check("Я знаю что он придёт. Открылась свободная вакансия. красивый машина")
            .unwrap();
        assert!(!issues
            .iter()
            .any(|issue| issue.rule_id == "ru.punctuation.comma_before_subordinator_basic"));
        assert!(!issues
            .iter()
            .any(|issue| issue.rule_id == "ru.style.pleonasm_phrase_seed"));
        assert!(!issues
            .iter()
            .any(|issue| issue.rule_id == "ru.grammar.adj_noun_agreement_demo"));
    }

    #[test]
    fn strict_profile_includes_all_implemented_rules() {
        let mut options = CheckOptions::default();
        options.rule_filter.profile = Profile::Strict;
        let result = checker()
            .check_with_options("Я знаю что он придёт. Открылась свободная вакансия. Новый приказу присвоили номер.", &options)
            .unwrap();
        assert!(result
            .issues()
            .iter()
            .any(|issue| issue.rule_id == "ru.punctuation.comma_before_subordinator_basic"));
        assert!(result
            .issues()
            .iter()
            .any(|issue| issue.rule_id == "ru.style.pleonasm_phrase_seed"));
        assert!(result.issues().iter().any(|issue| {
            issue.rule_id == "ru.grammar.nominal_group_modifier_agreement_basic"
        }));
        assert!(!result
            .issues()
            .iter()
            .any(|issue| issue.rule_id == "ru.grammar.adj_noun_agreement_demo"));
    }

    #[test]
    fn inline_suppression_is_opt_in() {
        let text = "Привет , мир. # orthos-disable-line ru.punctuation.no_space_before_mark";
        assert!(checker()
            .check(text)
            .unwrap()
            .iter()
            .any(|issue| issue.rule_id == "ru.punctuation.no_space_before_mark"));

        let mut options = CheckOptions::default();
        options.suppressions.inline_enabled = true;
        let result = checker().check_with_options(text, &options).unwrap();
        assert!(!result
            .issues()
            .iter()
            .any(|issue| issue.rule_id == "ru.punctuation.no_space_before_mark"));
    }

    #[test]
    fn file_suppression_filters_requested_rule() {
        let mut options = CheckOptions::default();
        options
            .suppressions
            .file_rule_ids
            .insert("ru.punctuation.no_space_before_mark".to_owned());
        let result = checker()
            .check_with_options("Привет , мир !", &options)
            .unwrap();
        assert!(!result
            .issues()
            .iter()
            .any(|issue| issue.rule_id == "ru.punctuation.no_space_before_mark"));
    }

    #[test]
    fn chat_plan_selects_low_noise_rules_before_running_the_checker() {
        let checker = checker();
        let mut options = CheckOptions::default();
        options.rule_filter.profile = Profile::Chat;
        let rules = checker.selected_rules(&options).collect::<Vec<_>>();
        assert!(rules.iter().all(|rule| {
            (rule.is_default_safe() && matches!(rule.domain, Domain::Orthography | Domain::Grammar))
                || (rule.id == "ru.grammar.relative_pronoun_case_role_basic"
                    && rule.domain == Domain::Grammar && rule.status == RuleStatus::Implemented
                    && matches!(rule.detector, crate::corpus::Detector::RelativePronounCaseRoleBasic { .. }))
        }));
        assert!(rules.iter().any(|rule| rule.id == "ru.orthography.ne_common_confusables"));
        for id in [
            "ru.orthography.sentence_initial_capital",
            "ru.punctuation.sentence_terminal",
            "ru.orthography.technical_name_canonical_casing",
            "ru.orthography.cyrillic_single_substitution",
            "ru.grammar.repeated_word",
        ] {
            assert!(!rules.iter().any(|rule| rule.id == id), "{id}");
        }

        // A single long-running checker can alternate between all profiles.
        for profile in [Profile::Default, Profile::Chat, Profile::Strict, Profile::Chat] {
            options.rule_filter.profile = profile;
            let result = checker.check_with_options("как дела", &options).unwrap();
            assert_eq!(result.issues().is_empty(), profile == Profile::Chat);
        }
    }

    #[test]
    fn chat_abstains_on_fragments_names_and_identifiers_but_checks_nearby_words() {
        let checker = checker();
        let mut options = CheckOptions::default();
        options.rule_filter.profile = Profile::Chat;
        for text in [
            "ну да  да))", "ладно договорились", "чем занят", "чисто для примера",
            "я тут", "ты тут", "он сразу спросил", "Он лишь изредка заходил в гости.",
            "еду в Шымкент", "нас пять человек", "Github и Postgresql",
            "слово «незнаю» написано слитно", "#незнаю @незнаю", "НеЗнаю",
            "тест+незнаю@пример.рф", "/tmp/незнаю.cfg", "незнаю.json",
            "незнаю42 42незнаю", "https://example.org/незнаю", "`незнаю`",
            "я не знаю", "он учится", "надо учиться", "девочка пришла",
        ] {
            let result = checker.check_with_options(text, &options).unwrap();
            assert!(result.issues().is_empty(), "{text}: {:?}", result.issues());
        }
        for (text, expected) in [
            ("🐈 @незнаю,незнаю", "🐈 @незнаю,не знаю"),
            ("#незнаю я незнаю", "#незнаю я не знаю"),
            ("посмотри `незнаю` и вобщем", "посмотри `незнаю` и в общем"),
            ("он сказал: «незнаю»", "он сказал: «не знаю»"),
            ("Сабака вошла в подезд", "Собака вошла в подъезд"),
            ("Девочка пришёл", "Девочка пришла"),
            ("они пришёл", "они пришли"),
        ] {
            let result = checker.check_with_options(text, &options).unwrap();
            let fixed = crate::apply_verified_issue_replacements(text, result.checked_issues());
            assert_eq!(fixed.text(), expected, "{text}: {:?}", result.issues());
            assert!(checker.check_with_options(expected, &options).unwrap().issues().is_empty());
        }
    }

    #[test]
    fn chat_filter_keeps_parallel_results_and_explicit_rule_controls_consistent() {
        let checker = checker().with_rule_worker_limit(2);
        let mut options = CheckOptions::default();
        options.rule_filter.profile = Profile::Chat;
        options.collect_timings = true;
        let text = "@незнаю вобщем я незнаю";
        let serial = checker.check_with_options(text, &options).unwrap();
        options.execution_strategy = ExecutionStrategy::DeterministicParallel;
        let parallel = checker.check_with_options(text, &options).unwrap();
        assert_eq!(serial.issues(), parallel.issues());
        assert_eq!(parallel.issues().len(), 2);
        let count: usize = parallel.timings.unwrap().rules.iter().map(|r| r.issue_count).sum();
        assert_eq!(count, 2);

        let id = crate::RuleId::new("ru.orthography.sentence_initial_capital").unwrap();
        options.rule_filter.include_rule_ids.insert(id.clone());
        assert_eq!(checker.check_with_options("текст", &options).unwrap().issues().len(), 1);
        options.rule_filter.exclude_rule_ids.insert(id);
        assert!(checker.check_with_options("текст", &options).unwrap().issues().is_empty());
    }
}
