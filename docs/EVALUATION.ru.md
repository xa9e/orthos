# Конвейер оценки

**Русский** | [English](EVALUATION.md)
Проект в первую очередь оценивает детерминированные диагностики. Метрики свободно генерируемых исправлений пока не оптимизируются.

## Конвейер

```text
сторонний архив или распакованный каталог
  -> scripts/import/{rlc_annotated,lorugec,ruspellgold}.py
  -> нормализованный JSONL
  -> scripts/eval/benchmark_jsonl.py
  -> отчёт: частота диагностик, ложные срабатывания на исправленных целях,
     разбивка по правилам/меткам, примеры, время и конфигурация
```

Зарегистрированные наборы описаны в `data/dataset-registry.json`; см. [`DATASETS.ru.md`](DATASETS.ru.md).

## Примеры импорта

```bash
mkdir -p data/eval/gec data/eval/spelling reports/eval

python scripts/import/rlc_annotated.py \
  --input /datasets/rlc-annotated-main.zip \
  --output data/eval/gec/rlc-annotated.jsonl \
  --part all

python scripts/import/lorugec.py \
  --input /datasets/LORuGEC-main.zip \
  --output data/eval/gec/lorugec.jsonl

python scripts/import/ruspellgold.py \
  --input /datasets/RuSpellGold.zip \
  --output data/eval/spelling/ruspellgold.jsonl
```

Все специализированные импортёры принимают ZIP или распакованный каталог.

## Зарегистрированный запуск одной командой

`run_benchmark.py` читает `data/dataset-registry.json`, импортирует локальный архив и запускает benchmark:

```bash
python scripts/eval/run_benchmark.py \
  --dataset ruspellgold \
  --archive /datasets/RuSpellGold.zip \
  --checker-bin target/debug/orthos \
  --rules rules \
  --profile default \
  --limit 500
```

Просмотр команд без выполнения:

```bash
python scripts/eval/run_benchmark.py \
  --dataset lorugec \
  --archive /datasets/LORuGEC-main.zip \
  --dry-run
```

## Команда benchmark

Точный smoke-запуск по одной записи:

```bash
python scripts/eval/benchmark_jsonl.py \
  --input data/eval/gec/lorugec.jsonl \
  --rules rules \
  --profile default \
  --mode per-record \
  --limit 100 \
  --output reports/eval/lorugec-smoke.json
```

Быстрый изолированный запуск с одним загруженным checker-ом на ограниченный блок:

```bash
python scripts/eval/benchmark_jsonl.py \
  --input data/eval/gec/rlc-annotated.jsonl \
  --rules rules \
  --profile default \
  --mode isolated-batch \
  --batch-size 5000 \
  --output reports/eval/rlc-annotated-isolated.json
```

`isolated-batch` сохраняет точную границу каждого документа и по умолчанию использует protocol-v1 `check-jsonl`: single-line и multi-line records идут через один checker process на chunk без flattening Markdown, HTML, code fences или межстрочного синтаксиса. `--isolated-protocol legacy-lines` нужен только старым compatible checker adapters и сохраняет прежний `check-lines`/per-record fallback. Это рекомендуемый precision-режим; `--batch-size` ограничивает число requests на streaming process.

Исследовательский режим объединённого документа остаётся доступен:

```bash
python scripts/eval/benchmark_jsonl.py \
  --input data/eval/gec/rlc-annotated.jsonl \
  --rules rules \
  --profile default \
  --mode batch \
  --batch-size 500 \
  --output reports/eval/rlc-annotated-batch.json
```

`batch` объединяет записи блока в один многострочный документ. Поэтому document context, чувствительные к строкам правила, заголовки и диапазоны suppressions могут пересекать границы записей. Используйте его для исследовательского ранжирования, а не финальных заявлений о precision. `per-record` остаётся простым точным smoke-режимом, а `isolated-batch` сохраняет ту же изоляцию с намного меньшими затратами на повторную загрузку морфологии.

При наличии бинарного файла избегайте накладных расходов `cargo run`:

```bash
cargo build
python scripts/eval/benchmark_jsonl.py \
  --input data/eval/spelling/ruspellgold.jsonl \
  --checker-bin target/debug/orthos \
  --rules rules \
  --profile default \
  --mode per-record
```

