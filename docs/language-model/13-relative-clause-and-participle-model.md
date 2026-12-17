# Relative-clause and postpositive-participle model

**English** | [Русский](13-relative-clause-and-participle-model.ru.md)

This layer turns several Russian constructions that look deceptively local
into reusable typed syntax facts. The target is not maximum recall. It is a
small high-confidence core that can support agreement, punctuation, safe
fixes, and later clause/coreference work without each detector inventing its
own nearest-word heuristic.

## Pipeline

The relevant path is:

1. morphology normalizes OpenCorpora `PRTF`/`PRTS` into full/short
   participles and preserves `verb_form=Participle`;
2. contextual disambiguation can project an ambiguous `который` to a proven
   subject or direct-object case;
3. head resolution finds a defensible nominal antecedent rather than blindly
   taking the nearest noun;
4. morphosyntax emits typed participle-head and relative-pronoun-antecedent
   relations;
5. `RelativeClauseCandidate` combines the relative relation with a proven
   clause predicate and, when safe, a following main-clause predicate;
6. the agreement graph, punctuation rules, replacement engine, and debug
   layer consume those facts.

The order matters. A detector should not repeat steps 2–5 from raw tokens.

## Relative pronoun agreement

For `который`, the antecedent controls number and, in singular, gender. The
relative pronoun's case is intentionally *not* compared with the antecedent:

- `Книга, о которой говорили` is valid: nominative antecedent, prepositional
  relative pronoun;
- `Книга, о котором говорили` conflicts in gender;
- plural agreement does not require a gender feature.

The relation is represented as
`RelativePronounAntecedentAgreement` and becomes a
`RelativePronounAntecedent` agreement-graph edge.

## Subject and object case projection

Case may still be useful for a safe replacement when clause context proves
its role.

`relative_pronoun_subject_projection` keeps nominative readings only when an
immediately following reliable intransitive predicate proves that `который`
is the subject. This makes the replacement in
`Система, который работает` deterministic: `которая`.

A second path handles reviewed bare non-accusative government without pretending that
it is an ordinary accusative direct object. `GovernedObject(case)` is emitted when a
unique verb-government seed proves a case such as `помогать + dative` or
`управлять + instrumental`. With an explicit nominative subject, the role can repair an
incorrect relative case (`Сотрудник, которого помогает коллега` → `которому`). Without
an explicit subject, Russian pro-drop is respected: an already compatible observed case
may prove the governed-object reading (`которому помогает`), while a case compatible
with neither subject nor the reviewed object frame remains unresolved instead of being
forced to nominative. Multi-case frames such as `угрожать + dative|instrumental` abstain.

`relative_pronoun_object_projection` is stricter. It projects to accusative
only when:

- neither a preposition nor a fronted nominal claims the relative;
- a reviewed verb frame does not license a competing case and the verb
  is not immediately negated;
- a nearby predicate is reliably verbal and has a transitive reading with no
  competing intransitive reading;
- a *separate* nominative subject compatible with that predicate is proven.

Thus `Система, который использует инженер` can safely become
`Система, которую использует инженер`, while
`Система, который использует` keeps its case ambiguity and gets no guessed
replacement.
For accusative inflection, animacy comes from the antecedent when it actually changes
the adjectival surface (plural and masculine singular). Syncretic source readings may
still produce a fix when every admissible branch converges on one surface, e.g.
`Документы, которое ...` → `Документы, которые ...`; otherwise replacement abstains.

The role is also stored on `RelativeClauseCandidate`. A separate
`ru.grammar.relative_pronoun_case_role_basic` rule checks the surface case only
after that role is proven. Therefore `Система, которой работает` can become
`Система, которая работает`, and `Система, которой использует инженер` can
become `Система, которую использует инженер`. Fronted prepositional relatives
can additionally use a reviewed verb-government frame when the bare preposition is
not case-unique: `говорить о + prepositional` proves `о которую` → `о которой`, and
`работать с + instrumental` proves `с которую` → `с которой`. Every competing verb
lemma must license the same preposition and the union of allowed cases must be one
case; otherwise the role stays unresolved.

A relative `который` immediately after a comma is excluded from ordinary
modifier-head pruning. Otherwise `который оператор использует` would be
misread as a normal adjective+noun group before object-role projection gets
a chance to run.

The projection and the clause model now share one role decision. A second
nominative **reading** is not a second proven subject. In `студенты, которые читают книги`,
`книги` can be the object. The model must not force `которые` into the accusative.
Likewise, technical `оператор` may denote an operation rather than a person.
If both readings survive, `использует оператор` does not prove that the
relative is a direct object.

