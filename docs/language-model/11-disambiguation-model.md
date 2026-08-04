# Contextual morphological disambiguation

**English** | [Русский](11-disambiguation-model.ru.md)

Most Russian word forms are morphologically ambiguous, and most model-backed
rules refuse to act on ambiguous tokens. Without contextual disambiguation
the engine is precise but mute. This layer removes readings that are
impossible in their local context — in the constraint-grammar tradition:
deterministic, rule-based, and fully explainable.

## Position in the pipeline

`LinguisticFactStore::from_tokens_with_analyses` runs
`disambiguate_readings` before any other fact layer is built. Every
downstream model (ambiguity classes, agreement graph, coordination,
punctuation slots, government frames) sees the reduced reading sets.

## Competing substantivized role after a preposition

Modifier-head pruning does not force a pronominal or substantivized adjective onto the following noun when an adjacent known preposition licenses one of its non-agreeing case readings. This preserves the standalone complement analysis in constructions such as `у всех деньги`: genitive `всех` remains available for the preposition, so the fact layer can stop the group before `деньги`. Ordinary attributive phrases such as `у всех людей` still prune to the agreeing genitive reading.

The guard requires a reviewed preposition entry, an `Apro` or `Subx` modifier reading with a licensed case, and proof that this reading does not agree with any adjacent noun reading. It therefore does not disable normal modifier disambiguation globally.

## Safety invariants

- a token never loses its last reading;
- the licensing token must be reliable before it can eliminate readings of a
  neighbour (e.g. a preposition in *all* of its readings);
- if no consistent combination exists at all — a likely real grammar error —
  the engine does not prune, so the error stays visible to detectors;
- every elimination is recorded as a typed `ReadingElimination` proof with
  the constraint id, the evidence token, and a human-readable explanation;
- constraints run to a bounded fixpoint (`MAX_DISAMBIGUATION_PASSES`),
  because one elimination can make a neighbour reliable enough to license
  the next one.

## Implemented constraints

| Constraint | Effect |
| --- | --- |
| `preposition_verb_exclusion` | finite verb / gerund readings cannot directly follow a preposition («из стали» loses the «стать» reading) |
| `preposition_case_government` | a preposition from the government registry intersects the case set of the adjacent nominal («у дома» keeps only the genitive reading) |
| `modifier_head_agreement` | adjacent full-form modifier + noun keep only readings participating in at least one agreeing combination («новые дома» resolves both tokens to nominative plural) |

## Observability

- `LinguisticFactStoreSummary.eliminated_readings` counts eliminations;
- the debug snapshot (`orthos debug`) carries the eliminations under
  `fact_store.disambiguation`, capped by `max_fact_items`;
- `LinguisticFactStore::disambiguation()` exposes the trace to rule code.

## Growth path

- extend the preposition seed with multi-case prepositions (`в`, `на`, `с`,
  `по`, `за`) — the single largest recall lever for this layer;
- number/numeral constraints (paucal forms after «два/три/четыре»);
- pronoun and particle homonymy (`то`, `это`, `всё`) via clause context;
- cross-token windows beyond direct adjacency once the relation layer
  (roadmap A3) exists.
