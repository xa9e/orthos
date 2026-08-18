fn parse_cli_or_exit() -> Cli {
    match Cli::try_parse() {
        Ok(cli) => cli,
        Err(error) => {
            let code = match error.kind() {
                clap::error::ErrorKind::DisplayHelp | clap::error::ErrorKind::DisplayVersion => 0,
                _ => 1,
            };
            let _ = error.print();
            std::process::exit(code);
        }
    }
}

fn main() -> Result<()> {
    let mut cli = parse_cli_or_exit();
    let uses_project_config = command_uses_project_config(&cli.command);
    if !uses_project_config && (cli.config.is_some() || cli.no_config) {
        anyhow::bail!(
            "--config/--no-config apply only to project-policy commands; this command is independent of .orthos.yaml"
        );
    }
    let no_config_override = uses_project_config && cli.no_config;
    let project_config = if uses_project_config {
        load_project_config(cli.config.take(), cli.no_config)?
    } else {
        None
    };
    if !no_config_override {
        validate_project_config_snapshot(&cli.command, project_config.as_ref())?;
    }
    apply_project_config(&mut cli.command, project_config.as_ref())?;
    let morphology_policy = project_morphology_policy(project_config.as_ref());
    enforce_project_morphology_policy(&cli.command, project_config.as_ref())?;
    match cli.command {
        Command::Check {
            input,
            rules,
            morph_lexicon,
            no_curated_morph_supplement,
            morph_requirements,
            format,
            selection,
            suppressions,
            timings,
            fail_on,
            execution_strategy,
        } => check_cmd(CheckCommandArgs {
            input,
            rules: resolve_rules_source(rules),
            morph_lexicon,
            no_curated_morph_supplement,
            morph_requirements,
            format,
            selection,
            suppressions,
            timings,
            fail_on,
            execution_strategy: execution_strategy.into(),
        }),
        Command::CheckTree {
            tree,
            rules,
            morph_lexicon,
            no_curated_morph_supplement,
            morph_requirements,
            format,
            selection,
            suppressions,
            fail_on,
            jobs,
            execution_strategy,
        } => check_tree_cmd(CheckTreeCommandArgs {
            tree,
            rules: resolve_rules_source(rules),
            morph_lexicon,
            no_curated_morph_supplement,
            morph_requirements,
            format,
            selection,
            suppressions,
            fail_on,
            jobs,
            execution_strategy: execution_strategy.into(),
            morphology_policy: morphology_policy.clone(),
        }),
        Command::CheckJsonl(args) => check_jsonl_cmd(args),
        Command::CheckLines {
            input,
            rules,
            morph_lexicon,
            no_curated_morph_supplement,
            selection,
            suppressions,
            fail_on,
            max_line_bytes,
            max_cached_morph_forms,
            morph_requirements,
            execution_strategy,
        } => check_lines_cmd(CheckLinesCommandArgs {
            input,
            rules: resolve_rules_source(rules),
            morph_lexicon,
            no_curated_morph_supplement,
            selection,
            suppressions,
            fail_on,
            max_line_bytes,
            max_cached_morph_forms,
            morph_requirements,
            execution_strategy: execution_strategy.into(),
        }),
        Command::FixTree {
            tree,
            rules,
            morph_lexicon,
            no_curated_morph_supplement,
            morph_requirements,
            in_place,
            fail_on_changes,
            format,
            jobs,
            selection,
            suppressions,
            execution_strategy,
        } => fix_tree_cmd(FixTreeCommandArgs {
            tree,
            rules: resolve_rules_source(rules),
            morph_lexicon,
            no_curated_morph_supplement,
            morph_requirements,
            in_place,
            fail_on_changes,
            format,
            jobs,
            selection,
            suppressions,
            execution_strategy: execution_strategy.into(),
            morphology_policy: morphology_policy.clone(),
        }),
        Command::Fix(args) => fix_cmd(FixCommandArgs {
            input: args.input,
            rules: resolve_rules_source(args.rules),
            morph_lexicon: args.morph_lexicon,
            no_curated_morph_supplement: args.no_curated_morph_supplement,
            morph_requirements: args.morph_requirements,
            output: args.output,
            in_place: args.in_place,
            format: args.format,
            quiet: args.quiet,
            fail_on_changes: args.fail_on_changes,
            selection: args.selection,
            suppressions: args.suppressions,
            execution_strategy: args.execution_strategy.into(),
        }),
        Command::Debug {
            input,
            rules,
            morph_lexicon,
            no_curated_morph_supplement,
            morph_requirements,
            selection,
            suppressions,
            execution_strategy,
        } => debug_cmd(DebugCommandArgs {
            input,
            rules: resolve_rules_source(rules),
            morph_lexicon,
            no_curated_morph_supplement,
            morph_requirements,
            selection,
            suppressions,
            execution_strategy: execution_strategy.into(),
        }),
        Command::Plan { rules, format, selection } =>
            plan_cmd(resolve_rules_source(rules), format, selection),
        Command::ListRules {
            rules,
            all,
            format,
            selection,
        } => list_rules_cmd(resolve_rules_source(rules), all, format, selection),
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
        Command::ProtocolSchema => protocol_schema_cmd(),
        Command::MachineInfo => machine_info_cmd(),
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
