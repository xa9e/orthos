# Practical evaluation suite and structural corpus audit

The practical suite is a manifest-driven layer above individual normalized JSONL fixtures. Its job is to make corpus composition and structural health deterministic while keeping detector quality results separate. A genuine Orthos false positive or false negative is valid evaluation data and **must not** be removed merely to make the structural audit green.

The registry is `testdata/fixtures/eval/practical-suite.manifest.json`. Entries are sorted by `name` by the runner, so execution and summaries do not depend on JSON object order or on filesystem traversal order. Shared quality defaults (including the bundled demo morphology path) live in `quality_defaults`; a slice only overrides them when needed.

## Commands

Run only the deterministic structural audit:

```bash
python scripts/eval/run_practical_suite.py audit \
  --output reports/eval/practical-suite/structural-summary.json
```

Run the full practical suite (structural audit first, then every enabled slice through `benchmark_jsonl.py`):

```bash
python scripts/eval/run_practical_suite.py full \
  --checker-bin "$CARGO_TARGET_DIR/debug/orthos" \
  --output reports/eval/practical-suite/summary.json
```

The full command is observational with respect to detector quality by default. It can therefore contain real FP/FN cases without failing because Orthos currently misses or over-detects them. To opt into a slice's existing benchmark quality gate, add `--quality-gates`; quality-gate failures then use a different suite status/exit path from structural failures.

For CI logs, `--format json` prints a single stable JSON object. The suite summary has no timestamp or runtime field. Detailed per-slice benchmark reports remain separate files under `reports/eval/practical-suite/`. Each run stages its report in a fresh temporary directory. Missing, malformed, or inconsistent reports are execution failures, even if the subprocess exits successfully. Only validated reports are atomically published; a failed slice does not reference a previous run’s report. Use separate report directories for concurrent suite invocations.

## What the structural audit measures

The summary reports total/valid/malformed records; clean and dirty counts; counts by dataset, inferred rule domain, labels, and manifest category; duplicate IDs and duplicate input texts; dirty records without a correction; records that simultaneously declare a clean expectation and contain dirty evidence; and missing labels. Structural gates enforce per-slice minimum sizes plus manifest-level minimum corpus/category/domain/dataset coverage and maximum anomaly counts.

A record is considered dirty when the corpus itself provides error evidence, such as a differing correction/target, edits, non-empty `metadata.expected_rule_ids`, `expectations.input_must_trigger`, or an explicit dirty label. This classification never consults the checker output. A clean expectation includes an empty `metadata.expected_rule_ids`, `expected_clean`/`clean` metadata, or an explicit `clean-reference`/`clean-control` label; combining that with dirty evidence is reported as a structural contradiction.

Domain counts are record counts, not confusion metrics. Domains are inferred from rule IDs found in `metadata`/`expectations` and from canonical domain labels (`grammar`, `syntax`, `morphology`, `orthography`/`spelling`, `punctuation`, `typography`, `style`). Each record contributes at most once to a given domain.

## How to add an evaluation slice

1. Add the normalized JSONL fixture under `testdata/fixtures/eval/`. Keep the standard normalized fields (`id`, `dataset`, `source_file`, `input`, `correction`, `targets`, `edits`, `labels`, `metadata`); fixture-specific expectation data may use additional fields such as `expectations`.
2. Add one object to `slices` in `practical-suite.manifest.json`. Usually only `name`, `path`, `categories`, and `min_records` are required. The default quality mode is `strict` + `isolated-batch` + JSONL isolation.
3. If the slice has a separately approved quality gate, add `quality.gate_config`. This does **not** turn it into a structural gate and is used only when the suite is invoked with `--quality-gates`.
4. Raise global structural minimums (`min_total_records`, relevant category/domain/dataset floors) when the new slice is intended to increase guaranteed corpus coverage. Do not raise anomaly ceilings just to hide accidental duplicates or malformed records.
5. Run the structural command and `python -m pytest tests/dev_tools/test_practical_suite_audit.py`. Then run `full` with a built checker to collect detector behavior. Real quality misses belong in the benchmark result; they are not corpus-shape failures.

Minimal registry entry:

```json
{
  "name": "new-agreement-slice",
  "path": "testdata/fixtures/eval/new_agreement_slice.jsonl",
  "categories": ["agreement", "practical"],
  "min_records": 40
}
```

No Python framework change is needed for another JSONL slice with the normalized contract.

## Practical context and round-two coverage

The default manifest includes the 120 round-two common-error positives, 144 independent clean controls, and 24 context-boundary examples (12 erroneous inputs with corrected counterparts and 12 clean controls). The latter cover quotation scope, reflexive verb endings, finite government frames, case preservation and Unicode offsets. Its paired differential expectations identify the intended diagnostic without pretending to know the exact set of all diagnostics produced by the strict profile.

Metalinguistic quotation classification is conservative and cached once per input document. It distinguishes explicit linguistic mentions from speech introductions and supports simple coordinated lists of quoted forms. It is not a general discourse parser.

## Partial rule contracts and lexical regressions

