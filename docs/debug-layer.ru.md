# Отладочный слой

**Русский** | [English](debug-layer.md)

`orthos debug` — машиночитаемый путь проверки детерминированных грамматических диагностик. Он отделён от обычного вывода: `check` остаётся компактным, а `debug` возвращает полный `CheckResult` и структурированный снимок `debug`.

## CLI

```bash
cargo run -- debug examples/bad.txt --rules rules --profile strict > debug.json
```

Полезные выборки:

```bash
jq '.debug.engine.rule_outputs[] | select(.raw_issue_count > 0)' debug.json
jq '.debug.analysis.fact_store.government_frames[] | select(.kind == "Verb")' debug.json
jq '.debug.language_model.verb_government.entries[] | select(.lemma == "говорить")' debug.json
```

## Структура снимка

Текущая версия схемы — `5`.

Снимок содержит:

- `analysis.summary_before` и `analysis.summary_after`;
- необязательные выгрузки токенов и морфологии;
- `fact_store.summary`, включая `eliminated_readings`;
- `fact_store.disambiguation` с доказательством для каждого исключённого морфологического разбора;
- `fact_store.clause_boundaries` с диапазонами маркера, вида и уверенности;
- рамки управления с управляющим, зависимым, падежами, уверенностью, блокерами и статусом конфликта;
- `model_ref` у рамки глагольного управления, если она получена из языковой модели;
- `engine.execution_plan`;
- количество сырых, подавленных и выданных диагностик по каждому правилу;
- инвентарь модели глагольного управления.

`model_ref` ориентирован на источник. Для глагольной рамки он хранит:

- `lemma` — лемму реестра, совпавшую с управляющим словом;
- `complement_kind` — прямое или предложное дополнение;
- `preposition` — предлог из строки seed-данных, если он нужен;
- `source_id` — id источника строки;
- `note` — короткое пояснение.

Это позволяет без догадок сравнить три слоя:

1. `debug.language_model.verb_government.entries` — знания модели;
2. `debug.analysis.fact_store.government_frames[].model_ref` — сработавшую строку модели;
3. `debug.engine.rule_outputs` — правило, выдавшее или подавившее итоговую диагностику.

Тот же след источника копируется в `DiagnosticProof.facts` как `model_lemma`, `model_complement_kind`, `model_preposition` и `model_source_id`.

## Дополнительные seed-инвентари

Версия debug-схемы `5` добавляет ограниченные инвентари новых типизированных моделей:

```bash
jq '.debug.language_model | {
  adjective_government,
  distributive_periods,
  partitive_quantifiers
}' debug.json
```

В каждом инвентаре полный `entry_count` сохраняется, а `entries` обрезается лимитом `DebugLimits.max_language_model_entries`. Поэтому нулевой или малый лимит можно отличить от действительно пустой модели.

## Контракт разработки

Новый детектор на основе модели должен иметь тесты двух уровней:

1. тест факта/модели: нужный лингвистический факт существует в `LinguisticFactStore`;
2. тест правила/отладки: правило выдаёт или подавляет ожидаемую диагностику, а debug объясняет причину.

Не используйте случайные `println!` как контракт. Значимый факт должен быть видим в отладочном снимке или объекте доказательства.

## Покрытие модели фикстурами

Схема debug версии `2` добавила положительное покрытие глагольного управления:

```bash
jq '.debug.language_model.verb_government | {entry_count, fixture_count, false_positive_fixture_count, entries_without_fixture}' debug.json
```

Здоровое состояние встроенного набора:

```json
{
  "entry_count": 29,
  "fixture_count": 29,
  "false_positive_fixture_count": 8,
  "entries_without_fixture": []
}
```

Непустой `entries_without_fixture` означает, что строка модели добавлена без регрессионной фикстуры. Это нельзя скрывать изменением детектора: сначала добавьте фикстуру и морфологическую строку.

## Видимость фикстур ложных срабатываний

Версия схемы `3` добавила `false_positive_fixture_count`. Полный список отрицательных фикстур не включается в снимок, но счётчик подтверждает наличие контракта молчания. Сами фикстуры находятся в `data/grammar/verb_government.false_positive.tsv` и проверяются Rust-регрессией.

Для ложных кандидатов, пересекающих синтаксические острова, debug всё равно показывает рамку с блокером вроде `DirectSpeechBoundary` или `ParenthesisBoundary`. Кандидат не исчезает бесследно: система объясняет, почему диагностика не была выдана.

## Безопасность связей через границы частей предложения

Версия схемы `4` добавляет `debug.analysis.fact_store.clause_boundaries`. Это переиспользуемый синтаксический сигнал. Рамка глагольного управления, пересекающая маркер вроде `что`, остаётся в `government_frames`, но получает `ClauseBoundary` в `blockers` и `conflict: false`.

```bash
jq '.debug.analysis.fact_store | {clause_boundaries, government_frames: [.government_frames[] | select(.blockers[]? == "ClauseBoundary")]}' debug.json
```

Так сохраняется консервативная политика из `IDEA.md`: модельные правила пропускают небезопасные связи через неглубокие синтаксические границы, а не выдают уверенные предупреждения.
