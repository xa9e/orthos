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

`isolated-batch` использует протокол `check-lines`: правила и морфология загружаются один раз на блок, но каждая запись проверяется как отдельный документ с локальными координатами. Это рекомендуемый режим precision-аудита больших корпусов. Увеличивайте `--batch-size`, чтобы реже загружать словарь; уменьшайте его, если набор запрошенных форм занимает слишком много памяти.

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

- конфигурацию: пути, режим, лимит, правила, профиль, морфологический словарь, команду проверяющего модуля и дополнительные аргументы;
- число примеров, ожидаемо ошибочных и чистых записей, количество токенов;
- диагностики на источниках и исправленных целях;
- диагностики на 1000 предложений и 1000 токенов;
- число и долю исправленных предложений с ложными срабатываниями;
- ложные диагностики на 1000 токенов целей;
- прокси precision, recall и F0.5 для обнаружения ошибок источника;
- полную разбивку по id правил и наиболее частые правила;
- диагностики и обнаруженные записи по меткам набора;
- примеры неожиданных диагностик на исправленных целях;
- грубое попадание домена метки (`orthography`, `punctuation`, `grammar`, `style`);
- время, число запусков проверяющего модуля и среднее время запуска;
- необязательные результаты аудита источника, непроверенные диагностики и пропавшие ожидания.

Precision/recall/F0.5 здесь — прокси, а не точные GEC-метрики. Ограничения подробно описаны в [`evaluation-methodology.ru.md`](evaluation-methodology.ru.md).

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
