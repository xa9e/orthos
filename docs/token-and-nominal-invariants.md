# Token and nominal identity invariants

This page contains the detailed token-identity and nominal-role guarantees that
support the compile-time correctness strategy. See
[`compile-time-correctness.md`](compile-time-correctness.md) for the broader
state-space reduction policy.

### Required token ranges for islands and clauses

`SyntacticIsland`, `ClauseCandidate`, `SentenceSyntax`, and `SyntaxSpan` no
longer store independent `start_token: Option<usize>` / `end_token: Option<usize>`
fields. Island/clause objects exist only when a word-bearing span has a proven
ordered `TokenRange`; sentence/syntax-span objects use one `Option<TokenRange>`
when a span may legitimately contain no token. The shared `token_range_for_span`
boundary returns `Option<TokenRange>` directly, so half-present pairs no longer
exist even transiently. `TokenRange` deliberately does not implement
`Deserialize`, so wire data cannot bypass its constructor.

### Semantic token indices at the morphology boundary

`AnalysisContext::analyses_for_token_index` and `TokenMorphAnalysisCache` now
accept `TokenIndex` instead of raw `usize`. Disambiguation trace records use the
same semantic type for target/evidence token identities while serializing as the
same JSON integer. Conversion is explicit at the few `enumerate()`/trace
boundaries that actually create token indices. This makes it impossible to
accidentally pass a byte offset, line number, or arbitrary length to the
morphology cache, ambiguity model, or token-trace query while avoiding a
repository-wide generic index framework.









### Resolved nominal-role capability

`ResolvedNominalGroupCandidate` can only be produced after every structural
modifier/head slot has at least one surviving morphology reading compatible with
that role. Government frame constructors consume this capability rather than a
raw `NominalGroupCandidate`; they no longer receive `AmbiguityModel` just to
re-project the head. Surface homonyms such as `встречу` therefore cross the
boundary with only their nominal-head reading while competing verb readings stay
outside the capability.

### Removed unreachable government/ledger fallback variants

`GovernmentFrameKind::Unknown` was never constructible by any frame producer,
and `DiagnosticLedgerKind::Unknown` existed only to map that unreachable value.
Both variants are removed. Adding a new real government-frame kind now makes the
ledger classification `match` non-exhaustive until the new kind is explicitly
classified.

### Nominal groups carry typed role slots

`NominalGroupCandidate` now stores `NominalModifierSlot` and `NominalHeadSlot`,
each with its own `TokenIndex`. Morphology consumers no longer reconstruct a
modifier index from `start_token + offset * 2`; token identity is established
once during structural grouping and transported with the role.

### Clause markers and governed heads use semantic token types

`ClauseMarker` now stores one required `TokenRange`, `DependencyEdge` stores
`TokenIndex` endpoints, and governed nominal candidates store a typed governor
index. Marker discovery therefore proves the multiword marker range before the
marker can enter clause-boundary analysis.

### Punctuation slots use semantic token identities

`PunctuationSlot.left_token_index` and `right_token_index` now use `TokenIndex`.
They remain distinct identities rather than being forced into `TokenRange`,
because a punctuation slot models a relation between two surrounding tokens,
not ownership of every token in an interval.

### Coordination facts carry proven token identities

Coordination members/connectors now store `TokenIndex`, and each
`CoordinationGroup` stores one required `TokenRange` instead of separate start
and end integers. Group construction therefore proves member ordering before a
coordination fact can enter the syntax model.

### Required ranges for nominal and numeral phrases

`NominalGroupCandidate` and `NumeralPhraseCandidate` now store one proven
`TokenRange` instead of independent `start_token/end_token` integers. Existing
algorithms keep lightweight `start_token()/end_token()` accessors returning
`usize` for slice arithmetic, while construction itself can no longer represent
an inverted phrase range.

### Stored token identity uses `TokenIndex`

Long-lived syntax facts now keep token identity as `TokenIndex` in
`ClauseTerm`, `NumeralComponentSlot`, and `MorphosyntacticTerm`. Raw `usize`
remains appropriate for local iteration and arithmetic, but crossing into a
stored syntax object is an explicit semantic conversion. Legacy helpers that
still operate on slices unwrap with `.get()` at their boundary.
