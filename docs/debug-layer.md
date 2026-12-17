# Debug layer
**English** | [Русский](debug-layer.ru.md)
`orthos debug` is the machine-readable inspection path for deterministic grammar diagnostics.
It is intentionally separate from normal human output: ordinary `check` stays compact,
while `debug` emits the full `CheckResult` plus a structured `debug` snapshot.

## CLI

```bash
cargo run -- debug examples/bad.txt --rules rules --profile strict > debug.json
```

Useful slices:

```bash
jq '.debug.engine.rule_outputs[] | select(.raw_issue_count > 0)' debug.json
jq '.debug.analysis.fact_store.government_frames[] | select(.kind == "Verb")' debug.json
jq '.debug.language_model.verb_government.entries[] | select(.lemma == "говорить")' debug.json
```

## Snapshot shape

The current schema version is `20`.

The snapshot contains:

- `analysis.summary_before` and `analysis.summary_after`;
- optional token and morphology dumps;
- `fact_store.summary` (including `eliminated_readings`);
- `fact_store.disambiguation` with one proof per eliminated morphological reading;
- `fact_store.clause_boundaries` with marker/kind/confidence spans;
- `fact_store.predicate_cores` with proven predicate centers that do not require an explicit subject;
- `fact_store.zero_copula_nominal_cores` with typed nominal subject/predicate evidence, separator state, blockers, and dash policy;
- `fact_store.clause_cores` with explicit subject/predicate facts, word order, predicate kind, and confidence;
- `fact_store.clause_dependencies` with marker → parent/dependent predicate links, resolution state, and blockers;
- `fact_store.clause_junctions` with nested-subordinator structure, closing comma, continuation predicate, and `то/так/но` correlative state;
- `fact_store.clause_hierarchy` with predicate nodes, roots, dependency-link ids, depth and blockers;
- `fact_store.clause_coordinations` with independent/shared-subject/common-element clause coordination and comma policy;
- `fact_store.coordination_series` with repeated-conjunction role/context proof, existing/missing comma state, and blockers;
- `fact_store.prepositional_scopes` with relation-backed preposition + resolved nominal-group scope;
- `fact_store.introductory_constructions` with stable sentence-initial phrase structure and comma state;
- `fact_store.relative_clauses` with the resolved antecedent, relative pronoun, relative predicate, inferred main predicate, and opening/closing-boundary state;
- government frames with governor/dependent/cases/confidence/blockers/conflict status;
- verb-government frame `model_ref` when a frame was produced from the language model;
- `engine.execution_plan`;
- per-rule raw/suppressed/emitted issue counts;
- language-model inventories for verb/adjective government, distributive periods, and partitive quantifiers.

`model_ref` is intentionally source-facing. For a verb-government frame it records:

- `lemma`: the registry lemma that matched the governor;
- `complement_kind`: direct or prepositional complement;
- `preposition`: the preposition required by the seed row, if any;
- `source_id`: the seed source identifier;
- `note`: the short seed-row explanation.

This lets a developer compare three layers without guessing:

1. `debug.language_model.verb_government.entries`: what the model knows;
2. `debug.analysis.fact_store.government_frames[].model_ref`: which model row fired;
3. `debug.engine.rule_outputs`: which rule emitted or suppressed the final issue.

The same source trace is also copied into `DiagnosticProof.facts` for emitted issues as `model_lemma`, `model_complement_kind`, `model_preposition`, and `model_source_id`.

## Zero-copula nominal facts

Debug schema version `20` exposes `debug.analysis.fact_store.zero_copula_nominal_cores`. The model records the proven subject and nominal predicate, evidence kind, clause-start kind, separator
state, independent `dash_policy`, blockers, and whether a dash is required. Actionable cores are projected into `predicate_cores` with `predicate_kind: Nominal` and into
`clause_cores` with the explicit subject; both use `source: ZeroCopulaNominal`. Dependency,
hierarchy, and coordination consumers therefore see one shared predicative structure.

```bash
jq '.debug.analysis.fact_store | {zero_copula_nominal_cores, predicate_cores}' debug.json
```

## Clause-dependency hierarchy

Debug schema version `20` exposes `debug.analysis.fact_store.clause_hierarchy`. The snapshot has
`root_ids`, `max_depth`, and predicate nodes with `incoming_links`, `outgoing_links`, `depth`,
`actionable`, and `root`. Nested links refined through a junction additionally expose
`refinement_junction` in `clause_dependencies`.

