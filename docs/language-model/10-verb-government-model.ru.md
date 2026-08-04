# Модель глагольного управления

**Русский** | [English](10-verb-government-model.md)

Начальные данные находятся в:

```text
data/grammar/verb_government.seed.tsv
```

Rust-точка входа — `VerbGovernmentRegistry::russian_seed()`.

## Схема данных

```text
lemma	complement_kind	preposition	cases	source_id	note
```

`complement_kind`:

- `direct_object`: `ждать ответа`, `управлять проектом`, `помогать проекту`;
- `prepositional_object`: `говорить о задаче`, `надеяться на успех`.

Для `direct_object` поле `preposition` пусто; для `prepositional_object` обязательно.

## Путь выполнения

1. Морфология даёт леммы управляющего глагола.
2. `VerbGovernmentRegistry` находит валентностные записи.
3. Синтаксис строит `GovernmentFrameKind::Verb`.
4. `ru.grammar.verb_government_basic` потребляет конфликтные рамки.
5. Debug показывает инвентарь и построенные рамки.
6. `model_ref` указывает на исходную строку seed-данных.

Благодаря связанным парадигмам OpenCorpora личные формы вроде `говорит` и `проверяет` используют канонические леммы `говорить` и `проверять`.

## Политика безопасности

- нет диагностики без именной морфологии вершины зависимого;
- нет диагностики через небезопасный синтаксический остров;
- постпозитивная группа в именительном, согласующаяся с конечным глаголом как подлежащее, сохраняет рамку в debug, но блокирует её причиной `CompetingSubjectRole`;
- нет диагностики через активную границу части предложения вроде непунктуированного `что`;
- предложное дополнение не упрощается до общего предлогового детектора;
- прямое дополнение не подставляется, если реестр знает только предложную валентность;
- role-aware builder не перескакивает через уже возможную зависимую группу.

## Проверка

```bash
python scripts/morph/validate_language_model_data.py
cargo test verb_government
cargo run -- debug examples/bad.txt --rules rules --profile strict > debug.json
```

## Трассировка в debug

Каждая рамка из реестра должна вести к строке начальных данных. `model_ref` хранит `lemma`, `complement_kind`, необязательный `preposition`, `source_id` и `note`. Если факт нужен детектору, но не виден через эту ссылку, контракт отладки неполон. Выданная диагностика копирует тот же след в `DiagnosticProof.facts`, поэтому обычный JSON полезен и без полного снимка.

## Контракт положительных фикстур

```text
data/grammar/verb_government.fixtures.tsv
```

Для каждой строки seed существует один fixture key:

- `valid_text` не выдаёт `ru.grammar.verb_government_basic`;
- `invalid_text` выдаёт ровно одну диагностику;
- `invalid_excerpt` содержится во фрагменте диагностики.

Компактная морфология:

```text
data/grammar/verb_government.fixture_morph.tsv
```

Перед изменением модели:

```bash
python scripts/morph/validate_language_model_data.py
```

Debug показывает `fixture_count`, `false_positive_fixture_count` и `entries_without_fixture`. Новая строка без положительной фикстуры — незавершённая работа, а не безобидная отложенная задача.

## Контракт ложноположительных фикстур

```text
data/grammar/verb_government.false_positive.tsv
```

Такая строка должна дать ноль диагностик. Если указан `expected_blocker`, debug всё равно показывает рамку и блокер, например `DirectSpeechBoundary` или `ParenthesisBoundary`. Пустой блокер означает, что рамка вообще не должна строиться, часто из-за непустого токенного разрыва.

## Ложные связи через границу части

В таблице есть синтетические зонды:

```text
проверять что проекту
говорить о что задачу
```

Они не претендуют на хороший русский текст; они доказывают, что модель не соединяет управляющий глагол с зависимым через активный маркер границы части предложения. Ожидается видимая рамка с `ClauseBoundary` в `blockers` и отсутствие диагностики.

Границу создаёт общий `ClauseBoundaryMap`. Нельзя повторять это локальной пунктуационной логикой детектора.
