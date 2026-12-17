# Compile-time correctness roadmap

Orthos should reduce the number of semantically invalid Rust programs that can
compile without turning the codebase into a type-level framework. The preferred
shape is: weak external representation -> validate once -> stronger internal
representation -> ordinary domain code.

## Implemented first slice

### Validated `Corpus`

`CorpusFile` is the weak YAML/serde boundary. `Corpus::load_dir` validates rule
metadata, source references, IDs, uniqueness, and cross-rule links. The
resulting `Corpus` now owns private fields and exposes read-only slices only.
It no longer derives `Deserialize`, so serde cannot silently reconstruct an
unvalidated `Corpus` behind the validation boundary.

Compile-fail documentation locks down direct struct construction.

### Actionable diagnostic proof capability

`DiagnosticProof` still represents runtime evidence and can be non-actionable.
Internally, `DiagnosticProof::actionable()` performs that uncertainty check once
and returns the crate-private `ActionableDiagnosticProof`. Its possession proves
that strong/certain confidence, a conflict payload, and zero blockers were
checked once. External callers can inspect `is_actionable()`, but cannot obtain
fix authority at all.

Every admitted candidate carries a `FixAuthority` value: unrestricted legacy
API, trusted rule policy, actual actionable proof kind, or explicit editor
review. Proof-only overlap dominance cannot be triggered by a weak proof that
merely has the right enum tag.

A strong lexical conflict can still require the user's choice. A private
`ReviewScope` binds this proposal to its original local text and vetoes both
automatic proof authority and the fallback to trusted rule metadata. The
editor planner additionally checks the scope, span, observed text, one exact
replacement and absence of blockers. The public `edit_policy=review_only` fact
is explanatory, not authority. Its serialized form cannot recreate that scope.
An editor should recheck the plan and present only single-stage alternatives;
unattended edits must use the verified planner instead.







### Adjective valency is keyed by full complement shape

Adjective-government frames and their executable fixtures are keyed by
`(lemma, complement kind, preposition)` rather than lemma alone. The syntax
builder may therefore evaluate several typed valency frames for one unambiguous
short-adjective lemma without inventing boolean mode fields or rejecting real
polyvalency. Each frame still has to match its own direct/prepositional syntax
before it enters the government model.

### Validated adjective-valency entries

`AdjectiveGovernment` now has private fields, no `Deserialize`, and a fallible
constructor that rejects an empty lemma or empty case set. Debug output uses a
separate `AdjectiveGovernmentDebugEntry` DTO, preserving inspectable JSON
without giving wire data a path back into the trusted valency registry.

### Government frames carry role-projected dependent analyses

Case-government frames created from a `NominalGroupCandidate` now store only
analyses that can inhabit the nominal-head role. Homonymous verb readings such
as `встречу` (noun accusative / first-person verb) no longer leak into a
`GovernedNominal` term after the nominal relation has been selected. Downstream
case checks and replacements therefore operate on a stronger role-projected
state instead of repeatedly revalidating POS.

### Algebraic government model provenance

`GovernmentFrameModelRef` is now the enum `Verb | Adjective` rather than a
verb-shaped struct with fields that would be meaningless for adjective
valency. An adjective frame cannot carry a fake
`VerbGovernmentComplementKind`; verb-only metadata exists only in the `Verb`
variant.

### Output-only trusted diagnostic proofs

`DiagnosticProof` is no longer a serde input DTO. Its fields are private,
construction/building methods are crate-only, and external code reads it through
accessors. `Issue` and the diagnostic ledger therefore serialize trusted proof
output but do not deserialize it back into an authority-bearing domain object.
This closes the remaining route where an external caller could manufacture a
`Strong` conflict proof through a struct literal or wire payload.

### Semantic corpus identifiers

Rule identities now use `RuleId`, while corpus source identities use the
separate `SourceRefId` newtype. `RuleId` validates the
`ru.<namespace>.<snake_case_slug>` shape during smart construction or serde
input; `SourceRefId` rejects empty identifiers. There is deliberately no
infallible `From<&str>` for `RuleId`. CLI strings are parsed once at the option
boundary before entering `RuleFilter`.

A compile-fail contract also proves that `SourceRefId` cannot be passed where a
`RuleId` is required, despite both having a string wire representation.

### Validated replacement ranges

Analysis continues to use the lightweight `Span` coordinate type. The fix
boundary converts a `Span` plus its source text into the private
`ValidatedTextRange<'text>` capability, proving ordering, bounds, and UTF-8
character boundaries once. No-op checks, overlap resolution, and replacement
application operate on that stronger range instead of rechecking raw offsets.

Keeping this capability inside the fix subsystem avoids spreading branded
lifetimes across the morphology and syntax model.



### Token and nominal identity invariants

Token ranges, semantic token identities, typed nominal slots, resolved nominal
role capabilities, clause markers, punctuation slots, and coordination ranges
are documented in [Token and nominal identity invariants](token-and-nominal-invariants.md).

### Staged auto-fix lifecycle

The previous `FixResult` state has been split into ordinary concrete types:
`PlannedFixes` and `PostconditionSafeFixes`. Postcondition validation consumes
the plan. Their payload is private and not deserializable, so callers cannot
fabricate an approved result or reuse a plan after its state transition.


### Inflection replacements preserve dictionary variant branches

Paradigm lookup can expose orthographic variant forms under one lemma/paradigm.
Replacement candidates now preserve the set of normalized `v_*` variant
grammemes from the observed analysis. A non-variant source such as `развитием`
therefore selects `развитию` and cannot silently cross into the `v_be` branch
`развитью`; the same invariant is shared by government, modifier and predicate
inflection fixes.

### Bounded postcondition-safe fix closure