## Fronted genitive relatives

In `Сервер и клиент, код которых инженер проверил, работают`, three questions
have different answers:

1. **What fills the verb slot?** `инженер` is the subject; `код` is the direct
   object. In `адреса которых изменились`, the fronted noun is itself the subject.
2. **What licenses genitive?** `которых` depends on the noun inside the clause.
   The model needs an actual genitive reading, a short nominal group following a
   comma and a bounded predicate in the same syntactic region. It preserves the
   genitive even if the noun's role is unresolved. It does not classify the
   pronoun as the verb's object or as a modifier of the following subject.
3. **Who controls number and gender?** A separate resolution before the comma
   can license a [group antecedent](17-agreement-and-nominal-reference.md).
   A fronted role alone never selects a head. The expanded agreement rule and
   debug view use the same synthetic edge. A proven fronted direct object
   with a separate subject can restrict the *edge* to genitive without deleting
   other readings from the token.

If the subject follows the verb, a matching clause core must independently
confirm that exact predicate–subject pair before a conflicting direct-object
frame is blocked. A sparse-lexicon fallback can preserve a warning but cannot
supply an automatic edit.

A prepositional phrase is different: in `доступ к которым мы получили`, the
preposition governs the relative, not the subject `мы`. Look for
`CompetingSubjectRole` in `government_frames[].blockers` on the crossing
frame. A local case error in `к которых` still needs checking.

## Antecedent head resolution

The resolver scans a bounded local nominal region and uses morphology to
prefer a unique head. Important guards include:

- known prepositions are not allowed to masquerade as noun homonyms;
- a genitive tail can be skipped when a farther noun is the unique
  number/gender-compatible relative antecedent (`зависимостями кода,
  которые ...`);
- a nominal front such as `исправления, безопасность которых ...` is not
  a reason to attach `которых` to `безопасность`;
- when no unique defensible head remains, the relation is not emitted.

This head-aware rule is what keeps the relative-pronoun detector quiet on
technical prose while still handling ordinary local relative clauses.

### Reporting without selecting a head

For `Система описывает параметры, для которого новая версия работает`,
`для` licenses genitive, but `которого` disagrees with `Система` in gender and
with `параметры` in number. The store records both refutations without choosing
an antecedent. This narrow fallback requires a complete subject–verb–object
prefix, a preposition with one case and a proven subordinate predicate.
It applies only if no graph edge already owns the pronoun. One compatible
or unresolved alternative prevents the report. Otherwise the rule and the
[ledger](09-diagnostic-ledger-and-document-context.md) share one proof, with no fix.

### Coordinated antecedents

The [nominal reference index and attachment policy](17-agreement-and-nominal-reference.md)
keep these alternatives separate from the lexical agreement edge. A group interpretation
does not turn the last noun into a plural dictionary entry.

The coordination layer is consulted before a nearest noun is treated as the sole
antecedent. Additive nominal groups (`X и Y`, `X, Y и Z`) can prove aggregate plural
number, so `Проект и система, которые работают` does not become the false nearest-head
fix `система, которая`. A disjunctive group keeps number unresolved; a plural relative
pronoun over it is treated as attachment ambiguity rather than rewritten. Conversely, a
singular relative may legitimately attach only to the final member of an additive group,
so the model does not force group agreement in that reading. Relative-pronoun **case** is
still controlled by its role inside the subordinate clause, never by antecedent case.

## Postpositive participles

`PostpositiveParticipleAgreement` is deliberately narrower than generic
modifier agreement. It requires:

- an OpenCorpora/full-form participle (`PRTF` / `adjective_form=Full`);
- a comma-introduced postpositive position;
- a unique left nominal head selected with compatible case evidence;
- no stronger competing nominal head to the right;
- no unknown immediate ASCII/technical head such as `gate` that would make
  the Russian noun guess unsafe.

The head resolver can skip a genitive nominal tail, for example linking
`Рамка глагольного управления, пересекающая ...` to `Рамка`, not
`управления`.

Short participles (`PRTS`) are normalized as short predicates and cannot
enter this relation. That distinction prevents phrases such as
`ожидаемо ошибочных записей` from being interpreted as a detached
participle construction. The same typed form/voice evidence now supports two
orthography seeds: `ru.orthography.ne_short_participle` separates fused `не` only for an
short participle with explicit passive evidence and no active contradiction, while
`ru.orthography.short_participle_single_n` removes one doubled `н` only when that
one-letter correction uniquely resolves to the same proof. Both abstain on known source
forms, adjective/participle ambiguity, and missing passive evidence.

