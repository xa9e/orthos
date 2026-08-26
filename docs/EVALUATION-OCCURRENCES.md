# Occurrence-level diagnostic evaluation

**English** | [Русский](EVALUATION-OCCURRENCES.ru.md)

This layer complements record-level `metadata.expected_rule_ids`. It is intended for diagnostic
corpora where one sentence may contain several occurrences of the same rule or where span quality
matters independently from rule-family recall.

## Gold schema

```json
"metadata": {
  "expected_issues": [
    {
      "start": 18,
      "end": 32,
      "rule_ids_any_of": ["ru.grammar.preposition_government_basic"],
      "replacement_any_of": ["приказу"],
      "span_tolerance": 0,
      "external_label": "adp_government_case"
    }
  ],
  "span_unit": "utf8_bytes"
}
```

`start` and `end` are UTF-8 byte offsets, matching Rust `Span`. A zero-width range is allowed for
insertions. `rule_ids_any_of` and `replacement_any_of` are optional. External corpora may therefore
contribute trustworthy occurrence locations before Orthos has a one-to-one taxonomy mapping.
`external_label`, `generator`, `phenomenon`, and other provenance keys are retained but do not by
themselves force an Orthos rule match.

An empty `expected_issues` array is an explicit clean control. Absence of the key means the record
has no occurrence-level contract and is excluded from occurrence scoring.

## Matching

The evaluator performs one-to-one bipartite matching between gold occurrences and emitted Orthos
diagnostics. The matching contract is layered rather than all-or-nothing:

1. **location** — the diagnostic byte span overlaps the gold span, is compatible with a zero-width
   insertion, or falls within `span_tolerance`;
2. **rule** — when `rule_ids_any_of` is present, the emitted rule belongs to that set;
3. **replacement** — when `replacement_any_of` is present, the emitted replacement either equals a
   listed local replacement or, for a wider diagnostic span, applying the diagnostic edit to the
   corrupted input reconstructs one of the clean targets exactly.

One-to-one assignment prefers exact spans, then correct rule, then a correct replacement, then the
smallest span distance. Each diagnostic can satisfy only one gold occurrence and each gold occurrence
can consume only one diagnostic. Therefore two identical rule IDs at different locations remain two
independent expectations.

Strict TP/FN/FP use **location + rule**. Replacement quality is reported separately, so a detector
that correctly identifies `Для человеком` as government conflict but cannot synthesize `человека`
is a detection TP and a replacement error rather than an artificial FN+FP pair. The report exposes:

- location TP/FP/FN plus precision, recall/sensitivity, FNR, F1, and F0.5;
- rule accuracy conditional on a location match;
- strict location+rule TP/FP/FN plus precision, recall/sensitivity, FNR, F1, and F0.5;
- replacement accuracy conditional on strict matches with a gold replacement contract;
- clean-control counts and per-rule/external-label breakdowns.

Occurrence annotation enumerates gold positive spans, not every possible negative span. Therefore occurrence `tn` (and `location_tn`) is `null`, not zero. Specificity, FPR, balanced accuracy, ordinary accuracy, and MCC are consequently `null` at occurrence level and in occurrence `by_rule` rows. This is intentional: treating every unannotated character range as a TN would create a meaningless, arbitrarily huge denominator. Undefined precision/recall/F-scores are also serialized as JSON `null`.

The ordinary JSON report keeps only a small sample of FN/FP examples for readability.

## Complete diagnostic dumps

Use `--diagnostic-dump-dir` to write the complete untruncated occurrence audit:

```bash
python scripts/eval/benchmark_jsonl.py \
  --input data/eval/diagnostic/rublimp.jsonl \
  --checker-bin target/debug/orthos \
  --mode isolated-batch \
  --diagnostic-dump-dir reports/eval/rublimp-diagnostics \
  --output reports/eval/rublimp.json
```

The directory contains:

```text
tp.jsonl
fn.jsonl
fp.jsonl
by-rule.csv
paired-differential.jsonl  # when paired_differential records are present
```

Registered datasets with `occurrence_expectations: true` automatically default to
`<report-dir>/<dataset>-diagnostics` when launched through `scripts/eval/run_benchmark.py`.

## Paired differential corpora

RuBLiMP and SyntErr records also keep the clean target alongside the corrupted input. This enables
a differential analysis independent of absolute baseline noise:

```text
Dclean = diagnostics(clean)
Dbad   = diagnostics(corrupted)
delta  = Dbad - Dclean
```

The benchmark also computes a paired differential. For every `paired_differential` record it builds
rule-ID multisets on corrupted and clean sides and subtracts the clean baseline.
`introduced_rule_counts` therefore contains diagnostics introduced only by the perturbation. For
mapped examples, `mapped_pair_recall` requires at least one expected Orthos rule to appear in that
delta rather than merely firing on both sentences. The complete per-record delta is written to
`paired-differential.jsonl`.

A paired source is **not** automatically an exact-occurrence source. Importers expose an
`expected_issues` entry only when they can prove a local alignment. Nonlocal RuBLiMP mutations and
wide two-sided SyntErr punctuation changes stay in the paired corpus but do not receive fabricated
single spans.

## Rule mappings

External labels and Orthos rules are separate namespaces. Mapping files live under
`data/eval/mappings/` and are deliberately conservative. A mapping is added only when the current
Orthos rule has the same diagnostic contract as the external phenomenon. Broad labels stay
external rather than being forced into a nearby rule family.

A local gold span can also remain external-only when the correction depends on information absent
from the sentence. For example, first/second-person past-tense gender (`я/ты ... пришёл/пришла`)
is not locally observable from the pronoun. Importers may therefore keep the occurrence and clean
target while omitting `rule_ids_any_of`; an audit metadata field should explain that suppression.
`--mapped-only` must filter after such row-level observability checks.

This prevents circular evaluation: third-party generators define the perturbation, while Orthos
rule implementations remain independent consumers of that evidence.
