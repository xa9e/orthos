    #[test]
    fn postcondition_validation_batches_safe_fixes_into_one_checker_run() {
        use std::cell::Cell;

        let text = "x z";
        let baseline = vec![
            issue("ru.test.first", Span::new(0, 1), Some("y")),
            issue("ru.test.second", Span::new(2, 3), Some("q")),
        ];
        let initial = apply_issue_replacements(text, &baseline);
        let calls = Cell::new(0usize);

        let result = retain_postcondition_safe_fixes(text, &baseline, initial, |candidate| {
            calls.set(calls.get() + 1);
            assert_eq!(candidate, "y q");
            Ok(Vec::new())
        })
        .expect("postcondition check succeeds");

        assert_eq!(result.text(), "y q");
        assert_eq!(result.applied().len(), 2);
        assert_eq!(calls.get(), 1);
    }

    #[test]
    fn postcondition_validation_keeps_fix_that_removes_its_issue() {
        let text = "x";
        let baseline = vec![issue("ru.test.rule", Span::new(0, 1), Some("y"))];
        let initial = apply_issue_replacements(text, &baseline);

        let result = retain_postcondition_safe_fixes(text, &baseline, initial, |candidate| {
            assert_eq!(candidate, "y");
            Ok(Vec::new())
        })
        .expect("postcondition check succeeds");

        assert_eq!(result.text(), "y");
        assert_eq!(result.applied().len(), 1);
        assert!(result.skipped().is_empty());
    }

    #[test]
    fn postcondition_validation_rejects_fix_when_original_issue_survives() {
        let text = "x";
        let baseline = vec![issue("ru.test.rule", Span::new(0, 1), Some("y"))];
        let initial = apply_issue_replacements(text, &baseline);

        let result = retain_postcondition_safe_fixes(text, &baseline, initial, |_| {
            Ok(vec![issue("ru.test.rule", Span::new(0, 1), None)])
        })
        .expect("postcondition check succeeds");

        assert_eq!(result.text(), text);
        assert!(result.applied().is_empty());
        assert_eq!(
            result.skipped()[0].reason,
            FixSkipReason::PostconditionFailed
        );
    }

    #[test]
    fn postcondition_validation_rejects_fix_that_creates_another_issue() {
        let text = "x";
        let baseline = vec![issue("ru.test.rule", Span::new(0, 1), Some("y"))];
        let initial = apply_issue_replacements(text, &baseline);

        let result = retain_postcondition_safe_fixes(text, &baseline, initial, |_| {
            Ok(vec![issue("ru.test.new_rule", Span::new(0, 1), None)])
        })
        .expect("postcondition check succeeds");

        assert_eq!(result.text(), text);
        assert!(result.applied().is_empty());
        assert_eq!(
            result.skipped()[0].reason,
            FixSkipReason::PostconditionFailed
        );
    }

    #[test]
    fn postcondition_validation_keeps_safe_prefix_of_cumulative_fixes() {
        let text = "x z";
        let baseline = vec![
            issue("ru.test.first", Span::new(0, 1), Some("y")),
            issue("ru.test.second", Span::new(2, 3), Some("q")),
        ];
        let initial = apply_issue_replacements(text, &baseline);

        let result = retain_postcondition_safe_fixes(text, &baseline, initial, |candidate| {
            if candidate == "y z" {
                Ok(vec![issue("ru.test.second", Span::new(2, 3), Some("q"))])
            } else {
                Ok(vec![issue("ru.test.new_rule", Span::new(0, 1), None)])
            }
        })
        .expect("postcondition check succeeds");

        assert_eq!(result.text(), "y z");
        assert_eq!(result.applied().len(), 1);
        assert_eq!(result.applied()[0].rule_id, "ru.test.first");
        assert_eq!(result.skipped()[0].rule_id, "ru.test.second");
        assert_eq!(
            result.skipped()[0].reason,
            FixSkipReason::PostconditionFailed
        );
    }

    #[test]
    fn applies_one_copy_of_identical_edits() {
        let text = "незнаю";
        let span = Span::new(0, text.len());
        let result = apply_issue_replacements(
            text,
            &[
                issue("ru.test.first", span, Some("не знаю")),
                issue("ru.test.second", span, Some("не знаю")),
            ],
        );

        assert_eq!(result.text(), "не знаю");
        assert_eq!(result.applied().len(), 1);
        assert_eq!(result.skipped()[0].reason, FixSkipReason::Duplicate);
    }

    #[test]
    fn fix_closure_rechecks_each_stage_and_preserves_stage_relative_spans() {
        use crate::{CheckOptions, Checker, Corpus, MorphLexicon, Profile};
        use std::path::PathBuf;

        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let corpus = Corpus::load_dir(root.join("rules")).expect("corpus loads");
        let morph = MorphLexicon::parse_tsv(
            "пришёл\tприйти\tVERB\tgender=masc|number=sing|tense=past|mood=ind\n\
             пришла\tприйти\tVERB\tgender=fem|number=sing|tense=past|mood=ind\n\
             новый\tновый\tADJ\tgender=masc|number=sing|case=nom|adj_form=full|degree=pos\n\
             новая\tновый\tADJ\tgender=fem|number=sing|case=nom|adj_form=full|degree=pos\n\
             студентка\tстудентка\tNOUN\tgender=fem|number=sing|case=nom|animacy=anim\n",
        );
        let checker = Checker::with_morph_lexicon(corpus, morph);
        let mut options = CheckOptions::default();
        options.rule_filter.profile = Profile::Strict;
        let text = "Пришёл новый студентка";
        let checked = checker.check_with_options(text, &options).unwrap();
        let planned = apply_verified_issue_replacements(text, checked.checked_issues());

        let closure = retain_postcondition_safe_fix_closure(
            text,
            &checked,
            planned,
            |candidate| checker.check_with_options(candidate, &options),
        )
        .expect("bounded closure succeeds");

        assert_eq!(closure.text(), "Пришла новая студентка");
        assert_eq!(closure.stage_count(), 2);
        assert_eq!(closure.applied_count(), 2);
        assert_eq!(closure.stages()[0].source_text(), text);
        assert_eq!(
            closure.stages()[0].result_text(),
            "Пришёл новая студентка"
        );
        assert_eq!(
            closure.stages()[1].source_text(),
            "Пришёл новая студентка"
        );
        assert_eq!(
            closure.stages()[1].result_text(),
            "Пришла новая студентка"
        );
        assert!(closure.stages()[0].applied()[0].span.start > 0);
        assert_eq!(closure.stages()[1].applied()[0].span.start, 0);
    }

    #[test]
    fn fix_closure_falls_back_when_opened_issue_has_no_verified_next_fix() {
        use crate::{CheckOptions, Checker, Corpus, MorphLexicon, Profile};
        use std::path::PathBuf;

        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let corpus = Corpus::load_dir(root.join("rules")).expect("corpus loads");
        let morph = MorphLexicon::parse_tsv(
            "пришёл\tприйти\tVERB\tgender=masc|number=sing|tense=past|mood=ind\n\
             новый\tновый\tADJ\tgender=masc|number=sing|case=nom|adj_form=full|degree=pos\n\
             новая\tновый\tADJ\tgender=fem|number=sing|case=nom|adj_form=full|degree=pos\n\
             студентка\tстудентка\tNOUN\tgender=fem|number=sing|case=nom|animacy=anim\n",
        );
        let checker = Checker::with_morph_lexicon(corpus, morph);
        let mut options = CheckOptions::default();
        options.rule_filter.profile = Profile::Strict;
        let text = "Пришёл новый студентка";
        let checked = checker.check_with_options(text, &options).unwrap();
        let planned = apply_verified_issue_replacements(text, checked.checked_issues());

        let closure = retain_postcondition_safe_fix_closure(
            text,
            &checked,
            planned,
            |candidate| checker.check_with_options(candidate, &options),
        )
        .expect("fallback succeeds");

        assert_eq!(closure.text(), text);
        assert_eq!(closure.stage_count(), 0);
        assert_eq!(closure.applied_count(), 0);
        assert!(closure
            .skipped()
            .iter()
            .any(|skip| skip.reason == FixSkipReason::PostconditionFailed));
    }

    #[test]
    fn fix_closure_closes_nested_two_modifier_agreement_in_two_stages() {
        use crate::{CheckOptions, Checker, Corpus, MorphLexicon, Profile};
        use std::path::PathBuf;

        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let corpus = Corpus::load_dir(root.join("rules")).expect("corpus loads");
        let morph = MorphLexicon::parse_tsv(
            "новый\tновый\tADJ\tgender=masc|number=sing|case=nom|adj_form=full|degree=pos\n\
             новая\tновый\tADJ\tgender=fem|number=sing|case=nom|adj_form=full|degree=pos\n\
             важный\tважный\tADJ\tgender=masc|number=sing|case=nom|adj_form=full|degree=pos\n\
             важная\tважный\tADJ\tgender=fem|number=sing|case=nom|adj_form=full|degree=pos\n\
             книга\tкнига\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n",
        );
        let checker = Checker::with_morph_lexicon(corpus, morph);
        let mut options = CheckOptions::default();
        options.rule_filter.profile = Profile::Strict;
        let text = "Новый важный книга";
        let checked = checker.check_with_options(text, &options).unwrap();
        let planned = apply_verified_issue_replacements(text, checked.checked_issues());
        let closure = retain_postcondition_safe_fix_closure(
            text,
            &checked,
            planned,
            |candidate| checker.check_with_options(candidate, &options),
        )
        .expect("nested modifier closure succeeds");

        assert_eq!(closure.text(), "Новая важная книга");
        assert_eq!(closure.stage_count(), 2);
        assert_eq!(closure.applied_count(), 2);
        assert_eq!(closure.stages()[0].source_text(), text);
        assert_eq!(closure.stages()[0].result_text(), "Новая важный книга");
        assert_eq!(closure.stages()[1].source_text(), "Новая важный книга");
        assert_eq!(closure.stages()[1].result_text(), "Новая важная книга");
    }