Some GEC records declare only a subset of the intended rule behavior in
`expectations.input_must_trigger`, `expectations.input_must_not_trigger`
and `expectations.correction_silent_rules`. The benchmark reports these as
`partial_rule_contract`: required rule hits/recall, forbidden-rule violations,
fully matched records, per-rule counts, and all failed obligations. Undeclared
rules are not treated as either correct or incorrect. An unrelated diagnostic
on an erroneous text cannot satisfy a missing required rule.

The lexical expansion includes 92 exact token/replacement regression pairs
in `practical_lexical_expansion.tsv`, with 32 natural sentence-level error
examples and 12 clean controls in `practical_lexical_natural.jsonl`. These
are development regressions, not a blind holdout set. The natural fixtures
declare UTF-8 byte spans, expected rule IDs and exact replacement strings.

For reproducible A/B testing, pin the checker binary, morphology TSV, rule
tree and corpus for each run. Change only the intended component when
isolating its contribution; do not compare aggregate scores across different
corpus compositions.

The contextual grammar slice `practical_contextual_grammar.jsonl` adds five
error/correction pairs and seven clean controls. Its partial contracts test
singular agreement with compound numerals ending in one, fronted accusative
objects in indefinite-personal clauses, and verbatim scholarly quotations.
A number conflict can be proven even when nominative and accusative remain
ambiguous; an automatic replacement must satisfy both readings. The
fronted-object guard requires a noun accusative reading and a finite,
transitive plural predicate, rather than a suffix-based assumption.

The `practical_tsya_contextual.jsonl` slice has 15 error/correction pairs and
20 controls for the reflexive verb endings -тся/-ться. Each error carries an
exact UTF-8 byte span, required rule ID and replacement, not just an
expected diagnostic count. The controls include preposed infinitives,
question pronouns, punctuation and line boundaries, metalinguistic mentions,
and code spans. The finite repair must not fire if a later possible
predicate can license the original infinitive. These are development
regressions, not an independent blind test of Russian syntax.

Legacy exact-case phrase rules can opt into `focus_changed_word: true` when
exactly one alphabetic word differs and the surrounding bytes are identical.
The whole phrase is still matched, but the diagnostic and replacement cover
only that word. This allows equivalent diagnostics to consolidate with the
contextual ending detector without changing unrelated phrase rules.

The verb-valency slice `practical_verb_valency.jsonl` adds ten error/correction
pairs and fifteen clean controls. It tests direct and prepositional objects
across up to two reviewed adverbs, inflected governor lemmas, and boundary
conditions. Morphological disambiguation and government frames share the
negated-accusative case policy. A competing lexical governor interpretation
cannot independently prove a conflict. For `читать`, a dative recipient
followed by a plausible accusative content group is not an erroneous object.

The subordinate-boundaries slice `practical_subordinate_boundaries.jsonl`
adds eighteen error/correction pairs and twenty-one controls. Integration tests
apply the exact byte-range edits to the input and compare the entire result,
including whitespace. Temporal `когда/пока` openings require independently
proven finite subject-predicate cores and an explicit right-side subject.
Conditional `то` must not be confused with the demonstrative in `то письмо`;
compound conjunctions with focus/negation remain conservative. The proven main
subject boundary includes its agreeing attributive group. A potentially
ambiguous correlative before that group requires intransitivity evidence.

The verified fix planner recognizes a narrowly proven same-span overlap:
a missing-comma correction to comma plus one space subsumes normalization
of the same run of ASCII spaces. It requires actionable punctuation proof
and exactly one competing multiple-spaces correction. Other overlap
components remain subject to the existing conservative rejection policy.

The `practical_morph_paradigms.jsonl` slice tests adjective case repairs
and the separation of prepositional government from the government of a
cardinal quantifier. The outer preposition must not force its own case on
the counted noun in `через пять минут`. Both demo and production morphology
should be evaluated explicitly because the demo can hide missing readings
and the full dictionary can expose previously untested ambiguity.

The `practical_compound_cardinal_roles.jsonl` slice distinguishes lexical
POS from the locally proven cardinal role. A composable sequence may project
OpenCorpora's adjectival `один` to a cardinal without modifying the underlying
dictionary. The case-folded abbreviation homonym of `сто` is excluded only
for a mixed/lowercase cardinal component inside a proven compound; an
all-uppercase token or another ambiguous reading blocks that projection.
Single-component relations must not claim a noun already owned by the complete
compound. Both the ordinary and simulated external dictionary are tested for
exact repair; the production cache is evaluated independently.

Postposed `спустя` is guarded when a preceding dictionary-backed duration
supports that attachment. Agreement repairs may not invalidate an already
proven compatible preposition attachment. These are bounded safety constraints,
not general temporal or ellipsis parsing.

The `practical_subject_role_boundaries.jsonl` slice tests competing
attachments of indeclinable nouns and boundaries between relative pronouns
and following attributive groups. The subject model rejects a speculative
adjacent attachment when an earlier unambiguous inanimate nominative head
already licenses the intransitive finite predicate and the adjacent noun
has an indeclinable genitive reading. This is an ambiguity blocker, not
a proof that the earlier head is always the syntactic subject.
The expanded nominal modifier detector stops at a relative pronoun with
an actionable clause role, or a bounded comma + case-licensing preposition
cue, without suppressing conflicts inside the following nominal group.

