# Quantity model: numeral → noun

**English** | [Русский](04-quantity-model.ru.md)

The model adds the first explicit quantity relation layer. The goal is not to
hard-code `два дома` as a phrase. The goal is to represent the relation:

```text
quantifier/numeral -> counted noun -> expected case + number
```

## Why this belongs in the language model

Russian cardinal numerals are not ordinary adjective modifiers. In nominative
contexts the classes behave differently:

- `один` behaves like an agreeing modifier;
- `два`, `три`, `четыре` govern genitive singular;
- `пять` and higher cardinal numerals govern genitive plural;
- collectives and `полтора` use specialized typed rules;
- safe oblique cardinal cases and compound-cardinal case propagation are modeled in the generic relation;
- fractions and ranges still require separate relation models.

The existing `numeral_government_class` helper already encoded part of this. The
new `QuantityAgreementCheck` makes it available as a structured diagnostic
primitive instead of a bare compatibility value.

## New primitives

```text
QuantityRelationKind::NumeralNoun
QuantityConflict
QuantityAgreementCheck
numeral_noun_agreement_check(...)
```

The check returns one of three outcomes:

- compatible: at least one confident numeral/noun analysis fits;
- incompatible: all known analyses conflict and the conflict can be explained;
- unknown: morphology is missing, unsupported or ambiguous.

## Syntax relation candidate

`syntax/relations` now has:

```text
SyntaxRelationKind::NumeralNoun
adjacent_numeral_noun_candidates(...)
```

This is deliberately shallow. It creates only adjacent word candidates and lets
the morphology layer decide whether they are actually numeral/noun pairs. This
keeps the detector conservative while moving the project away from raw token
window hacks.

## Implemented seed rule

```text
ru.grammar.numeral_noun_agreement
```

Covered examples:

```text
valid:   два дома, пять домов
invalid: два дом, пять дома
```

## Special numeral gender: `оба/обе`

`ru.grammar.oba_obe_gender_agreement_basic` checks adjacent pairs whose morphology proves lemma `оба` and a noun with one gender class. Masculine and neuter nouns select `оба/обоих/обоим/обоими`; feminine nouns select `обе/обеих/обеим/обеими`.

The detector also validates the local case/number shape before reporting: nominative forms require a genitive-singular counted noun, while oblique forms require a plural noun in a matching case. Common gender, mixed noun homonyms, punctuation and malformed quantity shapes suppress the diagnostic. A replacement is emitted only when one counterpart surface in the same dictionary paradigm preserves the full case set.

```text
valid:   оба брата, обе сестры, обоих братьев, обеих сестёр
invalid: оба сестры, обе брата, обоих сестёр, обеих братьев
```

## Adjacent `полтора/полторы/полутора` groups

`ru.grammar.poltora_agreement_basic` checks adjacent direct and oblique forms. `полтора` selects masculine or neuter count nouns, `полторы` selects feminine nouns, and direct groups require a unique genitive-singular form.

The detector can repair either side or both sides when the same dictionary paradigms prove one target:

```text
полтора часов   -> полтора часа
полторы часа    -> полтора часа
полтора недели  -> полторы недели
полторы часов   -> полтора часа
```

For oblique `полутора`, the noun must be plural in a compatible genitive, dative, instrumental or prepositional case. A unique case-preserving plural form is suggested (`полутора часа` → `полутора часов`); when several readings remain possible (`полутора часу`), the diagnostic stays actionable but has no replacement. Valid pluralia tantum are accepted. Punctuation, unsupported cases and mixed lexeme targets remain silent; the full non-adjacent model stays planned.

## Direct collective numerals with feminine person nouns

`ru.grammar.collective_feminine_noun_basic` replaces the former literal phrase seed for collective numerals with feminine animate person nouns. In strict literary usage, these nouns select cardinal forms. Direct pairs derive both the numeral and genitive-singular noun form; safe oblique pairs preserve the noun and replace only the numeral:

```text
двое девушек      -> две девушки
трое женщин       -> три женщины
двоих девушек     -> двух девушек
двоими девушками  -> двумя девушками
```

Direct `четверо`–`десятеро` are handled by the same typed layer. `четверо` maps to cardinal `четыре` and a genitive-singular noun; 5–10 map to their cardinal form and keep the genitive-plural noun (`четверо женщин` → `четыре женщины`, `пятеро девушек` → `пять девушек`).

Safe oblique 4–10 are also covered: `четверых` always maps to `четырёх`, and dative/instrumental forms map directly (`четверым` → `четырём`, `пятерыми` → `пятью`, …). The `-ерых` forms for 5–10 cannot be mapped from surface alone because accusative requires `пять/шесть/...`, while genitive and prepositional require `пяти/шести/...`; they therefore require contextual case proof.

The verb-homonymous dative forms `двоим/троим` are handled only after a preposition whose reviewed government model licenses dative and no other case. The following noun must independently prove plural dative, feminine gender and animacy (`к двоим женщинам` → `к двум женщинам`, `благодаря троим девушкам` → `благодаря трём девушкам`). Bare forms, mixed-case prepositions, masculine/common-gender nouns and pluralia tantum remain silent.

The ambiguous `пятерых`–`десятерых` forms are handled when context proves one case. A preceding preposition and the noun can prove genitive or prepositional (`для пятерых женщин` → `для пяти женщин`, `о шестерых женщинах` → `о шести женщинах`). A strong compatible direct-object frame whose only expected case is accusative can prove that case (`проверил пятерых женщин` → `проверил пять женщин`). Unmodeled verbs, blocked frames, mixed government and incompatible noun cases stay silent.

