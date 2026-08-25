# Algorithmic Russian word-formation model

**English** | [Русский](01-word-formation-model.ru.md)

## Why this layer exists

The checker must not become a graveyard of isolated regular expressions. Many
Russian spelling and grammar rules depend on word structure: prefix, root,
derivational suffix, inflectional suffix, ending, postfix, interfix, and
productive alternations. A spelling detector should be able to ask whether a
prefix/base boundary is actually supported by the derivation model instead of
guessing from the first letters of a token.

The implementation provides:

- typed morpheme kinds and ranked `WordFormationParse` candidates;
- a project-authored morpheme inventory stored in a reviewable TSV source;
- build-time validation and generation of static Rust inventory arrays;
- typed prefix-orthography behaviors backed by inventory facts;
- conservative prefix/base boundary proofs for systematic spelling rules;
- model-backed detectors for prefix-final `з/с` and initial `и/ы` after prefixes.

## Inventory source and validation

`data/morphemes/ru_derivational_morphemes.seed.tsv` is the source of truth for
the built-in seed. `build.rs` validates the TSV and generates static Rust arrays
into `OUT_DIR`; there is no runtime file loading for this layer. The build
rejects malformed rows, duplicate `(kind, form)` entries, unsupported kinds or
productivity values, invalid `з/с` pairs, and inconsistent `и/ы` behavior tags.

The inventory remains project-authored and intentionally conservative. It is
not a copied morphemic dictionary. Larger coverage should come from licensed or
curated resources that can be transformed into the same validated data model.

Important orthographic evidence tags currently include:

- `z_s_pair` on both allomorphs of an alternating prefix;
- `i_y_shift` on native consonant-final prefixes for which root-initial `и`
  shifts to `ы`;
- `i_y_preserve` on explicit preserving prefixes such as `меж-` and `сверх-`;
- `i_y_shift_base` only on reviewed root allomorphs that may serve as direct
  evidence for the `и → ы` rule.

Detector code consumes these facts through typed `PrefixOrthographyBehavior`
values rather than maintaining separate hardcoded prefix lists.

## Current derivation algorithm

`RussianDerivationModel::analyze_word` normalizes a word, then searches:

1. known endings, longest first;
2. possible prefix chains, currently up to two prefixes;
3. a known root at the start of the remaining base;
4. suffix chains that consume the rest of that base;
5. an unknown-root fallback only when no known parse exists.

The result is a ranked list of `WordFormationParse` values with ordered
`MorphemeSegment`s, score, and confidence. Unknown-root parses keep the API
total but are not sufficient evidence for systematic spelling corrections.

## Prefix/base boundary proof

Prefix detectors no longer accept a boundary merely because the remainder
*starts with* any known root. `prove_prefix_base_boundary` requires a complete,
known, non-low-confidence parse of the entire remainder after the candidate
prefix.

The `и/ы` detector is stricter still: the known root must start directly at the
boundary and carry `i_y_shift_base`. This avoids treating accidental letter
matches as morphology. For example, `сидр` and `сидеть` must not be interpreted
as `с- + ид...` or `с- + иде...`. The broader root `иде-` therefore does not
carry shift evidence; the narrower reviewed allomorph `идей-` supports
`безидейный → безыдейный` without reintroducing that false positive.

Preserving prefixes are explicit facts as well. A matching `меж-` or `сверх-`
boundary prevents the shift detector from falling back to a shorter prefix such
as `с-`.

## Prefix-final з/с

`ru.orthography.prefix_final_s_z` discovers alternating prefix pairs from the
inventory rather than from a second pair table. The build validates that every
`z_s_pair` member has its `з/с` counterpart. At runtime the detector:

1. matches a typed alternating prefix candidate;
2. determines the expected allomorph from the following sound;
3. requires a complete known parse of the remaining derivational base;
4. abstains if that proof is unavailable.

Examples:

- `разсказать` → `рассказать`;
- `расбить` → `разбить`;
- `безсмертный` → `бессмертный`;
- `расист` is ignored because no supported prefix/base derivation is proven.

## Initial и/ы after a prefix

`ru.orthography.i_y_after_native_prefix` uses the same inventory and proof
layer. It only fires when a prefix tagged `i_y_shift` is followed directly by a
reviewed `i_y_shift_base` root and the rest of the base parses completely.

Examples:

- `сиграть` → `сыграть`;
- `разискать` → `разыскать`;
- `предистория` → `предыстория`;
- `безидейный` → `безыдейный`;
- `взимать`, `межинститутский`, `сверхинтересный`, `сидеть`, and `сидр` are
  intentionally left unchanged.

## Known limitations

- The curated root inventory is still small.
- Root alternations such as `лаг/лож`, `бер/бир`, and many consonant alternants
  are not yet modeled systematically.
- The model does not yet use POS/features from `MorphAnalysis` to validate a
  derivation family.
- A complete morphemic parse is evidence, not a lexical identity proof; further
  reduction of homographic parses will require lexicon/lemma integration.
- The model has no stress layer. Rules such as `о/ё/е` after sibilants therefore
  remain blocked and must not be approximated with a broad regex.
- The layer cannot replace a full morphological dictionary such as an
  OpenCorpora-derived lexicon.

## Roadmap

1. Add explicit allomorph groups and derivational-family identities.
2. Connect word-formation proofs with `MorphAnalysis`/lemma evidence.
3. Add import tooling for larger licensed or curated morpheme datasets while
   preserving build-time validation and deterministic generated arrays.
4. Extend derivational templates beyond the current
   `prefix* + root + suffix* + ending` family.
5. Benchmark word-formation detectors separately for precision and false
   positives before widening coverage.
