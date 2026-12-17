# CLI usage and integration notes

**English** | [Русский](CLI_USAGE.ru.md)
`orthos` keeps command-line behavior deterministic enough for editors, CI, and batch processing. Rule ids are stable; JSON issue output is sorted by byte span, then rule id.

## Basic commands
```bash
orthos doctor
orthos check report.txt
orthos check report.txt --format json
orthos validate
orthos test-examples
```

Read from STDIN by omitting the input path, for example `cat report.txt | orthos check --format json`. From a source checkout, `cargo run -- <command>` is the equivalent development form.

The standard rules are embedded in the binary; a checkout build still prefers its on-disk `rules/` so local edits remain visible. Detached/cargo-installed binaries therefore work without a resource directory and never consume an unrelated current directory's `rules/`. Production morphology discovery uses `ORTHOS_MORPH_CACHE`, then `ORTHOS_HOME`, then a checkout cache, then `$XDG_DATA_HOME/orthos/lexicon` (or `~/.local/share/orthos/lexicon`). `orthos morph-install` installs to that per-user location. Explicit `--morph-lexicon` and explicit `--rules` always win. Project/CI defaults such as profile, severity threshold, tree extensions, and exclusions can live in [`.orthos.yaml`](PROJECT_CONFIG.md). `orthos doctor` summarizes the discovered config, rule backend/counts, morphology source, production readiness, and native-index state in one human/JSON report.

For CI/pre-commit, add `--fail-on warning` (warnings or errors) or `--fail-on error` (errors only). Orthos still writes complete human/JSON diagnostics first, then returns status `2` when the threshold is reached; without `--fail-on`, diagnostics keep the historical zero exit status and execution failures remain separate.

## Recursive multi-file checks
`check-tree` loads the rule corpus and morphology once, then checks selected files in deterministic path order. Directory traversal defaults to `md,txt`; multi-part suffixes such as `ru.md` are supported, while explicitly named files are always checked.
```bash
cargo run -- check-tree docs README.ru.md --extension ru.md --profile strict --fail-on warning
cargo run -- check-tree docs --extension md,txt --profile strict --format jsonl > issues.jsonl
cargo run -- fix-tree docs --extension ru.md --profile strict --fail-on-changes
cargo run -- fix-tree docs --extension ru.md --profile strict --in-place
cargo run -- check-tree --staged --allow-empty --fail-on warning
cargo run -- check-tree --changed-from origin/main --allow-empty --fail-on warning
```
Recursion does not follow directory symlinks and skips `.git`, `target`, `node_modules`, `.venv`, `vendor`, `.pytest_cache`, `.mypy_cache`, `.ruff_cache`, `.tox`, `.nox`, `dist`, `build`, and `_build`; `--exclude-dir` adds more names. A tree selection that matches zero files is an error by default so a typo cannot silently green-light CI; use `--allow-empty` only when an empty shard is intentional. `check-tree` supports JSONL `{path, path_uri, issues}` and repository-level SARIF 2.1.0 (`--format sarif`) with rule metadata, locations, and replacement candidates. `fix-tree` previews verified closures by default (`changed`, `written`, `applied_fixes`, `stages`, `skipped`); `--in-place` writes only changed files. Every replacement is atomic and permission-preserving and all documents are planned before the first write, but the whole file set is not claimed as one filesystem transaction if a later write itself fails.
`check-tree` writes a short file/issue/severity summary to STDERR; JSONL/SARIF on STDOUT remains clean. Add `--quiet` when even the normal STDERR summary is unwanted.
## Independent line protocol
`check-lines` loads rules and morphology once, then checks every physical input line as an independent document. It writes one compact JSON issue array per input line:

```bash
cargo run -- check-lines records.txt --rules rules --profile strict > issues.jsonl
```

A blank input line produces `[]`. Every issue uses coordinates local to its own document, so its first line is always `1`. The number of JSONL output rows must equal the number of newline-delimited input records. Embedded newlines inside one record are not supported by this protocol; use ordinary `check` for a real multi-line document.

The command accepts the same profile, rule, suppression, execution-strategy, morphology-overlay, domain, severity, and status controls as `check`. It intentionally has no human output mode: stdout is always JSONL; stderr is reserved for operational warnings and errors (for example a missing production morphology cache). Add `--fail-on info|warning|error` to emit all rows and return status `2` at EOF when the threshold is reached; project `fail_on` supplies the default when the CLI flag is absent.
For config-free production batch jobs, add `--require-production --require-indexes` and optionally `--require-release TAG`; these checks run before any JSONL is emitted.
For multiline or interactive clients, use protocol-v1 `check-jsonl`; see [JSONL streaming protocol](STREAM_PROTOCOL.md).
All machine-oriented check entry points (`check`, `check-tree`, `check-lines`, and `check-jsonl`) accept `--require-production`, `--require-indexes`, and `--require-release TAG`; startup fails before machine output when the requested morphology guarantee is not satisfied. For `check-tree`, an intentionally empty `--allow-empty` selection skips morphology because no document will be analyzed.
The formal machine schema for issues, check/check-lines/check-tree/fix-tree rows, and protocol-v1 request/response envelopes is emitted by `orthos protocol-schema`.
## Plan/debug command