The rule is deliberately silent for masculine person nouns, common gender, children, pluralia tantum, punctuation, ambiguous lexemes, context-unlicensed dative `двоим/троим` (also verb forms in OpenCorpora), context-unlicensed `-ерых` and non-adjacent groups.


## Oblique cardinal case agreement

The generic quantity relation now models unambiguous dative, instrumental and
prepositional cardinal forms. For numerals `2+`, an oblique numeral requires a
plural counted noun in the same case:

```text
к двум домам
с пятью домами
о четырёх домах
```

The expected case/number pair is stored in `QuantityConflict` itself and is
propagated into the government frame, proof and replacement pipeline. It is no
longer reconstructed from `Paucal`/`Many` after the fact.

Genitive and animate-accusative shadow forms are modeled by their required noun
shape. Paucal animate accusative (`двух братьев`) and genitive (`двух домов`)
both require a genitive-plural noun; inanimate accusative (`два дома`) keeps the
direct genitive-singular pattern. A surface such as `двух` may still carry
several numeral readings, so a confident rejection is emitted only when the
surviving readings imply one target shape; otherwise the relation remains
`Unknown` until context narrows it.


## Compound numeral case propagation

Compound-cardinal components share grammatical case in oblique contexts. A
bounded disambiguation relation now propagates a case only across a structurally
valid component pair whose surviving readings are pure numerals, for example:

```text
для двадцати двух домов
к двадцати двум домам
с двадцатью пятью домами
```

The relation uses canonical numeral lemmas to classify inflected components, so
`двадцати` is still a `Decade` and `двух` a `UnitPaucal`. It activates only for
allowed component orders such as `Decade -> Unit` or `Hundred -> Decade/Teen/Unit`.
If the neighbouring component has no reading in the proven case, no reading is
removed and the malformed phrase remains visible to the detector. Arbitrary
adjacent numerals such as `два три` are not treated as one compound numeral.

This makes contextual cascades possible without surface-specific rules:

```text
для -> двадцати[gen] -> двух[gen] -> домов[gen, plural]
```


### Animate accusative and direct-object context

Paucal accusative splits by animacy. Inanimate `два дома` keeps the direct
`Genitive + Singular` head shape, while animate `двух сотрудников` requires
`Genitive + Plural`. A surface such as `двух` is morphologically ambiguous, so
context must prove the accusative reading before quantity government uses the
animate target.

Finite first/second-person direct-object predicates provide one such proof:
`проверяю` cannot agree with a postposed nominative `двадцать ...` subject, so
verb disambiguation may remove that nominative alternative. Compound-numeral
case agreement then propagates Accusative to `двух`, after which quantity
government can repair:

```text
Проверяю двадцать двух сотрудника.
-> Проверяю двадцать двух сотрудников.
```

The verb-government frame recognizes the resulting quantity chain rather than
re-applying Accusative directly to the genitive-plural noun head. This prevents
a false verb-government conflict on the corrected phrase.

## Bounded collective-numeral groups

The feminine-person collective rule now consumes a bounded attributive group rather than
requiring immediate numeral+noun adjacency. One or two full genitive-plural adjective or
participle modifiers may intervene. For `двоe`–`четверо`, the existing genitive-plural
modifier is preserved while the feminine noun is inflected to genitive singular; for
`пятеро`–`десятеро`, modifier and noun stay genitive plural and only the collective
numeral changes. The bounded modifier projection may resolve a substantivized-noun
homonym such as `молодых` only when a single modifier lemma agrees with the proven right
head. Longer or structurally richer groups deliberately remain unresolved.

## Bounded word-cardinal ranges

The quantity layer now exposes a bounded candidate for single-word cardinal
ranges such as `два-три` and `два–три`. The tokenizer deliberately keeps these
forms in one `Word` token, so the candidate carries explicit lower and upper
endpoint spans while the full quantity span still covers the range and its
short nominal group. The right endpoint selects the noun form:

```text
два-три дома
пять-шесть домов
два-три новых дома
```

A relation is built only when both endpoint surfaces have morphology-backed,
pure cardinal `NUMR` readings and the endpoints share at least one grammatical
case. The ordinary quantity compatibility check is then run on the right
endpoint. If an endpoint has a non-numeral homonym, an unknown numeral class,
or surviving readings that imply different noun targets, no confident error is
created. A preceding plain numeral component also blocks the seed, so a partial
shape such as `двадцать два-три дома` is not reinterpreted as an independent
range.

This slice intentionally does not normalize digit ranges (`2–3 дома`), mixed
digit/word endpoints, multiword endpoints, or em-dash-separated material.

## Known limitations

The generic relation now handles adjacent cardinals, one/two-modifier nominal
groups, safe oblique cases, compound-cardinal case propagation, and bounded
word-cardinal ranges. It still intentionally leaves these shapes conservative:

- fractional numerals;
- digit/mixed or compound-endpoint ranges such as `2–4 дома`;
- compound numerals with internal punctuation or non-numeral material;
- longer nominal groups beyond the bounded modifier model;
- context-sensitive forms whose surviving numeral readings imply different target shapes;
- ambiguous forms where one analysis may still be valid.

These require stronger relation-graph or nominal-group evidence rather than a
larger surface exception table.
