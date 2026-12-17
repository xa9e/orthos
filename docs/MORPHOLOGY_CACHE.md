# Full Morphology Cache


The repository includes `data/lexicon/demo_morph.tsv`, a small built-in lexicon
used by tests and examples. Production morphology uses the OpenCorpora-derived
`morph-cache-v2` release in the native `RLM2/RLI3/RLL1` format. The old
`morph-cache-v1` (`RLM1/RLI2`) release is deprecated.

## One-command install

The preferred installer is the native Rust command:

```bash
orthos morph-install
orthos morph-status --require-production --require-indexes --require-release morph-cache-v2
```

Binary caches are identified by RLM2/RLM1 magic as well as the conventional
`.bincache` suffix, so custom service filenames such as `morphology.rlm2` remain
binary/indexed instead of being misread as TSV. Native sidecars stay adjacent as
`<cache>.idx` and `<cache>.lidx`.

It downloads over HTTPS, verifies SHA-256, decompresses Zstandard assets, validates
RLM2/RLI3/RLL1 identity, and activates the complete set without shelling out to
`curl`, `zstd`, or a system checksum utility. By default it installs into the
per-user data directory; `--dest DIR` installs into an explicit checkout/service
location.

The source checkout also keeps `scripts/setup/install_morph_cache.sh` as a
shell-only fallback/manual deployment path. That script has its own external
tool preflight (`--check-tools`).

For a built or `cargo install` binary, install the published cache with the
native Rust installer:

```bash
orthos morph-install
orthos morph-status --require-production --require-indexes --require-release morph-cache-v2
```

The default destination is `$XDG_DATA_HOME/orthos/lexicon` (normally
`~/.local/share/orthos/lexicon`), and detached binaries discover it
automatically. HTTPS download, SHA-256 verification, zstd decompression, native
format validation, cache/index identity checks, and exact source timestamp
restoration are implemented inside Orthos; `morph-install` does not require
`curl`, `zstd`, `sha256sum`, or another external installer tool.

From a checkout, quickstart uses the same native path with an explicit
destination. You can invoke it directly too:

```bash
./target/release/orthos morph-install --dest data/lexicon
```

The release contains the `RLM2` morphology cache, `RLI3` form index, and `RLL1`
lemma/paradigm index. Orthos downloads `SHA256SUMS`, reuses compressed assets
only when their SHA-256 still matches, validates the entire decompressed set,
and activates the matching indexes before committing the new primary cache. A
`.version` marker makes re-running the default release a cheap no-op.

Use `--version`, `--base-url`, `--dest`, `--download-cache`, `--offline`, or `--force` when needed. `--offline` never contacts the release server and fails closed unless `SHA256SUMS` plus all three verified compressed assets are already in the selected download cache.
`ORTHOS_MORPH_DOWNLOAD_CACHE` changes the compressed-download cache and
`ORTHOS_MORPH_CACHE_BASE_URL` provides a mirror without changing command lines.
The checkout-only `scripts/setup/install_morph_cache.sh` remains available for
release/debug workflows and supports additional shell-oriented options such as
`--cache-dir` and `--user`; that script requires its external download,
checksum, and zstd tools.

## Check the active morphology mode

`orthos morph-status` reports the effective backend, cache path and size, whether each sidecar index is current for that exact cache file, and whether the curated project supplement is enabled. For binary caches it also rejects invalid primary format magic as not production-ready. Normal checks require the full indexed OpenCorpora cache. JSON status reports `full_opencorpora` separately from structurally valid `production_ready` and `indexes_ready`; compiling the test TSV as RLM2 cannot pass this gate. Supply a test lexicon explicitly only for debugging; use `--require-production --require-indexes` to enforce the production policy even with an explicit path.

The demo lexicon is deliberately a bootstrap/test model, not a production Russian dictionary. On the repository's 44 Russian Markdown documents, the lightweight morphology coverage audit currently measures 18.24% of Cyrillic tokens with the demo model versus 98.85% with `morph-cache-v2` plus project supplements. Reproduce the measurement with:

```bash
cargo run --example morph_coverage -- --russian-only README.ru.md docs
cargo run --example morph_coverage --   --russian-only   --cache data/lexicon/opencorpora.bincache   README.ru.md docs
```

