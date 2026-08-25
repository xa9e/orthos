# Dataset source catalog

This companion to [DATASETS.md](DATASETS.md) records source-specific import, provenance, licensing, and observed upstream counts. Full third-party corpora are not vendored.


### RLC-GEC / `rlc-annotated`

Expected local archive:

```text
rlc-annotated-main.zip
```

Source files expected by the importer:

```text
LICENSE
README.md
documents.csv
sentences.csv
annotations.csv
rlc_test.csv
```

License / redistribution:

- The prior archive contained an MIT License file.
- Redistribution is allowed under MIT terms, but the default project policy still avoids committing the full corpus.

Schema and counts in the previously inspected archive:

- `documents.csv`: 2,004 documents.
- `sentences.csv`: 31,519 sentence rows with `text`, `corrected`, `status`, document linkage.
- `annotations.csv`: 41,410 edit annotations with `tag`, `quote`, `correction`, token-boundary `start`/`end`, and `annotation_source`.
- `rlc_test.csv`: 519 edit rows; grouped importer output has 216 unique sentence pairs.

Importer behavior:

- The importer accepts either an unpacked directory or a local ZIP archive.
- Main sentence records are emitted from `sentences.csv` and enriched with grouped annotations from `annotations.csv` plus document metadata.
- By default, unchanged sentence pairs are skipped; use `--keep-uncorrected` to keep clean controls.
- `--part all` appends grouped `rlc_test.csv` pairs.
- Missing expected CSV members fail with explicit file-member errors.

Command:

```bash
python scripts/import/rlc_annotated.py \
  --input /path/to/rlc-annotated-main.zip \
  --output data/eval/gec/rlc-annotated.jsonl \
  --part all
```

Observed default output on the previously attached archive with `--part all`: **16,512** normalized records.

### LORuGEC / `lorugec`

Expected local archive:

```text
LORuGEC-main.zip
```

Source files expected by the importer:

```text
README.md
LORuGEC.xlsx
LORuGEC.val.m2
LORuGEC.test.m2
```

License / redistribution:

- The referenced README asks users to cite the BEA 2025 paper.
- No explicit OSI-style license file was present in the prior inspected archive. Treat redistribution as unclear until maintainers publish explicit terms.
- Do not commit the full workbook or M2 files.

Schema and counts in the previously inspected archive:

- `LORuGEC.xlsx`: 960 data rows after the header.
- Workbook columns include rule name, rule definition, source URL, grammar section, base-model difficulty, incorrect sentence, corrected sentence, whether both sentences match, and `Prompt/Query` marker.
- `Prompt` rows map to validation: 348 rows.
- `Query` rows map to test: 612 rows.
- Grammar sections in the workbook: Spelling, Punctuation, Grammar, Semantics.
- `LORuGEC.val.m2`: 348 M2 blocks.
- `LORuGEC.test.m2`: 612 M2 blocks.

Importer behavior:

- The importer accepts either an unpacked directory or a local ZIP archive.
- Default mode reads `LORuGEC.xlsx` using stdlib XML parsing, not `pandas` or `openpyxl`, to preserve rule metadata without extra dependencies.
- XLSX source and correction sentences are detokenized before writing JSONL, so punctuation spacing artifacts such as `слово , слово .` do not dominate benchmark diagnostics.
- `--source m2` is available as a fallback when only M2 files are present.
- Spreadsheet rows without explicit spans create a pair-level edit note. M2 rows preserve span and correction fields.

Command:

```bash
python scripts/import/lorugec.py \
  --input /path/to/LORuGEC-main.zip \
  --output data/eval/gec/lorugec.jsonl
```

Fallback command:

```bash
python scripts/import/lorugec.py \
  --input /path/to/LORuGEC-main.zip \
  --source m2 \
  --output data/eval/gec/lorugec-m2.jsonl
```

Observed default output on the previously attached archive: **960** normalized records.

### RuSpellGold / `ruspellgold`

Expected local archive:

```text
RuSpellGold.zip
```

Source files expected by the importer:

```text
README.md
RuSpellGold.py
data/complete_test/test.json
data/aranea/split.json
data/literature/split.json
data/news/split.json
data/social_media/split.json
data/strategic_documents/split.json
```

License / redistribution:

- Dataset card declares `apache-2.0`.
- README also notes that copyright of texts from source publications/resources remains with original authors or publishers.
- Redistribution is broadly allowed under Apache-2.0 for the dataset package, but the source-text copyright caveat means the project should still avoid committing full normalized dumps by default.

Schema and counts in the previously inspected archive:

- Complete test JSONL: 1,711 sentence pairs.
- Domain shards: aranea 756, literature 260, news 245, social_media 200, strategic_documents 250.
- Fields: `source`, `correction`, `domain`.
- No labels, spans, or rule annotations are present; importer assigns the coarse label `spelling`.

Importer behavior:

