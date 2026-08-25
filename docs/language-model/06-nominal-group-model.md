# Nominal-group candidate model

**English** | [Русский](06-nominal-group-model.ru.md)

The model promotes the the current model `governor + one modifier + head` bridge into a
small typed nominal-group layer. The goal is still not full Russian parsing; the
point is to stop making grammar detectors rediscover the same local group shape
with private token-window hacks.

## Why this layer exists

Earlier morphology-backed grammar rules worked mostly on adjacent pairs:

```text
preposition -> nominal
numeral -> noun
adjective -> noun
```

That misses ordinary Russian groups where one or more modifiers intervene:

```text
согласно новому важному приказу
два новых больших дома
новый важный приказ
```

The head of the group is the word that satisfies government or quantity
constraints. Modifiers are separate dependents that need agreement constraints.
Treating all of this as pairwise adjacency is the road to regex-spaghetti with a
morphology sticker slapped on top.

## New syntax primitives

```text
NominalGroupCandidate {
    start_token,
    end_token,
    modifiers,
    head,
    span,
    confidence,
    blockers,
}

GovernedNominalGroupCandidate {
    kind,
    governor,
    group,
    span,
    confidence,
    blockers,
}
```

Public extractors:

```text
short_nominal_group_candidates(tokens, max_modifiers)
preposition_governed_nominal_group_candidates(tokens, prepositions, max_modifiers)
numeral_governed_nominal_group_candidates(tokens, max_modifiers)
```

The legacy relation API remains available:

```text
preposition_nominal_group_candidates(...)
numeral_nominal_group_candidates(...)
```

Those functions now consume the typed group candidates and expose the old
`left/right` relation shape for detectors that have not migrated yet.

## Implemented seed rules

```text
ru.grammar.preposition_nominal_group_government_basic
ru.grammar.numeral_nominal_group_agreement_basic
ru.grammar.nominal_group_modifier_agreement_basic
```

Covered examples:

```text
valid:   Согласно новому важному приказу, встреча перенесена.
invalid: Согласно новому важному приказа, встреча перенесена.

valid:   Два новых больших дома стояли рядом.
invalid: Два новых больших дом стояли рядом.

valid:   Новому важному приказу присвоили номер.
invalid: Новый важному приказу присвоили номер.
```

## Conservative limits

The model is intentionally small:

- only contiguous word groups are accepted;
- newline-separated groups are blocked;
- punctuation-separated groups are blocked by construction;
- group length is capped by the detector call site, currently up to three modifiers;
- morphology still decides whether a candidate is actually usable;
- relative-pronoun readings such as `который` are not treated as proven modifiers without separate syntactic evidence;
- a modifier is not attached rightward when it already agrees with a plain left head, or when a genitive complement separates it from a later agreeing head;
- a direct-plural modifier is not forced onto a capitalized proper name known only in oblique singular forms, and an instrumental adjective before or after a finite predicate is treated as potentially predicative;
- `Subx` readings, pronominal plural forms before a singular proper name, adjectives agreeing with a pronoun to the left, and a capitalized accusative adjective after a transitive predicate are competing non-modifier roles unless stronger local structure resolves them;
- an immediate known preposition can lock `modifier + noun` roles and suppress irrelevant lexical homonyms of the preposition, modifier, or head;
- in a bounded two-modifier group, a pronominal first modifier may be licensed after a proven predicate when the second modifier independently agrees with the same head; this does not generalize to sentence-initial substantivized pronouns;
- unresolved ambiguity still blocks diagnostics when no stronger typed context projects a role;
- coordination, apposition, detached modifiers and participial clauses are not parsed.

The important design shift is the API. New rules can now ask for a *group with
modifiers and head*, not just a nearest token.

## Typed slots

The structural group now stores semantic slots directly:

```text
NominalGroupCandidate {
    modifiers: Vec<NominalModifierSlot { token_index, token }>,
    head: NominalHeadSlot { token_index, token },
    token_range,
    blockers,
}
```

This removes the old downstream convention that reconstructed modifier identity
as `group.start_token() + offset * 2`. Consumers now receive a typed role and a
`TokenIndex` produced once by the group builder, so whitespace/token-layout
arithmetic cannot silently change which token a morphology query targets.

`ResolvedNominalGroupCandidate` now attaches role-projected morphology after contextual ambiguity reduction. Structural slots remain morphology-free, while syntax consumers can request noun/head-only or modifier-only readings. Preposition-locked and bounded-group contexts may project away a competing POS reading only when the surrounding typed structure licenses that role; otherwise the ambiguity remains visible and suppresses the diagnostic.

## Bridge to quantity phrases

The nominal-group model now also serves `QuantifiedNominalGroupCandidate`: a compound numeral phrase may govern either a head-only group (`двадцать пять домов`) or a short group with modifiers (`двадцать два новых дома`). This required allowing the internal group builder to construct zero-modifier head groups for syntax consumers that need a counted noun without an adjective slot.

The crucial design point remains unchanged: nominal grouping is structural, while morphology decides whether a candidate is safe enough for diagnostics.
