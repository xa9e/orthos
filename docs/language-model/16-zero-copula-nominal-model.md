# Zero-copula nominal predicate model

**English** | [Русский](16-zero-copula-nominal-model.ru.md)

Russian present-tense nominal clauses can contain a predicative center without an overt finite
copula. A punctuation-only detector that rescans `Москва столица` can insert a dash, but the rest of
the syntax layer then still sees no predicate. `ZeroCopulaNominalCore` turns the safely proven seed
case into a reusable language fact.

## Seed contract

The model remains intentionally narrow but now has two independent evidence kinds. An inanimate
proper-name nominative subject followed by a common nominative noun predicate, for example
`Москва столица России`, is recorded as
`InanimateProperSubjectCommonNominativePredicate`. The demonstrative pronoun `это` followed by a
common nominative noun, for example `Это ошибка`, is recorded as
`DemonstrativePronounSubjectCommonNominativePredicate`.

A core stores:

- subject and nominal predicate `ClauseTerm`s;
- syntactic island id;
- sentence-initial or post-subordinator clause start;
- separator state (`MissingDash` or `Dash`) and an independent dash policy (`Required` or `NotRequired`);
- separator span and whole core span;
- confidence and explicit blockers.

The model blocks cross-island pairs, a following lexical predicate in the same clause, coordinated
nominal tails that need a larger predicate structure, and an intentionally bounded long tail.
Animate proper-name subjects such as `Иван инженер` are outside this first seed rather than being
silently generalized from the dash rule.

## PredicateCore and ClauseCore projection

An actionable zero-copula core is projected into the common predicate inventory:

```text
ClausePredicateKind::Nominal
PredicateCoreSource::ZeroCopulaNominal
```

The same fact is also projected into `ClauseCore` with source `ZeroCopulaNominal`, an explicit
subject, a nominal predicate, and preposed subject position. The nominal predicate can therefore
participate in clause dependency/hierarchy while coordination consumers retain the subject. For
example, `Я знаю что Москва столица России` can produce the dependency `знаю → столица`, and the
nominal predicate becomes a depth-1 node under `знаю`.

This is the architectural reason for keeping the zero-copula fact below punctuation detectors: a
single proof feeds both dash policy and clause structure.

## Dash policy

`requires_dash()` is true only for an actionable core whose dash policy is `Required` and whose
separator state is `MissingDash`. The proper-name seed uses `Required`; demonstrative `Это ошибка`
uses `NotRequired`. Therefore the predicative fact is available to clause syntax without inventing
a punctuation error. An emphatic written `Это — ошибка` is also accepted as the same predication
with separator state `Dash`.

The existing `ru.punctuation.dash_inanimate_proper_nominal_predicate_basic` detector consumes only
the proper-name evidence instead of calling morphology again. Technical/opaque-span suppression
remains a detector policy, while grammatical evidence belongs to the model.

## Debug and proof contract

Debug schema `20` exposes `fact_store.zero_copula_nominal_cores`. The projected nominal predicate is also visible in `fact_store.predicate_cores`, while the
subject-bearing projection is visible in `fact_store.clause_cores`; both use the zero-copula source.

The rule capability contract exposes `ZeroCopulaNominalClause` as a typed syntax proof signal, so
this rule no longer appears as a morphology/surface-only diagnostic.

## Current limits

This seed does not yet cover:

- general animate nominal predicates (`Иван инженер`);
- demonstrative subjects beyond the narrow `это + common nominative noun` structure;
- adjective, numeral, infinitive, or multiword nominal predicates;
- predicate coordination (`Москва столица и центр`);
- semantic/copular distinctions where a dash is optional or context-sensitive;
- explicit past/future copulas, which belong to ordinary verbal predicate structure.

These extensions should widen `ZeroCopulaNominalCore` evidence kinds rather than adding new
punctuation-specific morphology scans.