- The importer accepts either an unpacked directory or a local ZIP archive.
- Default mode uses `data/complete_test/test.json`.
- Identical source/correction pairs are skipped by default; use `--keep-identical` to keep all clean controls.
- `--split domains` concatenates domain shards instead of the complete duplicate.

Command:

```bash
python scripts/import/ruspellgold.py \
  --input /path/to/RuSpellGold.zip \
  --output data/eval/spelling/ruspellgold.jsonl
```

Observed default output on the previously attached archive: **1,213** normalized records.

### GERA / `gera`

GERA contains native-speaker middle-school essays with fine-grained M2 annotation. The importer
reads `GERA.train.m2`, `GERA.dev.m2`, and `GERA.test.m2`, converts token spans to Orthos UTF-8 byte
spans, reconstructs corrected targets, and keeps `noop` sentences as clean controls by default.

```bash
python scripts/import/gera.py \
  --input /path/to/GERA \
  --output data/eval/gec/gera.jsonl
```

A real-upstream smoke import on 2026-08-20 produced **6,681 records** (4,592 train / 775 dev /
1,314 test), **3,341 clean controls**, and **5,988 primary-annotator gold error occurrences**.
Source fine-grained error labels are preserved as `external_label`; Orthos rule IDs are not guessed.
No explicit license file was observed in the upstream repository during integration, so full raw and
normalized data remain local-only until redistribution terms are clarified.

### RuBLiMP / `rublimp`

RuBLiMP is imported as a paired diagnostic corpus: `target_sentence` is the corrupted Orthos input
and `source_sentence` is the grammatical target. The importer uses `target_word`/`source_word` only
when the replacement uniquely reconstructs the clean sentence. It handles metadata-only soft
hyphens and sentence-initial case differences but refuses to turn nonlocal perturbations into false
exact spans.

```bash
python scripts/import/rublimp.py \
  --input /path/to/RuBLiMP \
  --output data/eval/diagnostic/rublimp.jsonl
```

Useful filters are `--mapped-only`, repeated `--subtype` / `--level`, and
`--limit-per-subtype N`. The committed mapping
`data/eval/mappings/rublimp-to-orthos.json` intentionally contains only direct implemented
counterparts.

A real-upstream smoke import on 2026-08-20 produced **45,000 records** across 51 subtypes:
**42,473** have exact local occurrence spans and **2,527** nonlocal perturbations remain paired
examples without an occurrence claim. **5,909** records currently have conservative Orthos rule mappings, all with exact spans.
Another 91 first/second-person gender pairs remain paired external diagnostics because speaker gender
is not observable from the local sentence. Clause-subject and generic verb-object subtypes remain
external-only until Orthos implements equivalent contracts. The upstream repository publishes an Apache-2.0 license; Orthos
still does not vendor the full source-derived sentence collection by default.

### SyntErr v4 / `synterr-v4`

SyntErr's SFT JSONL already has the desired direction: `src` is corrupted, `tgt` is clean, and
`rule` is the generator label. Orthos stores that label independently from its own rule taxonomy.
No default one-to-one Orthos mapping is currently asserted: an audit of the public v4 examples
showed that broad generator labels with familiar names contain constructions outside the narrower
diagnostic contracts of similarly named Orthos rules.

```bash
python scripts/import/synterr.py \
  --input /path/to/qwen_sft_v4.jsonl \
  --output data/eval/diagnostic/synterr-v4.jsonl
```

A real-upstream smoke import on 2026-08-20 produced **39,209 records** across 59 generator labels.
**39,091** expose a bounded local occurrence span; **118** wide constructions (often two-sided
punctuation around a long phrase) remain paired examples without a fabricated single occurrence.
No public v4 generator label is currently treated as an exact Orthos-rule synonym. The dataset card declares
CC BY 4.0.

### RULEC-GEC / `rulec-gec`

RULEC-GEC is supported as a **local-only acquired source**. Its public Git repository documents the
format and license but requires users to sign and email a User Agreement before the annotated M2
files are supplied. Orthos therefore has no downloader for this dataset.

```bash
python scripts/import/rulec_gec.py \
  --input /path/to/locally-obtained-RULEC-GEC \
  --output data/eval/gec/rulec-gec.jsonl
```

The importer expects `RULEC-GEC.train.M2`, `.dev.M2`, and `.test.M2`, preserves source categories as
external labels, converts token spans to UTF-8 byte offsets, and keeps edit-free blocks as clean
controls. Upstream documents **206,258 tokens** and CC BY-SA 4.0 research use; no external-record
count is claimed here because the corpus itself was not obtained during this integration pass.

### `technical-prose-local`
A local user-supplied technical prose corpus for false-positive measurement and controlled injected-error recall. Its directory or ZIP must contain `orthos-technical-corpus.json` with `schema_version: 1`, a dataset name, and `sources`; every source requires `path`, `license`, `source_url`, and explicit `clean_reference: true`. Raw texts are never vendored automatically.