For the bounded sentence-initial subject + finite transitive verb + object
pattern followed by a prepositional relative clause, the relative agreement
rule can also prove a conflict across both antecedent alternatives. It
requires a case-licensed relative pronoun and a nearby proven clause
predicate, without crossing a line or punctuation boundary. This diagnostic
lists both incompatible antecedents and intentionally has no replacement:
the absence of a compatible local antecedent does not identify the intended
referent. No artificial single-antecedent agreement edge is introduced.

The `practical_shared_head_coordination.jsonl` slice exercises contrastive
attributes sharing a singular noun. The syntax model licenses an additional
plural interpretation only for reviewed opposing adjective classes, a
literal additive connector, a common case-compatible head, and uninterrupted
local attachment. The original singular lexical readings are preserved.
A plural nominative postpositive participle can additionally license
plural predicate agreement across a bounded comma-closed participial phrase
with an unambiguous intransitive finite predicate and no competing postposed
subject. Unknown or ambiguous tails are left unresolved.
Case-incompatible participles remain diagnostic; the replacement layer
must not change a potentially plural referent to singular merely to satisfy
the literal head. A case-licensed preposition with a local nominal complement
is not a nominal competitor, even if the dictionary has a letter-name homonym.

The `practical_foreign_agreement_bridges.jsonl` slice records exact
predicate edit offsets and replacement strings for the shared-head
coordination construction with plain foreign terminology inside the
participial phrase. A proven agreement relation may cross a foreign phrase
only when every grammar-opaque overlap is fully interior and consists of
space-separated Latin words. Other opaque overlaps remain barriers.
The proof retains the complete relation span, but the issue and edit target
only the predicate. Tests separately verify overlapping code/URL barriers
and exact byte preservation of the foreign text.

The `practical_prepositional_role_boundaries.jsonl` slice separates fixed
prepositional complements from subsequent attributive groups and prevents
prepositional homonyms from being claimed by a short adjective's direct
valency frame. The same fixed-complement registry is consulted by
disambiguation and attributive relation construction. A dictionary-backed
preposition reading blocks the competing direct adjective frame, including
when the following prepositional phrase is malformed. Independent
preposition government remains responsible for its own case constraints.

The `practical_technical_reference_boundaries.jsonl` slice checks qualified
Maven coordinates and local GitLab merge-request references. The coordinate
recognizer requires a dotted ASCII group and an artifact, with bounded
optional colon-separated components. An unqualified `!number` is protected
only after a same-line MR or merge request label. Terminal punctuation is
not part of the protected atom. Numeric sentence starts must not turn the
first subsequent word into a capitalization target.

The contextual reflexive spelling slice is also evaluated with native
OpenCorpora morphology. A finite VERB reading with number and tense
(or imperative mood and person) is sufficient when the separate verb
form tag is absent. Explicit nonfinite tags are not overridden. The CLI
preload set includes the alternative -тся/-ться spelling, including
when the source typo has no lemma index entry. An indexed-cache
integration test disables the project supplement and exercises both
single-input and JSONL requests. The ambiguous modal "может" requires
a directly preceding sentence-initial nominative singular pronoun
when a competing conjunction reading remains.

The `practical_indefinite_personal_roles.jsonl` slice distinguishes fronted
accusative objects from explicit nominative subjects before plural
transitive verbs, including native OpenCorpora finite readings without
an explicit Finite tag. A preposition-like indeclinable proper-name
homonym with a case-licensed intervening nominal complement also blocks
a speculative subject relation. The latter check consults surface
readings before downstream relations are constructed, because contextual
disambiguation may already have discarded the competing nominal reading.

The `practical_secondary_case_government.jsonl` slice tests native
locative readings in static-location verb frames. Case government is
directional: an observed locative satisfies an expected prepositional
case, and an observed partitive satisfies an expected genitive case,
but neither implication is reversed. The same predicate is used by
the government registries, disambiguation and nominal government frames.
This is not a lexical license to generate locative forms for every noun;
the dictionary must supply the observed secondary-case reading.

The `practical_temporal_adjunct_roles.jsonl` slice distinguishes source-time
prepositional groups from modeled instrumental complements. A reviewed
singular time noun in genitive after `с/со`, with compatible modifiers,
can block an otherwise conflicting prepositional verb frame using
`CompetingAdjunctRole`. The original frame and its modeled case remain
intact; no unrestricted genitive alternative is added to the valency
registry. Other temporal constructions and competing adjunct roles
remain unresolved by this narrow guard.

The `practical_temporal_adjunct_complements.jsonl` slice tests subsequent
prepositional verb complements after source-time adjuncts. The traversal
is bounded to two uniquely resolved temporal groups and stops at
punctuation, newlines, unknown group structure, or syntactic boundaries.
Resolved case-government frames now retain the dependent group span
separately from the complete evidence span. Replacement inflects only
modifiers within that group, so an earlier adjunct remains byte-identical.
Three basic-rule cases were checked end-to-end with the native morphology
cache and the CLI fix command; expanded-rule conflicts remain diagnostic-only.

The `practical_prepositional_quantity_composition.jsonl` slice checks
oblique prepositional verb frames containing a single numeral. When
the verb-selected numeral reading gives a unique noun case and number,
at least one noun reading must satisfy both constraints together.
A secondary locative reading cannot license a singular noun after
a numeral requiring plural. The proof records both case and number.
The original GEC regression "Говорили о двух дому" must remain
actionable with native morphology. Equivalent nested quantity and
verb-government edits may coalesce only when both have actionable
proofs and produce byte-identical resulting outer text; differing
targets remain rejected.

