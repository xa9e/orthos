# Predicate and clause-core model

**English** | [Русский](14-predicate-and-clause-core-model.ru.md)

## Goal

Complex Russian punctuation cannot be implemented reliably from surface markers alone. A
subordinator, conjunction, comma candidate, or participial boundary is useful only after the
engine can prove where predication exists. The model therefore exposes two different facts:

- `PredicateCore`: a proven predicate center; an explicit subject is not required;
- `ClauseCore`: a resolved explicit subject-predicate pair built on morphosyntactic relations.

The split is intentional. Russian freely omits or shares subjects (`Он ушёл потому что устал`),
and imperatives form clauses without a nominative subject (`так что включите fallback`). At the
same time, rules that need word order or subject identity must not infer those facts from a bare
predicate.

## Pipeline

The current fact-store order is:

1. tokenize and build syntactic islands;
2. contextually disambiguate morphology;
3. build `PredicateCore` facts from readings whose predicate role is unanimous;
4. build morphosyntactic subject-predicate relations;
5. resolve competing relations into explicit `ClauseCore` facts;
6. build provisional `ClauseDependencyGraph` links from markers, predicate cores, islands, and sentence boundaries;
7. build `ClauseJunction` facts for safely bounded nested marker pairs and refine provisional nested links;
8. derive `ClauseDependencyHierarchy` roots and depths from actionable dependency links;
9. consume graph/hierarchy evidence in clause-aware punctuation detectors.

No detector is expected to repeat nominative-case projection, imperative filtering, or
predicate-POS classification when an appropriate core already exists.

For adjacent preposed noun subjects, the morphosyntactic relation may project
away an imperative homonym only after its attachment guards succeed, every
subject reading is a nominative noun, and at least one indicative reading
agrees. All predicate readings must be finite indicative/imperative verbs.
This local projection preserves the shared ambiguity model; it does not
extend to a potential preposed object, an incompatible indicative reading,
or a relation across punctuation or a line break.

## PredicateCore

A predicate core records:

- token and token index;
- shared syntactic island;
- predicate morphology class;
- syntax confidence.

The predicate role must be proven by **all retained readings**. A noun/verb homonym therefore
does not become a predicate core merely because one reading is verbal.

Current predicate kinds are:

- `FiniteVerb` — finite verb, including imperative forms;
- `Predicative`;
- `ShortAdjective`;
- `ShortParticiple`;
- `Ambiguous` — never actionable.

Infinitives are deliberately excluded from `FiniteVerb`.

`PredicateCore` is the right evidence for clause-boundary rules that do not need an explicit
subject. For example, both predicates are available in `Он ушёл потому что устал`, even though
only the first predicate has an overt subject.

### Recoverable finite predicates

A predicate core may also be built from a **proven lower-level correction**. The first supported
case is fused `не + finite verb`: when the surface token is unknown to morphology, is not a
lexicalized `не` verb, and the existing negation-spacing model proves a verbal base, the core
keeps the original token but marks `source = RecoverableNegatedVerb` and stores the recovered
base in `normalized_surface`.

For example, `Я знаю что незнаю ответ` can still prove a predicative right side for `что`, while
the orthography layer independently reports `незнаю → не знаю`. Recovery is rejected when the
surface is already morphologically known, when the `не` form is lexicalized, or when recovered
readings do not unanimously prove a finite predicate.

This is deliberately an evidence bridge between layers, not an implicit autocorrection pass.

## ClauseCore

A clause core records a selected explicit subject-predicate relation:

- subject term and predicate term;
- the complete subject span plus optional coordination-group provenance;
- `Preposed` or `Postposed` subject order;
- predicate kind;
- relation source (`SubjectPredicateAgreement`, quantified-subject agreement, coordinated-subject agreement, or zero-copula projection);
- span, island, confidence, and relation blockers.

A core remains useful when agreement itself is a confident conflict: the grammatical error does
not erase the structural hypothesis that these two terms form a subject-predicate relation.

