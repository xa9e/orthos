# Evaluation methodology

**English** | [Русский](evaluation-methodology.ru.md)

The evaluation pipeline measures **deterministic diagnostics** emitted by `orthos` on normalized Russian correction datasets. It does not train models and it does not score generated corrections.

## Current benchmark contract

Input is normalized JSONL produced by `scripts/import/`:

```json
{
  "id": "dataset/local-id",
  "dataset": "rlc-annotated|lorugec|ruspellgold|custom",
  "source_file": "original member or local path",
  "input": "source sentence expected to contain an issue",
  "correction": "single corrected target when available",
  "targets": ["one or more corrected targets"],
  "edits": [],
  "labels": [],
  "metadata": {}
}
```

Dataset-specific data must stay in `metadata`, `labels`, or `edits`; new importers must not add ad-hoc top-level keys. That stability matters because benchmark scripts, CI fixtures, and downstream reports consume the same shape.

`data/dataset-registry.json` records the local archive names, importer commands, output paths, licensing status, and limitations for the supported datasets. The registry is operational metadata, not a scoring definition and not a license grant.

## What the benchmark can measure now

`scripts/eval/benchmark_jsonl.py` runs the checker on `input` sentences and on corrected targets, then reports:

- configuration: benchmark mode, input/output path, checker command, profile, rules path, morphology lexicon, extra checker args;
- example, token, and expected dirty/clean counts;
- diagnostics on source inputs;
- diagnostics on corrected targets;
- diagnostics per 1,000 sentences;
- diagnostics per 1,000 tokens;
- corrected-target false-positive sentence rate;
- corrected-target false-positive diagnostics per 1,000 target tokens;
- examples with unexpected diagnostics on corrected targets;
- strict **record-level binary detection** when a record has an explicit correction/target: TP/FP/FN/TN plus precision, recall/sensitivity, specificity, FPR, FNR, F1, F0.5, balanced accuracy, accuracy, and MCC;
- a **recall proxy**: dirty source examples with at least one diagnostic divided by dirty source examples;
- a **precision proxy**: detected dirty source examples divided by detected dirty source examples plus corrected-target false-positive sentences;
- **F0.5 proxy** over the two legacy proxy values;
- exact expected-rule scoring for `metadata.expected_rule_ids`, with TP/FP/FN overall and a real TN only for per-rule rows where every evaluated exact-contract record is an enumerated binary opportunity;
- occurrence/span TP/FP/FN and positive-class metrics for `metadata.expected_issues`, without fabricated negative spans;
- coarse label-domain hit rate for labels that can be mapped to `orthography`, `punctuation`, `grammar`, or `style`;
- full issues by rule id;
- issues by dataset label;
- detected records by dataset label;
- runtime summary: total seconds, checker seconds, checker invocation count, average checker milliseconds.

These numbers are suitable for regression tracking and for answering: “Did this rule change make the checker noisier or less responsive on known examples?”

## Exact `fix` outcome evaluation

Correction quality is evaluated separately by `scripts/eval/benchmark_fixability.py`; it does not reinterpret the diagnostic proxy metrics above. The fix benchmark runs the real `fix`/`fix-tree` machine interface over both dirty records and clean controls, compares final text to the primary correction by exact string equality, checks harmful clean edits, and by default runs a second pass for idempotence. Documented alternate targets are also exact string matches and are reported separately from an incorrect alternate correction.

These are outcome counts/rates, not M2/ERRANT edit alignment. In particular, an arbitrary text diff is never called GEC precision or recall. The only detection-like fix metric is explicitly named a proxy because it is inferred from applied/stage/skipped-fix evidence rather than the complete raw diagnostic set. Breakdowns use explicit dataset/label/task fields and `metadata.expected_rule_ids`; no fired-rule attribution is invented.

## What the benchmark cannot measure yet

The current diagnostics are not a full GEC scorer. Specifically:

- it does not compute exact M2/ERRANT precision, recall, or F-scores;
- it does not align checker spans to source edit spans across datasets that lack `metadata.expected_issues`;
- it verifies replacement correctness only for occurrence contracts that provide `replacement_any_of` or a reconstructible clean target, not across all datasets;
- it does not handle multi-reference scoring beyond choosing the first available target for corrected-target false-positive checks;
- outside exact-rule/occurrence contracts, it does not distinguish “right sentence, wrong rule id” from “right broad domain” except through the weak label-domain hit rate;
- it does not estimate severity, user-visible usefulness, or explanation quality;
- it does not resolve whether a corrected-target diagnostic indicates a noisy checker, an imperfect reference, or a valid issue outside the dataset annotation scope.

The three legacy proxy metrics are intentionally named as proxies. They mix source-record hits with corrected-target noise and must not be presented as a canonical GEC confusion matrix.

The newer confusion metrics are deliberately split by evaluation unit. `source_record_detection` is a binary record classifier against explicit reference equality/difference; it can define all four cells, but a TP does not prove the right error was found. Exact-rule overall scoring has no global TN because the set of all possible absent rule IDs is not enumerated; only a concrete per-rule row has a meaningful TN across exact-contract records. Occurrence scoring has no TN because gold data enumerates positive spans rather than negative-span opportunities. For every metric, a zero denominator produces `null`, never a cosmetically convenient zero. Accuracy is emitted only where all four binary cells belong to a meaningful enumerated universe; MCC is emitted only when its denominator is non-zero.

## Dataset-specific caveats

### RLC-GEC / rlc-annotated

RLC sentence rows include corrected text and annotations. `annotations.csv` has token-boundary `start`/`end` fields, but checker diagnostics currently use textual positions. Exact span scoring therefore needs a future alignment layer.

`rlc_test.csv` contains edit rows; the importer groups them into sentence-pair records to avoid duplicate benchmark examples.

### LORuGEC

The workbook source preserves rule metadata and grammar sections. Those labels are useful for coarse grouping, but spreadsheet rows do not provide source spans. The M2 files do provide token spans, but they carry less rule metadata than the workbook. Choose the source deliberately:

- `--source xlsx` for metadata-rich rule and section analysis;
- `--source m2` for token-span-oriented future scoring work.

No explicit redistribution license was present in the referenced archive metadata, so full raw files and generated full JSONL dumps should remain local-only unless maintainers publish clear terms.

### RuSpellGold

RuSpellGold is mostly useful for spelling/orthography false-positive and recall smoke checks. It has source/correction pairs and domains, but no detailed labels or edit spans. The importer assigns the coarse label `spelling`.

The dataset metadata indicates Apache-2.0, while the README also warns that underlying source-text copyrights remain with original authors or publishers. Keep full normalized dumps out of the repository by default.

### Generic pair files

`gec_pairs_to_jsonl.py` is for tiny ad-hoc TSV/CSV files. It has no native labels, spans, domains, or provenance beyond the configured columns. Use dataset-specific importers when available.

## Avoiding overfitting

Rules must not be shaped to memorize benchmark sentences. Practical guardrails:

- inspect false positives on corrected targets before celebrating source hits;
- inspect `unexpected_target_diagnostic_examples`, not only aggregate rates;
- prefer broad linguistic conditions over literal sentence fragments;
- keep fixture examples tiny and representative, not exhaustive;
- add counterexamples when adding rules;
- review top corrected-target rule ids after every detector/rule change;
- do not tune thresholds against one dataset without checking at least one other dataset family;
- separate `implemented`, `planned`, and `research` rules in the corpus so aspirational taxonomy does not pollute release metrics.

## CI fixture policy

CI should run only tiny committed fixtures under `testdata/fixtures/import/`. Full third-party archives and generated JSONL files stay out of Git by default:

```text
data/eval/
reports/eval/
```

Recommended CI checks:

```bash
python -m pytest tests/test_importers.py
python -m compileall -q scripts tests
cargo fmt -- --check
cargo test
cargo run -- validate --rules rules
cargo run -- test-examples --rules rules
```

When `pytest` is unavailable, run the importer scripts directly against fixtures and then run the benchmark with a fake checker or compiled local binary.

## Interpreting proxy metrics