The `practical_concessive_clause_boundaries.jsonl` slice covers the
compound conjunction "несмотря на то что" in initial and medial
position. An initial subordinate may precede an indefinite-personal
main clause when the first finite verb is proven intransitive and the
following accusative nominal has a proven plural transitive predicate.
A reviewed plain Latin nominal phrase may supply the subordinate
subject; code, punctuation and line breaks remain barriers. Competing
transitivity readings still block this additional inference. Native
OpenCorpora evaluation is required alongside the synthetic integration
fixture because the latter does not represent all dictionary homonyms.

The `practical_nested_initial_boundaries.jsonl` slice covers correlative
initial clauses whose main subject contains a substantivizable full
adjective, and an initial clause with an embedded `что` complement.
The correlative recovery requires an intransitive subordinate predicate
and compatible nominative adjective readings. The embedded-complement
recovery requires an opening comma, a proven short-predicate inner
core, and an adjacent independent pronoun-led finite core. Reciprocal
nearest-predicate links are not accepted as evidence of the closing
comma position. This detector-level recovery does not yet repair the
dependency hierarchy for other consumers. Native-cache evaluation
and exact-edit integration tests cover both failure modes.

The `practical_causal_indefinite_boundaries.jsonl` slice extends the
bounded indefinite-personal boundary proof to initial "поскольку",
"хотя" and "так как". The new cases require a proven Russian subordinate
subject, an intransitive subordinate verb, and a singular accusative
nominal immediately before an unambiguously plural transitive main
predicate. The reviewed foreign-subject bridge remains confined to the
original concessive construction. A potentially discordant ClauseCore
with the same noun/predicate configuration is not independent evidence
for a comma: the nominal may be an object rather than a subject. Defer
that boundary to the stricter role proof and abstain if the subordinate
verb has competing transitivity readings. Corrected counterparts and
independent clean controls are included; these are development
regressions, not a blind holdout.

### Exact document reuse in isolated JSONL benchmarks

In `isolated-batch` mode with the JSONL protocol, the benchmark now checks each
distinct document surface once per slice, across both original and corrected
texts. Equality is exact: whitespace, line endings, case, and Unicode
normalization are not modified. Results are projected back to every original
record in its original order, so duplicate documents still contribute all
their individual expected labels and occurrences to quality metrics. This
optimization assumes the checker's documented independent-document semantics
and a fixed checker configuration for the whole invocation.

The `configuration.checked_documents` counter reports submitted record
surfaces (before joining in `batch` mode), and
`configuration.deduplicated_documents` indicates whether the optimization
was active. Runtime counters continue to count checker process invocations.
Use `--no-deduplicate-documents` on either `benchmark_jsonl.py` or
`run_practical_suite.py full` for the previous source/target execution pattern,
for example to test independence or compare execution overhead. Joined
`batch` mode, `per-record` mode, and the legacy-lines protocol retain their
previous execution semantics. Existing report metrics are unchanged; only
runtime and execution configuration should differ for equivalent runs.

### Bounded parallel quality slices

Pass `--jobs N` to `run_practical_suite.py full` to execute at most N
independent slice benchmarks concurrently. The default is 1. For N > 1
an explicit prebuilt `--checker-bin` is required to avoid competing Cargo
builds. Use a separate reports directory for each concurrently invoked suite;
the worker isolation is within a single suite, not between separate suites
sharing the same output directory. Keep the checker, rules, fixtures and
morphology files unchanged while the suite is running. Production JSONL
morphology requires prebuilt current indexes.

Each worker owns its temporary report and publishes it atomically only
after checking the subprocess exit status and report validity. An execution
failure is reported for that slice without suppressing other slices.
Summaries remain ordered by manifest slice name regardless of completion
order. Quality gates retain their previous semantics.

Choose N according to available CPU cores, RAM and storage bandwidth,
not just the host's logical CPU count. Independent checkers have independent
working sets. Start with 2 on memory-constrained machines; measure before
increasing concurrency. A parallel run can be slower on a host with
contended storage or throttled CPU.

### Archiving historical checker binaries

Large historical ELF checker snapshots can be compressed losslessly using
Zstandard without retaining a second uncompressed copy:

```sh
python scripts/eval/archive_checker.py compress reports/eval/iteration-23/orthos-before
python scripts/eval/archive_checker.py restore reports/eval/iteration-23/orthos-before
```

The archive uses the historical `.zst` and `.zst.json` sidecar format.
The sidecar records the original basename, SHA-256, byte length and file mode.
Compression verifies decompressed bytes before deleting the original,
synchronizes archive and metadata to disk, and refuses mismatched existing
archives. Restore recreates the exact original path and executable mode,
verifies the bytes, and leaves the archive intact. Existing correct restored
files are accepted. An incomplete archive publication can be retried while
the original remains present.

Archive operations are serialized per directory. Only archive immutable,
inactive checker snapshots: other tools must not mutate these files or
their archives concurrently. The tool requires a Linux/Android filesystem
supporting directory locking, atomic rename and fsync, Python 3.11+ and
the `zstd` executable. Do not use it for morphology caches, rules or
fixture datasets. Restore a compressed checker before rerunning its
historical benchmark command.

