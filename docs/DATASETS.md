# Evaluation datasets

**English** | [Русский](DATASETS.ru.md)

The evaluation layer normalizes external Russian GEC/spellcheck datasets into one local JSONL schema and keeps full third-party corpora out of the repository unless redistribution is explicitly safe.

## Dataset registry

Machine-readable dataset metadata lives in:

```text
data/dataset-registry.json
```

The registry records, per dataset:

- dataset name;
- expected local archive name;
- source URL/name;
- license and usage status;
- importer command template;
- normalized output path;
- recommended benchmark mode;
- observed external counts from the prior attached archives;
- fixture counts and known limitations.

The registry is intentionally JSON, not YAML, so orchestration scripts can read it with Python stdlib only. It is **not** a downloader and it must not be treated as a license grant.

Run a registered local archive end to end:

```bash
python scripts/eval/run_benchmark.py \
  --dataset lorugec \
  --archive /datasets/LORuGEC-main.zip \
  --checker-bin target/debug/orthos \
  --rules rules \
  --limit 100 \
  --report-dir reports/eval
```

If the three known archives are in `~/Downloads`, they can be used directly:

```bash
for item in \
  "lorugec:$HOME/Downloads/LORuGEC-main.zip" \
  "rlc-annotated:$HOME/Downloads/rlc-annotated-main.zip" \
  "ruspellgold:$HOME/Downloads/RuSpellGold.zip"
do
  dataset=${item%%:*}
  archive=${item#*:}
  python scripts/eval/run_benchmark.py --dataset "$dataset" --archive "$archive" \
    --checker-bin target/debug/orthos --rules rules --profile strict --limit 100
done
```

Dry-run the commands without importing or benchmarking:

```bash
python scripts/eval/run_benchmark.py \
  --dataset rlc-annotated \
  --archive /datasets/rlc-annotated-main.zip \
  --dry-run
```

## Normalized JSONL schema

Every importer writes one JSON object per line:

```json
{
  "id": "dataset-local-id",
  "dataset": "rlc-annotated|lorugec|ruspellgold|...",
  "source_file": "relative/original/file/path",
  "input": "incorrect or source sentence",
  "correction": "single corrected sentence if available",
  "targets": ["one or more corrected references if available"],
  "edits": [],
  "labels": [],
  "metadata": {}
}
```

Rules:

- `input` is required.
- `correction` may be empty when only labels/spans exist.
- `targets` contains available corrected references.
- `labels` preserves source labels/rules where available.
- `metadata` stores dataset-specific fields. Do not add dataset-specific top-level keys.

Diagnostic corpora may additionally use occurrence-level expectations:

```json
"metadata": {
  "expected_issues": [
    {
      "start": 18,
      "end": 32,
      "rule_ids_any_of": ["ru.grammar.preposition_government_basic"],
      "replacement_any_of": ["приказу"],
      "external_label": "adp_government_case"
    }
  ],
  "span_unit": "utf8_bytes"
}
```

`start`/`end` are **UTF-8 byte offsets**, exactly like Orthos `Span`. `rule_ids_any_of` and
`replacement_any_of` are optional: external datasets may provide a trustworthy location and
phenomenon label before a safe one-to-one Orthos rule mapping exists. An empty `expected_issues`
list is an explicit clean control.

## Repository policy

Do **not** vendor full third-party datasets into this repository by default.

Preferred workflow:

```text
external archive -> scripts/import/* -> local data/eval/*.jsonl -> scripts/eval/benchmark_jsonl.py
```

Generated evaluation outputs are ignored by `.gitignore`:

```text
data/eval/
reports/eval/
```

Tiny fixtures used by importer tests live under:

```text
testdata/fixtures/import/
```

The committed fixture suite also builds temporary ZIP archives in tests, so archive-aware import paths are checked without committing raw full corpora.

## Snapshot note

The repository still contains only tiny committed fixtures under `testdata/fixtures/import/`; full third-party corpora are not vendored. During the 2026-08-20 integration pass the current public GERA, RuBLiMP, and SyntErr sources were imported end to end to verify the counts recorded below. RULEC-GEC was not downloaded because its upstream repository requires a signed User Agreement before the annotated corpus is supplied. Rerun importers against fresh upstream data rather than treating these counts as permanent constants.

## Dataset source catalog

Source-specific import commands, provenance, licensing notes, and observed counts are maintained in [DATASET-SOURCES.md](DATASET-SOURCES.md).

## Generic pair importer
For ad-hoc TSV/CSV sentence pairs without useful metadata:

```bash
python scripts/import/gec_pairs_to_jsonl.py input.tsv data/eval/gec/custom.jsonl \
  --dataset custom \
  --delimiter $'\t' \
  --source-col 0 \
  --target-col 1 \
  --label grammar
```

Prefer dataset-specific importers when source labels, spans, domains, or rule metadata exist.
## Candidate future datasets

EACL 2024 multi-reference Russian GEC, additional independently corrected Russian treebanks for clean controls, and MultiGEC-style multilingual benchmarks remain candidates. New sources should be added only with explicit provenance, licensing notes, deterministic importers, and regression fixtures.
