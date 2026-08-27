# Orthos

[![CI](https://github.com/xa9e/orthos/actions/workflows/ci.yml/badge.svg)](https://github.com/xa9e/orthos/actions/workflows/ci.yml)

**English** | [Русский](README.ru.md)

Orthos is a fast, rule-first Russian proofreader written in Rust. It checks spelling, punctuation, morphology, agreement, government, typography, and technical prose while keeping every diagnostic inspectable and deterministic.

It is usable as a CLI today: check one file, lint a documentation tree, feed text through STDIN, emit JSON for tooling, or apply only fixes that Orthos can prove safe.

## Quick start

Requirements: Rust 1.91+, Cargo, Git, and `bash` for the checkout quickstart script. Orthos downloads, verifies, and decompresses production morphology in Rust, so `orthos morph-install` does not require `curl`, `zstd`, or external checksum tools. `jq` is optional for JSON examples.

```bash
git clone https://github.com/xa9e/orthos.git
cd orthos
./scripts/setup/quickstart.sh
```

`quickstart.sh` builds the release binary, installs and verifies the OpenCorpora-derived production morphology cache when it is missing, and runs a strict smoke check on `examples/bad.txt`. If you only want to try the CLI without the morphology download:

```bash
./scripts/setup/quickstart.sh --demo
```

Demo mode keeps the surface checks available, but morphology-backed grammar coverage is intentionally smaller; the `orthos init` CI policy requires production.

To keep `orthos` available as a normal user command after setup, opt in to a symlink under `~/.local/bin` (the script warns if that directory is not in `PATH`):

```bash
./scripts/setup/quickstart.sh --link
```

The standard rule corpus is embedded in the binary, so a detached install works too. For a user-local binary plus automatically discovered production morphology:

```bash
cargo install --path . --locked
orthos morph-install
orthos morph-status --require-production --require-indexes --require-release morph-cache-v2
```

`ORTHOS_MORPH_CACHE=/custom/cache.bincache`, `ORTHOS_HOME=/path/to/orthos`, explicit `--morph-lexicon`, and explicit `--rules` remain available overrides.

## Use Orthos on real work

From the checkout, add the freshly built binary to the current shell:

```bash
export PATH="$(pwd)/target/release:$PATH"
```

The examples below can then use `orthos` like a normal command. A symlink to `target/release/orthos` also keeps resource discovery working.

| Task | Command |
| --- | --- |
| Verify setup/resources | `orthos doctor` |
| Inspect machine-readable config schema | `orthos config-schema` |
| Inspect machine JSON/JSONL schema | `orthos protocol-schema` |
| Discover machine interfaces | `orthos machine-info` |
| Check one file | `orthos check report.txt` |
| CI gate on tracked docs | `orthos check-tree --tracked` |
| Check staged docs | `orthos check-tree --staged --allow-empty` |
| JSON for tooling | `orthos check report.txt --format json` |
| Long-lived JSONL tooling | `orthos check-jsonl --profile strict` |
| Explain a finding | `orthos explain ru.punctuation.no_space_before_mark` |
| Preview safe fixes | `orthos fix report.txt` |
| Structured fix plan | `orthos fix report.txt --format json --quiet` |
| Apply safe fixes | `orthos fix report.txt --in-place` |

Run `orthos init` to create [`.orthos.yaml`](docs/PROJECT_CONFIG.md) at the Git root; the generated `tree.paths: [.]` makes the project gate simply `orthos check-tree`.

### Check one document

```bash
orthos check README.md
orthos check report.txt --profile strict
```

`default` is the conservative profile. `strict` enables the full implemented surface, including more heuristic, style, and advanced model-backed checks. Use `default` for a low-noise gate and `strict` when reviewing text interactively.

### Check a documentation repository

`check-tree` recursively checks `.md` and `.txt` by default, skips common vendor/build directories and symlinks, and checks documents concurrently (auto CPU, capped at 8) without changing output order.

```bash
orthos check-tree docs README.md
orthos check-tree docs --profile strict
orthos check-tree docs --extension md,txt,rst --fail-on warning
orthos check-tree --staged --allow-empty --fail-on warning
orthos check-tree --changed-from origin/main --allow-empty --fail-on warning
```

For CI, `--fail-on info|warning|error` returns exit status `2` when the selected threshold is reached:

```bash
orthos check-tree docs README.md --fail-on warning
```

### Check text from a pipeline

When no input path is given, `check` reads STDIN:

```bash
printf 'Согласно важному приказа, встреча перенесена.\n' | \
  orthos check --profile strict
```

For services or batch jobs that already have one document per line, `check-lines` emits one JSON issue array per input line:

```bash
orthos check-lines documents.txt --profile strict --require-production --require-indexes --fail-on warning > diagnostics.jsonl
```

For editors, workers, or services that keep Orthos alive and need true multi-line documents, use the versioned request/response protocol:

```bash
printf '%s\n' '{"version":1,"id":"doc-42","text":"Первая строка.\nЯ незнаю."}' | \
  orthos check-jsonl --profile strict --require-production --require-indexes
# {"version":1,"id":"doc-42","issues":[...]}

orthos protocol-schema > orthos-machine-v1.schema.json
```

`id` is echoed unchanged, one response is flushed for every request, and request
errors are returned as structured JSON without killing a long-lived stream. For
a **finite** CI/batch stream, add `--fail-on warning`; the gate is evaluated at
EOF after all response rows have been flushed. See
[the streaming protocol](docs/STREAM_PROTOCOL.md).

### Get machine-readable diagnostics

```bash
set -o pipefail
orthos check report.txt --profile strict --require-production --require-indexes --format json | jq
orthos check-tree docs --profile strict --format jsonl > orthos.jsonl
orthos check-tree docs --profile strict --format sarif > orthos.sarif
```

JSON/JSONL includes stable rule ids, source spans, severity, message, and replacement candidates. SARIF 2.1.0 adds rule metadata, file regions, and replacement candidates for code-scanning/annotation systems. `orthos machine-info` is the versioned discovery document for transports, schemas, stream ownership, and exit codes; `orthos protocol-schema` contains the v1 JSON Schema definitions for check/fix/tree/status/plan/rule-catalog and streaming responses. Machine payloads go to STDOUT and operational messages go to STDERR. Exit `0` means success, `1` means setup/runtime/protocol failure, and `2` means a configured findings/changes threshold was reached after the machine payload was emitted.

Rule catalogs are machine-readable too:

```bash
orthos list-rules --format json > orthos-rules.json
```

### Apply safe fixes

`fix` does **not** blindly rewrite every diagnostic. It applies only exact, non-overlapping replacements that pass the auto-fix policy and a post-fix safety re-check.

```bash
# Corrected text to STDOUT; the source file is untouched.
orthos fix report.txt --profile strict

# Structured in-memory result: corrected text + verified replayable stages/hashes.
orthos fix report.txt --profile strict --format json --quiet

# Write a new file.
orthos fix report.txt --profile strict --output report.fixed.txt

# Atomically replace the input file.
orthos fix report.txt --profile strict --in-place
```

For a tree, preview first, then opt in to writes:

```bash
orthos fix-tree docs --profile strict
orthos fix-tree docs --profile strict --in-place
```

## Production morphology

The full OpenCorpora-derived dictionary is published separately (about 90 MiB compressed and about 1 GiB installed):

```bash
orthos morph-install                         # detached/per-user install
orthos morph-install --dest data/lexicon     # explicit checkout/custom directory
orthos morph-status --require-production --require-indexes --require-release morph-cache-v2
```

The native installer handles HTTPS, SHA-256 and zstd internally, verifies native
formats and index/cache identity, reuses verified downloads, and activates only
a complete validated set. The source-checkout shell installer remains available
for release/debug workflows. Custom mirrors/destinations and reproducible
rebuilds from raw OpenCorpora XML are documented in
[docs/MORPHOLOGY_CACHE.md](docs/MORPHOLOGY_CACHE.md).

## What Orthos catches today

Orthos combines surface rules with reusable morphology, nominal-group, valency, quantity, syntax-boundary, and technical-text models.

```text
Согласно важному приказа, встреча перенесена.
→ preposition + nominal-group government
Два новых дом стояли рядом.
→ numeral + nominal-group agreement
Красивый машина стояла рядом.   /   Девочка пришёл.
→ modifier/head and subject/predicate agreement
Он говорит о задачу.
→ verb valency / prepositional-object case
Из за дождя кое кто опоздал. Я то понял. Ну ка проверь.
→ compound-preposition and clitic hyphenation
Он ушёл потому что устал. Конечно это риск.
→ clause-marker and introductory-phrase punctuation
Мaма сказала: я незнаю, но надо учится.
→ mixed alphabet, common не-confusable, and -тся/-ться
Сабака вошла в подезд. Празник закончился позно.
→ собака, подъезд, праздник, поздно: frequent spelling mistakes
Акуратный ученик сматрел на завот.
→ аккуратный, смотрел, завод: doubled consonants, unstressed vowels, voiced/devoiced pairs
3D модель и API шлюз описаны в README.md.
→ technical compounds while README.md stays in a technical safe zone
```

The common-error layer now adds precision-first coverage for checkable/dictionary unstressed vowels, alternating roots, voiced/devoiced pairs, silent and doubled consonants, Ъ/Ь, И/Ы/Й, prefixes, ПРЕ-/ПРИ-, sibilants/Ц, suffixes, -тся/-ться, lexical Н/НН and НЕ/НИ, solid/separate spelling, hyphens, colloquial/borrowed vocabulary, and safe phrase confusions. A dictionary-backed single-substitution detector suggests a fix only when one safe vowel or paired-consonant replacement has a unique lexical candidate.

Implemented families also cover typography, numeral constructions, punctuation safe zones, URL/code/identifier handling, replacement candidates, and structured debug proofs. LORuGEC, RLC, and RuSpellGold regression slices guard against obvious false positives. See the [rule corpus](rules/) and [technical-text docs](docs/TECHNICAL_TEXT.md).

## Measured quality

The latest `common-errors24` integration was measured against the previous clean `main` (`ee7a1a7`) without changing existing gold fixtures; its independent common-error corpus was curated separately from the rule-pack implementations.

| Evaluation | Before | Current | Precision / FP control |
| --- | ---: | ---: | --- |
| Orthography spelling | 77/120 (64.2%) | **91/120 (75.8%)** | precision **100% → 100%**, target diagnostics **0 → 0** |
| Independent common-error corpus | 5/104 (4.8%) | **40/104 (38.5%)** | precision **83.3% → 97.6%**, target diagnostics **1 → 1** |
| Linguistic / technical clean controls | 6 / 7 source diagnostics | **6 / 7** | target diagnostics unchanged: **6 / 7** |

The full practical suite passes: orthography-spelling source hits rose **77 → 91** while target diagnostics in the other slices stayed unchanged. The main known recall gap is unseen unstressed-vowel errors: the independent mini-slice is still **0/8**. Integration also passed `cargo test --workspace --all-targets`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, executable rule examples, and 12/12 replacement-map/evaluation validator tests.

## Profiles and inspection

`default` is conservative; `strict` enables the full implemented surface. `typography-only` and `grammar-research` support narrower workflows. Filters and suppressions can target domains, severities, or stable rule ids.

```bash
set -o pipefail
orthos check input.txt --profile strict
orthos check input.txt --domain punctuation --severity error
orthos check input.txt --rule-id ru.punctuation.no_space_before_mark
orthos debug input.txt --profile strict | jq
orthos plan --profile strict
orthos list-rules --all
orthos completions bash > ~/.local/share/bash-completion/completions/orthos
```

Completion generators are also available for `zsh`, `fish`, `powershell`, and `elvish`.

See [CLI usage](docs/CLI_USAGE.md) for the complete selection, suppression, and JSON contracts.

## Development and further reading

```bash
cargo fmt --check
cargo test --workspace --all-targets
cargo clippy --workspace --all-targets --all-features -- -D warnings
python3 -m venv .venv
.venv/bin/python -m pip install -r requirements-dev.txt
.venv/bin/python scripts/dev/project_health.py
.venv/bin/python -m pytest -q
```

Further reading: [automation](docs/AUTOMATION.md), [project config](docs/PROJECT_CONFIG.md),
[CI/pre-commit](docs/CI_INTEGRATION.md), [morphology](docs/MORPHOLOGY_CACHE.md),
[datasets/evaluation](docs/DATASETS.md), [architecture](docs/ARCHITECTURE.md),
[technical text](docs/TECHNICAL_TEXT.md), [rule authoring](docs/rule-authoring-guide.md),
and [debugging](docs/debug-layer.md). `IDEA.md` describes the longer-term direction.

## License

Orthos code is [AGPL-3.0-or-later](LICENSE). External datasets retain their own licenses; OpenCorpora-derived morphology is CC BY-SA 3.0.
