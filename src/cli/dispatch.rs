fn main() -> Result<()> {
    let mut cli = Cli::parse();
    let uses_project_config = command_uses_project_config(&cli.command);
    if !uses_project_config && (cli.config.is_some() || cli.no_config) {
        anyhow::bail!(
            "--config/--no-config apply only to project-policy commands; this command is independent of .orthos.yaml"
        );
    }
    let project_config = if uses_project_config {
        load_project_config(cli.config.take(), cli.no_config)?
    } else {
        None
    };
    validate_project_config_snapshot(&cli.command, project_config.as_ref())?;
    apply_project_config(&mut cli.command, project_config.as_ref())?;
    let morphology_policy = project_morphology_policy(project_config.as_ref());
    enforce_project_morphology_policy(&cli.command, project_config.as_ref())?;
    match cli.command {
        Command::Check {
            input,
            rules,
            morph_lexicon,
            no_curated_morph_supplement,
            format,
            selection,
            suppressions,
            timings,
            fail_on,
            execution_strategy,
        } => check_cmd(
            input,
            resolve_rules_source(rules),
            morph_lexicon,
            no_curated_morph_supplement,
            format,
            selection,
            suppressions,
            timings,
            fail_on,
            execution_strategy.into(),
        ),
        Command::CheckTree {
            tree,
            rules,
            morph_lexicon,
            no_curated_morph_supplement,
            format,
            selection,
            suppressions,
            fail_on,
            jobs,
            execution_strategy,
        } => check_tree_cmd(
            tree,
            resolve_rules_source(rules),
            morph_lexicon,
            no_curated_morph_supplement,
            format,
            selection,
            suppressions,
            fail_on,
            jobs,
            execution_strategy.into(),
            morphology_policy.clone(),
        ),
        Command::CheckJsonl(args) => check_jsonl_cmd(args),
        Command::CheckLines {
            input,
            rules,
            morph_lexicon,
            no_curated_morph_supplement,
            selection,
            suppressions,
            execution_strategy,
        } => check_lines_cmd(
            input,
            resolve_rules_source(rules),
            morph_lexicon,
            no_curated_morph_supplement,
            selection,
            suppressions,
            execution_strategy.into(),
        ),
        Command::FixTree {
            tree,
            rules,
            morph_lexicon,
            no_curated_morph_supplement,
            in_place,
            fail_on_changes,
            format,
            jobs,
            selection,
            suppressions,
            execution_strategy,
        } => fix_tree_cmd(
            tree,
            resolve_rules_source(rules),
            morph_lexicon,
            no_curated_morph_supplement,
            in_place,
            fail_on_changes,
            format,
            jobs,
            selection,
            suppressions,
            execution_strategy.into(),
            morphology_policy.clone(),
        ),
        Command::Fix {
            input,
            rules,
            morph_lexicon,
            no_curated_morph_supplement,
            output,
            in_place,
            selection,
            suppressions,
            execution_strategy,
        } => fix_cmd(
            input,
            resolve_rules_source(rules),
            morph_lexicon,
            no_curated_morph_supplement,
            output,
            in_place,
            selection,
            suppressions,
            execution_strategy.into(),
        ),
        Command::Debug {
            input,
            rules,
            morph_lexicon,
            no_curated_morph_supplement,
            selection,
            suppressions,
            execution_strategy,
        } => debug_cmd(
            input,
            resolve_rules_source(rules),
            morph_lexicon,
            no_curated_morph_supplement,
            selection,
            suppressions,
            execution_strategy.into(),
        ),
        Command::Plan { rules, format, selection } =>
            plan_cmd(resolve_rules_source(rules), format, selection),
        Command::ListRules { rules, all, selection } =>
            list_rules_cmd(resolve_rules_source(rules), all, selection),
        Command::Validate { rules } => validate_cmd(resolve_rules_source(rules)),
        Command::TestExamples {
            rules,
            morph_lexicon,
            no_curated_morph_supplement,
            cross_rule_valid,
            selection,
        } => test_examples_cmd(
            resolve_rules_source(rules),
            morph_lexicon,
            !no_curated_morph_supplement,
            cross_rule_valid,
            selection,
        ),
        Command::Explain(args) => explain_rule_cmd(args),
        Command::Completions(args) => completions_cmd(args),
        Command::Doctor {
            rules,
            morph_lexicon,
            format,
            require_production,
            require_indexes,
            require_release,
        } => doctor_cmd(
            resolve_rules_source(rules),
            morph_lexicon,
            project_config.as_ref(),
            format,
            require_production,
            require_indexes,
            require_release,
        ),
        Command::Init { path } => init_project_config(path),
        Command::ConfigSchema => config_schema_cmd(),
        Command::ConfigStatus { format } => config_status_cmd(project_config.as_ref(), format),
        Command::MorphInstall(args) => morph_install_cmd(
            args.version,
            args.base_url,
            args.dest,
            args.download_cache,
            args.offline,
            args.force,
        ),
        Command::MorphStatus { args } => morph_status_cmd(
            args.morph_lexicon,
            !args.no_curated_morph_supplement,
            args.format,
            args.require_production,
            args.require_indexes,
            args.require_release,
        ),
        Command::InternalSetMtime { path, secs, nanos } => {
            internal_set_mtime(path, secs, nanos)
        }
        Command::CompileLexicon {
            input,
            output,
            sorted_tsv,
            with_indexes,
        } => compile_lexicon_cmd(
            input,
            output,
            if sorted_tsv {
                LexiconCompileMode::StreamSortedTsv
            } else {
                LexiconCompileMode::LoadOrUpgrade
            },
            with_indexes,
        ),
    }
}
