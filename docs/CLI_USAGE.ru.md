# Использование CLI и интеграция

**Русский** | [English](CLI_USAGE.md)

Поведение командной строки `orthos` достаточно детерминировано для редакторов, CI и пакетной обработки. Идентификаторы правил стабильны; диагностики в JSON сортируются по байтовому диапазону, затем по идентификатору правила.

## Основные команды

```bash
cargo run -- check examples/bad.txt --rules rules
cargo run -- check examples/bad.txt --rules rules --format json
cargo run -- validate --rules rules
cargo run -- test-examples --rules rules
```

Чтобы читать из STDIN, не указывайте путь к входному файлу:

```bash
cat examples/bad.txt | cargo run -- check --rules rules --format json
```

## Протокол независимых строк

`check-lines` один раз загружает правила и морфологию, затем проверяет каждую физическую строку входа как отдельный документ. На каждую входную строку выводится один компактный JSON-массив диагностик:

```bash
cargo run -- check-lines records.txt \
  --rules rules \
  --profile strict \
  --morph-lexicon data/lexicon/opencorpora.bincache \
  > issues.jsonl
```

Пустая входная строка даёт `[]`. Координаты каждой диагностики локальны для своего документа, поэтому первая строка всегда имеет номер `1`. Число строк JSONL на выходе обязано совпадать с числом входных записей. Встроенные переводы строк внутри одной записи этим протоколом не поддерживаются; для настоящего многострочного документа используйте обычный `check`.

Команда принимает те же профили, фильтры правил, suppressions, execution strategy, морфологический overlay, домены, severity и статусы, что и `check`. Человеческого формата намеренно нет: stdout всегда содержит JSONL, stderr предназначен для ошибок.

## Команда plan/debug

`plan` показывает выбранные и пропущенные правила без запуска детекторов:

```bash
cargo run -- plan --rules rules
cargo run -- plan --rules rules --profile strict
cargo run -- plan --rules rules --profile strict --format json
cargo run -- plan --rules rules --status research --format json
```

JSON-сводка плана содержит количество выбранных и пропущенных правил, метаданные выбранных правил, требуемые capabilities и машиночитаемые причины пропуска.

## Профили

Профиль — первый уровень отбора правил. После него применяются фильтры по домену, важности, статусу и идентификатору.

- `default` — реализованные правила, считающиеся консервативными для обычной работы. Исключает правила со статусами `planned`/`research`, чисто стилистические и расширенные демонстрационные правила и эвристики, если они не запрошены явно.
- `strict` — все реализованные правила, включая стиль, расширенные demo-проверки, типографику и эвристики.
- `typography-only` — только реализованные правила домена `typography`.
- `grammar-research` — только исследовательские грамматические правила. Такие правила могут описывать будущую работу и не выдавать диагностики до появления детектора.

```bash
cargo run -- check examples/bad.txt --rules rules --profile default
cargo run -- check examples/bad.txt --rules rules --profile strict
cargo run -- check examples/bad.txt --rules rules --profile typography-only
cargo run -- list-rules --rules rules --profile grammar-research
```

## Фильтрация правил

Фильтры удобны для редакторов, политик CI и точечных регрессионных тестов.

```bash
cargo run -- check examples/bad.txt --rules rules --domain punctuation
cargo run -- check examples/bad.txt --rules rules --severity error
cargo run -- check examples/bad.txt --rules rules --rule-id ru.punctuation.no_space_before_mark
cargo run -- check examples/bad.txt --rules rules --exclude-rule ru.typography.hyphen_instead_of_dash
cargo run -- list-rules --rules rules --status default-safe
cargo run -- list-rules --rules rules --all --status research
```

Значения можно повторять или перечислять через запятую:

```bash
cargo run -- check examples/bad.txt --rules rules \
  --profile strict \
  --domain punctuation,orthography \
  --severity error,warning
```

Фильтры статуса переопределяют ограничение профиля:

- `default-safe`
- `implemented`
- `planned`
- `research`

Точный `rule-id` является явным включением. Точное исключение всегда имеет приоритет.

## Реестр правил

`list-rules` выводит поля, разделённые табуляцией:

```text
rule_id domain severity status detector_kind required_capabilities profile_visibility title
```

```bash
cargo run -- list-rules --rules rules --all
cargo run -- list-rules --rules rules --profile strict --domain typography
```

Если правило не объявляет capabilities, в `required_capabilities` выводится `-`. `profile_visibility` принимает значения `default-safe`, `strict` или `non-executable`.

## Подавления

Подавления выключены, пока вызывающая сторона не разрешит их явно. Это не даёт случайному тексту менять набор диагностик.

Подавление правила для всего файла из командной строки:

```bash
cargo run -- check input.txt --rules rules \
  --suppress-rule ru.punctuation.no_space_before_mark
```

