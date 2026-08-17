#[derive(Debug, Clone, clap::Args)]
struct CompletionArgs {
    /// Shell syntax to generate.
    #[arg(value_enum)]
    shell: clap_complete::Shell,
}

fn completions_cmd(args: CompletionArgs) -> Result<()> {
    use clap::CommandFactory;

    let mut command = Cli::command();
    let mut output = CliOutput(io::stdout());
    clap_complete::generate(args.shell, &mut command, "orthos", &mut output);
    flush_cli_output(&mut output);
    Ok(())
}