Evaluation scripts make the morphology source explicit so installing the cache locally cannot silently change the semantics of deterministic fast gates.

For manual or mirrored deployments, use the installer options above rather than bypassing checksum verification.


Download `SHA256SUMS` and the release manifest from the same release to verify
asset integrity and format magic. After installation, `orthos` automatically
uses `data/lexicon/opencorpora.bincache` when no `--morph-lexicon` is passed.
The prebuilt sidecars avoid the expensive first-run indexing step and enable
selective form and lemma-paradigm loading for verified fixes.

The release is built directly from `dict.opcorpora.xml(.zip/.bz2)`. The importer
inlines OpenCorpora lexeme links as ordered one-time moves before assigning
lemma/paradigm ids, so finite verbs, infinitives, participles, and gerunds share
the canonical source lexeme without reparenting shared comparative forms.
The release manifest records the source dictionary revision and SHA-256.

A reproducible source build uses bounded memory:

```bash
cargo build --release
python scripts/release/build_opencorpora_cache.py \
  --input /path/to/dict.opcorpora.xml.zip \
  --work-dir /tmp/orthos-opencorpora-build \
  --output-cache /tmp/opencorpora.bincache \
  --orthos-bin target/release/orthos
```

The builder streams XML twice, externally sorts the neutral TSV, and invokes
`compile-lexicon --sorted-tsv --with-indexes`; it does not retain all five
million records in RAM. It then requires production morphology plus current
RLI3/RLL1 indexes before writing `.build.json` provenance with checksums for all
three runtime components.

Existing local `RLM1` caches can be upgraded deterministically for compatibility
or testing without the raw TSV source, but those caches lack linked-lexeme
normalization and are not the source of the v2 release:

```bash
cargo run --release -- compile-lexicon \
  --input old-opencorpora.bincache \
  --output data/lexicon/opencorpora.bincache \
  --with-indexes
```

A locally compiled cache can still rebuild missing `RLI3`/`RLL1` sidecars on
first use, but production build/release workflows create and verify all three
components eagerly. The cache is derived from the OpenCorpora
morphological dictionary. OpenCorpora data is distributed under CC BY-SA 3.0;
the project code is licensed under AGPL-3.0-or-later.

## Reviewed demo adjective paradigms

The demo dictionary contains 49 reviewed full paradigms, totaling 1,323
explicit readings. The inventory in
`testdata/fixtures/morph/demo_adjective_paradigms.tsv` is checked by
`scripts/morph/validate_demo_adjective_paradigms.py`, also invoked by the
aggregate language-model-data validator. Masculine singular and plural
accusatives distinguish animate from inanimate referents. Incomplete sources
may supply case-syncretic readings, but the inferred accusative retains this
animacy distinction.

To compare the parsed readings against an independently installed native cache:

```bash
ORTHOS_TEST_PRODUCTION_CACHE=/path/to/opencorpora.bincache cargo test --locked --test practical_morph_paradigms reviewed_adjective_readings_crosscheck_production_cache -- --ignored --nocapture
```

This audit checks normalized form/lemma, POS, case, number, gender and
noncontradictory animacy. It is a comparison of runtime readings (including
case-syncretism expansion), not a claim that every raw source record matches.
Four exact feminine singular instrumental forms absent from the tested
OpenCorpora release remain in the demo inventory as literary variants:
`нашею`, `вашею`, `всею`, `второю`. For the first three see A. A.
Kamynina, *Современный русский язык. Морфология* (Moscow, 1999), § 77,
including the paradigm of `весь` and the declension of `наш/ваш` like
adjectives with sibilant stems; see
https://djvu.online/file/bhv9wC2O55th6 .
The Institute of Philological Studies, St Petersburg State University,
also describes both feminine instrumental endings -ой/-ей and -ою/-ею:
https://iphil.ru/imya-prilagatelnoe-imya-chislitelnoe-mestoimenie-13/ .
The same institute covers ordinal adjectives and their declension:
https://iphil.ru/imya-prilagatelnoe-imya-chislitelnoe-mestoimenie-3/ .
See also the explicit feminine instrumental variants `второй` / `второю`
in [the paradigm for второй](https://ru.wiktionary.org/wiki/второй).
The test allows only these exact reviewed omissions, not other mismatches.
