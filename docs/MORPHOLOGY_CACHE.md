# Full Morphology Cache


The repository includes `data/lexicon/demo_morph.tsv`, a small built-in lexicon
used by tests and examples. Production morphology uses the OpenCorpora-derived
`morph-cache-v2` release in the native `RLM2/RLI3/RLL1` format. The old
`morph-cache-v1` (`RLM1/RLI2`) release is deprecated.

## One-command install

From a source checkout, install the published and checksum-verified cache with:

```bash
scripts/setup/install_morph_cache.sh
orthos morph-status --require-production
```

The installer downloads into `.cache/morph-cache-v2`, verifies the release `SHA256SUMS`, decompresses to temporary files, and only then replaces `data/lexicon/opencorpora.bincache{,.idx,.lidx}`. `curl`, `sha256sum`, and `zstd` are required.

## Check the active morphology mode

`orthos morph-status` reports the effective backend, cache path and size, sidecar index availability, and whether the curated project supplement is enabled. Use `orthos morph-status --require-production` in automation that must never fall back to demo morphology.

The demo lexicon is deliberately a bootstrap/test model, not a production Russian dictionary. On the repository's 44 Russian Markdown documents, the lightweight morphology coverage audit currently measures 17.92% of Cyrillic tokens with the demo model versus 98.78% with `morph-cache-v2` plus project supplements. Reproduce the measurement with:

```bash
cargo run --example morph_coverage -- --russian-only README.ru.md docs
cargo run --example morph_coverage --   --russian-only   --cache data/lexicon/opencorpora.bincache   README.ru.md docs
```

Evaluation scripts make the morphology source explicit so installing the cache locally cannot silently change the semantics of deterministic fast gates.

```bash
mkdir -p data/lexicon
curl -L -o /tmp/opencorpora.rlm2.bincache.zst \
  https://github.com/xa9e/orthos/releases/download/morph-cache-v2/opencorpora.rlm2.bincache.zst
curl -L -o /tmp/opencorpora.rli3.idx.zst \
  https://github.com/xa9e/orthos/releases/download/morph-cache-v2/opencorpora.rli3.idx.zst
curl -L -o /tmp/opencorpora.rll1.lidx.zst \
  https://github.com/xa9e/orthos/releases/download/morph-cache-v2/opencorpora.rll1.lidx.zst

zstd -d /tmp/opencorpora.rlm2.bincache.zst -o data/lexicon/opencorpora.bincache
zstd -d /tmp/opencorpora.rli3.idx.zst -o data/lexicon/opencorpora.bincache.idx
zstd -d /tmp/opencorpora.rll1.lidx.zst -o data/lexicon/opencorpora.bincache.lidx
```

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
`compile-lexicon --sorted-tsv`; it does not retain all five million records in
RAM. Build provenance is written next to the cache as `.build.json`.

Existing local `RLM1` caches can be upgraded deterministically for compatibility
or testing without the raw TSV source, but those caches lack linked-lexeme
normalization and are not the source of the v2 release:

```bash
cargo run --release -- compile-lexicon \
  --input old-opencorpora.bincache \
  --output data/lexicon/opencorpora.bincache
```

Run one check against the new cache to build missing `RLI3`/`RLL1` sidecars, or
use all three prebuilt v2 assets. The cache is derived from the OpenCorpora
morphological dictionary. OpenCorpora data is distributed under CC BY-SA 3.0;
the project code is licensed under AGPL-3.0-or-later.
