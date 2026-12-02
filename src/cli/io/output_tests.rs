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

        write_text_atomic(&path, "исправленный текст", Some(&path))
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