`fix` no longer has to flatten edits from different checker runs into one span
space. `PostconditionSafeFixClosure` stores a bounded sequence of
`FixClosureStage` values; every stage keeps the exact source text against which
its `AppliedFix` spans were validated. A stage is allowed to expose a new
intermediate diagnostic only when its own originating rule count decreases.
The closure capability is produced only if the terminal text satisfies the
original strict document-level postconditions. If the chain cannot be closed,
the implementation falls back to the previous single-stage behaviour.

Fresh plans are always rebuilt from a fresh `CheckResult`, so actionable-proof
or trusted-rule authority is never carried across changed text implicitly.

### Checker-issued diagnostics

`CheckResult` (also `#[must_use]`) owns a private issue vector and a private
snapshot of which selected rules satisfied the trusted auto-fix metadata policy. It exposes
read-only `issues()` plus `checked_issues()`. The latter returns
`CheckedIssues<'_>`, an unforgeable public capability accepted by the verified
auto-fix planner. Arbitrary caller-built `Vec<Issue>` values cannot enter the
verified path, and callers cannot substitute forged high-confidence rule
metadata; both diagnostics and trusted-rule policy come from the same checker
execution. Arbitrary diagnostics can only use the explicitly unrestricted
replacement API.

### Crate safety rail

Both library and CLI roots use `#![forbid(unsafe_code)]`. If a future
performance-critical kernel genuinely requires unsafe Rust, that decision must
be explicit and architectural rather than silently introduced into ordinary
language-model code.








### Named lexicon compilation mode

The private lexicon compiler no longer receives `sorted_tsv: bool`. The CLI flag
is resolved immediately into `LexiconCompileMode::{LoadOrUpgrade,
StreamSortedTsv}`, so the two materially different algorithms are explicit in
signatures and tests rather than encoded as `true`/`false`.

### Normalized CLI fix destination

The fix command no longer carries `in_place: bool` plus optional input/output
paths through the whole operation and later relies on `expect("validated input
path")`. The boundary resolves that weak state once into
`FixDestination::{InPlace, File, Stdout}`. The actual fixing path exhaustively
matches the resolved destination and contains no lifecycle assertion.

### Removed duplicated root-knowledge flag

The derivation scorer no longer accepts a separate `known_root: bool`. Whether a
root is known is derived from the `MorphemeSegment` data itself. This removes the
representable inconsistency where a parse could claim a known root while
containing only an unknown-root segment and receive an inflated confidence.

### Removed phantom token-map mode

The orthographic token-map helper carried a `match_case_flag: bool`, but every
call site always passed `true`. The parameter and runtime branch were removed
instead of being promoted to a type. This is the preferred outcome when the
supposed state dimension does not actually exist in the program.

### Named malformed-line policy

Project TSV morphology import no longer passes a `strict: bool` through parser
layers. The internal `MalformedLinePolicy::{Reject, Skip}` enum makes each call
site state the actual semantic choice and prevents future boolean meanings from
being overloaded onto the same parameter.

### Derived diagnostic-ledger status

`DiagnosticLedgerEntry` no longer stores a mutable `status` alongside its proof.
Status is derived from `proof.is_actionable()`, eliminating the representable
state where an entry says "emitted" while its proof is blocked (or vice versa).
A small serialization DTO preserves the existing `status` field on the wire
without duplicating it in the domain object.

### Algebraic suppression state

The suppression engine previously represented scope state as `all: bool` plus a
rule set, allowing redundant/contradictory combinations such as `all=true` with
an arbitrary list. `SuppressionRuleSet` is now the closed enum `None | All |
Rules(set)`. Merge and match logic exhaustively handle those states, so the
invalid Cartesian-product combinations no longer exist in memory.

## Next high-value reductions

| Priority | Current weak representation | Stronger direction | Invalid programs to eliminate |
| --- | --- | --- | --- |
| done | rule/source links were raw `String` | checked `RuleId` / `SourceRefId` newtypes at serde and CLI boundaries | mixing IDs, empty/malformed IDs reaching engine code |
| done | raw `Span` was revalidated immediately before fix slicing | private `ValidatedTextRange<'text>` at the replacement boundary | slicing/replacement with reversed, out-of-range, or non-char-boundary offsets |
| done | planned fixes and postcondition-safe fixes previously shared `FixResult` | `PlannedFixes` -> consuming transition -> `PostconditionSafeFixes` | unchecked plans can no longer be represented as postcondition-approved output |
| done | verified auto-fix accepted arbitrary diagnostics and caller-supplied rule metadata | `CheckResult` -> `CheckedIssues<'_>` with private trusted-policy snapshot | fabricated diagnostics or forged high/low metadata entering the verified fix path |
| P2 | several proof fields are public mutable DTO-like state | separate wire/debug DTO from invariant-bearing proof builder where mutation is no longer needed | conflict/proof payload becoming internally contradictory after construction |
| P2 | corpus `Rule` is valid only because loader called `validate()` | validated rule boundary or private invariant-bearing fields incrementally | constructing/mutating an invalid rule inside core engine paths |
| P3 | parser/index kernels use raw `usize` offsets | narrow offset/length newtypes only where they remove repeated checks | mixing token indices, byte offsets, lengths, and line indices |

## Adoption rules

1. Prefer enums/private fields/newtypes before generic typestate.
2. A successful runtime validation should return a different type when that
   changes what downstream code may assume.
3. Do not encode independent state bits as many generic parameters.
4. Add a compile-fail test when an important public misuse should become
   impossible to compile.
5. Keep serde DTOs weak at the boundary; do not derive deserialization on a
   trusted domain type if it bypasses its constructor.
6. Measure diagnostics, compile time, and rust-analyzer usability after each
   type-level step.
