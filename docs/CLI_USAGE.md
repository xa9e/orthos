# CLI usage and integration notes

**English** | [Русский](CLI_USAGE.ru.md)

`orthos` keeps command-line behavior deterministic enough for editors, CI, and batch processing. Rule ids are stable; JSON issue output is sorted by byte span, then rule id.

## Basic commands

```bash
cargo run -- check examples/bad.txt --rules rules
cargo run -- check examples/bad.txt --rules rules --format json
cargo run -- validate --rules rules
cargo run -- test-examples --rules rules
```

Read from STDIN by omitting the input path:

```bash
cat examples/bad.txt | cargo run -- check --rules rules --format json
```

## Independent line protocol

`check-lines` loads rules and morphology once, then checks every physical input line as an independent document. It writes one compact JSON issue array per input line:

```bash
cargo run -- check-lines records.txt \
  --rules rules \
  --profile strict \
  --morph-lexicon data/lexicon/opencorpora.bincache \
  > issues.jsonl
```

A blank input line produces `[]`. Every issue uses coordinates local to its own document, so its first line is always `1`. The number of JSONL output rows must equal the number of newline-delimited input records. Embedded newlines inside one record are not supported by this protocol; use ordinary `check` for a real multi-line document.

The command accepts the same profile, rule, suppression, execution-strategy, morphology-overlay, domain, severity, and status controls as `check`. It intentionally has no human output mode: stdout is always JSONL and stderr is reserved for errors.

## Plan/debug command

Use `plan` to inspect selected and skipped rules without running detectors:

```bash
cargo run -- plan --rules rules
cargo run -- plan --rules rules --profile strict
cargo run -- plan --rules rules --profile strict --format json
cargo run -- plan --rules rules --status research --format json
```

The JSON plan summary includes selected/skipped counts, selected rule metadata, required capabilities, and machine-readable skipped-rule reasons.

## Profiles

Profiles are a first-stage rule gate. Additional domain, severity, status, and rule-id filters are applied after the selected profile.

- `default` — implemented rules considered conservative for normal use. It excludes planned/research rules, style-only checks, advanced demo rules, and heuristic checks unless explicitly requested.
- `strict` — all implemented rules, including style, advanced demo, typography, and heuristic checks.
- `typography-only` — implemented typography-domain rules only.
- `grammar-research` — research grammar rules only. Current research/manual rules may document future work and produce no issues until a detector exists.

Examples:

```bash
cargo run -- check examples/bad.txt --rules rules --profile default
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

Example:

```bash
cargo run -- list-rules --rules rules --all
cargo run -- list-rules --rules rules --profile strict --domain typography
```

`required_capabilities` is `-` when the rule declares none. `profile_visibility` is `default-safe`, `strict`, or `non-executable`.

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

## Publishing the OpenCorpora cache release

After the code commit and annotated `morph-cache-v2` tag are pushed to GitHub,
publish the package directory produced by `package_morph_cache.py`:

```bash
scripts/release/publish_morph_cache.sh /path/to/morph-cache-v2/assets
```

The publisher requires an authenticated GitHub CLI, verifies the remote tag,
checks `SHA256SUMS` and all zstd streams, then creates or updates the release
and uploads the three native cache components, manifest, and checksums.
Set `GH_REPO=OWNER/REPO` when publishing to a fork.

## Clean OpenCorpora precision audit

Convert an official annotated OpenCorpora export into the normalized clean
JSONL schema without loading the XML tree into memory:

```bash
python scripts/import/opencorpora_annotated.py \
  --input annot.opcorpora.xml.bz2 \
  --output data/eval/opencorpora-clean.jsonl
```

The importer accepts plain XML, bzip2, and zip exports, deduplicates sentence
surfaces, and records the original sentence id. Every record has identical
`input` and `correction`, so any benchmark diagnostic is a false-positive
candidate for manual review:

```bash
cargo build --release
python scripts/eval/benchmark_jsonl.py \
  --input data/eval/opencorpora-clean.jsonl \
  --rules rules \
  --profile strict \
  --morph-lexicon data/lexicon/opencorpora.bincache \
  --checker-bin target/release/orthos \
  --mode isolated-batch \
  --batch-size 5000 \
  --audit-expectations data/eval/opencorpora_grammar_audit.tsv \
  --output data/eval/opencorpora-clean-report.json
```

By default, the checker adds the small project morphology supplement to the supplied OpenCorpora cache. To audit the external dictionary in isolation, forward the explicit opt-out:

```bash
python scripts/eval/benchmark_jsonl.py \
  --input data/eval/opencorpora-clean.jsonl \
  --rules rules \
  --profile strict \
  --morph-lexicon data/lexicon/opencorpora.bincache \
  --checker-bin target/release/orthos \
  --checker-arg=--no-curated-morph-supplement \
  --mode batch \
  --batch-size 500
```

The same flag is accepted by `check`, `fix`, `debug`, and `test-examples`, and requires `--morph-lexicon`.

Use `--limit` for quick iterations. Batch mode is fast for exploratory rule
ranking and processes bounded chunks (`--batch-size`, default 500) to avoid
loading a corpus-sized morphology working set. For clean controls where every
`input` equals its target, source results are reused instead of invoking the
checker twice. Per-record mode is the final gate
for sentence-local precision because it prevents document-level rules from
observing neighboring corpus sentences.

## Cross-rule example audit

Run every selected rule against each valid embedded example to catch interactions
that isolated rule tests cannot see:

```bash
cargo run -- test-examples \
  --rules rules \
  --profile strict \
  --morph-lexicon data/lexicon/opencorpora.bincache \
  --cross-rule-valid
```

Invalid examples are still checked against their owning rule. Valid examples are
checked against the whole selected rule set. Sentence-capitalization and terminal-
punctuation checks are omitted only for examples that are explicitly fragments
rather than complete sentences; all other cross-rule diagnostics remain fatal.
Use `--domain grammar` for a fast morphology-focused gate or omit it for the
whole strict corpus.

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

The command is intentionally single-pass. A replacement is eligible only when
its diagnostic has a strong/certain actionable proof with no blockers, or the
rule metadata declares `confidence: high` together with
`false_positive_risk: low`. It validates every UTF-8 byte span, removes
identical duplicate edits, and rejects an entire connected component when
replacements overlap. Diagnostics without an exact `replacement`, or below the
auto-fix confidence policy, remain unapplied. A summary of applied and skipped
edits is written to stderr, leaving stdout usable as corrected text.
`--in-place` requires a file path; it cannot be used with stdin.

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

## GNU Parallel batch usage

Arch Linux setup:

```bash
sudo pacman -S --needed rust cargo jq parallel
```

Batch JSON per text file:

```bash
find corpus -type f -name '*.txt' -print0 \
  | parallel -0 'cargo run --quiet -- check {} --rules rules --format json > {.}.rulang.json'
```

Strict CI-style batch check:

```bash
find corpus -type f -name '*.txt' -print0 \
  | parallel -0 'cargo run --quiet -- check {} --rules rules --profile strict --format json > {.}.rulang.json'
```

Collect only error diagnostics:

```bash
find corpus -type f -name '*.txt' -print0 \
  | parallel -0 'cargo run --quiet -- check {} --rules rules --severity error --format json > {.}.errors.json'
```

The command starts a fresh process per file. For very large corpora, a future batch subcommand can reuse the loaded corpus, detector registry, capability registry, morphology lexicon, and compiled detector state across files.

## Engine architecture

See `docs/engine-architecture.md` for analysis context, detector registry, capability contracts, execution plans, suppressions, JSON contracts, performance, and future editor/LSP details.
