# Использование CLI и интеграция

**Русский** | [English](CLI_USAGE.md)
Поведение командной строки `orthos` достаточно детерминировано для редакторов, CI и пакетной обработки. Идентификаторы правил стабильны; диагностики в JSON сортируются по байтовому диапазону, затем по идентификатору правила.


## Основные команды
```bash
orthos doctor
orthos check report.txt
orthos check report.txt --format json
orthos validate
orthos test-examples
```

Чтобы читать из STDIN, не указывайте путь: `cat report.txt | orthos check --format json`. В source checkout эквивалентная development-форма — `cargo run -- <command>`.

Стандартные правила встроены в бинарник; checkout-сборка при этом предпочитает свой `rules/`, чтобы локальные изменения оставались видимыми. Поэтому отдельно скопированный или `cargo install`-бинарник работает без resource-каталога и не подхватывает чужой `rules/` из cwd. Production-морфология ищется через `ORTHOS_MORPH_CACHE`, затем `ORTHOS_HOME`, checkout-cache и `$XDG_DATA_HOME/orthos/lexicon` (либо `~/.local/share/orthos/lexicon`). `orthos morph-install` устанавливает кэш именно туда. Явные `--morph-lexicon` и явный `--rules` имеют приоритет. Постоянные project/CI настройки профиля, severity threshold, расширений и исключений описаны в [`.orthos.yaml`](PROJECT_CONFIG.ru.md). `orthos doctor` одним human/JSON отчётом показывает найденный config, rule backend/counts, morphology source, production readiness и состояние native-индексов.

## Рекурсивная проверка нескольких файлов

`check-tree` загружает правила и морфологию один раз, затем проверяет выбранные файлы в детерминированном порядке путей. Для каталогов по умолчанию выбираются `md,txt`; поддерживаются составные suffixes вроде `ru.md`, а явно указанный файл проверяется независимо от расширения.

```bash
cargo run -- check-tree docs README.ru.md --extension ru.md --profile strict --fail-on warning
cargo run -- check-tree docs --extension md,txt --profile strict --format jsonl > issues.jsonl
cargo run -- fix-tree docs --extension ru.md --profile strict --fail-on-changes
cargo run -- fix-tree docs --extension ru.md --profile strict --in-place
cargo run -- check-tree --staged --allow-empty --fail-on warning
cargo run -- check-tree --changed-from origin/main --allow-empty --fail-on warning
```

Рекурсивный обход не следует directory symlinks и пропускает `.git`, `target`, `node_modules`, `.venv`, `vendor`, `.pytest_cache`, `.mypy_cache`, `.ruff_cache`, `.tox`, `.nox`, `dist`, `build`, `_build`; `--exclude-dir` добавляет свои имена. Если не выбран ни один файл, команда по умолчанию завершается ошибкой, чтобы опечатка не дала зелёный CI; для намеренно пустого shard есть `--allow-empty`. `check-tree` поддерживает JSONL `{path, path_uri, issues}` и единый SARIF 2.1.0 (`--format sarif`) с metadata правил, locations и replacement candidates. `fix-tree` по умолчанию только показывает verified closure (`changed`, `written`, `applied_fixes`, `stages`, `skipped`), а `--in-place` пишет только изменяемые файлы. Каждый файл заменяется атомарно с сохранением permissions, и все документы полностью планируются до первой записи; весь набор файлов при этом не объявляется одной filesystem-транзакцией, если редкий I/O failure возникнет уже во время последовательных write/rename.
`check-tree` пишет короткий summary по файлам/issues/severity в STDERR; JSONL/SARIF в STDOUT остаётся чистым. `--quiet` убирает и обычный STDERR summary.

## Протокол независимых строк

Для CI и pre-commit можно оставить обычный вывод diagnostics, но запросить ненулевой exit code по порогу severity:

```bash
# Любой warning или error => exit 2.
cargo run -- check README.ru.md --rules rules --profile strict --fail-on warning

# Только error => exit 2; warnings не ломают job.
cargo run -- check README.ru.md --rules rules --profile strict --format json --fail-on error
```

Без `--fail-on` обратная совместимость сохраняется: найденные diagnostics сами по себе не меняют код возврата. При достижении порога Orthos сначала полностью пишет human/JSON-вывод, затем завершает процесс с кодом `2`; ошибки CLI, чтения корпуса или словаря остаются отдельными ошибками выполнения.