The `practical_compound_initial_boundaries.jsonl` slice covers initial
"после того как" and "в случае если" with proven finite predicate boundaries.
It includes split conjunctions, the conditional correlative "то", incomplete
clauses, and line breaks. The latter are rule-specific negative controls:
the independent sentence-capitalization rule may report lowercase line starts.
The native OpenCorpora homonym "вышли" (indicative "выйти" versus imperative
"выслать") is resolved by the local nominative-subject projection. All four
positive records and all ten rule-specific negative controls now pass. The
independent capitalization diagnostics on two line-break controls remain.
The original clause-punctuation slice verifies both new compound markers
against independently specified byte-offset expectations.

The technical-reference slice includes reviewed dotted references: JavaScript
`Promise` static members, ASCII systemd unit-name suffixes, and `.tar`
archive names. The suffix inventory follows
[systemd.unit(5)](https://www.freedesktop.org/software/systemd/man/latest/systemd.unit.html)
and the member inventory follows the
[MDN Promise reference](https://developer.mozilla.org/en-US/docs/Web/JavaScript/Reference/Global_Objects/Promise).
These are bounded recognition patterns, not full language or filename parsers.
A reviewed dotted reference immediately followed by punctuation and Cyrillic
prose protects only the reference; external punctuation and sentence
capitalization remain independently checkable. Arbitrary dotted word pairs
are not added to this allowlist.

The previous abbreviation heuristic suppressed missing spaces before uppercase
letters even after ordinary Cyrillic words (e.g. `Сервис.Ошибка`). The new
sentence-spacing slice requires detection on eight such boundaries and
protects six abbreviation, initial, numeric and technical controls. For
Cyrillic contexts, the surface detector now limits the uppercase exception
to one-letter uppercase initials and reviewed abbreviation stems shared with
sentence segmentation. The legacy exception for other scripts and mixed
notation remains. Suppression controls do not assert that compact forms
such as `г.Москве` satisfy every typographic convention.

Native OpenCorpora A/B (strict, isolated batch, 471 records per build):
technical-reference contracts 13/22 -> 22/22, clean-record false positives
6 -> 0; technical-clean negatives 11 -> 8 false-positive records and 13 -> 9
diagnostics; technical-practical report unchanged except configuration and
runtime. All 188 dirty records remain detected. Report artifacts:
`reports/eval/iteration-49/{before,after}/`.

Native OpenCorpora A/B (strict, isolated batch, 316 records per build):
sentence-spacing TP 0 -> 8, FN 8 -> 0, FP 0 -> 0, contracts 6/14 -> 14/14.
The technical-reference, technical-clean and markup/code reports are
identical except configuration and runtime. All 718 automated tests passed.
Report artifacts: `reports/eval/iteration-70/{before,after}/`.

The resultative-coordination slice separates bare `поэтому` from a
preceding coordinating conjunction (`и поэтому`, `а поэтому`, etc.).
The resultative detector must not insert a comma inside that conjunction +
adverb sequence. Independent-clause punctuation remains the responsibility
of the clause-coordination detector, and missing-comma controls require that
specific rule rather than accepting a diagnostic at the wrong position.

Native OpenCorpora A/B (strict, isolated batch, 561 records per build):
resultative-coordination FP 6 -> 0, TP 5 -> 5, contracts 4/12 -> 12/12;
technical-clean FP 8 -> 7; technical-practical and punctuation-clause
reports unchanged except configuration and runtime. Across these four
slices, TP 216 -> 216, FN 17 -> 17, FP 15 -> 8. All 653 automated tests
passed on the final test configuration. Reports:
`reports/eval/iteration-88/{before,after}/`.

The clause-coordination-role-boundaries slice exercises nominal coordination
before a subordinate marker and preposition/initial homonymy. A fallback
subject must not be inferred from a single-letter Russian preposition.
An actionable direct subordinate dependency crossing the interval from a
coordinating conjunction to its proposed right predicate blocks that link.

Native OpenCorpora A/B (strict, isolated batch, 570 records per build):
TP 218 -> 218, FN 17 -> 17, FP 11 -> 6. Technical-clean FP 7 -> 5,
technical-practical FP 1 -> 0, new slice contracts 6/9 -> 8/9.
Punctuation-clause and resultative-coordination reports unchanged except
configuration and runtime. All 655 automated tests passed.
Known remaining failures in the new slice: homogeneous subordinate
coordination without a repeated marker (005), and an object mistaken for
a coordinated subject in the corrected form of 008. These are retained,
not excluded from the evaluation. Reports:
`reports/eval/iteration-106/{before,after}/`.

Conditional coordination without a repeated subordinate marker now retains
scope ambiguity explicitly. The PossibleHomogeneousSubordinate blocker
prevents an unsupported missing-comma diagnosis for a parallel finite clause
after an actionable direct conditional dependency (если), when no separator
or intervening subordinate marker proves a boundary. It does not establish
a new dependency or authorize removal of an existing comma.

Native OpenCorpora A/B (strict, isolated batch, 251 records per build):
TP 40 -> 40, FN 17 -> 17, FP 6 -> 5, target contracts 8/9 -> 9/9.
The other three reports are unchanged except configuration and runtime.
All 608 library tests passed. One unrelated agreement diagnostic in the
corrected form of record 008 remains. Before reports:
`reports/eval/iteration-106/after/`; after:
`reports/eval/iteration-127/`.

A binary coordinated-subject candidate is rejected when its first nominal
has a competing direct-object reading licensed by an immediately preceding
verb with an independently established compatible subject, and its second
nominal agrees with the following predicate. This prevents a spurious
plural-subject edge spanning two clauses, including when the separator is
missing. The rule does not establish a general object attachment.

Native OpenCorpora verification (strict, isolated batch, 263 records):
record-level TP 82, FN 32, FP 5, TN 144 unchanged; target diagnostics 7 -> 6.
All nine clause-coordination-role-boundary contracts pass, with zero target
diagnostics. Grammar-agreement and subject-role reports match iteration-47
baseline content; technical-clean matches iteration-127. All 610 library
tests passed. Reports: `reports/eval/iteration-140/`.

Explicit bare question-mark operator mentions (e.g. Russian "оператором ?,")
protect only the question-mark byte when followed immediately by a comma,
semicolon, or colon. The detector respects the tokenizer's punctuation
clusters and does not treat ordinary terminal question marks as notation.
Native OpenCorpora regression (563 records): TP 219, FN 17 unchanged;
FP 5 -> 4, TN 322 -> 323; target diagnostics 6 -> 4. Sentence-spacing,
clause-punctuation and technical-practical reports retain their previous
content. All 612 library tests passed after fixing punctuation-cluster
recognition. Reports: `reports/eval/iteration-150/`.

For an unambiguous nominative head followed by "того же" and a reviewed
indeclinable inanimate noun, compatible genitive modifier evidence permits
recovery of the earlier subject instead of the adjacent foreign noun.
This is a bounded construction, not general nested nominal attachment.
Native OpenCorpora regression (260 records): TP 83, FN 32 unchanged;
FP 4 -> 3, TN 141 -> 142. Agreement, subject-role and foreign-agreement
control reports retain their previous content. The native paired test
confirms correct subject recovery, a real gender mismatch correction, and
preservation of a standalone foreign subject. All 613 library tests passed.
Reports: `reports/eval/iteration-164/`.

An instrumental dimension noun followed by a number and a recognized
digital storage unit (e.g. "объёмом 2 ТБ") blocks the unit from being
treated as a standalone subject. Native OpenCorpora regression (263
records): TP 84, FN 32 unchanged; FP 3 -> 2, TN 144 -> 145. Agreement,
subject-role and prepositional-quantity control reports retain their
previous content. All 614 library tests passed. Native controls confirm
both dimension variants and preservation of a genuine agreement error.
The standalone measurement subject "2 ТБ осталось" still receives a
pre-existing erroneous masculine agreement suggestion; this narrow
attachment fix does not model variable agreement of measurement subjects.
Reports: `reports/eval/iteration-174/`.

Preposition-locked modifier conflicts now retain an alternative plural
noun reading when the preposition licenses its case and the adjacent
head has a genitive noun reading. This suppresses the false positive
on "для данных времени выполнения". The initial unrestricted noun
alternative regressed "В новом конфигурации"; restricting it to plural
noun readings restored the full prepositional-role report. This is a
conservative ambiguity blocker, not proof of lexicalization or semantic
attachment. Native OpenCorpora comparison (261 records): TP 84, FN 32
unchanged; FP 2 -> 1, TN 143 -> 144. Three control reports are unchanged,
including all 14 prepositional-role contracts; 615 library tests passed.
Native paired checks confirm the full technical sentence is silent and
the configuration agreement error is retained. The isolated phrase
"Для новых времени." is still undetected with the production lexicon,
although the synthetic lexicon regression detects it. Do not interpret
the synthetic result as native coverage. Reports: `reports/eval/iteration-183/`
(first failed variant preserved under `first-attempt/`).

Initial subordinate comma detection no longer splits a predicate-first
main clause between a directly preceding negative particle and its
verb. The boundary is moved before the particle only when the
subordinate predicate directly precedes it; otherwise the detector
abstains instead of guessing the role of an intervening phrase.
Native OpenCorpora comparison (312 records across seven slices):
TP 66, FN 17 unchanged; FP 4 -> 3, TN 225 -> 226. The technical clean
slice now has 130/130 silent input records and zero target diagnostics.
All six control reports retain their substantive content.
615 library tests and all six practical subordinate integration tests
passed. Native paired controls verify exact comma placement before
"не отвечает" and preservation of the already punctuated forms.
An unknown foreign subject in "Хотя контейнер стартует Pod не
получает трафик" remains unresolved: the invalid comma after "не"
is suppressed, but a correct comma is not yet recovered.
Reports: `reports/eval/iteration-202/`.

Full native baseline at 9ee4ef3 (reports/eval/iteration-204):
39 slices, 2181 records, TP 1000, FN 179, FP 7, TN 995.
Record-level precision 99.30%, recall 84.82%, F1 91.49%,
specificity 99.30%. On the 35 SHA-256-matched slices (2124
records) against iteration 47, TP 975 and FN 179 are unchanged;
FP 19 -> 7 and TN 951 -> 963. Technical clean negatives now
have 130/130 silent input records; technical-practical has zero
false positive input records. No substantive report changes on the
other 33 matched slices. Four unmatched slices are excluded from
paired comparisons. The remaining false-positive records are in
document context (2), compound initial boundaries (2), linguistic
clean negatives (2), and subordinate boundaries (1).
These are curated record-level detection metrics, not an independent
estimate of real-world accuracy or exact correction quality.

Comitative subject regression (reports/eval/iteration-214):
616 library tests passed; CLI build passed. On five SHA-256-matched
native slices (283 records) TP 88 and FN 32 remain unchanged,
FP 2 -> 0, TN 161 -> 163. All 136 linguistic clean negatives
are silent; the other four reports have identical substantive fields.
Eleven paired native examples confirm plural and singular companion
constructions, preservation of wrong-gender, wrong-person and
inanimate-instrumental conflicts. The blocker is applied to all
matching subject-predicate edges before deduplication, not just to
the edge generated from the prepositional scope. This is a conservative
competing-role blocker, not a complete comitative subject model;
a full-corpus rerun is still required for the new revision.

Compound initial line-wrap capitalization regression (reports/eval/iteration-225):
616 library, 6 subordinate-boundary and 66 technical-text integration
tests passed; CLI build passed. On six SHA-256-matched native slices
(468 records), TP 205 and FN 26 remain unchanged, FP 4 -> 2,
TN 233 -> 235. The target slice has 4 TP and 10 TN; the other
five reports have identical substantive fields. Ten paired native
examples confirm three suppressed capitalization false positives,
preserved explicit sentence/paragraph boundaries, and preservation
of the same-line missing-comma diagnostic. Sentence segmentation is
unchanged. The fixture with a missing comma directly before a newline
is a rule-specific boundary control, not evidence that its punctuation
is correct. A preexisting capitalization false positive after an
explicit comma and newline was also reproduced; it is outside this
patch and should receive a separate continuation-boundary regression.

Visible comma line continuation (reports/eval/iteration-237):
the capitalization detector now abstains after a visible comma followed
by exactly one line break in Cyrillic prose. Sentence segmentation is
unchanged; blank lines, terminal punctuation and ordinary independent
lines retain their existing behavior. The sentence-spacing slice grows
from 14 to 24 records (6 clean, 4 dirty additions); suite totals are
2191 records, 1008 clean and 1183 dirty across 39 slices.
On five SHA-256-matched native slices (358 records), TP 115 and FN 0
remain unchanged, FP 7 -> 2 and TN 236 -> 241. The expanded target
slice improves from 19/24 to 24/24 rule contracts and FP 5 -> 0.
All four control reports have identical substantive fields.
616 library, 6 subordinate-boundary, 66 existing technical-text
and 22 Python tests passed. The new technical-text test passed on
a targeted rerun after correcting its Markdown-heading expectation:
both prior and new binaries already abstain there. The first failed
test log is retained. CLI build and structural audit passed.
This change does not establish a general multiline syntax model,
does not correct erroneous commas, and does not address colon or
semicolon continuations.

Short-adjective homonym and genitive attachment (reports/eval/iteration-248):
the maximal nominal-group selector now rejects a two-word candidate
whose sole modifier has only short-adjective readings, whose proposed
head has only genitive noun readings, and whose first token also has
a standalone nominal-head alternative. This preserves "права" as the
object head in "проверьте права доступа". No lexical exception is used.
617 library tests and CLI build passed. Seven SHA-256-matched native
slices (473 records) compared with the most recent available reports
from iterations 204, 214 and 237 show TP 121, FN 38 unchanged,
FP 2 -> 1, TN 312 -> 313. All six control reports have identical
substantive fields. This is a comparison to historical reports, not
a fresh execution of the immediately preceding binary on every slice.
Eight paired examples executed with both adjacent binary versions
confirm removal of the false government warning in the full document
033 and its isolated sentence, while preserving the genuine control
warning "Проверьте доступа". The malformed phrase "Проверьте права
доступ" remains undetected. Document 027's competing genitive subject
attachment remains unresolved. This narrow selection change does not
establish a general model of genitive noun dependencies.

Negated predicate after a genitive dependent (reports/eval/iteration-259):
the bounded transparent subject-predicate relation can recover an earlier
nominative-only inanimate noun before a genitive nominal dependent and
"не". The competing nominal readings must satisfy the existing genitive
dependency proof; the finite predicate must be intransitive and not
marked impersonal. Head selection does not depend on agreement with
the predicate. The new test asserts the recovered subject and both
compatible and conflicting agreement. The initial test fixture omitted
the particle's required nonempty feature field; after correcting that
fixture, all 618 library tests and the CLI build passed.
Seven SHA-256-matched native slices (483 records) compared against
historical reports from iterations 204, 214 and 248: TP 126 and FN 32
unchanged, FP 2 -> 1, TN 323 -> 324. Six control reports have identical
substantive fields. Document-context now has 24 TP, 16 TN, no FP/FN.
Eight paired native examples preserve the existing genuine agreement
and government warnings while removing the false warning in document
027 and its isolated sentence. These slice comparisons reuse prior
reports, not fresh runs of the adjacent binary on all records.
The recovery is deliberately bounded to negation; it is not a general
dependency parser. The remaining subordinate-boundary FP and known
agreement/government misses are outside this fix.

Split causal conjunction subject guard (reports/eval/iteration-272):
"потому, что" can expose an ambiguous "что" reading as a nominative
pronoun to the shallow subject-predicate candidate generator. The new
bounded guard requires all of: token "что", an available conjunction
analysis, an immediately preceding comma, and the preceding word
"потому" separated only by whitespace. It is applied both to adjacent
subject-predicate candidates and clause subject-context validation;
it does not globally suppress interrogative or relative "что".
Nine paired native examples removed the two false agreement diagnostics
for "Он ушёл не потому, что устал, а потому, что его позвали" and
"Он ушёл потому, что его позвали", while preserving the genuine
mismatch in "Он ушёл потому, что друзья позвал его". Other examples
cover ordinary causal, interrogative, indirect-question and relative
uses. The separate "Это то, что его беспокоит" hyphen false positive
and the missed "Что произошли?" agreement error remain unchanged.
619 library tests pass and the CLI builds. Six SHA-256-matched control
slices (469 records) were compared with iteration-259 reports: TP 122
and FN 32 unchanged, FP 1 -> 0, TN 314 -> 315. The only changed slice
was practical_subordinate_boundaries (39 records); the other five
control reports have identical substantive fields. This is a targeted
slice comparison, not a fresh full-corpus benchmark.
Emphatic-to demonstrative complement guard (reports/eval/iteration-273):
The lexical "emphatic_to_pronoun_seed" rule previously treated any
"word + то" pair as a missing hyphen, including demonstrative "то"
(lemma "тот", neuter singular nominative/accusative). The bounded
context guard now abstains when that reading is followed by demonstrative
complement evidence: "же", a concordant nominal head, an actionable
subordinate-clause marker or relative adverb, or a preposition followed
by a case-marked pronoun. It preserves particle suggestions when no such
complement follows. A 21-case CLI matrix suppressed all 8 prior
demonstrative/relative false positives and retained all 5 genuine
emphatic-particle detections; 8 additional relative-clause controls also
remained clean. The existing 110-record technical-orthography fixture
still detects all 4 curated emphatic-to seed examples (080-083); its
record-level totals are TP 100, FN 10, FP 0, with no negative records
and therefore no specificity estimate. The 620 library tests, 23 CLI
unit tests, and 5 OpenCorpora attributive integration tests pass.
`cargo clippy --offline --all-targets` passes with existing warnings
outside the changed detector. A full `cargo test --offline` run reaches
an unrelated `cli_language_model_fixes` failure: the demo morphology
fix test expects "которую" -> "которой" but receives the unchanged form.
The global `cargo fmt --all -- --check` also reports pre-existing
formatting differences in unrelated test files; the changed detector
file passes its targeted rustfmt check.

Iteration 274–277 follow-up (reports/eval/iteration-274):
The initial demonstrative guard required a dictionary reading of "то"
and suppressed genuine emphatic particles before questions and adverbial
phrases. The revised guard works with sparse demo morphology, checks
relative and nominal complement evidence, and distinguishes soft line
wraps (LF, CRLF, CR) from paragraph boundaries. On the paired 37-case
matrix, the pre-274 binary produced demo TP 15, TN 0, FP 22, FN 0 and
production TP 5, TN 22, FP 0, FN 10. The final revision produced TP 15,
TN 22, FP 0, FN 0 with both backends. All 620 library tests and both
relative CLI integration tests pass. The production technical-orthography
110-record report is identical to iteration-273 in every field except
configuration and runtime, with matching input SHA-256. This is targeted
regression evidence, not a new full-corpus benchmark.

The separate relative CLI failure was caused by two valid feminine
instrumental forms "которой" and "которою" in the demo lexicon (8571d5c).
The engine correctly diagnoses the incorrect case without guessing a
replacement. Commit df29469 tests this abstention and an unambiguous
masculine replacement separately.

A separate 17-case exploratory matrix found eight existing false positives
for "то и дело" and alternating "то ... то" / "то ли ... то ли".
These remain a separate follow-up; the general coordination model does
not currently include "то" in its conjunction inventory.

Iteration 278–279 (reports/eval/iteration-277 and iteration-279):
Local bounded lookahead now preserves "то и дело" and paired alternating
conjunctions "то ... то" and "то ли ... то ли", without adding "то" to
the global coordination inventory. The 19-case unit test preserves
emphatic controls, sentence boundaries, paragraph boundaries and "то есть".
All 621 library and both relative CLI integration tests pass. Both backends
pass all 54 focused matrix records each (21 TP, 33 TN, 0 FP, 0 FN).
The practical suite now includes 33 curated clitic boundary records
(20 clean, 13 dirty) with explicit partial-rule obligations. Both demo
and production reports satisfy all 66 obligations each: 13 required
hits and 53 forbidden-rule checks. Other rules still emit diagnostics:
demo has 2 target sentence-capitalization diagnostics; production adds
2 subject-predicate agreement diagnostics. These are not attributed to
the clitic rule. Structural audit: 2224 records, 1028 clean, 1196 dirty,
no findings; all 22 practical suite audit Python tests pass.
The lookahead remains conservative and bounded; complex coordination
with internal punctuation or missing separators is not proven here.
