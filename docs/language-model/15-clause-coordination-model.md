# Clause coordination model

**English** | [Русский](15-clause-coordination-model.ru.md)

## Goal

Russian compound-sentence punctuation cannot be derived from the surface pattern `X и Y`.
The same conjunction may connect:

- two independent clauses: `Сервис отвечает, и воркер читает очередь`;
- two predicates with one subject: `Сервис отвечает и читает очередь`;
- two predications under one fronted element: `Утром сервис отвечает и воркер читает очередь`.

The model therefore exposes `ClauseCoordinationLink`, built above `PredicateCore` and
`ClauseCore`. Punctuation detectors consume this typed fact instead of rescanning morphology.

## Link structure

Each link records:

- coordinating conjunction and span;
- nearest proven predicate center on the left and right;
- explicit left/right subjects when locally provable;
- an inherited shared subject when the second predicate has no competing nominative subject;
- an optional typed common initial element;
- comma state and the insertion gap before the conjunction;
- confidence and explicit blockers.

Current link kinds are:

- `IndependentClauses`;
- `SharedSubjectPredicates`;
- `CommonInitialElement`;
- `Unresolved`.

## Explicit subjects

The layer first reuses selected `ClauseCore` facts. It may then recover a local preposed subject
for this coordination only when nominative subjecthood is proven against the relevant predicate
readings. This local proof does not mutate global `ClauseCore` selection.

That distinction matters because global clause-core selection intentionally resolves competing
relations conservatively, while a coordination junction may still have enough local evidence to
prove `воркер → читает`.

Coordination conjunction homographs are excluded from subject projection. In particular,
OpenCorpora contains proper-name noun readings for the letter `и`; those readings must never
create a spurious `и → читает` clause core.

A `ClauseCore` backed by an additive coordinated subject retains the first member as its
representative subject term but also records the full subject span and coordination-group id. The
clause-coordination layer therefore does not propagate that representative member alone as a
shared subject of a later predicate. Until group-level shared-subject propagation is modeled, this
case stays unresolved rather than manufacturing singular agreement from a plural subject group.

## Shared subject

If the left clause has an explicit subject, the right side has no competing nominative subject,
and the same subject is morphologically compatible with the right predicate, the link becomes
`SharedSubjectPredicates`.

This is the structural difference between:

- `Сервис отвечает и читает очередь` — shared subject, no compound-clause comma;
- `Сервис отвечает и воркер читает очередь` — distinct subjects, independent clauses.

The model does not infer a shared subject merely because a conjunction is present.

### Propagation across chains

Clause links are built left-to-right inside a sentence. When the left predicate of a new link is
the right predicate of the previous actionable link, its proven subject may be inherited. This
lets `Сервис читает и пишет и отправляет` keep the same shared subject through the whole chain,
and lets `Сервис отвечает и воркер читает и логгер пишет` preserve `воркер` as the left subject
of the second independent-clause link. The debug flag `left_subject_inherited` makes this
propagation explicit.

## Common initial element

The implemented common-element subtypes are `InitialAdverbial`,
`InitialPrepositionalPhrase`, `InitialSubordinateClause`, and
`InitialIntroductoryConstruction`. All are deliberately narrow. An
initial adverbial is accepted only when:

1. exactly one word precedes the first clause center in the sentence;
2. its retained morphology proves an adverbial surface (adverb or a safe standalone
   instrumental nominal reading);
3. the right clause does not introduce its own initial adverbial before its subject/predicate;
4. two predicate centers are proven on the coordinated sides.

This distinguishes:

- `Утром сервис отвечает и воркер читает очередь` — common initial element;
- `Вчера сервис отвечал, и сегодня воркер отдыхал` — separate local adverbials, therefore no
  shared-element suppression.

The same fact works for subjectless/impersonal predication:
`Утром похолодало и пошёл снег`.

Initial prepositional scope is now materialized as reusable `PrepositionalScopeGroup`. It combines
a structural nominal group of up to three modifiers, resolved nominal roles, actionable
`PrepositionCaseGovernment`, every required `AttributiveAgreement`, and same-island proof. Thus
`В новой системе сервис отвечает и воркер читает очередь` is supported without treating an
arbitrary sentence prefix as a common element. A right-side local scope such as
`... и в старом кеше ...` blocks inheritance of the left scope.