### Coordinated subjects

An actionable additive `CoordinationGroup` can now project through the existing
`CoordinatedSubjectPredicate` agreement proof into `ClauseCore`. The conservative seed covers
`Маша и Петя пришли` and comma lists ending in `и`; the group supplies plural subject number,
shared nominative safety and the predicate head. The representative `subject` term remains the
first member for API compatibility, while `subject_span` covers the complete group and
`coordination_group_id` makes that representation explicit. Agreement conflicts such as
`Маша и Петя пришёл` still preserve the structural core and the agreement edge carries the
number conflict.

Projection is suppressed when the coordination proof itself is unresolved: disjunction does not
force plural number, first/second-person groups wait for person resolution, unsafe case ambiguity
is rejected, clause/island boundaries block the edge, and a member already proven as the subject
of another predicate wins over a surface coordination reading. Clause coordination also does not
reinterpret the representative first member as a singular shared subject; propagating an entire
coordinated subject to a later predicate requires a future group-level subject representation.

## Safe postposed subjects

Postposed subjects are essential for Russian word order but are dangerous for object/subject
confusion. The model accepts a postposed noun only when nominative subjecthood is proven. Besides
strict nominative readings, this includes the already typed inanimate nominative/accusative
syncretism when the predicate evidence makes subjecthood possible.

Thus `Заработала сеть` can produce a postposed subject relation even when the lexicon retains both
`nom` and `acc` readings of `сеть`, while `Увидела кошку` does not reinterpret an accusative-only
animated object as a subject. If an immediately preposed word already proves a subject role, or
looks like an out-of-vocabulary technical name atom (`.NET запускает сервисы`, `GitHub Actions
публикует артефакт`), the postposed nom/acc hypothesis is suppressed so an object cannot steal
subjecthood.

## Competition resolution

Adjacent Russian words can produce locally plausible but mutually incompatible relations. In
`сеть работает система отвечает`, for example, a local scanner may consider both
`сеть → работает` and postposed `система → работает`.

`ClauseCore` selection is global over the candidate relations in an island. Candidates are
ordered deterministically and selected under a one-subject/one-predicate constraint. This keeps
the two non-overlapping centers `сеть → работает` and `система → отвечает` instead of exposing a
competing local relation as an equally valid clause fact.

A narrow recovery path also handles a missing punctuation boundary after an already proven
postposed clause. In `заработала сеть система ожила`, the first inverted relation licenses a
second forward subject-predicate hypothesis only when the following two words themselves prove a
new subject and predicate. This is a missing-boundary hypothesis, not a general relaxation of
subject context.

## ClauseDependencyGraph

The fact store now adds a morphologically grounded graph above the earlier surface-only
`SyntaxDocument::ClauseGraph`. Each `ClauseDependencyLink` records a subordinate marker, order,
parent predicate when resolvable, dependent predicate when directly resolvable, a weaker
right-side boundary-evidence predicate, confidence, and explicit blockers.

Simple postposed subordination (`Он ушёл потому что устал`) becomes `Direct`. An initial
subordinate clause with two proven predicate centers becomes `InitialDependent`. Nested links are
built in two phases. In `Он сказал что если будет дождь, то останется`, the provisional outer
`что` is first `NestedRightContext`, while the inner `если` is blocked by
`UnresolvedParentMarker`: two predicates around a marker are not automatically a dependency edge.

When an actionable `ClauseJunction` proves the inner predicate, its closing comma, and the
continuation predicate, the graph refines both links. The outer link becomes
`NestedContinuation` (`сказал → останется`), and the inner link becomes
`NestedInitialDependent` (`останется → будет`). Both links keep `refinement_junction`, the id of
the junction that licensed the refinement. Weak temporal `когда/пока` ambiguity may be upgraded
only by this complete nested structure. If the closing comma is absent, the junction is not
actionable and no ownership is invented.