Подавление всех диагностик на один запуск:

```bash
cargo run -- check input.txt --rules rules --suppress-rule all
```

Встроенные подавления требуют `--allow-inline-suppressions`:

```text
Привет , мир. # orthos-disable-line ru.punctuation.no_space_before_mark
Я знаю что он придёт. # orthos-disable-line
# orthos-disable-next-line ru.typography.multiple_spaces
Слишком  много пробелов.
# orthos-disable-file ru.style.pleonasm_phrase_seed
```

Поддерживаемые директивы:

- `orthos-disable-line [rule-id[,rule-id...]]`
- `orthos-disable-next-line [rule-id[,rule-id...]]`
- `orthos-disable-file [rule-id[,rule-id...]]`

Без идентификаторов директива подавляет все правила в своей области. Такой режим лучше использовать редко: правило-специфичные подавления проще проверять в редакторах и CI.

## Стратегия выполнения

По умолчанию правила выполняются последовательно:

```bash
cargo run -- check examples/bad.txt --rules rules --execution-strategy serial
```

Детерминированный параллельный режим включается явно, использует scoped threads стандартной библиотеки и сохраняет итоговый порядок диагностик:

```bash
cargo run -- check examples/bad.txt --rules rules \
  --profile strict \
  --execution-strategy deterministic-parallel
```

На маленьких файлах параллельный режим может быть медленнее. Это стабильная архитектурная точка расширения, а не гарантированное ускорение.

## Компиляция морфологического кэша

Для небольших TSV или миграции бинарного кэша:

```bash
cargo run --release -- compile-lexicon \
  --input morph.tsv \
  --output data/lexicon/opencorpora.bincache
```

Для большого TSV, отсортированного по исходному столбцу `form`, добавьте `--sorted-tsv`. Компилятор делает два последовательных прохода и атомарно пишет RLM2, не загружая весь TSV или словарь в память. Сборщик релиза OpenCorpora сам выполняет преобразование и сортировку:

```bash
python scripts/release/build_opencorpora_cache.py \
  --input dict.opcorpora.xml.zip \
  --work-dir /tmp/orthos-opencorpora-build \
  --output-cache /tmp/opencorpora.bincache \
  --orthos-bin target/release/orthos
```

## Публикация релиза OpenCorpora cache

После отправки коммита и аннотированной метки `morph-cache-v2` опубликуйте каталог, созданный `package_morph_cache.py`:

```bash
scripts/release/publish_morph_cache.sh /path/to/morph-cache-v2/assets
```

Скрипт публикации требует авторизованный GitHub CLI, проверяет удалённую метку, `SHA256SUMS` и все zstd-потоки, затем создаёт или обновляет релиз и загружает три нативных компонента кэша, манифест и контрольные суммы. Для ответвления репозитория задайте `GH_REPO=OWNER/REPO`.

## Precision-аудит на чистой OpenCorpora

Преобразование официального размеченного экспорта OpenCorpora в нормализованный чистый JSONL без загрузки всего XML-дерева в память:

```bash
python scripts/import/opencorpora_annotated.py \
  --input annot.opcorpora.xml.bz2 \
  --output data/eval/opencorpora-clean.jsonl
```

Импортёр принимает обычный XML, bzip2 и zip, удаляет повторяющиеся поверхности предложений и сохраняет исходный id. В каждой записи `input` совпадает с `correction`, поэтому любая диагностика является кандидатом на ложное срабатывание и должна быть проверена вручную:

```bash
cargo build --release
python scripts/eval/benchmark_jsonl.py \
  --input data/eval/opencorpora-clean.jsonl \
  --rules rules \
  --profile strict \
  --morph-lexicon data/lexicon/opencorpora.bincache \
  --checker-bin target/release/orthos \
  --mode isolated-batch \
  --batch-size 5000 \
  --audit-expectations data/eval/opencorpora_grammar_audit.tsv \
  --output data/eval/opencorpora-clean-report.json
```

По умолчанию checker добавляет к указанному кэшу OpenCorpora небольшое морфологическое дополнение проекта. Для изолированного аудита внешнего словаря передайте явный opt-out:

```bash
python scripts/eval/benchmark_jsonl.py \
  --input data/eval/opencorpora-clean.jsonl \
  --rules rules \
  --profile strict \
  --morph-lexicon data/lexicon/opencorpora.bincache \
  --checker-bin target/release/orthos \
  --checker-arg=--no-curated-morph-supplement \
  --mode batch \
  --batch-size 500
```

Тот же флаг принимают `check`, `fix`, `debug` и `test-examples`; он требует `--morph-lexicon`.

