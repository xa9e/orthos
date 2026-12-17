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

Текущая версия схемы — `20`.

Снимок содержит:

- `analysis.summary_before` и `analysis.summary_after`;
- необязательные выгрузки токенов и морфологии;
- `fact_store.summary`, включая `eliminated_readings`;
- `fact_store.disambiguation` с доказательством для каждого исключённого морфологического разбора;
- `fact_store.clause_boundaries` с диапазонами маркера, вида и уверенности;
- `fact_store.predicate_cores` с доказанными предикативными центрами без требования явного субъекта;
- `fact_store.clause_cores` с явными связками субъект/предикат, порядком слов, типом сказуемого и уверенностью;
- `fact_store.clause_dependencies` со связями marker → parent/dependent predicate, состоянием разрешения и blockers;
- `fact_store.clause_junctions` со структурой вложенного стыка союзов, закрывающей запятой, continuation-predicate и состоянием коррелята `то/так/но`;
- `fact_store.clause_hierarchy` с predicate-nodes, roots, ids dependency-links, depth и blockers;
- `fact_store.clause_coordinations` с независимыми частями, общим субъектом/элементом и готовой comma-policy;
- `fact_store.coordination_series` с доказательством роли/контекста повторяющегося союза, состоянием запятых и blockers;
- `fact_store.prepositional_scopes` с relation-backed предлогом и resolved nominal-group;
- `fact_store.introductory_constructions` со структурой устойчивой начальной вводной фразы и состоянием запятой;
- `fact_store.relative_clauses` с определённым антецедентом, относительным местоимением, предикатом придаточного, безопасно выведенным предикатом главной части и состоянием закрывающей границы;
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

## Факты нулевой связки

Версия debug-схемы `20` показывает `debug.analysis.fact_store.zero_copula_nominal_cores`. Модель хранит доказанные subject и nominal predicate, evidence kind, clause-start kind, состояние
separator, независимую `dash_policy`, blockers и признак требуемого тире. Actionable cores проецируются в `predicate_cores` как `predicate_kind: Nominal` и в `clause_cores`
с явным subject; оба используют `source: ZeroCopulaNominal`. Dependency, hierarchy и coordination
consumers поэтому видят одну общую предикативную структуру.

```bash
jq '.debug.analysis.fact_store | {zero_copula_nominal_cores, predicate_cores}' debug.json
```

## Иерархия clause dependency

Версия debug-схемы `20` показывает `debug.analysis.fact_store.clause_hierarchy`: `root_ids`,
`max_depth` и predicate-nodes с `incoming_links`, `outgoing_links`, `depth`, `actionable`, `root`.
Nested links, уточнённые через junction, дополнительно показывают `refinement_junction` в
`clause_dependencies`.

```bash
jq '.debug.analysis.fact_store | {clause_dependencies, clause_junctions, clause_hierarchy}' debug.json
```

## Факты координации клауз

Версия debug-схемы `14` показывает `debug.analysis.fact_store.clause_coordinations` вместе с provenance общего элемента. Запись
хранит союз, левый/правый predicates, явные либо общие субъекты, типизированный общий начальный
элемент, состояние separator, blockers и выведенную comma-policy.

```bash
jq '.debug.analysis.fact_store.clause_coordinations' debug.json
```

`IndependentClauses` может требовать запятую; `SharedSubjectPredicates` подавляет запятую ССП;
`CommonInitialElement` может доказать необходимость удалить уже стоящую запятую. Для общего придаточного поле `common_element_source_dependency` указывает исходный dependency-link.

## Факты предложного scope

Версия debug-схемы `20` показывает `debug.analysis.fact_store.prepositional_scopes`. Каждый scope
объединяет известный предлог, resolved nominal-group (включая modifiers), actionable управление
предлога, согласование modifiers, доказательство общего syntactic island и набор governed cases.

```bash
jq '.debug.analysis.fact_store.prepositional_scopes' debug.json
```

## Факты вводных конструкций

Та же схема показывает `debug.analysis.fact_store.introductory_constructions`. Консервативный
начальный inventory сейчас содержит `в частности`, `иными словами`, `более того` и
`как правило`. Конструкция остаётся actionable, даже если обязательная запятая пропущена;
состояние пунктуации явно отражается в `requires_closing_comma`.

```bash
jq '.debug.analysis.fact_store.introductory_constructions' debug.json
```

## Факты координационных серий

Версия debug-схемы `20` показывает `debug.analysis.fact_store.coordination_series`. Серия с
повторяющимся союзом — не строковый шаблон: она хранит однородную роль, доказанный context-head,
необязательный governed case, members/connectors, уже стоящие запятые, gaps с пропущенными
запятыми и явные blockers.

```bash
jq '.debug.analysis.fact_store.coordination_series' debug.json
```

Текущие actionable-контексты: `VerbGovernment`, `SubjectPredicate` и `ModifierHead`. Известные
phraseological pairs остаются видимыми как blocked series, а не исчезают из модели.

## Восстанавливаемое предикативное доказательство

Версия debug-схемы `11` расширяет `predicate_cores` полями `source` и
`normalized_surface`. `source: RecoverableNegatedVerb` означает, что исходный токен не имел
морфологического разбора, но консервативная модель написания `не` доказала: после отделения `не`
остаётся finite-глагол. Исходный токен остаётся predicate-token; восстановленная основа служит
доказательством, а не скрытой правкой текста.

