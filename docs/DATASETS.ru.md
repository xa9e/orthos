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

В репозитории находятся только маленькие фикстуры. Полные архивы ниже в эту сессию не включены. Количества сохранены по предыдущему изучению архивов и могут устареть. При получении свежих данных нужно заново запустить импортёры и обновить наблюдаемые значения.

## Конкретные наборы

### RLC-GEC / `rlc-annotated`

Ожидаемый архив:

```text
rlc-annotated-main.zip
```

Ожидаемые файлы:

```text
LICENSE
README.md
documents.csv
sentences.csv
annotations.csv
rlc_test.csv
```

Лицензия и распространение:

- ранее изученный архив содержал MIT License;
- MIT разрешает распространение, но политика проекта всё равно не коммитит полный корпус по умолчанию.

Наблюдавшаяся схема и количества:

- `documents.csv`: 2 004 документа;
- `sentences.csv`: 31 519 строк с `text`, `corrected`, `status` и связью с документом;
- `annotations.csv`: 41 410 правок с `tag`, `quote`, `correction`, токенными `start`/`end` и `annotation_source`;
- `rlc_test.csv`: 519 строк правок; после группировки — 216 уникальных пар предложений.

Поведение импортёра:

- принимает распакованный каталог или ZIP;
- создаёт основные записи из `sentences.csv`, обогащая их сгруппированными аннотациями и метаданными документа;
- по умолчанию пропускает неизменённые пары; `--keep-uncorrected` сохраняет чистые контрольные примеры;
- `--part all` добавляет сгруппированные пары из `rlc_test.csv`;
- отсутствие ожидаемого CSV приводит к явной ошибке имени файла в архиве.

```bash
python scripts/import/rlc_annotated.py \
  --input /path/to/rlc-annotated-main.zip \
  --output data/eval/gec/rlc-annotated.jsonl \
  --part all
```

Ранее наблюдавшийся результат с `--part all`: **16 512** записей.

### LORuGEC / `lorugec`

Ожидаемый архив:

```text
LORuGEC-main.zip
```

Ожидаемые файлы:

```text
README.md
LORuGEC.xlsx
LORuGEC.val.m2
LORuGEC.test.m2
```

Лицензия и распространение:

- README просит цитировать статью BEA 2025;
- явного файла OSI-лицензии в ранее изученном архиве не было;
- до публикации условий распространение считается неясным, workbook и M2 не коммитятся.

Наблюдавшиеся данные:

- `LORuGEC.xlsx`: 960 строк после заголовка;
- столбцы: имя/описание правила, URL, раздел грамматики, сложность для базовой модели, ошибочное и исправленное предложение, совпадение, маркер `Prompt/Query`;
- `Prompt`: 348 validation-строк;
- `Query`: 612 test-строк;
- разделы: Spelling, Punctuation, Grammar, Semantics;
- `LORuGEC.val.m2`: 348 блоков;
- `LORuGEC.test.m2`: 612 блоков.

Поведение импортёра:

- принимает каталог или ZIP;
- по умолчанию читает `LORuGEC.xlsx` стандартным XML-парсером Python без `pandas` и `openpyxl`;
- детокенизирует источник и исправление, чтобы артефакты вида `слово , слово .` не доминировали в диагностике;
- `--source m2` используется, если доступны только M2;
- строки XLSX без диапазонов получают заметку уровня пары, M2 сохраняет span и correction.

```bash
python scripts/import/lorugec.py \
  --input /path/to/LORuGEC-main.zip \
  --output data/eval/gec/lorugec.jsonl
```

```bash
python scripts/import/lorugec.py \
  --input /path/to/LORuGEC-main.zip \
  --source m2 \
  --output data/eval/gec/lorugec-m2.jsonl
```

Ранее наблюдавшийся результат: **960** записей.

### RuSpellGold / `ruspellgold`

Ожидаемый архив:

```text
RuSpellGold.zip
```

Ожидаемые файлы:

```text
README.md
RuSpellGold.py
data/complete_test/test.json
data/aranea/split.json
data/literature/split.json
data/news/split.json
data/social_media/split.json
data/strategic_documents/split.json
```

Лицензия и распространение:

- карточка набора указывает `apache-2.0`;
- README сохраняет авторские права на исходные тексты за авторами и издателями;
- пакет в целом допускает распространение, но полные нормализованные выгрузки по умолчанию не коммитятся.

Наблюдавшаяся схема:

- полный test JSONL: 1 711 пар;
- домены: aranea 756, literature 260, news 245, social_media 200, strategic_documents 250;
- поля: `source`, `correction`, `domain`;
- детальных меток и диапазонов нет, импортёр назначает `spelling`.

Поведение импортёра:

- принимает каталог или ZIP;
- по умолчанию использует `data/complete_test/test.json`;
- одинаковые значения `source`/`correction` пропускаются, `--keep-identical` сохраняет чистые контроли;
- `--split domains` объединяет доменные части вместо полного дубликата.

```bash
python scripts/import/ruspellgold.py \
  --input /path/to/RuSpellGold.zip \
  --output data/eval/spelling/ruspellgold.jsonl
```

Ранее наблюдавшийся результат: **1 213** записей.

### `technical-prose-local`

Локальный пользовательский корпус технической прозы. В отличие от сторонних GEC-наборов, он предназначен прежде всего для измерения false positives и контролируемого injected-error recall.

В корне каталога или ZIP должен лежать `orthos-technical-corpus.json` со `schema_version: 1`, именем dataset и списком `sources`. Для каждого source обязательны `path`, `license`, `source_url` и `clean_reference: true`. Без явного подтверждения clean reference импорт прекращается с ошибкой. Сырые тексты не вендорятся автоматически.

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