Для быстрых итераций используйте `--limit`. Режим batch подходит для ранжирования правил и обрабатывает ограниченные блоки (`--batch-size`, по умолчанию 500), чтобы не создавать морфологический рабочий набор размером с корпус. Когда `input` совпадает с target, результат исходной проверки переиспользуется вместо второго запуска проверяющего модуля. Финальным барьером точности на уровне отдельных предложений служит режим `per-record`: он не позволяет документным правилам видеть соседние предложения корпуса.

## Перекрёстный аудит примеров правил

Запустите каждое выбранное правило на каждом корректном встроенном примере, чтобы найти взаимодействия, невидимые в изолированных тестах:

```bash
cargo run -- test-examples \
  --rules rules \
  --profile strict \
  --morph-lexicon data/lexicon/opencorpora.bincache \
  --cross-rule-valid
```

Некорректные примеры проверяются своим правилом. Корректные — всем выбранным набором. Правила заглавной буквы и конечной пунктуации пропускаются только для примеров, явно помеченных как фрагменты, а не полные предложения; остальные перекрёстные диагностики считаются ошибкой. Для быстрого морфологического контрольного прогона используйте `--domain grammar`, для полного корпуса strict не указывайте домен.

## Безопасное применение исправлений

`fix` запускает тот же детерминированный проверяющий модуль и применяет только точные замены, пережившие консолидацию диагностик:

```bash
# Вывести исправленный текст, не меняя исходный файл.
cargo run -- fix input.txt --rules rules --profile strict

# Явный выходной файл.
cargo run -- fix input.txt --rules rules --profile strict --output corrected.txt

# Атомарная замена исходного файла с сохранением прав.
cargo run -- fix input.txt --rules rules --profile strict --in-place
```

Команда намеренно однопроходная. Замена допустима только при применимом доказательстве `strong`/`certain` без блокеров либо при метаданных правила `confidence: high` и `false_positive_risk: low`. Проверяются все байтовые диапазоны UTF-8, одинаковые повторные правки объединяются, а при пересечении замен отклоняется весь связный компонент. Диагностики без точного `replacement` или ниже порога автоматического исправления остаются неприменёнными. Сводка применённых и пропущенных правок выводится в stderr, поэтому stdout остаётся исправленным текстом. `--in-place` требует путь к файлу и не работает со stdin.

Этот контракт ставит точность выше количества правок: диагностика может быть полезной, но недостаточно надёжной для автоматического применения.

## Стабильный JSON-контракт

`--format json` для `check` пишет в stdout стабильный массив объектов диагностики. Времена, если включены, идут в stderr, поэтому JSON-потребителям не нужен второй формат.

Каждый issue содержит:

- `rule_id` — стабильный идентификатор правила;
- `severity` — `info`, `warning` или `error`;
- `message` — сообщение детектора для пользователя;
- `span.start` и `span.end` — полуинтервал байтовых смещений UTF-8;
- `start.line`, `start.column`, `end.line`, `end.column` — строки и столбцы Unicode scalar с нумерацией от 1, подходящие для редакторов;
- `replacement` — точная замена, если детектор может её доказать;
- `suggestion` — более общее предложение уровня правила;
- `explanation` — объяснение уровня правила;
- `source_refs` — стабильные ссылки на источники из корпуса;
- `excerpt` — читаемый фрагмент окружения.

Сортировка детерминирована: начало байтового диапазона, конец, id правила.

## Режим timings/performance

```bash
cargo run -- check examples/bad.txt --rules rules --profile strict --timings
cargo run -- check examples/bad.txt --rules rules --format json --timings > issues.json
```

В stderr выводятся микросекунды и количество issues для каждого правила, отсортированные по id. Это полезно для быстрой проверки регрессий, но не является статистически строгим замером производительности.

## Пакетная обработка через GNU Parallel

```bash
sudo pacman -S --needed rust cargo jq parallel
```

Отдельный JSON для каждого текстового файла:

```bash
find corpus -type f -name '*.txt' -print0 \
  | parallel -0 'cargo run --quiet -- check {} --rules rules --format json > {.}.rulang.json'
```

Строгая пакетная проверка в стиле CI:

```bash
find corpus -type f -name '*.txt' -print0 \
  | parallel -0 'cargo run --quiet -- check {} --rules rules --profile strict --format json > {.}.rulang.json'
```

Сбор только диагностик уровня `error`:

```bash
find corpus -type f -name '*.txt' -print0 \
  | parallel -0 'cargo run --quiet -- check {} --rules rules --severity error --format json > {.}.errors.json'
```

Для каждого файла запускается отдельный процесс. Для очень больших корпусов будущая batch-команда сможет переиспользовать загруженный корпус правил, реестр детекторов и возможностей, морфологический словарь и скомпилированное состояние между файлами.

## Архитектура движка

Контекст анализа, реестр детекторов, контракты возможностей, планы выполнения, подавления, JSON-контракты, производительность и будущая интеграция редактора и LSP описаны в `docs/engine-architecture.md`.
