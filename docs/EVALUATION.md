# Evaluation pipeline

**English** | [Русский](EVALUATION.ru.md)
This project evaluates deterministic diagnostics first. It does **not** optimize generative correction metrics yet.

## Pipeline
```text
third-party archive or extracted directory
  -> scripts/import/{rlc_annotated,lorugec,ruspellgold}.py
  -> normalized JSONL
  -> scripts/eval/benchmark_jsonl.py
  -> report with diagnostic rates, corrected-target false positives, rule/label breakdowns, examples, and runtime/configuration metadata
```

Registered datasets are described in `data/dataset-registry.json`; see `docs/DATASETS.md`.

## Import examples

```bash
mkdir -p data/eval/gec data/eval/spelling reports/eval

python scripts/import/rlc_annotated.py \
  --input /datasets/rlc-annotated-main.zip \
  --output data/eval/gec/rlc-annotated.jsonl \
  --part all

python scripts/import/lorugec.py \
  --input /datasets/LORuGEC-main.zip \
  --output data/eval/gec/lorugec.jsonl

python scripts/import/ruspellgold.py \
  --input /datasets/RuSpellGold.zip \
  --output data/eval/spelling/ruspellgold.jsonl
```

All dataset-specific importers accept either a ZIP archive or an extracted directory.

## One-command registered run

`run_benchmark.py` reads `data/dataset-registry.json`, imports a local archive, then invokes the benchmark.

```bash
python scripts/eval/run_benchmark.py \
  --dataset ruspellgold \
  --archive /datasets/RuSpellGold.zip \
  --checker-bin target/debug/orthos \
  --rules rules \
  --profile default \
  --limit 500
```

Use `--dry-run` to inspect commands without execution:

```bash
python scripts/eval/run_benchmark.py \
  --dataset lorugec \
  --archive /datasets/LORuGEC-main.zip \
  --dry-run
```

## Benchmark command

Accurate per-record smoke run:

```bash
python scripts/eval/benchmark_jsonl.py \
  --input data/eval/gec/lorugec.jsonl \
  --rules rules \
  --profile default \
  --mode per-record \
  --limit 100 \
  --output reports/eval/lorugec-smoke.json
```

Fast, record-isolated run with one loaded checker per bounded chunk:

```bash
python scripts/eval/benchmark_jsonl.py \
  --input data/eval/gec/rlc-annotated.jsonl \
  --rules rules \
  --profile default \
  --mode isolated-batch \
  --batch-size 5000 \
  --output reports/eval/rlc-annotated-isolated.json
```

`isolated-batch` preserves each document boundary exactly and now uses protocol-v1 `check-jsonl` by default: single-line and multi-line records share one checker process per chunk without flattening Markdown, HTML, code fences, or cross-line syntax. Use `--isolated-protocol legacy-lines` only for older compatible checker adapters; that fallback keeps the former `check-lines`/per-record behavior. This is the preferred precision mode, and `--batch-size` bounds requests per streaming process.

Exploratory joined-document mode remains available:

```bash
python scripts/eval/benchmark_jsonl.py \
  --input data/eval/gec/rlc-annotated.jsonl \
  --rules rules \
  --profile default \
  --mode batch \
  --batch-size 500 \
  --output reports/eval/rlc-annotated-batch.json
```

`batch` joins each chunk into one multi-line document. Document context, line-sensitive rules, headings, and suppression ranges can therefore cross record boundaries. Use it for exploratory ranking, not final precision claims. `per-record` remains the simplest exact smoke mode, while `isolated-batch` provides the same record isolation with much lower morphology startup overhead.

When a compiled binary exists, avoid `cargo run` overhead:

```bash
cargo build
python scripts/eval/benchmark_jsonl.py \
  --input data/eval/spelling/ruspellgold.jsonl \
  --checker-bin target/debug/orthos \
  --rules rules \
  --profile default \
  --mode per-record
```

When you want the benchmark to use the exact cargo contract without compiling first, pass the wrapper:

