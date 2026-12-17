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


### Project-proven reading precedence

Before contextual pruning, fact-store inputs pass through `prefer_project_analyses`. A curated
project reading can therefore override a conflicting external lexicon homonym without deleting
the external data. This is used for the nominative first-person pronoun `я`, which the current
OpenCorpora cache also exposes as a letter/abbreviation reading. The raw external analysis
remains observable, while syntax facts consume the reviewed project reading.

For an explicit first- or third-person pronoun subject, an imperative homonym on the following
predicate is removed before agreement pruning. This prevents a real number error such as
`Я пришли` from being hidden by the unrelated imperative lemma `прислать`; second-person
`ты/вы` deliberately retain imperative ambiguity.

An ambiguous nominal subject candidate must not lose oblique readings through
subject-predicate agreement while the adjacent predicate has an imperative
reading. For example, `Документы вышли` can be a command with a preposed
accusative object. The contextual pruning pass defers this relation instead
of manufacturing nominative certainty.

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
| `verb_case_government` | a reliable verb valency removes incompatible oblique homonyms at the direct nominal head or through up to two proven full modifiers (`помогает цели`: genitive/dative → dative; `проверяет важные задачи` resolves the head to accusative); nominative is preserved as a possible postverbal subject |
| `numeral_case_number_government` | reliable non-collective nominative/accusative cardinal numerals resolve compatible noun case/number homonyms (`два дома` keeps genitive singular; `пять домов` keeps genitive plural), including across up to two reliable modifiers |
| `modifier_head_agreement` | adjacent full-form modifier + noun keep only readings participating in at least one agreeing combination («новые дома» resolves both tokens to nominative plural) |
| `subject_predicate_role_projection` | a reliable nominative subject may eliminate explicit oblique nominal homonyms from a sentence-final short adjective/participle predicate slot without consulting agreement compatibility; this keeps real gender/number errors visible to the detector |
| `relative_pronoun_subject_projection` | after a relative-clause boundary, ambiguous `который` is narrowed to nominative only when an immediately following reliable intransitive predicate proves a subject slot |
| `relative_pronoun_object_projection` | ambiguous `который` is narrowed to accusative only for a reliable transitive predicate with no intransitive reading and a separate proven nominative subject; preposition-governed relatives are excluded |
| `subject_predicate_agreement` | locally licensed subject/predicate readings are pruned only through compatible pairs; a mixed ADV/short-ADJ token immediately before another reliable predicate is deliberately preserved instead of being claimed too early |

Both relative projections share the [clause role decision](13-relative-clause-and-participle-model.md).
A possible fronted genitive, a competing subject, or an ambiguous verb frame can
block a projection. Preserving a reading is not an elimination: compare
`fact_store.fronted_relatives[].retained_cases` with `fact_store.disambiguation`.

## Observability

- `LinguisticFactStoreSummary.eliminated_readings` counts eliminations;
- the debug snapshot (`orthos debug`) carries the eliminations under
  `fact_store.disambiguation`, capped by `max_fact_items`;
- `LinguisticFactStore::disambiguation()` exposes the trace to rule code.

## Growth path

- extend the preposition seed with multi-case prepositions (`в`, `на`, `с`,
  `по`, `за`) — the single largest recall lever for this layer;
- extend verb-valency disambiguation from bounded modifier chains to richer relation-layer complements while preserving subject/recipient alternatives;
- extend numeral constraints to oblique cardinal forms and richer compound numeral phrases;
- pronoun and particle homonymy (`то`, `это`, `всё`) via clause context;
- generalize the proven relative-pronoun role projection beyond `который` only after
  equivalent morphology and clause-boundary evidence exists;
- widen cross-token windows only through typed relation facts, not raw token distance.