Так верхний синтаксический слой не теряется из-за уже доказуемой орфографической ошибки, а само
допущение остаётся видимым в debug.

## Факты стыка союзов

Версия debug-схемы `10` добавляет `debug.analysis.fact_store.clause_junctions`. Junction
строится только для вложенной пары, уже подтверждённой dependency graph. Он хранит внутренний
predicate, запятую, закрывающую внутреннее придаточное, continuation-predicate, необязательный
коррелят `то/так/но` и наличие запятой между двумя subordinators. `SeparableNestedClause`
разрешает открывающую запятую; `TightCorrelative` явно блокирует такое исправление.

```bash
jq '.debug.analysis.fact_store.clause_junctions' debug.json
```

## Граф зависимостей клауз

Версия debug-схемы `9` добавляет `debug.analysis.fact_store.clause_dependencies`. Запись
связывает подчинительный marker с предикативными доказательствами слева и справа. `Direct` и
`InitialDependent` означают разрешённую пару parent/dependent predicate.
`NestedRightContext` намеренно хранит только доказательство предикативной области справа, если
до первого правого предиката встретился вложенный marker: модель не выдумывает прямое
attachment. У внутреннего marker, чей родитель скрыт за ещё не разрешённым marker, появляется
`UnresolvedParentMarker`.

```bash
jq '.debug.analysis.fact_store.clause_dependencies' debug.json
```

Так пунктуационное правило может использовать `proves_subordinate_boundary`, не приписывая
модели более сильную синтаксическую связь. Правила, которым действительно нужна dependency-edge,
обязаны требовать `actionable: true`.

## Предикативные центры clause core

Версия debug-схемы `8` добавляет `debug.analysis.fact_store.predicate_cores` и `clause_cores`. Predicate core доказывает роль сказуемого после снятия морфологической неоднозначности и не требует явного субъекта, поэтому покрывает нулевой/общий субъект и императив. Clause core — это
предикативный центр, построенный после контекстного снятия морфологической неоднозначности:
доказанные субъект и сказуемое, препозиция/постпозиция субъекта, морфологический тип
сказуемого (`FiniteVerb`, `ShortAdjective`, `ShortParticiple` или `Predicative`), источник
relation, уверенность и общий syntactic island. Конкурирующие соседние связи разрешаются
глобально: один субъект и один предикат входят не более чем в один выбранный core.

```bash
jq '.debug.analysis.fact_store | {predicate_cores, clause_cores}' debug.json
```

## Согласование с именной группой

В версии `20` в `debug.analysis.fact_store` доступны [данные о выборе вершины](language-model/17-agreement-and-nominal-reference.ru.md):

- `nominal_references`: альтернативы одиночному существительному в порядке вершин. Длина каждого списка
  индексов участников и союзов ограничена `max_tokens`, но счётчики сохраняют полное число элементов.
- `nominal_attachments`: поддерживаемые связи в порядке рёбер графа. Сравните `lexical_compatibility`
  с `decision`, `reason` и `source`. Ключ связи с первым списком — `head_token`. В `alternatives`
  не входит само существительное.

К каждому списку отдельно применяется `max_fact_items`. Пустые списки не выводятся.
Это данные модели, а не список ошибок: несовместимость с отдельным словом ещё не исключает согласования с группой.

```bash
jq '.debug.analysis.fact_store | {nominal_references, nominal_attachments}' debug.json
```

## Факты относительных придаточных

`relative_clauses` (v6) хранит антецедент, местоимение, сказуемое придаточного,
сказуемое главной части при наличии доказательства, состояние закрывающей границы
и роль местоимения (`subject`, `direct_object`, `governed_object`, `prepositional_object`
или `unresolved`). Этими данными пользуются правила постановки запятых и подавления ложных
связей между частями предложения. Начиная с v7 поле `relative_expected_case` указывает
доказанный падеж, например предложный для `говорить о`. Два необязательных списка v20
разделяют роль в придаточном и выбор антецедента:

- `fronted_relatives`: в `код которых инженер проверил` значение `front_role: direct_object`
  относится к слову `код`, а не к `которых`. Индекс `subject_token` указывает на `инженер`.
  Сравните `retained_cases` (падежи токена после контекстного разбора) и `attachment_cases`
  (падежи местоимения на конкретном ребре). Если связь с антецедентом построена, поле
  `attachment` описывает решение в формате `nominal_attachments`.
- `relative_alternative_conflicts`: предлог определяет `expected_case`, но оба кандидата
  противоречат форме. В `alternatives[].conflicts[]` видны пары ожидаемых и фактических
  значений признака. Оба варианта (сначала подлежащее, затем дополнение) равноправны.
  Выбранной вершины и замены нет.

Оба списка упорядочены по `relative_token`, ограничены по отдельности через `max_fact_items`
и не выводятся, если пусты. Индексы учитывают пробелы. Сами списки текст не копируют.

```bash
jq '.debug.analysis.fact_store | {relative_clauses, fronted_relatives, relative_alternative_conflicts}' debug.json
```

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