```bash
python scripts/eval/benchmark_jsonl.py \
  --input data/eval/gec/lorugec.jsonl \
  --checker-bin scripts/eval/run_cargo_checker.py \
  --rules rules \
  --profile default \
  --mode per-record \
  --limit 50
```

The wrapper invokes:

```bash
cargo run --quiet -- check <file> --rules rules --format json --profile default
```

If `cargo` is unavailable, use a compiled binary or a fake checker for tests; the wrapper exits with a clear error instead of pretending the benchmark ran.

With the demo morphology lexicon:

```bash
python scripts/eval/benchmark_jsonl.py \
  --input data/eval/gec/rlc-annotated.jsonl \
  --checker-bin target/debug/orthos \
  --rules rules \
  --morph-lexicon data/lexicon/demo_morph.tsv \
  --profile strict \
  --mode per-record \
  --limit 500
```

Forward extra checker arguments with repeated `--checker-arg=...` values:

```bash
python scripts/eval/benchmark_jsonl.py \
  --input data/eval/gec/rlc-annotated.jsonl \
  --checker-bin target/debug/orthos \
  --rules rules \
  --checker-arg=--status=implemented \
  --checker-arg=--domain=orthography
```

For fail-closed CI thresholds and the machine-readable `gate` result, see [Benchmark release gates](EVALUATION_GATES.md).

## Audited diagnostic expectations

A diagnostic on a nominally clean corpus is only a false-positive *candidate*: the source sentence itself may contain an error. `benchmark_jsonl.py` accepts an optional strict TSV audit:

```text
record_id<TAB>rule_id<TAB>verdict<TAB>note
```

Allowed verdicts are `source_error`, `false_positive`, and `needs_review`:

```bash
python scripts/eval/benchmark_jsonl.py \
  --input data/eval/opencorpora-clean.jsonl \
  --audit-expectations data/eval/opencorpora_grammar_audit.tsv \
  --output data/eval/opencorpora-clean-report.json
```

The JSON report stores `source_diagnostic_audit` with counts by verdict, unaudited diagnostics, and missing expectations. A missing expectation is a deliberate drift signal: the audited behavior disappeared or its record/rule id changed.

## Report fields

The benchmark reports:

The terminal output starts with a developer-oriented breakdown. It shows overall detection and correction signals plus slices by dataset, domain, task/label, rule, and clean-vs-dirty status. Every rate carries support (numerator/denominator where defined, or precision/recall supports for F0.5); unavailable denominators render as `N/A`, and weak/strong/high-FP/high-FN rankings exclude slices with fewer than three samples/support observations so a one-example 100% slice is not promoted as a headline result. The same structure is stored under `developer_breakdown` in the JSON report. Add `--summary-markdown reports/eval/summary.md` for a standalone Markdown version.

This breakdown is deliberately single-run reporting, not a baseline comparator. To judge whether a change became more practical rather than merely more trigger-happy, read dirty recall together with precision proxy, corrected-target false-positive rate, clean-control trigger rate, and replacement accuracy when occurrence annotations make it evaluable.

- configuration block: input path, deterministic `dataset_sha256`, output path, mode, limit, rules path, profile, morphology lexicon, checker command, extra checker args;
- number of examples, expected dirty examples, expected clean examples, and token counts;
- diagnostics on source inputs;
- diagnostics per 1,000 source sentences and per 1,000 source tokens;
- diagnostics on corrected targets;
- diagnostics per 1,000 corrected-target sentences and per 1,000 corrected-target tokens;
- corrected-target false-positive sentence count and rate;
- false-positive diagnostics per 1,000 target tokens;
- strict source-record confusion metrics (`TP/FP/FN/TN`, precision, recall/sensitivity, specificity, FPR, FNR, F1, F0.5, balanced accuracy, accuracy, MCC) when an explicit correction/target labels record-level error presence;
- the existing source detection precision, recall, and F0.5 proxies (retained for backwards compatibility and still explicitly named as proxies);
- full issues by rule id plus top rule ids;
- issues and detected records grouped by dataset label;
- examples with unexpected diagnostics on corrected targets;
- label-domain hit rate for labels that can be mapped to rough rule domains;
- runtime summary with checker invocation count and average checker time;
- optional source-diagnostic audit counts, unaudited diagnostics, and missing expectations.

