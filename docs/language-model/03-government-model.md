# Government model

**English** | [Русский](03-government-model.ru.md)

The model adds the first executable **government** layer. It is intentionally small, but it changes the architectural direction: case-government rules should not remain a pile of phrase substitutions.

## Linguistic basis

Russian syntactic descriptions traditionally separate subordinate links into agreement, government, and adjunction. Government is the relation where the head licenses the dependent form, often by requiring a particular case. The project models this as a typed constraint, not as a string pair.

For prepositions, this maps cleanly to a relation:

```text
preposition -> nominal dependent -> required case set
```

The original seed covered only simple one-word preposition + one-word nominal windows. adds a narrow `preposition + modifier + nominal head` candidate; variant government and longer multiword nominal groups are still deliberately excluded until the parser can represent them.

## Runtime layers

### `PrepositionGovernmentRegistry`

Stores a normalized preposition and its allowed cases. adds a curated seed registry for frequent single-case governors:

- genitive: `без`, `для`, `до`, `из`, `от`, `у`, `около`, `вокруг`, `после`, `против`, `вследствие`;
- dative: `к`, `согласно`, `благодаря`, `вопреки`;
- prepositional: `о`, `об`, `при`;
- instrumental: `между`, `над`, `под`.

Ambiguous prepositions such as `в`, `на`, `с`, `за`, and broad `по` are represented by multi-case entries. Generic preposition government therefore does not pretend to resolve their sense; narrower verb/adjective valency frames may license a single case in context.

### `AdjectiveGovernmentRegistry`

Stores adjective lemmas with the case sets licensed for nominal complements. The first executable seed is deliberately narrow: `равноценный` licenses a dative complement (`равноценные истребителям`). The fact builder consults this typed registry before creating an attributive-agreement relation, so government is not misreported as failed agreement.

### Recipient before a modeled content complement

A conflicting direct-object candidate is blocked as `CompetingRecipientRole` only when the candidate is an animate or proper-name oblique nominal with a dative reading, the same verb has both direct and licensed prepositional valency, and that licensed preposition is followed by a nominal group. The prepositional extractor may then step over exactly that clear recipient and build the typed content frame. Thus `читать Лехе про мальчика` exposes both the blocked recipient candidate and the compatible `читать -> про мальчика` frame; `читать Лехе про мальчику` targets the bad content case instead of blaming `Лехе`. Inanimate dative candidates, bare recipients, and ordinary direct objects such as `читать книгу про ...` are not skipped.

### `FeatureConstraintSet`

A reusable constraint container for grammatical features. It starts with case constraints and reserves room for number and gender constraints. The point is to let future rules share the same typed representation instead of hand-rolling one more `Option<Case>` comparison.

### `GovernmentCheck`

The government checker returns a structured result:

- relation kind;
- compatibility;
- expected case set;
- observed case set;
- unknown reason if the diagnostic must be suppressed.

This mirrors the agreement layer and prepares the future `DiagnosticProof` API.

### `preposition_government_candidates`

The syntax layer now emits a `SyntaxRelationKind::PrepositionGovernment` candidate for adjacent preposition + word pairs. The detector consumes this relation candidate instead of scanning raw tokens directly.

## Executable rule

Implemented rule:

```text
ru.grammar.preposition_government_basic
```

Examples:

```text
Согласно приказа, встреча перенесена. -> diagnostic
Согласно приказу, встреча перенесена. -> no diagnostic
К дом пришёл курьер. -> diagnostic
К дому пришёл курьер. -> no diagnostic
```

The detector is conservative:

- unknown preposition -> suppress;
- no nominal analysis -> suppress;
- ambiguous nominal with at least one compatible case -> suppress;
- missing case feature -> suppress;
- all known cases incompatible -> diagnostic.

Replacement generation is stricter than detection. For the proven distributive shape `по + один + noun`, it narrows the replacement target to dative (`по одной команды` → `по одной команде`). Other polysemous `по` and `в` frames remain without an automatic fix unless context proves one case.

## Chat case suggestions

The regular `chat` profile offers a **noun-only editor suggestion**:
`согласно приказа` → `приказу`, `вопреки прогнозов` → `прогнозам`.
These suggestions are not applied by `fix --profile chat`. Selecting a rule
explicitly by ID invokes the ordinary document rule instead.

The pilot covers genitive in place of dative after `согласно` and `вопреки`.
It requires full OpenCorpora, a proven government conflict and one inflection
preserving the lemma and paradigm IDs, number and gender. Ambiguous number
blocks a suggestion (`согласно решения`) unless one already-dative adjective
resolves it (`согласно важному решения суда` → `согласно важному решению суда`).
A change to the governor, modifier or word boundaries invalidates the edit.

## Why this matters

The old phrase seed is still useful as a baseline, but it cannot scale. `согласно приказа` and `к дом` are not the same surface phrase problem; they are instances of a more general government mechanism. The new layer gives future rules a place to grow without becoming regex soup.

## Next steps

1. Promote the the current model short nominal-group seed into a typed `NominalGroupCandidate` with modifier nodes.
2. Represent variant government as context-conditioned alternatives.
3. Add lexical governors beyond prepositions: verbs and deverbal nouns.
4. Add explanations: expected dative, observed genitive, source rule.
5. Feed UD/SynTagRus-shaped fixtures into relation extraction tests.
