# Evaluation and release workflows

## Chat profile: fused Russian negation

Use the [full OpenCorpora cache and both indexes](MORPHOLOGY_CACHE.md).
Save the previous binary before rebuilding, or omit `--baseline`.

```bash
python3 scripts/eval/production_ne.py --strict \
  --orthos target/release/orthos --baseline /path/to/old/orthos \
  --morph-lexicon data/lexicon/opencorpora.bincache
```

The [handwritten challenge](../testdata/fixtures/eval/production_ne.tsv) was
frozen before testing the new detector. None of its 36 malformed positive
tokens occurred in rules or tests at `649f853`. It tests generalization to
other verbs, not real-world chat precision.

- `plain` (16) lacks a space after «не». `combined` (20) also lacks a soft
  sign in a verb after «ты», including reflexive forms. `exact` requires
  the exact UTF-8 byte span and replacement. `passed` also excludes extra
  alerts. `lost_ne` separately counts suggestions dropping the negation.
- `clean` (20) and `paired` (36 corrected phrases at the end of the stream)
  require silence. `lexical` (10) allows abstention or only restoring the
  soft sign without splitting the word. `scope` (8) requires abstention
  outside the narrow «ты» context; these are not examples of correct prose.

`--strict` gates only the candidate. Repeat with `--no-curated-morph-supplement`
to disable the built-in supplement. This measures `check-jsonl` suggestions,
not `fix` auto-application.

With `--variants`, a separate process capped at 256 cached forms replays
the same 20 verbs in 100 case/spacing variants, 260 contexts requiring
abstention (code, addresses, punctuation, etc.) and 20 corrected phrases.
These are derived tests, not additional independent observations.

## Publishing the OpenCorpora cache release

After the code commit and annotated `morph-cache-v2` tag are pushed to GitHub,
publish the package directory produced by `package_morph_cache.py`:

```bash
scripts/release/publish_morph_cache.sh /path/to/morph-cache-v2/assets
```

The publisher requires an authenticated GitHub CLI, verifies the remote tag,
checks `SHA256SUMS` and all zstd streams, then creates or updates the release
and uploads the three native cache components, manifest, and checksums.
Set `GH_REPO=OWNER/REPO` when publishing to a fork.

## Clean OpenCorpora precision audit

Convert an official annotated OpenCorpora export into the normalized clean
JSONL schema without loading the XML tree into memory:

```bash
python scripts/import/opencorpora_annotated.py \
  --input annot.opcorpora.xml.bz2 \
  --output data/eval/opencorpora-clean.jsonl
```

The importer accepts plain XML, bzip2, and zip exports, deduplicates sentence
surfaces, and records the original sentence id. Every record has identical
`input` and `correction`, so any benchmark diagnostic is a false-positive
candidate for manual review:

```bash
cargo build --release
python scripts/eval/benchmark_jsonl.py \
  --input data/eval/opencorpora-clean.jsonl \
  --rules rules \
  --profile strict \
  --morph-lexicon data/lexicon/opencorpora.bincache \
  --checker-bin target/release/orthos \
  --mode isolated-batch \
  --batch-size 5000 \
  --audit-expectations data/eval/opencorpora_grammar_audit.tsv \
  --output data/eval/opencorpora-clean-report.json
```

By default, the checker adds the small project morphology supplement to the supplied OpenCorpora cache. To audit the external dictionary in isolation, forward the explicit opt-out:

```bash
python scripts/eval/benchmark_jsonl.py \
  --input data/eval/opencorpora-clean.jsonl \
  --rules rules \
  --profile strict \
  --morph-lexicon data/lexicon/opencorpora.bincache \
  --checker-bin target/release/orthos \
  --checker-arg=--no-curated-morph-supplement \
  --mode batch \
  --batch-size 500
```

The same flag is accepted by `check`, `fix`, `debug`, and `test-examples`, and requires `--morph-lexicon`.

Use `--limit` for quick iterations. Batch mode is fast for exploratory rule
ranking and processes bounded chunks (`--batch-size`, default 500) to avoid
loading a corpus-sized morphology working set. For clean controls where every
`input` equals its target, source results are reused instead of invoking the
checker twice. Per-record mode is the final gate
for sentence-local precision because it prevents document-level rules from
observing neighboring corpus sentences.

For CI, a clean-only corpus can use the false-positive ceilings and sample floor from [Benchmark release gates](EVALUATION_GATES.md); do not request recall thresholds because clean controls have no recall denominator.

## Cross-rule example audit

Run every selected rule against each valid embedded example to catch interactions
that isolated rule tests cannot see:

```bash
cargo run -- test-examples \
  --rules rules \
  --profile strict \
  --morph-lexicon data/lexicon/opencorpora.bincache \
  --cross-rule-valid
```

Invalid examples are still checked against their owning rule. Valid examples are
checked against the whole selected rule set. Sentence-capitalization and terminal-
punctuation checks are omitted only for examples that are explicitly fragments
rather than complete sentences; all other cross-rule diagnostics remain fatal.
Use `--domain grammar` for a fast morphology-focused gate or omit it for the
whole strict corpus.
