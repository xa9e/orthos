#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum LexiconCompileMode {
    LoadOrUpgrade,
    StreamSortedTsv,
}

fn compile_lexicon_cmd(
    input: PathBuf,
    output: PathBuf,
    mode: LexiconCompileMode,
    with_indexes: bool,
) -> Result<()> {
    if input == output {
        anyhow::bail!("input and output cache paths must differ");
    }
    let binary_input = input.extension().is_some_and(|extension| extension == "bincache");
    if mode == LexiconCompileMode::StreamSortedTsv {
        if binary_input {
            anyhow::bail!("--sorted-tsv accepts a TSV input, not a binary cache");
        }
        eprintln!("Streaming sorted TSV lexicon from {}...", input.display());
        let (form_groups, analyses) =
            MorphLexicon::compile_sorted_tsv_cache(&input, &output)?;
        eprintln!(
            "Wrote {analyses} analyses in {form_groups} form groups to {}.",
            output.display()
        );
        if with_indexes {
            build_cache_indexes(&output)?;
        }
        return Ok(());
    }
    eprintln!(
        "Loading {} lexicon from {}...",
        if binary_input { "binary" } else { "TSV" },
        input.display()
    );
    let lexicon = if binary_input {
        MorphLexicon::load_cache(&input)?
    } else {
        MorphLexicon::load_tsv(&input)?
    };
    eprintln!(
        "Loaded {} entries, writing current-format cache to {}...",
        lexicon.len(),
        output.display()
    );
    lexicon.save_cache(&output)?;
    if with_indexes {
        build_cache_indexes(&output)?;
    }
    eprintln!("Done.");
    Ok(())
}

fn build_cache_indexes(output: &std::path::Path) -> Result<()> {
    eprintln!("Building native form/lemma indexes for {}...", output.display());
    MorphLexicon::ensure_cache_indexes(output)?;
    eprintln!(
        "Indexes ready: {}.idx and {}.lidx",
        output.display(),
        output.display()
    );
    Ok(())
}

#[cfg(test)]
mod compile_lexicon_tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_path(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos();
        std::env::temp_dir().join(format!("orthos-{name}-{}-{nanos}.bincache", std::process::id()))
    }

    #[test]
    fn compile_lexicon_upgrades_binary_cache_to_current_format() {
        let input = temp_path("compile-input");
        let output = temp_path("compile-output");
        let lexicon = MorphLexicon::parse_tsv(
            "колёса\tколесо\tNOUN\tgender=neut|number=plur|case=nom\n\
             колеса\tколесо\tNOUN\tgender=neut|number=sing|case=gen\n",
        );
        lexicon.save_cache(&input).unwrap();

        compile_lexicon_cmd(
            input.clone(),
            output.clone(),
            LexiconCompileMode::LoadOrUpgrade,
            false,
        ).unwrap();

        assert_eq!(&fs::read(&output).unwrap()[..4], b"RLM2");
        let upgraded = MorphLexicon::load_cache(&output).unwrap();
        assert_eq!(upgraded.analyze("Колеса").len(), 2);
        assert!(compile_lexicon_cmd(
            output.clone(),
            output.clone(),
            LexiconCompileMode::LoadOrUpgrade,
            false,
        ).is_err());

        let _ = fs::remove_file(input);
        let _ = fs::remove_file(output);
    }

    #[test]
    fn compile_lexicon_streams_sorted_tsv_and_rejects_unsorted_input() {
        let input = temp_path("sorted-input").with_extension("tsv");
        let output = temp_path("sorted-output");
        fs::write(
            &input,
            "form\tlemma\tpos\tfeatures\tlemma_id\tparadigm_id\tsource_id\tstress\n\
             арбуз\tарбуз\tNOUN\tgender=masc|number=sing|case=nom\tlemma:watermelon\tparadigm:watermelon\tfixture\t\n\
             колеса\tколесо\tNOUN\tgender=neut|number=sing|case=gen\tlemma:wheel\tparadigm:wheel\tfixture\t\n\
             колёса\tколесо\tNOUN\tgender=neut|number=plur|case=nom\tlemma:wheel\tparadigm:wheel\tfixture\t\n",
        )
        .unwrap();

        compile_lexicon_cmd(
            input.clone(),
            output.clone(),
            LexiconCompileMode::StreamSortedTsv,
            false,
        ).unwrap();

        assert_eq!(&fs::read(&output).unwrap()[..4], b"RLM2");
        let compiled = MorphLexicon::load_cache(&output).unwrap();
        assert_eq!(compiled.len(), 3);
        assert_eq!(compiled.analyze("Колеса").len(), 2);
        assert!(compiled.analyze("form").is_empty());

        let unsorted = temp_path("unsorted-input").with_extension("tsv");
        fs::write(
            &unsorted,
            "ягода\tягода\tNOUN\tcase=nom\nарбуз\tарбуз\tNOUN\tcase=nom\n",
        )
        .unwrap();
        assert!(compile_lexicon_cmd(
            unsorted.clone(),
            output.clone(),
            LexiconCompileMode::StreamSortedTsv,
            false,
        ).is_err());

        let _ = fs::remove_file(input);
        let _ = fs::remove_file(unsorted);
        let _ = fs::remove_file(output);
    }

    #[test]
    fn compile_lexicon_can_emit_matching_native_indexes() {
        let input = temp_path("indexed-input").with_extension("tsv");
        let output = temp_path("indexed-output");
        fs::write(
            &input,
            "дом\tдом\tNOUN\tgender=masc|number=sing|case=nom\n",
        )
        .unwrap();

        compile_lexicon_cmd(
            input.clone(),
            output.clone(),
            LexiconCompileMode::LoadOrUpgrade,
            true,
        )
        .unwrap();

        assert_eq!(&fs::read(format!("{}.idx", output.display())).unwrap()[..4], b"RLI3");
        assert_eq!(&fs::read(format!("{}.lidx", output.display())).unwrap()[..4], b"RLL1");

        let _ = fs::remove_file(input);
        let _ = fs::remove_file(format!("{}.idx", output.display()));
        let _ = fs::remove_file(format!("{}.lidx", output.display()));
        let _ = fs::remove_file(output);
    }

}