Full participles coordinated by `и`/`или`/`либо` may remain inside one detached phrase
when each branch is compatible with the same nominal head. The closing-boundary scanner
therefore continues through `прочитанная вчера и обсуждённая сегодня` instead of
stopping at the second participle. A proven nominal coordination may also license a
plural participle over the aggregate group (`Проект и система, подготовленные ...`). A
singular participle is not automatically forced to plural because it may modify only the
final member (`Проект и система, подготовленная ...`). Disjunctive group attachment is
kept ambiguous instead of producing a nearest-head correction.

Two conservative punctuation seeds build on the same morphology. The opening-comma
detector can operate before the normal comma-introduced relation exists, but it reuses
the bounded participle-head resolver instead of guessing from the nearest noun. It
requires a unique fully agreeing left head, real dependent material, an explicit closing
comma, and a proven continuation of the main clause. A coordinated conjunction plus a
second full participle does not by itself count as expansion; dependent material in either
coordinated branch does. The closing-comma detector starts from an actionable
`PostpositiveParticipleAgreement` relation and requires a proven main-clause continuation,
either by head-predicate agreement or by a separate nominative subject-predicate pair.
Both scanners stop rather than cross a competing clause/attachment boundary.

## Relative-clause fact

`RelativeClauseCandidate` records:

- nominal antecedent;
- relative pronoun;
- proven relative-clause predicate;
- optional inferred main-clause predicate;
- proven relative-pronoun role: `subject`, `direct_object`, `governed_object`,
  `prepositional_object`, or `unresolved`, plus its expected case when known;
- clause span;
- optional missing closing-comma gap;
- whether a closing comma already exists;
- confidence and blockers.

Both relative-clause comma detectors consume this one fact. The agreement
graph also uses it to suppress a cross-clause false edge. For example, in
`Документы, которые подготовила команда готовы`, `команда → готовы` must not
be treated as a subject-predicate pair; the actionable issue is the missing
closing comma before `готовы`. A predicate belonging to a coordinated follow-up relative
branch (`и которую обновляет оператор`, `и в которой хранится конфигурация`) remains
inside the same relative-clause boundary and is not mistaken for the main predicate.

## Implemented rule consumers

- `ru.grammar.participle_agreement`;
- `ru.orthography.ne_short_participle`;
- `ru.orthography.short_participle_single_n`;
- `ru.grammar.relative_pronoun_antecedent_agreement_basic`;
- `ru.grammar.relative_pronoun_antecedent_agreement_expanded`;
- `ru.grammar.relative_pronoun_case_role_basic`;
- `ru.punctuation.comma_before_relative_clause_basic`;
- `ru.punctuation.comma_after_relative_clause_basic`;
- `ru.punctuation.comma_before_postpositive_participle_basic`;
- `ru.punctuation.comma_after_postpositive_participle_basic`.

The grammar rules consume typed agreement edges. Relative punctuation consumes
`RelativeClauseCandidate`. Participle punctuation reuses the typed participle relation
when it exists; the opening-comma seed uses a bounded local proof because the missing
comma itself prevents the normal comma-introduced relation from being built.

## Proof and debug contract

[Debug v20](../debug-layer.md) exposes independent bounded lists
`relative_clauses`, `fronted_relatives`, and `relative_alternative_conflicts`.
Run `cargo test --locked --test debug_relative_evidence` to check their
agreement with emitted proofs. Agreement diagnostics carry
normal `AgreementConflict` proofs; comma diagnostics carry
`PunctuationConflict` proofs with antecedent/relative/predicate facts.

Every disambiguation removal is still visible through the typed
`ReadingElimination` trace. This is important for replacement safety: a
replacement is allowed to depend on a projected case only when the projection
has an explicit linguistic reason.

## Safety policy and evaluation

Do not offer an edit if its head, role, boundary or inflection is ambiguous.
Reporting a conflict without a fix still requires a proof for every viable reading.

A useful regression gate is self-documentation: run only these four rules on
Russian README/docs with production OpenCorpora morphology. During initial
development this exposed 12 false positives; head-aware resolution,
PRTF/PRTS normalization, clause-role projection, and technical-head guards
reduced the same corpus to zero before the rules were accepted.
