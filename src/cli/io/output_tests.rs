#[cfg(test)]
mod cli_output_tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn atomic_text_write_replaces_content_and_preserves_permissions() {
        use std::os::unix::fs::PermissionsExt;

        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock after unix epoch")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "orthos-atomic-write-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir(&dir).expect("fixture directory creates");
        let path = dir.join("input.txt");
        fs::write(&path, "старый текст").expect("fixture writes");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640))
            .expect("fixture permissions set");

        write_text_atomic(&path, "исправленный текст", Some("старый текст"))
            .expect("atomic write succeeds");

        assert_eq!(
            fs::read_to_string(&path).expect("result reads"),
            "исправленный текст"
        );
        assert_eq!(
            fs::metadata(&path).expect("result stats").permissions().mode() & 0o777,
            0o640
        );
        assert_eq!(fs::read_dir(&dir).expect("directory reads").count(), 1);

        fs::remove_dir_all(dir).expect("fixture cleans up");
    }

    #[test]
    fn atomic_text_write_rechecks_the_whole_input_and_cleans_up_on_change() {
        let dir = std::env::temp_dir().join(format!(
            "orthos-changed-input-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("input.txt");
        let prefix = "Текст. ".repeat(4_096);
        let original = format!("{prefix}Да.");
        let edited = format!("{prefix}Он.");
        assert_eq!(original.len(), edited.len());
        fs::write(&path, &edited).unwrap();

        let error = write_text_atomic(&path, "правка", Some(&original)).unwrap_err();
        assert!(error.to_string().contains("input changed"));
        assert_eq!(fs::read_to_string(&path).unwrap(), edited);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);

        fs::remove_file(&path).unwrap();
        assert!(write_text_atomic(&path, "правка", Some(&original)).is_err());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn stale_last_plan_stops_tree_before_the_first_replacement() {
        let dir = std::env::temp_dir().join(format!(
            "orthos-stale-tree-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let checker = Checker::new(Corpus::load_embedded().unwrap());
        let mut options = CheckOptions::default();
        options.rule_filter.profile = Profile::Strict;
        let source = "Текст  на проверку.\n";
        let plans = ["first.txt", "last.txt"].map(|name| {
            let path = dir.join(name);
            fs::write(&path, source).unwrap();
            let checked = checker.check_with_options(source, &options).unwrap();
            let planned = apply_verified_issue_replacements(source, checked.checked_issues());
            let fixed = retain_postcondition_safe_fix_closure(source, &checked, planned, |text| {
                checker.check_with_options(text, &options)
            })
            .unwrap();
            assert_ne!(fixed.text(), source);
            TreeFixPlan {
                path,
                source: source.to_owned(),
                fixed,
            }
        });

        let edited = "Текст  на просмотр.\n";
        fs::write(&plans[1].path, edited).unwrap();
        let err = write_tree_fixes(&plans).unwrap_err().to_string();
        assert!(err.contains("last.txt") && err.contains("input changed"));
        assert_eq!(fs::read_to_string(&plans[0].path).unwrap(), source);
        assert_eq!(fs::read_to_string(&plans[1].path).unwrap(), edited);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn explicit_morph_lexicon_loads_curated_project_supplement() {
        let path = std::env::temp_dir().join(format!(
            "orthos-primary-morph-{}-supplement.tsv",
            std::process::id()
        ));
        fs::write(
            &path,
            "колу\tкол\tNOUN\tgender=masc|number=sing|case=dat|animacy=inan\n",
        )
        .expect("primary fixture writes");

        let lexicon = load_morph_lexicon(path.clone(), None, true).expect("lexicon loads");
        let _ = fs::remove_file(path);
        assert!(lexicon.analyze("колу").iter().any(|analysis| {
            analysis.lemma == "кола"
                && analysis.source_id.as_ref().is_some_and(|source| {
                    source.as_str() == "project.curated_morph_supplement"
                })
        }));
    }

    #[test]
    fn explicit_morph_lexicon_can_disable_curated_project_supplement() {
        let path = std::env::temp_dir().join(format!(
            "orthos-primary-morph-{}-pure.tsv",
            std::process::id()
        ));
        fs::write(
            &path,
            "колу	кол	NOUN	gender=masc|number=sing|case=dat|animacy=inan
",
        )
        .expect("primary fixture writes");

        let lexicon = load_morph_lexicon(path.clone(), None, false).expect("lexicon loads");
        let _ = fs::remove_file(path);
        assert!(lexicon.analyze("колу").iter().all(|analysis| {
            analysis.source_id.as_ref().is_none_or(|source| {
                source.as_str() != "project.curated_morph_supplement"
            })
        }));
    }

    #[test]
    fn selective_cache_preload_includes_russian_technical_compound_heads() {
        let forms = morph_forms_for_text("Новый JSON-ответ и S3-бакет готовы.");
        assert!(forms.contains("json-ответ"));
        assert!(forms.contains("ответ"));
        assert!(forms.contains("s3-бакет"));
        assert!(forms.contains("бакет"));
    }

    #[test]
    fn selective_cache_preload_includes_reflexive_candidate_without_source_lemma() {
        let forms = morph_forms_for_text("Он УЧИТЬСЯ. Надо обновлятся. API-тся тся.");
        for form in ["учиться", "учится", "обновлятся", "обновляться"] {
            assert!(forms.contains(form), "{forms:?}");
        }
        assert!(!forms.contains("api-ться"), "{forms:?}");
        assert!(!forms.contains("ться"), "{forms:?}");
    }

    #[test]
    fn invalid_default_cache_falls_back_to_demo_lexicon() {
        let mut path = std::env::temp_dir();
        path.push(format!(
            "orthos-invalid-cache-{}-{}.bincache",
            std::process::id(),
            "fallback"
        ));
        fs::write(&path, b"bad").expect("invalid cache fixture is written");

        let lexicon = load_default_morph_lexicon(&path, None);
        let _ = fs::remove_file(&path);

        assert!(!lexicon.analyze("девочка").is_empty());
    }
}