The legacy `source_detection_*_proxy` fields remain proxies, not exact GEC metrics. `source_record_detection` is a different, strictly record-level binary task: a source is positive when it differs from an explicit primary correction/target, and any emitted source diagnostic predicts positive. Records without an explicit reference are excluded. This makes TN and TN-dependent metrics meaningful for the record task, but a TP only means “some diagnostic was emitted on a reference-dirty record”; it does **not** prove the diagnostic matched the intended edit.

`source_exact_rule_expectations` and `source_occurrence_expectations` are separate scoring layers. Exact-rule overall TP/FP/FN count record-rule pairs, but overall TN is `null` because the report does not enumerate a global universe of possible rule IDs. A concrete `by_rule` entry does have TN: every exact-contract record is one binary opportunity for that specific rule. Occurrence/span scoring never invents negative spans, so occurrence TN, specificity, FPR, balanced accuracy, ordinary accuracy, and MCC are `null`; precision, recall/sensitivity, FNR, F1, and F0.5 remain defined when their own denominators exist. Undefined denominators are always emitted as JSON `null`.

The label-domain hit rate is intentionally coarse: it maps labels to domains such as `orthography`, `punctuation`, `grammar`, and `style`, then checks whether any fired rule belongs to the same broad domain. See `docs/evaluation-methodology.md` before using these numbers in public quality claims. Semantic task coverage is reported separately in [Evaluation taxonomy and coverage](EVALUATION_COVERAGE.md).

## Dataset regression fixtures

Curated dataset records live in `testdata/fixtures/eval/gec_dataset_regressions.jsonl`
and are executed by `tests/dataset_regressions.rs` (`cargo test --test dataset_regressions`).
Each record keeps the benchmark JSONL schema (`input`, `correction`, `targets`,
`edits`, `labels`) and adds an `expectations` object:

- `correction_silent_rules` — rules that must not fire on the corrected target
  (overrides the default guarded set; precision side);
- `input_must_trigger` — rules that must fire on the erroneous input
  (recall claims);
- `input_must_not_trigger` — rules that must stay silent even on the erroneous
  input.

Token morphology for these records is curated next to them in
`testdata/fixtures/eval/dataset_regressions_morph.tsv`. Adding a record means
adding its morphology in the same change, so a regression stays reproducible
without external dictionaries.

## Technical quality gate

IT-heavy text can use exact per-record expectations. Occurrence-level spans, duplicate rule occurrences, and complete TP/FN/FP dumps are specified in [EVALUATION-OCCURRENCES.md](EVALUATION-OCCURRENCES.md). `metadata.expected_rule_ids` contains the complete expected rule-id set; an empty list is a clean control. `--enforce-exact-expectations` fails when source diagnostics differ from that set or when a corrected target still produces diagnostics.

Run the complete local technical pipeline with:

```bash
python scripts/eval/run_technical_benchmark.py \
  --input /datasets/technical-prose \
  --checker-bin target/debug/orthos
```

The command first gates false positives on provenance-manifested clean prose, then creates deterministic single-error variants and gates exact detection on them.

## Fix quality gate

`metadata.expected_auto_fix` gives **dirty** records a separate exact repair contract. `true` means the real `orthos fix` result must equal the primary `correction` byte-for-byte; `false` keeps that dirty record advisory. Clean controls (`input == correction`) are evaluated too and do not need `expected_auto_fix`.

```bash
python scripts/eval/benchmark_fixability.py \
  --input testdata/fixtures/eval/technical_practical.jsonl \
  --checker-bin target/debug/orthos
```

The JSON report is the machine-readable CI result (`schema_version: 2`). `metrics.exact` reports dirty total, expected auto-fixable count, exact primary-target hits, expected-fix success rate, dirty unchanged, dirty changed to the wrong target, documented alternate-target matches, incorrect alternate corrections, clean preservation/overcorrection, and second-pass idempotence. A documented alternate target is recognized by exact string equality to another entry in `targets`, but an `expected_auto_fix: true` record still requires the primary `correction` exactly.

