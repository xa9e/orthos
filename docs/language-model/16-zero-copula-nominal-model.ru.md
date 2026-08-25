# Модель именного сказуемого с нулевой связкой

[English](16-zero-copula-nominal-model.md) | **Русский**

В русском именная клауза настоящего времени может иметь предикативный центр без явной finite
copula. Пунктуационный detector способен локально просканировать `Москва столица` и поставить тире,
но остальные syntax layers всё равно не увидят predicate. `ZeroCopulaNominalCore` превращает
безопасно доказанный seed-case в reusable language fact.

## Seed contract

Модель остаётся намеренно узкой, но теперь имеет два независимых evidence kind. Inanimate
proper-name subject в nominative перед common noun predicate в nominative, например
`Москва столица России`, получает
`InanimateProperSubjectCommonNominativePredicate`. Demonstrative pronoun `это` перед common noun в
nominative, например `Это ошибка`, получает
`DemonstrativePronounSubjectCommonNominativePredicate`.

Core хранит:

- `ClauseTerm` subject и nominal predicate;
- id syntactic island;
- sentence-initial или post-subordinator clause start;
- separator state (`MissingDash` или `Dash`) и независимую dash policy (`Required` или `NotRequired`);
- separator span и полный core span;
- confidence и явные blockers.

Модель блокирует cross-island pair, следующий lexical predicate той же клаузы, coordinated nominal
tail, требующий более крупной predicate-структуры, и намеренно bounded long tail. Animate proper
subject вроде `Иван инженер` пока остаётся за границей seed, а не обобщается молча из правила тире.

## Проекция в PredicateCore и ClauseCore

Actionable zero-copula core проецируется в общий predicate inventory:

```text
ClausePredicateKind::Nominal
PredicateCoreSource::ZeroCopulaNominal
```

Тот же факт проецируется в `ClauseCore` с source `ZeroCopulaNominal`, явным subject, nominal
predicate и preposed subject position. Поэтому nominal predicate участвует в clause dependency и
hierarchy, а coordination consumers не теряют subject. Например, `Я знаю что Москва столица России`
может дать dependency `знаю → столица`, после чего `столица` становится depth-1 node под `знаю`.

Именно поэтому zero-copula fact находится ниже punctuation detectors: одно доказательство питает и
dash policy, и общую clause structure.

## Dash policy

`requires_dash()` истинно только для actionable core с dash policy `Required` и separator state
`MissingDash`. Proper-name seed использует `Required`, а `Это ошибка` — `NotRequired`. Поэтому
предикативный факт доступен clause syntax без выдуманного punctuation error. Эмфатическое
`Это — ошибка` также принимается как та же predication со state `Dash`.

Существующий `ru.punctuation.dash_inanimate_proper_nominal_predicate_basic` читает только
proper-name evidence вместо повторного вызова morphology. Suppression технических/opaque spans
остаётся detector policy, а грамматическое evidence принадлежит модели.

## Debug и proof contract

Debug schema `20` показывает `fact_store.zero_copula_nominal_cores`. Проецированный nominal predicate виден в `fact_store.predicate_cores`.
Проекция с subject видна в `fact_store.clause_cores`; оба факта используют zero-copula source.

Rule capability contract выдаёт typed signal `ZeroCopulaNominalClause`, поэтому правило больше не
выглядит morphology/surface-only detector.

## Текущие ограничения

Seed пока не покрывает:

- общее animate nominal predication (`Иван инженер`);
- demonstrative subjects за пределами узкой структуры `это + common nominative noun`;
- adjective, numeral, infinitive и multiword nominal predicates;
- predicate coordination (`Москва столица и центр`);
- semantic/copular distinctions, где тире optional или context-sensitive;
- явные past/future copulas, относящиеся к обычной verbal predicate structure.

Расширения должны добавлять evidence kinds в `ZeroCopulaNominalCore`, а не возвращать
пунктуационно-специфичные morphology scans.
