# Roadmap

**English** | [Русский](roadmap.ru.md)

Long-term plan for Orthos: a rule-first, deterministic, explainable grammar
checker for Russian. The north star from `IDEA.md`: formalize the language as
deeply as a rule-first system allows, instead of imitating intelligence with a
pile of regexes.

## Where the engine stands

Implemented today:

- token/morphology/syntax fact pipeline (`LinguisticFactStore`): ambiguity
  model, syntactic islands, clause boundary map, nominal groups, agreement
  graph, coordination groups, punctuation slots, government frames,
  document context, diagnostic ledger;
- ~50 detector kinds wired to a YAML rule corpus with executable examples;
- conservative agreement/government rules backed by typed morphology and
  machine-readable proofs;
- ё/е-folded lexicon lookup with explicit-ё disambiguation;
- dataset regression contract (precision + recall claims per curated record);
- benchmark tooling for GEC-style datasets (LORuGEC, RLC, RuSpellGold);
- native verified OpenCorpora install (`morph-install`) with current RLM2/RLI3/RLL1
  indexes, embedded standard rules, project config, Git-aware tree checks, SARIF,
  and shell completions for detached/cargo-installed CLI use.

Structural weaknesses to attack, in order of leverage:

1. ambiguity throttles recall: most model-backed rules require unanimous
   analyses, and most Russian word forms are ambiguous;
2. clause segmentation is heuristic and shallow; participial/adverbial
   constructions are not modeled as units;
3. the dependency-lite layer is still incomplete, so some rules retain local
   adjacency logic instead of shared typed relations;
4. evaluation numbers are still partly proxy metrics; per-domain precision and
   recall are not yet mandatory release gates;
5. protocol-v1 `check-jsonl` now provides a long-lived multiline-safe tooling transport; full LSP/editor lifecycle integration is still future work.

## Design invariants (do not trade away)

- Deterministic, explainable rule engine; ML at most for ranking, never as
  the foundation.
- Every elimination of a hypothesis (morphological reading, clause split,
  diagnostic suppression) leaves a machine-readable trace.
- Conservative by default: prefer silence over confident nonsense.
- Linguistic facts live in declarative inventories (YAML, TSV seeds, typed
  Rust tables), never as ad-hoc string comparisons inside detectors.
- Every model-backed rule ships with true-positive and false-positive
  fixtures, and dataset regressions where a real corpus example exists.

## Workstream A: language model core

A1. **Contextual morphological disambiguation (constraint-grammar style).**
Reduce per-token reading sets using high-precision local constraints
(preposition case government, modifier-head agreement consistency,
impossible POS sequences), with eliminations recorded as proofs and the
last reading never removed. Exit criteria: measurable recall gain on
agreement/government rules on dataset slices without precision loss.

A2. **Clause and construction structure.** Promote clause boundaries from
marker heuristics to a clause model that knows: subordinator type,
participial/adverbial-participial turns, comparative turns, parenthesis-like
insertions. This unlocks the largest family of Russian comma rules
(обособление). Exit: punctuation rules for participial turns with curated
fixtures.

A3. **Dependency-lite relation layer.** A typed, conservative head-dependent
relation builder (subject, predicate, modifier, complement, coordination)
on top of the disambiguated readings — not a full parser, but a shared
substrate so rules stop re-implementing adjacency scans. Exit: subject and
predicate detection across intervening modifiers, used by at least two rules.

A4. **Word formation and morphemics.** Grow the derivational seed inventory
(prefixes, suffixes, alternations) into a segmentation model strong enough
for prefix-assimilation, `пол-` compounds, and hyphenation rules with proofs.

A5. **Quantity and numeral system.** Finish the compound numeral model
(typed components, case percolation, paucal forms) — Russian numerals are a
permanent error source and a showcase for the typed approach.

## Workstream B: rule corpus

- Systematize Lopatin/Rozental punctuation sections into normalized YAML with
  per-rule status, risk, and capability requirements (continue
  `rules/55-punctuation-systematics`).
- Orthography systematics: unstressed vowels (checkable via derivation),
  prefix families, `н/нн`, particles `не/ни`.
- Grammar systematics: government dictionary growth (verb valencies from
  seed lists), agreement edge cases (collective numerals, profession nouns).
- Each batch lands as: rules YAML + executable examples + fixtures + dataset
  regressions where possible.

## Workstream C: data and evaluation

- Keep the now-turnkey OpenCorpora native installer/release pipeline
  reproducible, checksum-verified, index-consistent, and license/provenance clear.
- Grow `gec_dataset_regressions.jsonl` continuously: every fixed noise class
  and every new detection capability gets a record with explicit
  precision/recall expectations.
- Expand the landed exact per-domain precision/recall dashboard and versioned threshold gates from the curated technical baseline to reviewed external-domain corpora.
- Add a stress-test corpus of adversarial well-formed Russian (quotes, poetry,
  dialogue, OCR artifacts) for false-positive control.

## Workstream D: engine and platform

- Performance budget: lexicon mmap/lazy loading, fact store reuse across
  rules, sub-100ms checks for editor-sized buffers with the full dictionary.
- Evolve the existing suppression/project-config UX without weakening
  fail-closed CI semantics.
- Evolve the landed `check-jsonl` streaming contract plus JSON/SARIF proof output into full editor/LSP integrations.

## Workstream E: productization (later, after A1–A3 mature)

- LSP server over the JSON diagnostics.
- WASM build for in-browser checking.
- Editor plugins and a CI action.
- Public benchmark page with honest per-domain metrics.

## Sequencing

1. **M1 — disambiguation core (A1)**: constraint engine + traces + dataset
   evidence.
2. **M2 — full-dictionary DX (C)**: **installer/release and threshold-gate plumbing landed**; the curated technical baseline is pinned, while external-domain baselines still need review.
3. **M3 — clause model (A2)**: participial/adverbial обособление with
   fixtures.
4. **M4 — relation layer (A3)** + subject-predicate rules v2.
5. **M5 — corpus sprints (B)** interleaved with noise-class regressions (C).
6. **M6 — platform (D, E)**: LSP + WASM once the linguistic core proves
   itself on benchmarks.

Each milestone must leave the suite green, the docs in sync, and the dataset
regression file strictly larger.
