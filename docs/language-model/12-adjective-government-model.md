# Adjective Government Model

## Goal

Model case government by reliable short predicative adjectives with the same
fact/proof/fix pipeline used for verb and preposition government. The model is
lexically conservative: a frame exists only for an adjective/complement shape
present in the committed seed registry.


The trusted seed now contains 19 frames. In addition to the original `рад`,
`доволен`, `богат`, `полон`, `достоин`, `верен`, `подобен`, `уверен в`,
`склонен к`, `готов к`, and `равноценен` coverage, it includes clean short-adjective
dative predicates for `равен`, `свойственен`, `полезен`, `вреден`, `понятен`,
`интересен`, `доступен`, and `известен`. A nominative dependent on a direct
frame is still preserved as a possible postposed subject.

## Typed frame shape

`AdjectiveGovernment` is a validated domain value. It has a normalized lemma,
a non-empty case set, and one algebraic complement kind:

- `DirectObject`: no preposition is representable;
- `PrepositionalObject`: a non-empty modeled preposition is required.

The semantic key is `(lemma, complement_kind, preposition)`, not lemma alone.
This permits future polyvalency without boolean flags or correlated optional
fields.

Wire input is the six-column seed:

```text
lemma  complement_kind  preposition  allowed_cases  source_id  note
```

The trusted type has private fields and no `Deserialize`; seed parsing and smart
constructors establish the invariants once.

## Syntax construction

An adjective frame is built only when all surviving analyses of the governor:

1. are adjectives;
2. are short-form adjectives;
3. resolve to one lemma with one or more registered valency frames.

For a direct frame, the bounded nominal-group search starts immediately after
the adjective. For a prepositional frame, the next word must be the exact
modeled preposition and must have a preposition reading; only then does the
nominal-group search begin.

The selected dependent is role-projected to nominal-head analyses before the
case frame is created. This is important for surface homonymy such as
`встречу`, which can be both a noun and a finite verb in OpenCorpora.

## Case narrowing

The frame compares the dependent nominal-head case set with the cases licensed
by adjective valency. This can add information beyond generic preposition
government.

Examples:

```text
рад встречу       -> рад встрече
уверен в проект   -> уверен в проекте
```

The generic prepositions `в` and `на` can license more than one case; the
adjective frame selects the case required by the lexical relation.

## Safety

The model reuses common government-frame safety:

- syntactic-island and clause-boundary blockers;
- strong diagnostic proofs;
- role-projected nominal heads;
- conservative whole-group inflection;
- postcondition re-checking after auto-fix.

Direct frames additionally suppress a conflict when the following nominative
nominal can be a postposed subject compatible with the short adjective, e.g.
`полон зал`.

A prepositional frame never jumps over a different preposition, punctuation,
or an unmodeled relation.

## Seed contract

Every seed frame must have one executable fixture keyed by the full semantic
frame key. Fixtures contain a valid sentence and an invalid sentence. Rust
integration tests run the actual checker for every row; Python dev validators
check seed/fixture completeness before Rust compilation.

## Current scope

The first production seed covers direct dative/genitive/instrumental frames and
selected prepositional frames such as `уверен в`, `склонен к`.

Future expansion should prefer frames where adjective valency materially
narrows ambiguity and where both positive and false-positive regressions can be
written. Polysemous or register-dependent frames should not be added merely to
increase seed size.

The `согласный с` and `похожий на` frames are intentionally excluded from the
trusted seed: adjacency alone cannot distinguish complements from adjuncts in
`с утра работать` and `на фотографии`. Reintroducing them requires a
relation-level adjunct/complement proof.

### Shared valency across adjective and passive participle readings

The reviewed pair `уверенный` (short adjective) / `уверить` (short passive
participle) shares the complement `в + prepositional`. Both readings remain
available; only the common frame is licensed. No other homonym or preposition
is generalized from this case. Disambiguation and frame construction use the
same eligibility helper. Dictionary evidence: [уверить](https://www.lexicography.online/у/уверить).