```bash
jq '.debug.analysis.fact_store | {clause_dependencies, clause_junctions, clause_hierarchy}' debug.json
```

## Clause-coordination facts

Debug schema version `14` exposes `debug.analysis.fact_store.clause_coordinations` with common-element provenance. Each entry
records the conjunction, left/right predicates, explicit or shared subjects, a typed common
initial element when proven, separator state, blockers, and the derived comma policy.

```bash
jq '.debug.analysis.fact_store.clause_coordinations' debug.json
```

`IndependentClauses` may require a comma; `SharedSubjectPredicates` suppresses the compound-clause
comma; `CommonInitialElement` can prove that an existing comma must be removed. Dependency-backed common subordinate scope exposes `common_element_source_dependency`.

## Prepositional-scope facts

Debug schema version `20` exposes `debug.analysis.fact_store.prepositional_scopes`. Each scope
combines a known preposition, a resolved nominal group (including modifiers), actionable
preposition government, modifier agreement, common-island proof, and the governed case set.

```bash
jq '.debug.analysis.fact_store.prepositional_scopes' debug.json
```

## Introductory-construction facts

The same schema exposes `debug.analysis.fact_store.introductory_constructions`. The conservative
initial inventory currently contains `в частности`, `иными словами`, `более того`, and
`как правило`. A construction remains actionable when its required comma is missing;
`requires_closing_comma` represents that punctuation state explicitly.

```bash
jq '.debug.analysis.fact_store.introductory_constructions' debug.json
```

## Coordination-series facts

Debug schema version `20` exposes `debug.analysis.fact_store.coordination_series`. A repeated-
conjunction series is not just a token pattern: it records the homogeneous role, a proven context
head, optional governed case, members, connectors, existing comma spans, missing-comma gaps, and
explicit blockers.

```bash
jq '.debug.analysis.fact_store.coordination_series' debug.json
```

Current actionable contexts are `VerbGovernment`, `SubjectPredicate`, and `ModifierHead`. Known
phraseological pairs remain visible as blocked series instead of disappearing from the model.

## Recoverable predicate evidence

Debug schema version `11` extends `predicate_cores` with `source` and
`normalized_surface`. `source: RecoverableNegatedVerb` means the surface token itself had no
morphological reading, but the conservative negation-spacing model proved that splitting `не`
reveals a finite verbal base. The original token remains the predicate token; the recovered base
is evidence, not a silent text rewrite.

This lets higher syntax survive a proven lower-level spelling error while keeping the assumption
visible in debug output.

## Clause-junction facts

Debug schema version `10` adds `debug.analysis.fact_store.clause_junctions`. A junction is
created only for a nested pair already proven by the dependency graph. It records the inner
predicate, the comma closing the inner clause, the continuation predicate, an optional
`то/так/но` correlative, and whether the gap between the two subordinators already contains a
comma. `SeparableNestedClause` licenses an opening comma; `TightCorrelative` explicitly blocks
that edit.

```bash
jq '.debug.analysis.fact_store.clause_junctions' debug.json
```

## Clause-dependency graph

Debug schema version `9` adds `debug.analysis.fact_store.clause_dependencies`. These entries
connect a subordinate marker to predicate evidence on both sides. `Direct` and
`InitialDependent` entries resolve an actual parent/dependent predicate pair.
`NestedRightContext` deliberately keeps only boundary evidence when a nested marker appears
before the first right-side predicate; it does not invent a direct attachment. An inner marker
whose parent is hidden behind another unresolved marker is reported with
`UnresolvedParentMarker`.

```bash
jq '.debug.analysis.fact_store.clause_dependencies' debug.json
```

This distinction lets punctuation rules use `proves_subordinate_boundary` without forcing
stronger syntactic ownership than the model can justify. Rules that need a real dependency
edge must require `actionable: true`.

## Clause-core facts

Debug schema version `8` adds `debug.analysis.fact_store.predicate_cores` and `clause_cores`. A predicate core proves a predicate role after disambiguation without requiring an explicit subject; this covers null/shared subjects and imperatives. A clause core is a
predicate-centered, explicitly proven subject-predicate fact derived after contextual
disambiguation. It records preposed vs postposed subject order, the predicate morphology
(`FiniteVerb`, `ShortAdjective`, `ShortParticiple`, or `Predicative`), source relation,
confidence, and the shared syntactic island. Competing adjacent subject-predicate readings
are resolved globally so one subject and one predicate participate in at most one selected core.

```bash
jq '.debug.analysis.fact_store | {predicate_cores, clause_cores}' debug.json
```

