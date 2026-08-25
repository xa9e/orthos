# Каталог источников датасетов

Это приложение к [DATASETS.ru.md](DATASETS.ru.md) хранит source-specific сведения об импорте, provenance, лицензиях и проверенных upstream-количествах. Полные сторонние корпуса не вендорятся.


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

### GERA / `gera`

GERA содержит школьные сочинения носителей русского с fine-grained M2-разметкой. Импортёр читает
`GERA.train.m2`, `GERA.dev.m2`, `GERA.test.m2`, переводит token spans в UTF-8 byte offsets Orthos,
восстанавливает corrected targets и по умолчанию сохраняет `noop` как clean controls.

```bash
python scripts/import/gera.py \
  --input /path/to/GERA \
  --output data/eval/gec/gera.jsonl
```

Real-upstream smoke 2026-08-20 дал **6 681 запись** (4 592 train / 775 dev / 1 314 test),
**3 341 clean control** и **5 988 gold error occurrences** primary annotator. Fine-grained source
labels сохраняются как `external_label`; Orthos-rule IDs не угадываются. Во время интеграции в
upstream repository не был найден явный license file, поэтому полный raw/normalized corpus остаётся
local-only до прояснения условий перераспространения.

### RuBLiMP / `rublimp`

RuBLiMP импортируется как paired diagnostic corpus: `target_sentence` становится corrupted input,
а `source_sentence` — clean target. `target_word`/`source_word` используются только если замена
однозначно восстанавливает clean sentence. Metadata-only soft hyphens и регистр первого слова
нормализуются, а nonlocal perturbations не превращаются в ложный exact span.

```bash
python scripts/import/rublimp.py \
  --input /path/to/RuBLiMP \
  --output data/eval/diagnostic/rublimp.jsonl
```

Есть `--mapped-only`, повторяемые `--subtype` / `--level` и `--limit-per-subtype N`. Mapping
`data/eval/mappings/rublimp-to-orthos.json` намеренно содержит только прямые implemented
counterparts.

Real-upstream smoke 2026-08-20: **45 000 записей**, 51 subtype; **42 473** имеют exact local
occurrence span, а **2 527** nonlocal perturbations остаются paired examples без occurrence claim.
Из них **5 909** записей имеют консервативный mapping на Orthos, и у всех есть exact span. Ещё 91
gender-pair первого/второго лица остаются paired external diagnostics: род говорящего локально не
наблюдаем из предложения. Clause-subject и generic verb-object subtypes остаются external-only до
появления эквивалентных контрактов Orthos. Upstream
публикует Apache-2.0 license; полная коллекция source-derived sentences по умолчанию не вендорится.

### SyntErr v4 / `synterr-v4`

В SyntErr SFT JSONL направление уже подходит Orthos: `src` — corrupted, `tgt` — clean, `rule` —
label генератора. Source label хранится независимо от taxonomy Orthos. Default one-to-one mapping
сейчас намеренно пуст: аудит public v4 показал, что широкие generator labels с похожими названиями
содержат конструкции за пределами более узких diagnostic contracts соответствующих Orthos rules.

```bash
python scripts/import/synterr.py \
  --input /path/to/qwen_sft_v4.jsonl \
  --output data/eval/diagnostic/synterr-v4.jsonl
```

Real-upstream smoke 2026-08-20: **39 209 записей**, 59 generator labels; **39 091** имеют bounded
local occurrence span, **118** широких конструкций (часто парное обособление длинного оборота)
остаются paired examples без фиктивного single occurrence. Ни один public v4 generator label сейчас не считается точным synonym Orthos-rule. Dataset card
объявляет CC BY 4.0.

### RULEC-GEC / `rulec-gec`

RULEC-GEC поддерживается как **локально получаемый источник**. Public Git repository описывает
формат и лицензию, но для получения annotated M2 нужно подписать и отправить User Agreement.
Поэтому Orthos принципиально не содержит downloader для RULEC-GEC.

```bash
python scripts/import/rulec_gec.py \
  --input /path/to/locally-obtained-RULEC-GEC \
  --output data/eval/gec/rulec-gec.jsonl
```

Импортёр ожидает `RULEC-GEC.train.M2`, `.dev.M2`, `.test.M2`, сохраняет source categories как
external labels, переводит token spans в UTF-8 bytes и оставляет blocks без edits как clean
controls. Upstream указывает **206 258 tokens** и CC BY-SA 4.0 research use; число records здесь не
заявляется, потому что сам corpus в этом проходе не получался.

### `technical-prose-local`

Локальный пользовательский корпус технической прозы. В отличие от сторонних GEC-наборов, он предназначен прежде всего для измерения false positives и контролируемого injected-error recall.

В корне каталога или ZIP должен лежать `orthos-technical-corpus.json` со `schema_version: 1`, именем dataset и списком `sources`. Для каждого source обязательны `path`, `license`, `source_url` и `clean_reference: true`. Без явного подтверждения clean reference импорт прекращается с ошибкой. Сырые тексты не вендорятся автоматически.
