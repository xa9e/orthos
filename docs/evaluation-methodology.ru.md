# Методология оценки

**Русский** | [English](evaluation-methodology.md)

Оценочный конвейер измеряет **детерминированные диагностики**, которые `orthos` выдаёт на нормализованных русских наборах исправлений. Он не обучает модели и не оценивает свободно сгенерированные исправления.

## Текущий контракт benchmark-а

Вход — нормализованный JSONL из `scripts/import/`:

```json
{
  "id": "dataset/local-id",
  "dataset": "rlc-annotated|lorugec|ruspellgold|custom",
  "source_file": "original member or local path",
  "input": "source sentence expected to contain an issue",
  "correction": "single corrected target when available",
  "targets": ["one or more corrected targets"],
  "edits": [],
  "labels": [],
  "metadata": {}
}
```

Специфичные для набора данные остаются в `metadata`, `labels` или `edits`. Импортёры не добавляют случайные поля верхнего уровня: одну схему используют benchmark-скрипты, CI-фикстуры и отчёты.

`data/dataset-registry.json` хранит локальные имена архивов, команды импортёров, пути результата, лицензионный статус и ограничения. Это эксплуатационные метаданные, а не определение метрики и не разрешение лицензии.

## Что уже измеряется

`scripts/eval/benchmark_jsonl.py` запускает проверяющий модуль на исходных `input` и исправленных целях и сообщает:

- конфигурацию: режим, пути, команду проверяющего модуля, профиль, каталог правил, морфологический словарь и дополнительные аргументы;
- количество примеров, токенов и ожидаемо ошибочных/чистых записей;
- диагностики на исходных предложениях и исправленных целях;
- диагностики на 1000 предложений и на 1000 токенов;
- долю исправленных предложений с ложными срабатываниями;
- ложные диагностики на 1000 токенов целей;
- примеры неожиданных диагностик на целях;
- строгую **record-level binary detection** для записей с явным correction/target: TP/FP/FN/TN, precision, recall/sensitivity, specificity, FPR, FNR, F1, F0.5, balanced accuracy, accuracy и MCC;
- **прокси полноты**: доля ошибочных исходных примеров, где есть хотя бы одна диагностика;
- **прокси точности**: обнаруженные ошибочные примеры, делённые на сумму обнаруженных ошибочных примеров и исправленных предложений с ложными срабатываниями;
- **прокси F0.5** над двумя прежними proxy-значениями;
- exact expected-rule scoring для `metadata.expected_rule_ids`: overall TP/FP/FN, а TN только в конкретном `by_rule`, где каждая exact-contract запись является перечисленной бинарной возможностью;
- occurrence/span TP/FP/FN и positive-class metrics для `metadata.expected_issues` без выдуманных negative spans;
- грубую долю попаданий по домену метки для `orthography`, `punctuation`, `grammar` и `style`;
- полные счётчики по id правил и меткам набора;
- обнаруженные записи по меткам;
- время: общее, время проверяющего модуля, число запусков и среднее число миллисекунд.

Эти числа подходят для регрессий и ответа на вопрос: стало ли правило шумнее или менее отзывчивым на известных примерах.

## Exact-оценка результата `fix`

Качество исправлений отдельно измеряет `scripts/eval/benchmark_fixability.py`; этот скрипт не переименовывает diagnostic proxy-метрики выше. Fix benchmark запускает реальный machine interface `fix`/`fix-tree` на dirty-записях и clean controls, сравнивает итоговый текст с основным `correction` точным сравнением строк, проверяет вредные изменения clean-текста и по умолчанию выполняет второй проход для idempotence. Документированные alternate targets тоже определяются только exact-сравнением и показываются отдельно от incorrect alternate correction.

Это метрики исходов, а не M2/ERRANT alignment правок. Произвольный text diff здесь не называется GEC precision или recall. Единственная detection-like метрика fix benchmark явно помечена как proxy, потому что выводится из applied/stage/skipped-fix evidence, а не из полного набора сырых диагностик. Breakdown использует только явные dataset/label/task и `metadata.expected_rule_ids`; атрибуция по фактически сработавшим правилам не выдумывается.

## Что пока не измеряется

Это ещё не полный GEC-scorer:

- нет точных M2/ERRANT precision, recall и F-score;
- span alignment доступен только для записей с `metadata.expected_issues`, а не для всех наборов;
- correctness replacement проверяется только для occurrence-contracts с `replacement_any_of` или восстанавливаемым clean target;
- при нескольких эталонах для проверки ложных срабатываний используется первая доступная цель;
- вне exact-rule/occurrence contracts «правильное предложение, неправильный id правила» почти не отличается от попадания в широкий домен;
- не оцениваются важность, пользовательская полезность и качество объяснения;
- диагностика на исправленной цели может быть шумом проверяющего модуля, несовершенным эталоном или настоящей ошибкой вне области аннотации.

Три старые proxy-метрики намеренно называются proxy: они смешивают source-record hits с шумом на corrected targets и не являются канонической confusion matrix GEC.

Новые confusion metrics разделены по единице оценки. `source_record_detection` — бинарная классификация записи по явному reference и поэтому имеет TP/FP/FN/TN. Overall exact-rule scoring имеет TP/FP/FN, но не TN: глобальный набор отсутствующих rule ID не перечислен; TN определён только для конкретного `by_rule` по exact-contract records. Occurrence scoring не имеет TN, потому что gold перечисляет положительные spans, а не отрицательные возможности. Нулевой знаменатель всегда даёт JSON `null`; accuracy выводится только для содержательно полного бинарного пространства, MCC — только при ненулевом знаменателе.

## Особенности наборов данных

### RLC-GEC / `rlc-annotated`

Строки RLC содержат исправленный текст и аннотации. В `annotations.csv` есть токенные `start`/`end`, а проверяющий модуль использует текстовые позиции, поэтому точному span-scoring нужен будущий слой выравнивания.

`rlc_test.csv` содержит строки правок; импортёр группирует их в пары предложений, чтобы не дублировать примеры.

### LORuGEC

Workbook сохраняет метаданные правил и разделы грамматики. Эти метки полезны для группировки, но строки таблицы не содержат диапазоны источника. M2-файлы имеют токенные диапазоны, но меньше метаданных:

- `--source xlsx` — анализ по правилам и разделам;
- `--source m2` — будущая работа с токенными диапазонами.

В метаданных архива не найдено явного разрешения на распространение, поэтому полные исходные файлы и сгенерированные JSONL остаются локальными до публикации ясных условий.

### RuSpellGold

Особенно полезен для smoke-проверок полноты и ложных срабатываний орфографии. Есть пары `source`/`correction` и домены, но нет детальных меток и диапазонов правок. Импортёр назначает грубую метку `spelling`.

Метаданные указывают Apache-2.0, но README отдельно предупреждает об авторских правах на исходные тексты. Полные нормализованные выгрузки по умолчанию не коммитятся.

### Универсальные файлы пар

`gec_pairs_to_jsonl.py` предназначен для маленьких TSV/CSV. У него нет собственных меток, диапазонов, доменов и provenance кроме настроенных столбцов. При наличии используйте специализированный импортёр.

## Как избегать переобучения на benchmark-е

- Проверять ложные срабатывания на исправленных целях до празднования попаданий по источнику.
- Смотреть `unexpected_target_diagnostic_examples`, а не только агрегаты.
- Предпочитать общие лингвистические условия буквальным фрагментам предложений.
- Делать фикстуры маленькими и репрезентативными, а не исчерпывающими.
- Добавлять контрпримеры вместе с правилами.
- После изменения правила проверять наиболее частые id на исправленных целях.
- Не подбирать пороги по одному набору без проверки другой семьи данных.
- Разделять `implemented`, `planned` и `research`, чтобы таксономический backlog не загрязнял метрики релиза.

## Политика CI-фикстур

CI запускает только маленькие фикстуры из `testdata/fixtures/import/`. Полные сторонние архивы и сгенерированные JSONL по умолчанию исключены из Git:

```text
data/eval/
reports/eval/
```

Рекомендуемые проверки:

```bash
python -m pytest tests/test_importers.py
python -m compileall -q scripts tests
cargo fmt -- --check
cargo test
cargo run -- validate --rules rules
cargo run -- test-examples --rules rules
```

Если `pytest` недоступен, запускайте импортёры напрямую на фикстурах, а benchmark — с фиктивным проверяющим модулем или локальным бинарным файлом.

## Интерпретация прокси-метрик

Хороший релиз обычно имеет:

- стабильную или растущую прокси-полноту источника;
- мало диагностик на 1000 токенов исправленных целей;
- низкую долю ложноположительных целевых предложений;
- отсутствие резкого всплеска одного id правила;
- изменение времени, объяснимое намеренным изменением детектора.

Плохой релиз часто показывает скачок полноты вместе со скачком ложных срабатываний на целях. Это означает, что проверяющий модуль стал громче, а не обязательно умнее.

## Сравнение baseline и candidate reports

Для сравнения двух JSON-отчётов используйте `scripts/eval/compare_benchmark_reports.py`. Comparator не привязан к фиксированной схеме отчёта: он рекурсивно находит числовые и `null`-метрики, распознаёт срезы `dataset`, `domain`, `label`, `task` и `rule`, если они присутствуют в mappings или list records, и отдельно показывает добавленные/удалённые срезы.
Opaque arrays без стабильного slice identity не интерпретируются как metric series, поэтому координаты spans, команды и diagnostic payloads не засоряют diff; list-based breakdown поддерживается, когда records содержат явный `dataset/domain/label/task/rule` identity.

Типовой workflow baseline -> candidate -> compare:

```bash
# 1. Сохранить отчёт на baseline revision.
python scripts/eval/benchmark_jsonl.py \
  --input data/eval/sample.jsonl \
  --output reports/eval/baseline.json \
  [те же checker/profile аргументы, что и для candidate]

# 2. На candidate revision запустить тот же benchmark contract.
python scripts/eval/benchmark_jsonl.py \
  --input data/eval/sample.jsonl \
  --output reports/eval/candidate.json \
  [те же checker/profile аргументы, что и для baseline]

# 3. Сравнить. Терминал получает human-readable summary, CI — JSON diff.
python scripts/eval/compare_benchmark_reports.py \
  reports/eval/baseline.json reports/eval/candidate.json \
  --json-out reports/eval/diff.json \
  --top-n 20
```

`absolute_delta` равна `candidate - baseline`. `relative_delta` считается как `(candidate - baseline) / abs(baseline)`; она равна `0`, если оба значения нулевые, и `null`, если baseline равен нулю, а candidate изменился. Missing и JSON `null` не отбрасываются: они попадают в diff со статусом `unavailable`.

Направление качества выводится консервативно: precision/recall/F-score/accuracy-подобные метрики считаются higher-is-better, а FP/FPR/false-positive/error-rate/latency-подобные — lower-is-better. Для неизвестной изменившейся метрики comparator не угадывает направление и ставит `unavailable`. Расширить/переопределить правило можно glob-паттерном:

```bash
python scripts/eval/compare_benchmark_reports.py baseline.json candidate.json \
  --direction '*custom_quality*=higher' \
  --direction '*custom_cost*=lower'
```

Terminal summary отдельно подсвечивает tradeoff, когда recall вырос, но precision, FP или FPR ухудшились в том же scope. JSON diff детерминированно содержит `overall`, `breakdown` по измерениям, `slice_changes`, `top_regressions`, `top_improvements`, `tradeoffs` и полный упорядоченный список `comparisons`.

Для CI можно задать пороги напрямую. Exit code `2` означает fail gate; JSON diff при этом всё равно записывается с точными checks/failures:

```bash
python scripts/eval/compare_benchmark_reports.py baseline.json candidate.json \
  --json-out reports/eval/diff.json \
  --max-absolute-regression '*precision*=0.01' \
  --max-absolute-regression 'fp=0' \
  --max-relative-regression '*fpr*=0.05'
```

Для постоянной CI-политики удобнее versioned gate config:

```json
{
  "schema_version": 1,
  "fail_on_regression": true,
  "max_absolute_regression": {
    "*precision*": 0.01,
    "*recall*": 0.01,
    "fp": 0
  },
  "max_relative_regression": {
    "*fpr*": 0.05
  }
}
```

```bash
python scripts/eval/compare_benchmark_reports.py baseline.json candidate.json \
  --json-out reports/eval/diff.json \
  --gate-config path/to/report-comparison-gate.json
```

При `fail_on_regression` любая распознанная regression должна либо отсутствовать, либо укладываться в явно заданный allowance threshold. В threshold-only режиме gate проверяет только совпавшие метрики. Если threshold не совпал ни с одной метрикой или совпавшая метрика missing/null, gate fails closed.
