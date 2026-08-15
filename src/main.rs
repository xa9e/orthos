#![forbid(unsafe_code)]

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

// The implementation is split into domain-oriented source shards to keep files small
// while preserving the original module API and private helper visibility.

include!("cli/arg_enums.rs");
include!("cli/tree_args.rs");
include!("cli/args.rs");
#[cfg(test)]
include!("cli/args_tests.rs");
include!("cli/run.rs");
include!("cli/check_tree.rs");
include!("cli/fix_workflow.rs");
include!("cli/fix_tree.rs");
include!("cli/compile_lexicon.rs");
include!("cli/morph_status.rs");
include!("cli/io/output.rs");
#[cfg(test)]
include!("cli/io/output_tests.rs");
include!("cli/options.rs");
include!("cli/commands/rules.rs");
