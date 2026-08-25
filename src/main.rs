#![forbid(unsafe_code)]
#![recursion_limit = "256"]

use anyhow::{Context, Result};
use clap::{Parser, Subcommand, ValueEnum};
use orthos::text::{TokenKind, lower_ru, tokenize};
use orthos::{
    CheckOptions, Checker, Corpus, DebugOptions, Domain, ExecutionPlanSummary, ExecutionStrategy,
    FixSkipReason, MorphLexicon, Profile, Rule, Severity, SkippedRuleReason, StatusFilter,
    SuppressionOptions, apply_verified_issue_replacements, retain_postcondition_safe_fix_closure,
};
use std::collections::BTreeSet;
use std::fs;
use std::io::{self, Read, Write};
use std::path::PathBuf;

struct CliOutput<W>(W);

impl<W: Write> Write for CliOutput<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self.0.write(buf) {
            Ok(written) => Ok(written),
            Err(error) if error.kind() == io::ErrorKind::BrokenPipe => std::process::exit(0),
            Err(error) => Err(error),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self.0.flush() {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == io::ErrorKind::BrokenPipe => std::process::exit(0),
            Err(error) => Err(error),
        }
    }
}

fn cli_stdout_buffered() -> io::BufWriter<CliOutput<io::Stdout>> {
    io::BufWriter::new(CliOutput(io::stdout()))
}

fn write_cli_output(writer: &mut impl Write, args: std::fmt::Arguments<'_>) {
    match writer.write_fmt(args) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => std::process::exit(0),
        Err(error) => {
            eprintln!("failed to write CLI output: {error}");
            std::process::exit(1);
        }
    }
}

fn flush_cli_output(writer: &mut impl Write) {
    match writer.flush() {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => std::process::exit(0),
        Err(error) => {
            eprintln!("failed to flush CLI output: {error}");
            std::process::exit(1);
        }
    }
}

fn write_cli_stdout(args: std::fmt::Arguments<'_>) {
    write_cli_output(&mut io::stdout().lock(), args);
}

fn flush_cli_stdout() {
    flush_cli_output(&mut io::stdout().lock());
}

macro_rules! out {
    ($($arg:tt)*) => {{
        write_cli_stdout(format_args!($($arg)*));
    }};
}

macro_rules! outln {
    () => {{
        write_cli_stdout(format_args!("\n"));
    }};
    ($($arg:tt)*) => {{
        write_cli_stdout(format_args!("{}\n", format_args!($($arg)*)));
    }};
}

macro_rules! outln_to {
    ($writer:expr, $($arg:tt)*) => {{
        write_cli_output(&mut $writer, format_args!("{}\n", format_args!($($arg)*)));
    }};
}

// The implementation is split into domain-oriented source shards to keep files small
// while preserving the original module API and private helper visibility.

include!("cli/resources.rs");
include!("cli/arg_enums.rs");
include!("cli/morph_status_args.rs");
include!("cli/morph_requirement_args.rs");
include!("cli/fix_args.rs");
include!("cli/explain_args.rs");
include!("cli/tree_jobs.rs");
include!("cli/tree_args.rs");
include!("cli/tree_walk.rs");
include!("cli/tree_git.rs");
include!("cli/check_jsonl_backend.rs");
include!("cli/bounded_utf8_line.rs");
include!("cli/check_jsonl.rs");
include!("cli/args.rs");
include!("cli/selection_args.rs");
include!("cli/config.rs");
include!("cli/config_paths.rs");
include!("cli/config_validation.rs");
include!("cli/config_morphology.rs");
include!("cli/config_snapshot.rs");
include!("cli/config_routing.rs");
include!("cli/config_values.rs");
include!("cli/config_commands.rs");
include!("cli/config_init.rs");
include!("cli/config_schema.rs");
include!("cli/protocol_schema.rs");
include!("cli/machine_info.rs");
include!("cli/explain.rs");
include!("cli/completions.rs");
#[cfg(test)]
include!("cli/args_tests.rs");
include!("cli/debug_command.rs");
include!("cli/dispatch.rs");
include!("cli/run.rs");
include!("cli/content_hash.rs");
include!("cli/sarif.rs");
include!("cli/check_tree.rs");
include!("cli/fix_machine.rs");
include!("cli/fix_workflow.rs");
include!("cli/fix_tree.rs");
include!("cli/compile_lexicon.rs");
include!("cli/morph_status.rs");
include!("cli/morph_requirements.rs");
include!("cli/morph_release_io.rs");
include!("cli/morph_download.rs");
include!("cli/morph_install.rs");
include!("cli/internal_mtime.rs");
include!("cli/doctor.rs");
include!("cli/io/output.rs");
#[cfg(test)]
include!("cli/io/output_tests.rs");
include!("cli/options.rs");
include!("cli/commands/rules.rs");
include!("cli/commands/rule_listing.rs");
include!("cli/rule_digest.rs");
