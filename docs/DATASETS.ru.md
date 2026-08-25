# Наборы данных для оценки

**Русский** | [English](DATASETS.md)

Оценочный слой приводит внешние русские GEC- и spellcheck-наборы к одной локальной JSONL-схеме. Полные сторонние корпуса не включаются в репозиторий без явного разрешения на распространение.

## Реестр наборов

Машиночитаемые метаданные находятся в:

```text
data/dataset-registry.json
```

Для каждого набора реестр хранит:

- имя набора;
- ожидаемое имя локального архива;
- источник;
- лицензию и статус использования;
- шаблон команды импортёра;
- путь нормализованного результата;
- рекомендуемый режим benchmark-а;
- ранее наблюдавшиеся внешние количества;
- число фикстур и известные ограничения.

JSON выбран специально, чтобы скрипты читали реестр только средствами стандартной библиотеки Python. Реестр **не** скачивает данные и не является лицензионным разрешением.

Полный запуск зарегистрированного архива:

```bash
python scripts/eval/run_benchmark.py \
  --dataset lorugec \
  --archive /datasets/LORuGEC-main.zip \
  --checker-bin target/debug/orthos \
  --rules rules \
  --limit 100 \
  --report-dir reports/eval
```

Архивы из `~/Downloads` можно использовать напрямую:

```bash
for item in \
  "lorugec:$HOME/Downloads/LORuGEC-main.zip" \
  "rlc-annotated:$HOME/Downloads/rlc-annotated-main.zip" \
  "ruspellgold:$HOME/Downloads/RuSpellGold.zip"
do
  dataset=${item%%:*}
  archive=${item#*:}
  python scripts/eval/run_benchmark.py --dataset "$dataset" --archive "$archive" \
    --checker-bin target/debug/orthos --rules rules --profile strict --limit 100
done
```

Просмотр команд без импорта и оценки:

```bash
python scripts/eval/run_benchmark.py \
  --dataset rlc-annotated \
  --archive /datasets/rlc-annotated-main.zip \
  --dry-run
```

## Нормализованная JSONL-схема

Каждый импортёр пишет один JSON-объект на строку:

```json
{
  "id": "dataset-local-id",
  "dataset": "rlc-annotated|lorugec|ruspellgold|...",
  "source_file": "relative/original/file/path",
  "input": "incorrect or source sentence",
  "correction": "single corrected sentence if available",
  "targets": ["one or more corrected references if available"],
  "edits": [],
  "labels": [],
  "metadata": {}
}
```

Правила схемы:

- `input` обязателен;
- `correction` может быть пустым, если доступны только метки или диапазоны;
- `targets` содержит доступные эталонные исправления;
- `labels` сохраняет метки и правила источника;
- специфичные поля набора помещаются в `metadata`, а не на верхний уровень.

Диагностические корпуса могут дополнительно хранить occurrence-level expectations:

```json
"metadata": {
  "expected_issues": [
    {
      "start": 18,
      "end": 32,
      "rule_ids_any_of": ["ru.grammar.preposition_government_basic"],
      "replacement_any_of": ["приказу"],
      "external_label": "adp_government_case"
    }
  ],
  "span_unit": "utf8_bytes"
}
```

`start`/`end` — **UTF-8 byte offsets**, то есть та же система координат, что у Orthos `Span`.
`rule_ids_any_of` и `replacement_any_of` необязательны: внешний корпус может надёжно задавать
позицию и phenomenon ещё до появления безопасного one-to-one mapping на Orthos-rule. Пустой
`expected_issues` означает явный clean control.

## Политика репозитория

По умолчанию полные сторонние наборы **не включаются** в репозиторий.

```text
внешний архив -> scripts/import/* -> локальный data/eval/*.jsonl
               -> scripts/eval/benchmark_jsonl.py
```

Сгенерированные результаты игнорируются `.gitignore`:

```text
data/eval/
reports/eval/
```

Маленькие тестовые фикстуры находятся в:

```text
testdata/fixtures/import/
```

Тесты также создают временные ZIP, поэтому архивные пути проверяются без коммита полных корпусов.

## Примечание о снимке

В репозитории по-прежнему находятся только маленькие фикстуры; полные сторонние корпуса не вендорятся. Во время интеграционного прохода 2026-08-20 текущие публичные GERA, RuBLiMP и SyntErr были реально импортированы end-to-end, поэтому приведённые ниже количества проверены на этих upstream-версиях. RULEC-GEC не скачивался: upstream выдаёт размеченный корпус только после подписания User Agreement. При обновлении источников импортёры нужно запускать заново.

## Каталог источников датасетов

Source-specific команды импорта, provenance, лицензии и проверенные количества вынесены в [DATASET-SOURCES.ru.md](DATASET-SOURCES.ru.md).

## Универсальный импортёр пар

Для небольших TSV/CSV без полезных метаданных:

```bash
python scripts/import/gec_pairs_to_jsonl.py input.tsv data/eval/gec/custom.jsonl \
  --dataset custom \
  --delimiter $'\t' \
  --source-col 0 \
  --target-col 1 \
  --label grammar
```

Если источник содержит метки, диапазоны, домены или правила, используйте специализированный импортёр.

## Возможные будущие наборы

RULEC-GEC, EACL 2024 multi-reference Russian GEC, AI Forever spellcheck/punctuation и MultiGEC 2025 рассматриваются как источники оценки, а не как текст правил для копирования.
