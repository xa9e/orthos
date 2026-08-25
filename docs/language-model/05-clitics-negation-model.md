# Clitic and negation model

**English** | [Русский](05-clitics-negation-model.ru.md)

This layer models two orthographic zones that look deceptively simple but become noisy if implemented as raw regular expressions.

## Clitic hyphenation

Russian has particles and pronominal components that attach orthographically with a hyphen:

- indefinite pronominal suffixes: `кто-то`, `что-либо`, `где-нибудь`;
- emphatic enclitic `-то` in a narrow seed set: `я-то`, `он-то`;
- imperative/colloquial `-ка` in a narrow seed set: `ну-ка`, `скажи-ка`.

The project represents this as `RussianCliticModel`, not as per-rule YAML lists. A detector asks the model whether `base + particle` belongs to a known hyphen group, then emits a replacement. New groups should be added only when their ambiguity is understood.

## Negation spacing

The rule `не + verb` is usually a free particle plus a verbal form, but Russian also has lexicalized words that do not exist without `не`: `ненавидеть`, `негодовать`, `несдобровать`.

The project therefore uses `split_negated_verb_candidate`:

1. Require a token beginning with `не`.
2. Do not flag lexicalized exceptions.
3. Do not flag if the whole token is already a known verbal lexeme.
4. Strip `не` and ask the morphological analyzer whether the remainder is a verb, participle, or gerund.
5. Emit `не <verb>` only when the remainder is known.

This is conservative by design. Unknown words are not guessed.

## Short participle negation

`ru.orthography.ne_short_participle` covers the context-free case that morphology can
actually prove. A fused `неX` is split only when the fused surface itself has no known
analysis and every preferred analysis of `X` is a short participle
(`PRTS` / `adjective_form=Short`). At least one preferred analysis must explicitly carry
`voice=Passive`, and none may carry `voice=Active`; this tolerates a less-informative
duplicate reading without turning missing voice into positive evidence. A known fused
lexeme, an adjective homonym, a full participle, or no explicit passive evidence makes
the detector abstain.
This keeps lexicalized short adjectives such as `независима` outside the rule while
allowing a safe fix such as `невыполнена` → `не выполнена` when the lexicon proves the
short participle reading.

## Full participle with a proven dependent phrase

`ru.orthography.ne_participle_dependent_word` handles a narrower construction than the
generic verb splitter. For a fused `неX`, `X` must resolve only to a full participle. The
right context must then prove either a governed prepositional nominal group or an
instrumental agent, followed by a noun that agrees with the participle. The prepositional
branch uses the same reviewed government registry as the syntax layer, so ambiguous
surfaces such as `в` and `на` are accepted only when the object's case proves the
prepositional reading. Without the dependent phrase or an agreeing head the rule abstains.

Examples covered by the seed include `Непрочитанная до конца книга` and
`Невыполненное в срок задание`; lexicalized/adjectival forms such as
`Независимый от системы модуль` are not inferred as participles. The diagnostic carries a
Strong lexical-conflict proof, so the verified fixer may split `не` safely.

## Curated opposition with `а`

`ru.orthography.ne_opposition_nouns_adjectives_adverbs` does not treat every `а` as an
opposition. It requires the exact local shape `неX, а Y`, a shared noun/adjective/adverb
part of speech, and one reviewed lemma pair such as `правда=>ложь` or
`громко=>тихо`. This is intentionally semantic-by-enumeration: `небольшой, а уютный`
stays untouched, while `небольшой, а маленький` has a direct configured opposition.
Malformed or duplicate opposition pairs are rejected when the rule corpus loads.

## Postpositive `-де` and symmetric opposition

The high-precision `-де` seed requires a morphology-proven particle, a known non-proper
host, same-line adjacency, and no following capitalized/proper-name continuation. This
keeps `он де` actionable while `Шарль де Голль` and `маркиз де Сад` remain untouched.
The broader `-те/-с/-то` rule stays planned because those surfaces lack equally strong
morphological evidence.

Configured `не ... а ...` semantic opposition pairs are undirected: one reviewed pair
`громко=>тихо` licenses both `негромко, а тихо` and `нетихо, а громко`. Reverse duplicate
pairs are rejected when the corpus loads.
