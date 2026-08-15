#[cfg(test)]
mod cli_args_tests {
    use super::*;

    #[test]
    fn pure_morphology_flag_requires_explicit_lexicon() {
        assert!(Cli::try_parse_from(["orthos", "check", "--no-curated-morph-supplement"]).is_err());

        let cli = Cli::try_parse_from([
            "orthos",
            "check",
            "--morph-lexicon",
            "fixture.tsv",
            "--no-curated-morph-supplement",
        ])
        .expect("pure morphology mode parses with an explicit lexicon");
        let Command::Check {
            morph_lexicon,
            no_curated_morph_supplement,
            ..
        } = cli.command
        else {
            panic!("check command expected");
        };
        assert_eq!(morph_lexicon, Some(PathBuf::from("fixture.tsv")));
        assert!(no_curated_morph_supplement);
    }
}
