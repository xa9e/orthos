# Benchmark release gates

**English** | [Русский](EVALUATION_GATES.ru.md)

`benchmark_jsonl.py` can turn an evaluation run into a fail-closed CI gate while
still writing the complete JSON report. Thresholds are explicit command-line
inputs; Orthos deliberately does not invent one universal quality number for
unrelated datasets or domains.

## Thresholds

A gate may require any combination of:

- `--gate-min-examples N` — minimum evaluated records;
- `--gate-min-dirty-examples N` — minimum dirty source records contributing to
  recall claims;
- `--gate-min-recall-proxy P` — minimum record-level source recall proxy;
- `--gate-min-precision-proxy P` — minimum precision proxy;
- `--gate-min-f0-5-proxy P` — minimum F0.5 proxy;
- `--gate-max-fp-diagnostics-per-1000-target-tokens N` — maximum diagnostics on
  corrected targets per 1,000 target tokens;
- `--gate-max-fp-target-sentence-rate P` — maximum fraction of corrected target
  records that still receive at least one diagnostic.

Probability thresholds accept values in `[0, 1]`; count/rate ceilings must be
non-negative. A requested metric that is undefined for the dataset fails the
gate instead of being silently skipped. For example, a clean-only corpus has no
recall proxy, so do not request a recall threshold on that corpus.

`--enforce-exact-expectations` participates in the same gate. It requires every
record to carry `metadata.expected_rule_ids`, exact source rule-id matches, and
quiet corrected targets.

For partially annotated data, `--enforce-partial-rule-contract` checks only
declared `expectations.input_must_trigger`, `input_must_not_trigger` and
`correction_silent_rules` obligations. Other rules and unannotated rows do not
affect this check. It fails with exit code 2 if any obligation is violated or
if the evaluated slice has no obligations. The JSON report lists every
violation under `partial_rule_contract.failures`. Without this option, those
results remain observational.

## CI example

Keep approved corpus-specific thresholds in CI/release configuration and make
missing values an error in the shell itself:

```bash
python scripts/eval/benchmark_jsonl.py \
  --input data/eval/gec/rlc-annotated.jsonl \
  --checker-bin target/release/orthos \
  --rules rules \
  --morph-lexicon data/lexicon/opencorpora.bincache \
  --profile strict \
  --mode isolated-batch \
  --batch-size 5000 \
  --gate-min-examples "${ORTHOS_GATE_MIN_EXAMPLES:?}" \
  --gate-min-dirty-examples "${ORTHOS_GATE_MIN_DIRTY_EXAMPLES:?}" \
  --gate-min-recall-proxy "${ORTHOS_GATE_MIN_RECALL:?}" \
  --gate-min-precision-proxy "${ORTHOS_GATE_MIN_PRECISION:?}" \
  --gate-min-f0-5-proxy "${ORTHOS_GATE_MIN_F05:?}" \
  --gate-max-fp-diagnostics-per-1000-target-tokens "${ORTHOS_GATE_MAX_FP_PER_1K:?}" \
  --gate-max-fp-target-sentence-rate "${ORTHOS_GATE_MAX_FP_SENTENCE_RATE:?}" \
  --output reports/eval/release-gate.json
```

A failed threshold returns exit status `2`, after the report is written. Runtime
or checker failures remain execution errors rather than quality-gate failures.
The JSON `gate` object records whether the gate was enabled, every comparator,
actual value, threshold, pass/fail result, and actionable failure messages.

## Versioned gate config

Use `--gate-config PATH` to version thresholds with a corpus. Schema version 1
accepts the threshold fields above plus `dataset_sha256`, `expected_profile`,
`expected_mode`, `expected_isolated_protocol`, `enforce_exact_expectations`, `enforce_partial_rule_contract`, `exact_domains`, and `exact_rules`.
Dataset/profile/mode/transport pins are comparisons, not silent runtime overrides. Explicit
CLI threshold flags override the corresponding aggregate threshold from JSON.
`exact_domains` can independently require minimum expected rule occurrences,
precision, recall, and F0.5 for each exact-expectation rule domain. `exact_rules`
uses the same threshold keys for individual rule ids, so a regression in one
grammar/orthography/punctuation rule cannot be hidden by stronger sibling rules.

The repository's curated technical contract is pinned in
`testdata/fixtures/eval/technical_practical.release-gate.json`. Its dataset hash,
319-record/178-dirty sample floors, exact expectations, strict profile,
`isolated-batch` + `jsonl` transport, aggregate 1.0 precision/recall/F0.5 proxies, domain-specific exact floors for grammar/orthography/punctuation, and zero corrected-target false-positive ceilings are executable regression claims:

```bash
python scripts/eval/benchmark_jsonl.py   --input testdata/fixtures/eval/technical_practical.jsonl   --checker-bin target/release/orthos   --rules rules   --morph-lexicon data/lexicon/opencorpora.bincache   --profile strict   --mode isolated-batch   --gate-config testdata/fixtures/eval/technical_practical.release-gate.json   --output reports/eval/technical-practical-release-gate.json
```

Unknown config keys, unsupported schema versions, invalid thresholds, dataset
hash drift, profile/mode drift, or transport drift all fail closed.

Every JSON report also records `configuration.dataset_sha256`, even when no gate
config is supplied. Store that digest with benchmark comparisons so two reports
can be proven to have evaluated identical normalized corpus bytes.

Per-rule gate example:

```json
{
  "schema_version": 1,
  "exact_rules": {
    "ru.grammar.example_rule": {
      "min_expected_rule_occurrences": 20,
      "min_precision": 0.98,
      "min_recall": 0.95
    }
  }
}
```

## Local contract preflight

The same Python test step used by CI also checks that registered dataset
orchestration metadata is complete and that every versioned `*.release-gate.json`
still matches its sibling JSONL hash, sample floors, exact-expectation coverage,
and record identities:

```bash
python -m pytest -q tests/dev_tools/test_evaluation_assets.py tests/dev_tools/test_benchmark_exact_rule_gate.py
```

This preflight is deterministic and requires no dataset download, network access,
wall-clock assumptions, or filesystem ordering. Run it when adding a rule-specific
gate or changing a curated evaluation fixture.

## Choosing thresholds

Establish thresholds from a reviewed baseline on a pinned dataset, Orthos build,
rule corpus, morphology release, profile, and benchmark mode. Use
`isolated-batch` or `per-record` for release claims; joined `batch` mode allows
cross-record document context and is intended for exploration.

Use sample-size floors together with quality thresholds. Without
`--gate-min-examples` and, for recall, `--gate-min-dirty-examples`, a filtered or
truncated dataset could accidentally make a small slice look healthier than the
approved benchmark.

For clean-corpus precision audits, gate only false-positive metrics and a sample
floor. For curated exact regressions, prefer `--enforce-exact-expectations` in
addition to aggregate thresholds. The proxy metrics are still not ERRANT/M2
scores; see [Evaluation methodology](evaluation-methodology.md) before making
public comparative claims.