Use `plan` to inspect selected and skipped rules without running detectors:

```bash
cargo run -- plan --rules rules --profile strict --format json
cargo run -- plan --rules rules --status research --format json
```

The JSON plan summary includes selected/skipped counts, selected rule metadata, required capabilities, and machine-readable skipped-rule reasons.

## Profiles

Profiles are a first-stage rule gate. Additional domain, severity, status, and rule-id filters are applied after the selected profile.

- `default` — implemented rules considered conservative for normal use. It excludes planned/research rules, style-only checks, advanced demo rules, and heuristic checks unless explicitly requested.
- `chat` — messages and unfinished phrases. Checks common spelling and selected agreement errors without requiring initial capitals or final punctuation. Use the ordinary profile for document formatting.
- `strict` — all implemented rules, including style, advanced demo, typography, and heuristic checks.
- `typography-only` — implemented typography-domain rules only.
- `grammar-research` — research grammar rules only. Current research/manual rules may document future work and produce no issues until a detector exists.

Examples:

```bash
cargo run -- check examples/bad.txt --rules rules --profile default
printf 'я незнаю' | cargo run -- fix --profile chat  # я не знаю
cargo run -- check examples/bad.txt --rules rules --profile strict
cargo run -- check examples/bad.txt --rules rules --profile typography-only
cargo run -- list-rules --rules rules --profile grammar-research
```

## Rule filtering

Use filters for editor integrations, CI policy, or targeted regression tests.

```bash
cargo run -- check examples/bad.txt --rules rules --domain punctuation
cargo run -- check examples/bad.txt --rules rules --severity error
cargo run -- check examples/bad.txt --rules rules --rule-id ru.punctuation.no_space_before_mark
cargo run -- check examples/bad.txt --rules rules --exclude-rule ru.typography.hyphen_instead_of_dash
cargo run -- list-rules --rules rules --status default-safe
cargo run -- list-rules --rules rules --all --status research
```

Filters accept repeated or comma-separated values:

```bash
cargo run -- check examples/bad.txt --rules rules \
  --profile strict \
  --domain punctuation,orthography \
  --severity error,warning
```

Status filters override the profile gate:

- `default-safe`
- `implemented`
- `planned`
- `research`

Exact rule-id includes are explicit selections. Exact excludes always win.

## Rule inventory

`list-rules` prints tab-separated fields:

```text
rule_id domain severity status detector_kind required_capabilities profile_visibility title
```

```bash
cargo run -- list-rules --rules rules --all
cargo run -- list-rules --rules rules --profile strict --domain typography
cargo run -- list-rules --format json > orthos-rules.json
```

Human output remains the eight-column TSV; `--format json` returns the same sorted inventory
under `#/$defs/ruleListOutput` from `orthos protocol-schema`. In TSV, missing capabilities
are `-`; `profile_visibility` is `default-safe`, `strict`, or `non-executable`.

## Suppressions

Suppressions are disabled unless the caller opts in. This prevents accidental text content from changing diagnostics.

Whole-file command-line suppression:

```bash
cargo run -- check input.txt --rules rules \
  --suppress-rule ru.punctuation.no_space_before_mark
```

Suppress every diagnostic for one run:

```bash
cargo run -- check input.txt --rules rules --suppress-rule all
```

Inline suppressions require `--allow-inline-suppressions`:

```text
Привет , мир. # orthos-disable-line ru.punctuation.no_space_before_mark
Я знаю что он придёт. # orthos-disable-line
# orthos-disable-next-line ru.typography.multiple_spaces
Слишком  много пробелов.
# orthos-disable-file ru.style.pleonasm_phrase_seed
```

Supported directives:

- `orthos-disable-line [rule-id[,rule-id...]]`
- `orthos-disable-next-line [rule-id[,rule-id...]]`
- `orthos-disable-file [rule-id[,rule-id...]]`

Without rule ids, a directive suppresses all rules for its scope. Use this sparingly; rule-specific suppressions are better for editor and CI auditability.

## Execution strategy

Default execution is serial:

```bash
cargo run -- check examples/bad.txt --rules rules --execution-strategy serial
```

Opt-in deterministic parallel execution uses scoped standard-library threads and preserves final issue ordering:

```bash
cargo run -- check examples/bad.txt --rules rules \
  --profile strict \
  --execution-strategy deterministic-parallel
```

For small files, parallel mode can be slower. It exists as a deterministic platform seam, not as magic speed powder.

