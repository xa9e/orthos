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
- collectives, fractions, ranges and oblique cases require separate rules.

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

## Known limitations

The original seed detector intentionally ignored intervening modifiers. handles one-modifier groups such as `два новых дома`, but still intentionally ignores:

- составные числительные: `двадцать два дома`;
- дробные числительные;
- ranges: `2–4 дома`;
- longer groups with multiple intervening modifiers;
- composed numerals with intervening modifiers;
- oblique-case quantity groups;
- ambiguous forms where one analysis may still be valid.

Those are not bugs in this layer. They are future relation-graph and nominal-group
work.