Для точного cargo-контракта без предварительной сборки:

```bash
python scripts/eval/benchmark_jsonl.py \
  --input data/eval/gec/lorugec.jsonl \
  --checker-bin scripts/eval/run_cargo_checker.py \
  --rules rules \
  --profile default \
  --mode per-record \
  --limit 50
```

Обёртка вызывает:

```bash
cargo run --quiet -- check <file> --rules rules --format json --profile default
```

Если `cargo` недоступен, используйте собранный бинарник или фиктивный проверяющий модуль в тестах. Обёртка завершится явной ошибкой, а не создаст видимость успешно выполненной оценки.

Запуск с демонстрационной морфологией:

```bash
python scripts/eval/benchmark_jsonl.py \
  --input data/eval/gec/rlc-annotated.jsonl \
  --checker-bin target/debug/orthos \
  --rules rules \
  --morph-lexicon data/lexicon/demo_morph.tsv \
  --profile strict \
  --mode per-record \
  --limit 500
```

Дополнительные аргументы проверяющего модуля передаются повторяющимися `--checker-arg=...`:

```bash
python scripts/eval/benchmark_jsonl.py \
  --input data/eval/gec/rlc-annotated.jsonl \
  --checker-bin target/debug/orthos \
  --rules rules \
  --checker-arg=--status=implemented \
  --checker-arg=--domain=orthography
```

Fail-closed CI thresholds и machine-readable `gate` описаны в [Benchmark release gates](EVALUATION_GATES.ru.md).

## Проверенные ожидания диагностик

Диагностика на формально чистом корпусе является только *кандидатом* на ложное срабатывание: ошибка может находиться в самом исходном предложении. `benchmark_jsonl.py` принимает необязательный строгий TSV-аудит:

```text
record_id<TAB>rule_id<TAB>verdict<TAB>note
```

Допустимые verdict-ы: `source_error`, `false_positive`, `needs_review`:

```bash
python scripts/eval/benchmark_jsonl.py \
  --input data/eval/opencorpora-clean.jsonl \
  --audit-expectations data/eval/opencorpora_grammar_audit.tsv \
  --output data/eval/opencorpora-clean-report.json
```

JSON-отчёт сохраняет `source_diagnostic_audit`: число диагностик по verdict-ам, непроверенные диагностики и пропавшие ожидания. Пропавшее ожидание является намеренным сигналом drift-а: проверенное поведение исчезло либо изменился id записи/правила.

## Поля отчёта

Benchmark сообщает:

Terminal-вывод начинается с developer-oriented breakdown: overall detection/correction и slices по dataset, domain, task/label, rule и clean-vs-dirty. У каждой rate-метрики рядом есть support (numerator/denominator, где он определён, либо supports precision/recall для F0.5); при недоступном знаменателе печатается `N/A`. Рейтинги weak/strong/high-FP/high-FN не поднимают в top slices с менее чем тремя samples/support observations, поэтому 100% на одном примере не выглядит как сильный результат. Та же структура сохраняется в JSON в `developer_breakdown`; `--summary-markdown reports/eval/summary.md` записывает отдельную Markdown-сводку.

Это single-run reporting, а не baseline comparator. Чтобы понять, стал ли change практичнее, а не просто начал чаще срабатывать, нужно смотреть dirty recall вместе с precision proxy, corrected-target false-positive rate, clean-control trigger rate и replacement accuracy, когда occurrence-аннотации позволяют её посчитать.

- конфигурацию: пути, детерминированный `dataset_sha256`, режим, лимит, правила, профиль, морфологический словарь, команду проверяющего модуля и дополнительные аргументы;
- число примеров, ожидаемо ошибочных и чистых записей, количество токенов;
- диагностики на источниках и исправленных целях;
- диагностики на 1000 предложений и 1000 токенов;
- число и долю исправленных предложений с ложными срабатываниями;
- ложные диагностики на 1000 токенов целей;
- строгие record-level confusion metrics (`TP/FP/FN/TN`, precision, recall/sensitivity, specificity, FPR, FNR, F1, F0.5, balanced accuracy, accuracy, MCC), когда наличие ошибки размечено явным `correction`/`target`;
- прежние прокси precision, recall и F0.5 для обнаружения ошибок источника, сохранённые для обратной совместимости;
- полную разбивку по id правил и наиболее частые правила;
- диагностики и обнаруженные записи по меткам набора;
- примеры неожиданных диагностик на исправленных целях;
- грубое попадание домена метки (`orthography`, `punctuation`, `grammar`, `style`);
- время, число запусков проверяющего модуля и среднее время запуска;
- необязательные результаты аудита источника, непроверенные диагностики и пропавшие ожидания.