## Nominal attachment decisions

In v20, `debug.analysis.fact_store` can also show [nominal reference evidence](language-model/17-agreement-and-nominal-reference.md):

- `nominal_references`: nonlexical candidates in head order. Member and connector token indices
  are capped separately at `max_tokens`; counts are untruncated.
- `nominal_attachments`: supported agreement edges in graph order. Compare `lexical_compatibility`
  to `decision`, `reason` and `source`. Join by `head_token`; `alternatives` excludes the lexical head.

Each list obeys `max_fact_items` and disappears when empty. A group can license a lexical mismatch.

```bash
jq '.debug.analysis.fact_store | {nominal_references, nominal_attachments}' debug.json
```

## Relative-clause facts

`relative_clauses` (v6) supplies comma rules and cross-clause agreement suppression with an antecedent,
relative token, predicate, optional main predicate, closing boundary and pronoun role (`subject`, `direct_object`,
`governed_object`, `prepositional_object` or `unresolved`). V7 adds `relative_expected_case` when proven,
e.g. `говорить о` → prepositional. Two optional v20 lists distinguish role from attachment:

- `fronted_relatives`: in `код которых инженер проверил`, `front_role: direct_object` belongs to `код`;
  `subject_token` points to `инженер`. Compare `retained_cases` (contextual token) with `attachment_cases`
  (synthetic edge). The optional `attachment` uses the same decision fields as `nominal_attachments`. Indices include whitespace.
- `relative_alternative_conflicts`: the preposition licenses `expected_case` but neither candidate agrees.
  `alternatives[].conflicts[]` lists each mismatch (subject, then object). No head or repair is chosen.

The lists use `relative_token` order and omit text. Each obeys `max_fact_items` and is omitted when empty.

```bash
jq '.debug.analysis.fact_store | {relative_clauses, fronted_relatives, relative_alternative_conflicts}' debug.json
```

## Additional seed inventories

Debug schema version `5` adds bounded inventories for the newer typed seed models:

```bash
jq '.debug.language_model | {
  adjective_government,
  distributive_periods,
  partitive_quantifiers
}' debug.json
```

Each inventory keeps the full `entry_count`, while `entries` is truncated by `DebugLimits.max_language_model_entries`. This makes a disabled or low limit distinguishable from an empty model.

## Development contract

A new model-backed detector should add tests at two levels:

1. fact/model tests: the expected linguistic fact exists in `LinguisticFactStore`;
2. rule/debug tests: the rule emits or suppresses the expected issue and debug explains why.

Do not use ad-hoc `println!` debugging as the contract. If a fact matters, expose it in the debug snapshot or in a proof object.


## Language-model fixture coverage

Debug schema version `2` added positive fixture coverage for verb government:

```bash
jq '.debug.language_model.verb_government | {entry_count, fixture_count, false_positive_fixture_count, entries_without_fixture}' debug.json
```

Expected healthy state for the built-in seed is:

```json
{
  "entry_count": 29,
  "fixture_count": 29,
  "false_positive_fixture_count": 8,
  "entries_without_fixture": []
}
```

If `entries_without_fixture` is non-empty, a model row was added without a regression fixture. Do not paper over that with a detector tweak; add the fixture and morphology row first.


## False-positive fixture visibility

Debug schema version `3` added `false_positive_fixture_count` for verb government.
This does not list every negative fixture by default; it gives a cheap
health signal that the model has a silence contract. The fixtures themselves live
in `data/grammar/verb_government.false_positive.tsv` and are enforced by the
model-backed Rust regression.

For island-based false positives, debug should still expose the candidate frame
with a blocker such as `DirectSpeechBoundary` or `ParenthesisBoundary`. That is
deliberate: the system can show why it did not emit, instead of making the
candidate disappear without explanation.


## Clause-boundary link safety

Debug schema version `4` adds `debug.analysis.fact_store.clause_boundaries`.
This is a reusable syntax signal, not a verb-government one-off. Verb-government
frames that cross an actionable subordinate marker such as `что` must stay visible
in `government_frames`, but with `ClauseBoundary` in `blockers` and `conflict: false`.

Useful slice:

```bash
jq '.debug.analysis.fact_store | {clause_boundaries, government_frames: [.government_frames[] | select(.blockers[]? == "ClauseBoundary")]}' debug.json
```

This protects the conservative policy from `IDEA.md`: model-backed grammar rules
should skip unsafe clause links instead of issuing confident diagnostics across
shallow syntax boundaries.