`metrics.proxy.detection_but_fix_did_nothing` is deliberately separate: it means a dirty record stayed unchanged while the fix machine payload contained applied/stage/skipped-fix evidence. The `fix` schema does not expose the complete raw diagnostic set, so this is a fix-workflow proxy, **not** diagnostic recall and not GEC precision/recall. No arbitrary text-diff score is labeled as GEC precision or recall.

`breakdowns` groups the same metrics only where the record has explicit metadata: by `dataset`, each `label`, `metadata.expected_rule_ids`, and `task`. Label/rule groups are multi-valued and can overlap; rule grouping uses the expected rule ids rather than inferred/fired rules. `gate.passed` is false and the command exits 2 for a failed required exact correction, any harmful edit to a clean control, or a non-idempotent second fix pass. Use `--skip-idempotence` only when the extra pass is intentionally omitted.

## Self-documentation quality gate

The repository's Russian documentation is also a real-Markdown regression corpus. This command requires zero `strict` diagnostics across `README.ru.md` and every `docs/**/*.ru.md` file:

```bash
python scripts/eval/run_self_doc_benchmark.py --checker-bin target/debug/orthos
```

It protects against regressions in fenced/indented code, lists, checklists, Markdown links, IT abbreviations, and mixed-script technical forms.

## Smoke tests

Importer and benchmark smoke tests use only tiny local fixtures:

```bash
python -m unittest tests.test_importers -v
```

If `pytest` is installed:

```bash
python -m pytest tests/test_importers.py
```

## Arch Linux setup

```bash
sudo pacman -S --needed rust cargo python jq parallel
```

No Python package installation is required for the current importers or benchmark script.

## GNU Parallel examples

Import all local archives in parallel:

```bash
parallel --halt now,fail=1 ::: \
  'python scripts/import/rlc_annotated.py --input /datasets/rlc-annotated-main.zip --output data/eval/gec/rlc-annotated.jsonl --part all' \
  'python scripts/import/lorugec.py --input /datasets/LORuGEC-main.zip --output data/eval/gec/lorugec.jsonl' \
  'python scripts/import/ruspellgold.py --input /datasets/RuSpellGold.zip --output data/eval/spelling/ruspellgold.jsonl'
```

Run small per-dataset benchmark samples in parallel after `cargo build`:

```bash
parallel --halt now,fail=1 ::: \
  'python scripts/eval/benchmark_jsonl.py --input data/eval/gec/rlc-annotated.jsonl --checker-bin target/debug/orthos --rules rules --profile default --limit 200 --output reports/eval/rlc-smoke.json' \
  'python scripts/eval/benchmark_jsonl.py --input data/eval/gec/lorugec.jsonl --checker-bin target/debug/orthos --rules rules --profile default --limit 200 --output reports/eval/lorugec-smoke.json' \
  'python scripts/eval/benchmark_jsonl.py --input data/eval/spelling/ruspellgold.jsonl --checker-bin target/debug/orthos --rules rules --profile default --limit 200 --output reports/eval/ruspellgold-smoke.json'
```

## Current caveats
- Full corpora are generated locally; they are not committed.
- LORuGEC redistribution terms are unclear in the prior inspected archive. Treat generated JSONL as local-only until license is explicit.
- RuSpellGold includes source-text copyright caveats despite Apache-2.0 dataset metadata.
- The checker is detection-first. Do not report correction F-scores from this pipeline as if they were full GEC quality.
- Benchmark reports examples with target diagnostics, but it cannot prove whether the reference is wrong or the checker is noisy without manual inspection.

## Practical manifested suite

For deterministic multi-fixture orchestration, structural corpus auditing, and instructions for adding a new JSONL slice, see [Practical evaluation suite and structural corpus audit](EVALUATION_SUITE.md). Structural gates are deliberately separate from detector quality gates, so real FP/FN cases may remain in the corpus.