Старые поля `source_detection_*_proxy` остаются именно прокси. Отдельный `source_record_detection` — бинарная record-level задача: source считается положительным, если он отличается от явного primary correction/target, а любое source-срабатывание считается положительным предсказанием. Записи без явного reference исключаются. Поэтому на этом уровне определены TN и TN-зависимые метрики, но TP не доказывает совпадение диагностики с целевой правкой.

Для `source_exact_rule_expectations` overall TP/FP/FN считаются по парам record-rule, а overall TN равен JSON `null`, потому что глобальное пространство возможных rule ID не перечислено. В `by_rule` TN содержательно определён: каждая exact-contract запись является одной бинарной возможностью для конкретного правила. На occurrence/span уровне отрицательные spans не перечислены, поэтому TN, specificity, FPR, balanced accuracy, обычная accuracy и MCC остаются `null`. Любой нулевой знаменатель даёт `null`, а не искусственный ноль. Подробнее — [`evaluation-methodology.ru.md`](evaluation-methodology.ru.md).

Семантическое покрытие benchmark по типам задач описано отдельно в [Evaluation taxonomy and coverage](EVALUATION_COVERAGE.ru.md).

## Регрессионные фикстуры наборов данных

Курируемые записи находятся в `testdata/fixtures/eval/gec_dataset_regressions.jsonl` и выполняются тестом `tests/dataset_regressions.rs`:

```bash
cargo test --test dataset_regressions
```

Запись сохраняет схему benchmark-а (`input`, `correction`, `targets`, `edits`, `labels`) и добавляет `expectations`:

- `correction_silent_rules` — правила, которые не должны срабатывать на исправленной цели;
- `input_must_trigger` — правила, обязанные сработать на ошибочном источнике;
- `input_must_not_trigger` — правила, обязанные молчать даже на ошибочном источнике.

Морфология хранится рядом в `testdata/fixtures/eval/dataset_regressions_morph.tsv`. Новая запись и её морфология добавляются одним изменением, поэтому регрессия воспроизводится без внешнего словаря.

## Технический quality gate

Для IT-heavy текста есть строгий режим с точными ожиданиями. Occurrence-level spans, duplicate rule occurrences и полный TP/FN/FP dump описаны в [EVALUATION-OCCURRENCES.ru.md](EVALUATION-OCCURRENCES.ru.md). В нормализованной записи `metadata.expected_rule_ids` может содержать ожидаемый набор rule ID; пустой список означает clean control. Флаг `--enforce-exact-expectations` завершает benchmark с ошибкой, если набор диагностик не совпал полностью или исправленный target всё ещё вызывает диагностики.

Полный локальный technical pipeline:

```bash
python scripts/eval/run_technical_benchmark.py \
  --input /datasets/technical-prose \
  --checker-bin target/debug/orthos
```

Команда проверяет чистый лицензированно-манифестированный корпус, создаёт single-error варианты и отдельно требует нулевой FP-rate на clean controls и exact match на внедрённых ошибках.

## Gate качества исправлений

`metadata.expected_auto_fix` задаёт для **dirty**-записей отдельный exact-контракт. `true` означает, что реальный результат `orthos fix` должен побайтно совпасть с основным `correction`; при `false` dirty-запись остаётся advisory. Clean controls (`input == correction`) тоже проверяются и не обязаны содержать `expected_auto_fix`.

```bash
python scripts/eval/benchmark_fixability.py \
  --input testdata/fixtures/eval/technical_practical.jsonl \
  --checker-bin target/debug/orthos
```