`proves_subordinate_boundary()` remains intentionally weaker than `is_actionable()` for provisional
links, while refined nested links are fully actionable.

### Coordinated dependents

When a subordinate marker immediately follows a single coordinating conjunction and the nearest
left predicate is already the dependent predicate of a resolved link, the new marker may inherit
that link's parent. The resulting `CoordinatedDependent` fact models structures such as
`Я знаю, что он придёт и что встреча состоится`: both `что` clauses attach to `знаю`, rather than
the second clause being incorrectly attached to `придёт`.

### Clause junctions

Nested marker pairs are promoted to `ClauseJunction` only when the inner predicate, its closing
comma, and a following continuation predicate are all proven. The model distinguishes:

- `SeparableNestedClause`: `что, если будет дождь, встречу перенесут`;
- `TightCorrelative`: `что если будет дождь, то встречу перенесут`.

The correlative inventory is deliberately narrow (`то`, `так`, `но`). This gives conjunction-
junction punctuation a typed fact instead of a substring exception.

### Clause dependency hierarchy

After junction refinement, actionable predicate centers are materialized as
`ClauseDependencyNode` objects. Each node records incoming/outgoing dependency-link ids, depth,
confidence and blockers. Roots have depth `0`; ordinary subordinate children have depth `1`;
refined nested clauses can therefore form depth `2+` structures. For example:

- `сказал` — depth 0;
- `останется` — depth 1;
- `будет` — depth 2.

`ClauseDependencyHierarchy` also exposes root nodes, predicate lookup and maximum depth. Independent
predications remain separate roots; coordinated subordinate clauses become sibling children of
the same parent.

## Consumers

The first consumers deliberately use different evidence strengths:

- initial subordinate-clause comma detection requires two explicit finite `ClauseCore` facts;
- generic single-word subordinator comma detection consumes `ClauseDependencyGraph` boundary evidence;
- stable multiword subordinators and focus-particle forms use the same graph, so null/shared subjects
  and imperatives remain covered without raw morphology scans;
- rules that need actual clause ownership can require an actionable dependency link instead of merely
  checking for predicates on both sides;
- homogeneous-subordinate punctuation consumes `CoordinatedDependent`;
- conjunction-junction punctuation consumes `ClauseJunction` and its correlative state;
- deeper consumers can use `ClauseDependencyHierarchy` instead of reconstructing parent chains from tokens.

The emitted diagnostics attach the proven left/right predicate centers to `DiagnosticProof`.

## Debug contract

Debug schema `20` exposes the current clause-model inventories:

```bash
jq '.debug.analysis.fact_store | {predicate_cores, clause_cores, clause_dependencies, clause_junctions, clause_hierarchy, clause_coordinations}' debug.json
```

A model-backed clause rule should be explainable from these facts rather than from hidden local
scans.

## Safety policy

- Cores are built only inside actionable syntactic islands.
- Predicate role must survive contextual disambiguation and be unanimous across retained readings.
- Infinitives do not count as finite predicate centers.
- Postposed subject recovery does not accept accusative-only objects.
- Cross-island subject-predicate links are not selected as clause cores.
- Missing-boundary recovery is licensed only by an already proven neighboring predicative structure.

## Current limits and next layer

The current layer does **not** yet claim a full clause parse. In particular it does not resolve:

- semantic control of infinitives;
- nested ownership beyond safely bounded adjacent junctions (for example deeper non-adjacent marker stacks);
- common elements beyond the initial-adverbial subtype implemented by the clause-coordination layer;
- hierarchy edges that require semantic control, ellipsis, or internal comma-bearing structures not represented by a safe junction.

Those are the next architecture targets. They can now be built on typed predicate/clause centers
instead of detector-local token scans.

See [Clause coordination model](15-clause-coordination-model.md) for shared subjects and common-element punctuation.

See [Zero-copula nominal predicate model](16-zero-copula-nominal-model.md) for nominal predicates and their `PredicateCore` projection.
