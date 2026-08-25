# Agreement Model

**English** | [Русский](02-agreement-model.ru.md)

The project now has the first explicit layer for grammatical agreement diagnostics. It is intentionally small, but it moves the engine away from opaque boolean helpers and toward inspectable linguistic constraints.

## Why this layer exists

Russian agreement is not a string pattern. A useful checker needs typed facts:

- case;
- number;
- gender;
- animacy where Russian accusative agreement morphologically exposes it;
- person;
- tense;
- syntactic relation type;
- ambiguity and provenance.

The current implementation exposes agreement checks as structured values rather than only `true` or `false`.

## Current public concepts

- `AgreementRelationKind`
  - `AdjectiveNoun`
  - `SubjectPredicate`
- `AgreementFeatureKind`
  - `Case`
  - `Number`
  - `Gender`
  - `Animacy`
  - `Person`
- `AgreementConflict`
  - feature name;
  - left value;
  - right value.
- `AgreementCheck`
  - relation kind;
  - compatibility;
  - conflicts;
  - unknown features.

This is the seed of a future diagnostic proof object.

For adjective–noun agreement, animacy is conditional rather than globally required: it is compared when both readings are accusative and the dictionary provides values. This distinguishes masculine singular accusative pairs such as animate `здорового` from an inanimate noun while leaving genuinely unknown animacy conservative. Less-informative duplicate readings of the same dictionary inflection are removed before contextual disambiguation when a more specific animacy-bearing reading exists.

## Implemented subject-predicate detector

`ru.grammar.subject_predicate_agreement_basic` consumes conservative typed subject-predicate relations rather than searching raw neighboring words.

The local model covers, among other bounded structures:

- `Девочка пришёл.`
- `Дети пришёл.`

It accepts:

- `Девочка пришла.`
- `Дети пришли.`

The current implementation also generates proven replacements from a shared paradigm, strictly checks subject and predicate roles, and permits masculine/feminine past-tense agreement for OpenCorpora common-gender (`Ms-f`) nouns plus a narrow reviewed seed of masculine role nouns. A singular nearest noun is not selected as the subject of a plural predicate when its agreeing phrase is proven to be the final member of a comma-separated nominal list with at least two preceding predicateless nominal members. Proven additive nominal coordination (`Маша и Петя`, `проект, система и модуль`) instead supplies a typed plural `CoordinatedSubjectPredicate` agreement edge and can project to a clause core without pretending that the nearest singular member is the whole subject. Disjunctive, first/second-person, unsafe case-ambiguous, cross-boundary, and competing-clause readings remain suppressed.

## Deliberate limitations

The detector remains deliberately conservative around:

- inverted orders where a preposed object or another nominative subject is still plausible;
- disjunctive coordination and reciprocal groups such as `друг другу` when number is unresolved;
- title/name or title/abbreviation appositions and incomplete multiword names;
- unbounded dependencies and punctuation-separated clauses;
- quantitative groups without a proven agreement target;
- unresolved morphological or syntactic ambiguity;
- unknown tokens whose agreement features cannot be recovered locally.

That is not weakness; that is damage control. A grammar checker that confidently hallucinates syntax is worse than no grammar checker.

## Next step

The relation layer is now the shared proof boundary. Further coverage should come from new typed relation builders inside sentence/clause boundaries, not from weakening detector-level safety. The main remaining work is to model longer dependencies, PP/genitive dependents, and predicate homonyms only when the intervening structure itself supplies a proof.

## Bounded subject-predicate evidence

Subject-predicate agreement no longer means only adjacent tokens. A noun subject may cross one locally proven adverb/particle token. An explicit personal pronoun (`я/ты/мы/вы`) may cross up to four validated local words because nominative case, person, and number are explicit; the scan stops at punctuation/newlines, conjunctions/subordinators, another finite predicate, or a competing nominative nominal. Context can project away a parenthetical conjunction, particle, imperative homonym, or oblique nominal homonym of the finite verb only in this stronger personal-subject proof.

Past-tense gender is different: `я пришёл/пришла` and `ты пришёл/пришла` cannot be resolved from the pronoun alone, so the model does not manufacture a gender conflict or correction.

A resolved short nominal group can also prove a forward subject: modifier–head agreement narrows syncretic head readings before subject–predicate agreement (`Некоторые открытки была`). A separate copular relation accepts one postpositive genitive dependent when competing readings are morphologically incompatible with the head (`конец дороги было`). These are bounded proofs, not generic dependency guesses.
An actionable `PrepositionalScopeGroup` may bridge a subject to the following finite predicate, optionally across one transparent adverb/particle. A nominative-only subject is sufficient; a nominative/accusative-syncretic subject additionally requires a proven intransitive predicate. Clause subordinators and relative introducers are never promoted to subjects by this bridge.