JSON-отчёт является machine-readable результатом для CI (`schema_version: 2`). В `metrics.exact` есть dirty total, число expected auto-fixable, exact-попадания в основной target, success rate обязательных исправлений, dirty unchanged, dirty changed to wrong target, exact-попадания в документированный alternate target, incorrect alternate correction, сохранность clean-записей/overcorrection и idempotence по второму запуску. Совпадение с другим элементом `targets` распознаётся как точный documented alternate, но запись с `expected_auto_fix: true` всё равно обязана прийти ровно к основному `correction`.

`metrics.proxy.detection_but_fix_did_nothing` вынесена отдельно: это dirty-запись без изменения текста, для которой machine payload fix-процесса содержит applied/stage/skipped-fix evidence. Полный набор сырых диагностик схема `fix` не отдаёт, поэтому это proxy поведения fix workflow, **не** diagnostic recall и не GEC precision/recall. Произвольный text diff здесь не называется GEC precision/recall.

`breakdowns` строятся только по явно присутствующим полям: `dataset`, каждому `label`, `metadata.expected_rule_ids` и `task`. Label/rule-группы многозначны и могут пересекаться; rule breakdown использует ожидаемые rule ids, а не угаданные или фактически сработавшие правила. `gate.passed` становится `false`, а команда завершается с кодом 2 при провале обязательного exact-контракта, любой вредной правке clean control или неидемпотентном втором запуске. `--skip-idempotence` следует использовать только при сознательном отказе от дополнительного прохода.

## Self-doc quality gate

Русская документация репозитория также является regression corpus для реального Markdown. Команда ниже требует ноль диагностик в `strict` для `README.ru.md` и всех `docs/**/*.ru.md`:

```bash
python scripts/eval/run_self_doc_benchmark.py --checker-bin target/debug/orthos
```

Это отдельно защищает от возврата шума на fenced/indented code, списках, checklist, Markdown links, IT-аббревиатурах и технических mixed-script формах.

## Smoke-тесты

```bash
python -m unittest tests.test_importers -v
```

При установленном `pytest`:

```bash
python -m pytest tests/test_importers.py
```

## Настройка Arch Linux

```bash
sudo pacman -S --needed rust cargo python jq parallel
```

Текущим импортёрам и benchmark-скрипту не нужны сторонние Python-пакеты.

## Примеры GNU Parallel

Параллельный импорт локальных архивов:

```bash
parallel --halt now,fail=1 ::: \
  'python scripts/import/rlc_annotated.py --input /datasets/rlc-annotated-main.zip --output data/eval/gec/rlc-annotated.jsonl --part all' \
  'python scripts/import/lorugec.py --input /datasets/LORuGEC-main.zip --output data/eval/gec/lorugec.jsonl' \
  'python scripts/import/ruspellgold.py --input /datasets/RuSpellGold.zip --output data/eval/spelling/ruspellgold.jsonl'
```

После `cargo build` можно параллельно запустить небольшие выборки:

```bash
parallel --halt now,fail=1 ::: \
  'python scripts/eval/benchmark_jsonl.py --input data/eval/gec/rlc-annotated.jsonl --checker-bin target/debug/orthos --rules rules --profile default --limit 200 --output reports/eval/rlc-smoke.json' \
  'python scripts/eval/benchmark_jsonl.py --input data/eval/gec/lorugec.jsonl --checker-bin target/debug/orthos --rules rules --profile default --limit 200 --output reports/eval/lorugec-smoke.json' \
  'python scripts/eval/benchmark_jsonl.py --input data/eval/spelling/ruspellgold.jsonl --checker-bin target/debug/orthos --rules rules --profile default --limit 200 --output reports/eval/ruspellgold-smoke.json'
```

## Текущие ограничения

- Полные корпуса генерируются локально и не коммитятся.
- Условия распространения LORuGEC в ранее изученном архиве неясны; JSONL остаётся локальным до явной лицензии.
- RuSpellGold содержит оговорки об авторских правах на исходные тексты, несмотря на Apache-2.0 в метаданных.
- Проверяющий модуль ориентирован на обнаружение. Нельзя выдавать F-score этого конвейера за полное качество исправления GEC.
- Примеры диагностик на целях требуют ручной проверки: отчёт не доказывает, ошибочен ли эталон или шумит проверяющий модуль.
