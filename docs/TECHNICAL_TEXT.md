# Technical / IT-heavy text

Orthos checks Russian prose around technical fragments without treating code, URLs, identifiers, or embedded English as malformed Russian.

The reusable `technical` analysis layer recognizes inline/fenced code, URLs, email/package coordinates, paths and identifiers, dotted names such as `Node.js` and `README.md`, versions/network notation, and multiword Latin phrases such as `don't repeat yourself`. Surface spacing, punctuation, and sentence-capitalization checks respect these safe zones while Russian errors next to them remain visible.

Mixed-script tokens remain errors when the scripts are mixed inside one lexical part (`мaма`). Intentional compound boundaries such as `API-шлюз`, `JSON-файл`, and `ГОСТ-ISO` are accepted. A mixed-script diagnostic receives an exact replacement only when every Latin letter has a Cyrillic homoglyph mapping and the resulting Russian form is present in the morphology model.

`data/lexicon/technical_abbreviations.txt` suppresses first-mention expansion advice for common IT acronyms such as API, HTTP, JSON, KISS, DRY, and SOLID. `data/lexicon/technical_morph_supplement.tsv` plus `technical_morph_supplement_extended.tsv` provide Russian paradigms for common technical nouns, including both `хеш` and `хэш` spellings and frequent forms such as `коммит`, `токен`, `релиз`, `баг`, `деплой`, `фича`, `рантайм`, and `таймаут`. General agreement/quantity models consume this morphology rather than using IT-specific grammar branches.

The implemented `ru.orthography.written_equivalents_complex_words` rule handles conservative whitelist-backed fixes such as `3D модель` → `3D-модель` and `API шлюз` → `API-шлюз`, while leaving phrases such as `API сервиса` alone.

The exact practical regression corpus is `testdata/fixtures/eval/technical_practical.jsonl`; `metadata.expected_rule_ids` makes unexpected and missing rules test failures, and corrected targets must remain quiet. `scripts/import/technical_prose.py` accepts only locally supplied, provenance-manifested clean prose, while `scripts/eval/inject_technical_errors.py` creates deterministic single-error variants. `scripts/eval/run_technical_benchmark.py` runs both the clean false-positive gate and the injected exact-recall gate in one command.

## Practical IT-heavy layer

The technical layer now separates grammar-opaque code/metadata from grammar-transparent technical morphology. Inline/fenced/indented code, YAML/TOML front matter, HTML comments, URLs, Markdown destinations, paths, and English phrase islands are opaque; `API-шлюз`, `S3-бакет`, `K8s-нода`, and `JSON-ответ` remain inflectable through their Russian heads.

Visible Markdown is still checked after structural markers. Checklist, blockquote, and GitHub Alert prose remains grammar-visible, while hidden comments and metadata stay quiet. Canonical technology casing, common SRE/cloud abbreviations, Russian measurement units, SemVer/OCI/CIDR/IPv6/UUID/git/env notation, and common English engineering phrases are covered by regression controls.

The current curated gate requires exact rule matches for 241 records and exact CLI repair for all 134 dirty records. The manifested technical pipeline gates clean false positives, injected single-error detection, and exact repair. A deeper dogfood gate exports all 44 Russian Markdown documents as clean controls and runs 283 full-document single-error variants with 1.0 detection precision/recall and 283/283 exact CLI repair. The self-documentation gate separately requires zero strict diagnostics across the repository's Russian Markdown documentation.