A good release should usually have:

- stable or improving source recall proxy;
- low corrected-target diagnostics per 1,000 tokens;
- low false-positive target sentence rate;
- no sudden spike in one rule id on corrected targets;
- runtime movement explained by a deliberate detector change.

A bad release often looks like a recall jump paired with a corrected-target false-positive spike. That means the checker got louder, not necessarily smarter.

## Comparing baseline and candidate reports

Use `scripts/eval/compare_benchmark_reports.py` to compare two JSON benchmark reports without pinning the comparator to a particular report schema. It recursively discovers numeric/null metric leaves, recognizes `dataset`, `domain`, `label`, `task`, and `rule` slices when those dimensions are present in mappings or list records, and keeps added/removed slices explicit.
Opaque arrays without stable slice identity are not interpreted as metric series, so span coordinates, commands, and diagnostic payloads do not flood the diff; list-based breakdowns remain supported when records carry explicit `dataset/domain/label/task/rule` identity.

A typical baseline -> candidate -> compare workflow is:

```bash
# 1. Produce and keep a report from the baseline revision.
python scripts/eval/benchmark_jsonl.py \
  --input data/eval/sample.jsonl \
  --output reports/eval/baseline.json \
  [the same checker/profile arguments used for the candidate]

# 2. On the candidate revision, run the identical benchmark contract.
python scripts/eval/benchmark_jsonl.py \
  --input data/eval/sample.jsonl \
  --output reports/eval/candidate.json \
  [the same checker/profile arguments used for the baseline]

# 3. Compare. Human-readable output goes to the terminal; JSON is for CI/artifacts.
python scripts/eval/compare_benchmark_reports.py \
  reports/eval/baseline.json reports/eval/candidate.json \
  --json-out reports/eval/diff.json \
  --top-n 20
```

`absolute_delta` is `candidate - baseline`. `relative_delta` is `(candidate - baseline) / abs(baseline)`; it is `0` when both values are zero and `null` when the baseline is zero but the candidate changed. Missing and JSON `null` values are retained as `unavailable` comparisons rather than silently dropped.

The comparator infers common quality directions conservatively: precision/recall/F-scores/accuracy-style metrics are higher-is-better, while FP/FPR/false-positive/error-rate/latency-style metrics are lower-is-better. An unknown changed metric is `unavailable` rather than being guessed. Override or extend direction inference with a glob when needed:

```bash
python scripts/eval/compare_benchmark_reports.py baseline.json candidate.json \
  --direction '*custom_quality*=higher' \
  --direction '*custom_cost*=lower'
```

The terminal summary has an explicit tradeoff section when recall improves while precision, FP, or FPR regress in the same scope. The JSON diff also contains deterministic `overall`, per-dimension `breakdown`, `slice_changes`, `top_regressions`, `top_improvements`, `tradeoffs`, and the complete ordered `comparisons` list.

For CI, thresholds can be supplied directly. Exit code `2` means the comparison gate failed; the JSON diff is still written and contains the exact checks/failures:

```bash
python scripts/eval/compare_benchmark_reports.py baseline.json candidate.json \
  --json-out reports/eval/diff.json \
  --max-absolute-regression '*precision*=0.01' \
  --max-absolute-regression 'fp=0' \
  --max-relative-regression '*fpr*=0.05'
```

A versioned gate file is more convenient for a committed CI policy:

```json
{
  "schema_version": 1,
  "fail_on_regression": true,
  "max_absolute_regression": {
    "*precision*": 0.01,
    "*recall*": 0.01,
    "fp": 0
  },
  "max_relative_regression": {
    "*fpr*": 0.05
  }
}
```

```bash
python scripts/eval/compare_benchmark_reports.py baseline.json candidate.json \
  --json-out reports/eval/diff.json \
  --gate-config path/to/report-comparison-gate.json
```

With `fail_on_regression`, every inferred regression must either have no regression at all or be covered by a passing allowance threshold. Threshold-only mode gates only matching metrics. A threshold that matches no metric, or a matched metric that is missing/null when the threshold needs a value, fails closed.
