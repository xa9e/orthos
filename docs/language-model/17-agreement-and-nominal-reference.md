# Whole-reading agreement and nominal reference

**English** | [Русский](17-agreement-and-nominal-reference.ru.md)

In `Сервер и клиент, которые работают`, the word `клиент` is singular, but `которые` can refer
to both participants. In `Сервер, которые работают` there is no such reading. Orthos keeps
two separate questions: **can these word forms agree?** and **what can the dependent refer to?**
A conflict on one lexical edge answers only the first.

## 1. Check complete pairs of readings

The morphology layer checks pairs of role-eligible analyses for modifier–noun,
antecedent–relative and subject–predicate agreement. It does not combine the number
of one reading with the person, gender or case of another. For example, suppose a subject
has readings `singular/first person` and `plural/third person`, and a predicate is
`singular/third person`. Number and person each match somewhere, but no pair matches both.

- A pair that satisfies every applicable constraint is positive evidence.
- Without a positive pair, a pair with missing evidence and no contradiction leaves the
  result unknown. Missing roles or a failed role guard also prevent rejection.
- Only a contradiction in **every** eligible pair establishes incompatibility. The feature
  refuting one pair need not be the same feature that refutes another.

Plural agreement does not require gender. In the accusative, missing animacy can
matter for masculine singular and plural modifiers. An animacy conflict is recorded
as such rather than as a case conflict. Relative case belongs to the subordinate
clause; it is not compared to the noun's case. For a detached participle, number and case
must be supported by the same reading. A plural form in the wrong case cannot borrow
the case of a different, singular analysis.

## 2. Look up alternatives by head, not by detector

`LinguisticFactStore::nominal_references()` builds a lazy, immutable
`NominalReferenceIndex` for the document. It uses morphology after disambiguation, syntactic
islands and coordination facts. The lexical reading stays on the agreement edge. The index
stores **only alternatives**, with the rightmost overt noun as the lookup key and the actual
token indices of the members and connectors. A candidate must retain a licensing head
reading on the edge. No plural dictionary reading is invented.

The index can be requested before graph construction. If a conflicting participle was
attached to the noun homonym of the second modifier (e.g. `второй`), the fact store can
retarget the relation to the overt noun. This requires a separately proven shared-head
candidate and direct adjacency. The resulting span, head and constraint are used by both
morphosyntax and the graph; the detector never rewrites an edge.

A fronted relative can otherwise be mistaken for another member of a list. In
`Сервер и клиент, адреса которых изменились`, the collector can stop at the comma when
it finds the relative construction and predicate. The candidate then ends at `клиент`,
not `адреса`. A comma alone is not proof of a clause boundary.

| Source | Example | Interpretation |
| --- | --- | --- |
| `Lexical` | `Проект и система, которая…` | The last noun can be the sole antecedent. |
| `Additive` | `Проект и система, которые…` | A supported coordination can license plural. |
| `SharedHead` | `Основной и резервный сервер, работающие…` | Two contrasting modifiers can denote two instances of the shared noun. |
| `Disjunctive` | `Проект или система, которые…` | The group does not establish the intended number. |
| `UnresolvedCoordination` | A nominal series without a proven additive or disjunctive reading | Do not infer plural from the number of members. |

Outside subject coordination the collector also checks adjacent oblique noun pairs
with a common case. This is not a general parser for arbitrary lists, ellipsis or anaphora.
The shared-head path is restricted to reviewed contrasts; two ordinary qualities, as in
`новый и дорогой сервер`, are not enough. [Rosenthal, §194](https://rus-yaz.niv.ru/doc/rules-rosental/articles/194-dva-opredeleniya-pri-odnom.htm)
describes how a singular noun can participate in different semantic readings. The narrow
recognizer and its abstention policy are project decisions, not a universal prescription.

## 3. Separate reporting from repair

For postpositive participles and relative pronouns, `nominal_attachment_evidence(edge)`
checks the lexical edge and relevant alternatives. It requires an actionable, unblocked
link between the actual tokens in the same syntactic region. The graph stores the dependent
on the left and the head on the right for both kinds; the resolver supplies morphology
with the argument order required by the relation.

| Decision | Consequence |
| --- | --- |
| `Accept` | A lexical or group reading supports agreement. No agreement issue. |
| `Abstain` | A required proof is missing, the link is blocked or an unresolved alternative remains. No agreement issue. |
| `ReportOnly` | All applicable readings conflict, but the repair target is ambiguous. The issue carries the proof fact `nominal_attachment=report_only` and no replacement. |
| `ReportAndRepair` | The conflict and target are sufficiently clear to **try** inflection. A unique, safe replacement is still required. |

For example, `Проект и система, работающим вместе` conflicts in the supplied nominative
context. Choosing singular `работающая` instead of plural `работающие` would choose an
intended referent for the writer. The model reports without making that choice.

The basic relative and postpositive participle rules consume stored edges. The expanded
relative rule also applies this policy to fronted edges built by the fact store, e.g.
`Сервер и клиент, адреса которых изменились`. Prenominal participles and relative case
checks are separate. See [relative clauses](13-relative-clause-and-participle-model.md).

A proven case correction may preserve an observed, supported plural instead of copying
singular from the last noun. The index checks that the same head reading is still available.
An unresolved group does not license this change; the grouped accusative path also withholds
a replacement rather than inferring animacy from the last noun. The [document ledger](09-diagnostic-ledger-and-document-context.md)
keeps the original lexical conflict and the reason why the group vetoed a report.

## Inspect and reproduce

[Debug snapshots](../debug-layer.md) distinguish lexical compatibility from the final
attachment decision. The `nominal_attachments` list covers **stored edges only**, not local
synthetic edges or all possible rule outputs. For fronted genitives, inspect
`fronted_relatives[].attachment` instead. Token indices refer to the full token stream,
including whitespace. Spans are half-open UTF-8 byte offsets. Lists are truncated independently
and can have different orders; join by `head_token`, not array position. Limits affect only
the snapshot, not the decision. The following tests use an inline lexicon, not a production
quality benchmark:

```bash
cargo test --locked --test debug_nominal_attachment
```