An initial subordinate clause becomes common scope only when `ClauseDependencyGraph` already has
an actionable `InitialDependent` link whose parent is the left coordinated predicate. The marker
is currently restricted to `когда`, `если`, or `пока`; the subordinate clause must have one
closing comma before the first main clause; and the two main predicates must have compatible
finite tense/mood profiles. A right-side local modifier blocks this scope. The common-element fact
stores the originating dependency-link id, so the cross-layer inference is inspectable.

Thus `Когда сеть работает, сервис отвечает и воркер читает очередь` is modeled as common
subordinate scope, while `Когда сеть работает, сервис отвечал, и воркер читает очередь` remains
independent because the main finite profiles conflict.

A stable sentence-initial introductory phrase is represented by `IntroductoryConstruction`, not
by a punctuation-rule substring fallback. The first conservative inventory is `в частности`,
`иными словами`, `более того`, and `как правило`. If its own closing comma is present and its
continuation is the first coordinated clause, it can become
`InitialIntroductoryConstruction` common scope. The common-element fact keeps the originating
construction id for provenance.

The model still does **not** claim that all common secondary members are solved. Broader
introductory/parenthetical semantics and arbitrary multiword adverbials remain future subtypes.

## Punctuation policy

`ClauseCoordinationLink` exposes policy helpers instead of making detectors reimplement the
syntax:

- `requires_comma()` — actionable `IndependentClauses` without a comma;
- `forbids_comma_due_to_common_element()` — actionable `CommonInitialElement` with a comma.

The two current rules therefore share one language-model source:

- `ru.punctuation.comma_between_compound_sentence_parts` inserts a comma only for proven
  independent clauses;
- `ru.punctuation.no_comma_with_common_element_compound` removes a comma only for a proven
  `CommonInitialElement` subtype (adverbial, relation-backed prepositional phrase, or the narrow
  dependency-backed subordinate-clause scope).

`SharedSubjectPredicates` suppresses both edits.

## Repeated-conjunction coordination series

`CoordinationSeries` is the token-level companion to clause coordination. It is built from an
actionable `CoordinationGroup`, but repeated conjunctions become actionable only when a syntactic
role context is proven:

- `VerbGovernment`: nominal members share a case licensed by the preceding verb;
- `SubjectPredicate`: nominative members share a following plural predicate;
- `ModifierHead`: coordinated modifiers share the following nominal head;
- `SharedSubjectPredicates`: every predicate member has an actionable finite `PredicateCore` and
  is compatible with one proven preposed subject before the leading conjunction.

The series stores both `existing_comma_spans` and `missing_comma_gaps`. Therefore the punctuation
rule does not infer commas from raw `и ... и`: it asks the model whether a repeated-conjunction
series is actionable and whether a specific gap is missing its comma. Known fixed phraseological pairs are represented with `PhraseologicalPair` blocker. Predicate
series with infinitives, missing finite cores, or subject-agreement conflicts remain explicitly
blocked.

This fact powers `ru.punctuation.repeated_conjunction_homogeneous`.

## Safety rules

- Both sides require actionable `PredicateCore` evidence.
- Cross-island links are blocked.
- Semicolon, colon, dash, and other non-comma separators block the simple comma policy.
- A right-side local adverbial prevents inheriting a left initial adverbial as common scope.
- Local subject recovery uses the existing nominative-subject proof and agreement compatibility.
- A missing right subject is not enough to infer a shared subject; the left subject must also be
  compatible with the right predicate and no competing nominative must intervene.
- The current common-element detector is intentionally narrower than the full Russian grammar
  rule.

## Debug contract

Debug schema `20` exposes the model at:

```bash
jq '.debug.analysis.fact_store.clause_coordinations' debug.json
```

Useful fields are `kind`, `left_subject`, `right_subject`, `shared_subject`,
`left_subject_inherited`, `common_element`, `common_element_kind`,
`common_element_source_dependency`, `comma_span`, `requires_comma`, and
`forbids_comma_due_to_common_element`.

## Next layers

The highest-value extensions are:

1. broader prepositional/adverbial scope beyond the bounded resolved nominal-group model;
2. broader common-subordinate scope beyond the conservative `когда/если/пока` profile;
3. broader introductory/parenthetical constructions beyond the four stable initial phrases;
4. clause coordination with adversative conjunctions and explicit semantic blockers;
5. scope competition when multiple fronted elements are present;
6. longer mixed coordination chains and multi-token predicate members.

These extensions should add new `ClauseCommonElementKind` or coordination-resolution states rather
than special-casing individual punctuation rules.
