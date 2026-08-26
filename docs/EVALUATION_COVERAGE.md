# Evaluation taxonomy and coverage

**English** | [Русский](EVALUATION_COVERAGE.ru.md)

Aggregate benchmark scores answer whether diagnostics improved; they do not answer which linguistic and technical tasks the benchmark actually exercises. `scripts/eval/taxonomy_coverage.py` provides that semantic inventory without running the checker or recomputing benchmark metrics.

The stable high-level families live in `data/evaluation-task-taxonomy.json`. They intentionally are **not** a 1:1 copy of rule ids. A case or rule may belong to more than one family (for example numeral agreement is both a numeral and an agreement concern), while some implementation rules need no dedicated task-family mapping. `clean_hard_negatives` and `correction_fix` are cross-cutting evaluation slices rather than linguistic domains.

The report counts cases, positives and clean controls per family; explicit rule expectation coverage; nearly empty task families; uncovered implemented rules; cases and covered rules that map to no task family; labels outside the known taxonomy/context vocabulary; tiny task/polarity and task/dataset slices; and coarse distribution imbalance. Rule coverage comes only from explicit fixture contracts: `metadata.expected_rule_ids`, `expectations.input_must_trigger`, `input_must_not_trigger`, and `correction_silent_rules`. Observed diagnostics, TP/FP/FN math, duplicate/schema checks, and generic structural auditing are deliberately out of scope.

Run the repository fixtures and keep both views:

```bash
python scripts/eval/taxonomy_coverage.py \
  --json-output reports/eval/taxonomy-coverage.json
```

Human-readable output goes to stdout; the JSON file contains the complete rule lists and slice details. `--format json` emits the same machine report on stdout. `--input PATH` may be repeated for an explicit suite, and `--input-dir DIR` recursively discovers `*.jsonl` fixtures.

With no input flags, the checker recursively scans `testdata/fixtures/eval`. New eval fixtures can therefore be cherry-picked into that tree without editing the checker. If a new label is intentionally auxiliary rather than a task signal, add a narrow pattern to `known_context_label_patterns`; if it represents a stable benchmark task, map it in a family instead. Keep the families high-level and resist encoding every dataset-specific label or every rule id.

A `positive` is inferred first from exact/explicit source expectations, then from a changed source/correction pair or edits. An exact empty `metadata.expected_rule_ids` is a clean control; unchanged source/correction pairs and explicit clean/false-positive labels are also controls. Cases that cannot be classified remain visible as `unclassified` rather than being silently forced into a side.
