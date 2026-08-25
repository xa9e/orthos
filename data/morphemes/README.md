# Russian morpheme seed inventory

This directory contains project-authored, redistributable morpheme inventories.
`ru_derivational_morphemes.seed.tsv` is the source of truth for the built-in
Russian derivation seed.

`build.rs` validates the TSV and generates static Rust inventory arrays into
Cargo's `OUT_DIR`. The runtime does not parse or load the TSV. Invalid rows,
duplicate `(kind, form)` keys, unsupported enum values, malformed `z_s_pair`
relationships, and inconsistent i/y behavior tags fail the build.

Columns:

- `kind`: `prefix`, `root`, `derivational_suffix`, `ending`, `interfix`, `postfix`;
- `form`: lowercase morpheme spelling;
- `tags`: `|`-separated semantic, grammatical, derivational, or reviewed
  orthographic evidence;
- `productivity`: `closed`, `limited`, `productive`, `highly_productive`;
- `note`: short project-authored review note.

Orthographic evidence is deliberately narrow. In particular, `i_y_shift_base`
means that a root allomorph is reviewed as direct evidence for the prefix
`и → ы` rule; it must not be added merely because a root happens to start with
`и`. `i_y_shift` and `i_y_preserve` classify prefix behavior, while `z_s_pair`
requires a validated counterpart differing in final `з/с`.

Licensing discipline: do not bulk-copy proprietary morphemic dictionaries here.
Use this curated seed for reviewed project facts and add licensed external
importers separately.
