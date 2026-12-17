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

## Chat: single edits and word boundaries (P2)

```bash
python3 scripts/eval/production_p2.py --orthos target/release/orthos \
  --baseline /path/to/old/orthos --morph-lexicon data/lexicon/opencorpora.bincache \
  --without-maps --variants --audit-fixes --no-regressions

python3 scripts/eval/benchmark_indexed_lookup.py target/release/orthos \
  data/lexicon/opencorpora.bincache --baseline /path/to/old/orthos \
  --cases 4096 --oov-stream
```

Use two detached binaries so each uses its own embedded rules. Both must
accept the same [full OpenCorpora release](MORPHOLOGY_CACHE.md). The first
command disables the project supplement by default; repeat with
`--with-supplement` to check the shipping configuration.

- [Primary sample](../testdata/fixtures/eval/production_p2.tsv): 16 each
  for substitutions, adjacent transpositions, omissions and insertions;
  24 more require **both** a space and one letter edit. Those 88 form
  `p2_total`. The challenge deliberately includes unsupported operations.
- [Particle probes](../testdata/fixtures/eval/production_particles.tsv)
  test the separate `бы/ли` design (`particles_total`, 32). This second
  set was written after the intended construction classes were known.
  Both sets were fixed before scoring the candidate. None of the 120
  misspellings occurred as whole words at `e9bbe03`. The evaluator checks
  against RLI3 that each source is unknown and every expected component
  exists (normalizing case and ё/е).
- Six known aliases, eight dative cases, and controls (including corrected
  pairs, informal messages, ambiguous nonwords and protected literals) are
  separate. Synthetic `--variants` repeat the same 88 sources in two cases
  and five literal contexts. These are regression probes, not population
  precision or an ongoing blind test once their results guide fixes.

`exact` requires a single diagnostic with the exact UTF-8 byte span and
replacement, including case and ё. `--without-maps` additionally replays
the inputs with the three surface-table detector families disabled; safety
vetoes may still use their invalid forms. `--audit-fixes` separately
checks `fix-tree` result hashes on temporary copies of the two fixtures.
`--no-regressions` rejects lost successes, new wrong suggestions and, with
the audit, new automatic edits. Retained misses are visible, not fatal.

The second command measures Linux CLI request/response time and process
memory, not Android performance. It also checks the *same* distinct unknown
tokens after four rotating mutations, singly and in bursts of 32, prefixed
with «сегодня». This stress test can hit the per-request work limit; alert
counts on these artificial messages do **not** measure recall. Warm p95,
maximum and average process CPU exclude the first request; CPU uses Linux
process ticks, so use a large sample.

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

## Russian keyboard proximity

Compare releases against a full indexed OpenCorpora cache:

```sh
python3 scripts/eval/production_keyboard.py \
  --orthos ./target/release/orthos --baseline /path/to/previous/orthos \
  --morph-lexicon "$ORTHOS_MORPH_CACHE" --audit-fixes --without-maps \
  --sample 512 --no-regressions > keyboard.json
```

The [handwritten chat challenge](../testdata/fixtures/eval/keyboard_chat.tsv)
contains 64 single-key slips and 8 separate fused particle probes. Paired
correct messages and seven literal wrappers per typo count as controls,
not extra positives. In `manual.candidate.chat.groups.one_key`, `exact`
means a unique replacement with the exact byte range. `includes_expected`
means a validated two-choice response contains the target **without**
an implicit winner. Do not pool these as unique hits. Ambiguity controls
can also return `valid_pair` for distinct dictionary forms at the same
key position. The manual regression gate requires both alternatives for
«наьираемого», rejects newly bad edits and lost successes, and checks
automatic previews if requested. Table exclusion repeats the manual tests.

The optional synthetic probe measures source recovery, not field precision.
Starting at RLI3 bucket 41,179, `--sample 512` generates 512 unknown forms
per length (5–6, 7–12, 13–20) and position (last two vs. all earlier)
combination. Known mutations are controls. Contrasts cover truncation,
dropped letters, extra neighbor keys, swaps and distant substitutions.
`changes_by_group` separates new outcomes from inherited alerts. Synthetic
results are not release gates. On Linux, add `--passes 3` for alternating
CLI runs of single and 32-OOV requests with a 256-form cache. These are not
phone measurements.