## Morphology status
`orthos morph-status` reports whether a production cache is available or a test lexicon was explicitly selected and whether native form/lemma indexes match that exact cache. Use `orthos morph-status --require-production --require-indexes` for a fast production-mode gate; see `docs/MORPHOLOGY_CACHE.md` for cache details.
## Morphology cache compilation
For small TSV files or binary-cache migration:

```bash
cargo run --release -- compile-lexicon \
  --input morph.tsv \
  --output data/lexicon/opencorpora.bincache
```

For a corpus-sized TSV sorted by its raw `form` column, add `--sorted-tsv`.
This performs two sequential passes and writes RLM2 atomically without loading
the complete TSV or lexicon into RAM. The OpenCorpora release builder handles
conversion and sorting automatically:

```bash
python scripts/release/build_opencorpora_cache.py \
  --input dict.opcorpora.xml.zip \
  --work-dir /tmp/orthos-opencorpora-build \
  --output-cache /tmp/opencorpora.bincache \
  --orthos-bin target/release/orthos
```

## Evaluation and release workflows

OpenCorpora cache publishing, clean-corpus precision audits, and cross-rule example audits are documented in [Evaluation and release workflows](EVALUATION_WORKFLOWS.md).

## Safe fix application

`fix` runs the same deterministic checker and applies only exact replacements
that survived diagnostic consolidation:

```bash
# Print corrected text; keep the source file unchanged.
cargo run -- fix input.txt --rules rules --profile strict

# Explicit output path.
cargo run -- fix input.txt --rules rules --profile strict --output corrected.txt

# Atomic in-place replacement with original permissions preserved.
cargo run -- fix input.txt --rules rules --profile strict --in-place
```

The command is intentionally bounded and proof-preserving. A replacement is eligible only when
its diagnostic has a strong/certain actionable proof with no blockers, or the
rule metadata declares `confidence: high` together with
`false_positive_risk: low`. It validates every UTF-8 byte span, removes
identical duplicate edits, and rejects an entire connected component when
replacements overlap.

When one verified correction reveals another verified diagnostic, `fix` may run
a short closure of fresh checker stages. Each stage keeps its own source-text
coordinate space; edits from later stages are never flattened or rebased into
the original spans. Every transition must reduce the rules that licensed that
stage, and the final text must satisfy the original strict document-level
postconditions. If the chain cannot reach such a terminal state, `fix` falls
back to the previous conservative single-stage result. Diagnostics without an
exact `replacement`, or below the auto-fix confidence policy, remain unapplied.
A summary of applied and skipped edits is written to stderr, leaving stdout
usable as corrected text. `--in-place` requires a regular file path and cannot
be used with stdin. Symbolic links are deliberately rejected because an atomic
path replacement would replace the symlink itself; pass the real file path
explicitly. If there are no proven changes, the file is not replaced at all,
so its inode/mtime remain unchanged.

This contract favors precision over edit count: a diagnostic may still be
useful without being safe enough for automatic application.

## Stable JSON contract

`--format json` for `check` writes a stable array of issue objects to stdout. Timings, when enabled, go to stderr so JSON consumers do not need a second schema.

Each issue contains:

- `rule_id` — stable rule identifier.
- `severity` — `info`, `warning`, or `error`.
- `message` — detector message for users.
- `span.start` and `span.end` — UTF-8 byte offsets, half-open range.
- `start.line`, `start.column`, `end.line`, `end.column` — 1-based Unicode scalar columns suitable for editor diagnostics.
- `replacement` — exact replacement when the detector can provide one.
- `suggestion` — broader rule-level suggestion when available.
- `explanation` — rule-level explanation when available.
- `source_refs` — stable source reference ids from the corpus when available.
- `excerpt` — nearby human-readable context.

Output sorting is deterministic: byte start, byte end, rule id.

## Timing/performance mode

```bash
cargo run -- check examples/bad.txt --rules rules --profile strict --timings
cargo run -- check examples/bad.txt --rules rules --format json --timings > issues.json
```

Timing output is per-rule microseconds and issue count, sorted by rule id on stderr. It is useful for quick regressions, not statistically rigorous benchmark claims.

## Shell completions

`orthos completions bash` generates completions from the installed CLI schema;
`zsh`, `fish`, `powershell`, and `elvish` are also supported. Generation does
not load project config, rule resources, or morphology.

## Native batch usage

Prefer one `check-tree` process: it loads rules/morphology once, checks documents
concurrently (auto CPU, capped at 8), and keeps deterministic output ordering.

```bash
orthos check-tree corpus --extension md,txt --profile strict --fail-on warning
orthos check-tree --changed-from origin/main --allow-empty --fail-on warning
orthos check-tree --staged --allow-empty --fail-on warning
```

Use `--jobs 1` for serial execution or `--jobs N` for an explicit bound. Use
`--files-from` only when another system already owns path selection; use
`check-lines` when it owns document *contents* one per physical line.

## Engine architecture

See `docs/engine-architecture.md` for analysis context, detector registry, capability contracts, execution plans, suppressions, JSON contracts, performance, and future editor/LSP details.