`check-lines` один раз загружает правила и морфологию, затем проверяет каждую физическую строку входа как отдельный документ. На каждую входную строку выводится один компактный JSON-массив диагностик:
Для multiline/interactive clients используйте protocol-v1 `check-jsonl`; см. [JSONL streaming protocol](STREAM_PROTOCOL.ru.md).
Формальную machine schema для issues, check/check-lines/check-tree/fix-tree rows и protocol-v1 request/response выдаёт `orthos protocol-schema`.
Все machine-oriented check entry points (`check`, `check-tree`, `check-lines`, `check-jsonl`) принимают `--require-production`, `--require-indexes` и `--require-release TAG`; при нарушении guarantee startup падает до machine output. У `check-tree` намеренно пустой `--allow-empty` selection не требует morphology, потому что документы не анализируются.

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
- `chat` — переписка и незаконченные фразы. Ловит частые орфографические ошибки и часть ошибок согласования. Не требует заглавной буквы и точки, не исправляет оформление. Для проверки документов используйте обычный профиль.
- `strict` — все реализованные правила, включая стиль, расширенные demo-проверки, типографику и эвристики.
- `typography-only` — только реализованные правила домена `typography`.
- `grammar-research` — только исследовательские грамматические правила. Такие правила могут описывать будущую работу и не выдавать диагностики до появления детектора.

```bash
cargo run -- check examples/bad.txt --rules rules --profile default
printf 'я незнаю' | cargo run -- fix --profile chat  # я не знаю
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
cargo run -- list-rules --format json > orthos-rules.json
```

Human output остаётся TSV из восьми колонок; `--format json` возвращает тот же реестр по
contract `#/$defs/ruleListOutput` из `orthos protocol-schema`. В TSV отсутствующие
capabilities — `-`; `profile_visibility`: `default-safe`, `strict` или `non-executable`.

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

## Статус морфологии
`orthos morph-status` показывает, доступен ли production cache или явно указан тестовый словарь и соответствуют ли native-индексы конкретному кэшу. Для быстрого production-gate используйте `orthos morph-status --require-production --require-indexes`; подробности — в `docs/MORPHOLOGY_CACHE.md`.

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

## Evaluation и release workflows

Публикация OpenCorpora cache, precision-аудит на чистом корпусе и перекрёстный аудит примеров правил вынесены в [отдельное руководство](EVALUATION_WORKFLOWS.ru.md).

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

Команда намеренно ограничена по глубине и сохраняет доказательства. Замена допустима только при применимом доказательстве `strong`/`certain` без блокеров либо при метаданных правила `confidence: high` и `false_positive_risk: low`. Проверяются все байтовые диапазоны UTF-8, одинаковые повторные правки объединяются, а при пересечении замен отклоняется весь связный компонент.

Если одна доказанная правка открывает следующую доказанную диагностику, `fix` может выполнить короткое замыкание из свежих прогонов checker-а. Каждый этап хранит собственное координатное пространство исходного для него текста; span-ы более поздних этапов не объединяются и не пересчитываются как будто они относились к первоначальному документу. На каждом переходе должно уменьшаться число диагностик правил, разрешивших правки этого этапа, а конечный текст обязан снова удовлетворять строгим postcondition относительно исходного документа. Если цепочка не закрывается, `fix` откатывается к прежнему консервативному однопроходному результату. Диагностики без точного `replacement` или ниже порога автоматического исправления остаются неприменёнными. Сводка применённых и пропущенных правок выводится в stderr, поэтому stdout остаётся исправленным текстом. `--in-place` требует путь к обычному файлу и не работает со stdin. Символические ссылки намеренно отклоняются: атомарная замена пути иначе уничтожила бы сам symlink. Укажите реальный файл явно. Если доказанных изменений нет, файл вообще не заменяется, поэтому inode/mtime остаются прежними.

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

## Shell completions

`orthos completions bash` генерирует completions из фактической CLI-схемы;
также поддерживаются `zsh`, `fish`, `powershell` и `elvish`. Команда не загружает
project config, rule resources или morphology.

## Встроенная пакетная обработка

Предпочитайте один процесс `check-tree`: он один раз загружает правила и
морфологию, параллельно проверяет документы (auto CPU, максимум 8) и сохраняет
детерминированный порядок.

```bash
orthos check-tree corpus --extension md,txt --profile strict --fail-on warning
orthos check-tree --changed-from origin/main --allow-empty --fail-on warning
orthos check-tree --staged --allow-empty --fail-on warning
```

`--jobs 1` включает serial execution, `--jobs N` задаёт лимит. `--files-from`
нужен, когда внешняя система уже выбирает пути; `check-lines` — когда она
передаёт содержимое документов по одному на физическую строку.

## Архитектура движка

Контекст анализа, реестр детекторов, контракты возможностей, планы выполнения, подавления, JSON-контракты, производительность и будущая интеграция редактора и LSP описаны в `docs/engine-architecture.md`.
