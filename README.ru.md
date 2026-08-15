# orthos

**Русский** | [English](README.md)

Движок проверки русского текста на Rust, построенный прежде всего на правилах.

Это не игрушка из регулярных выражений. Проект уже формирует прозрачный лингвистический слой для русского языка: токенизацию, морфологию, согласование, управление, количественные конструкции, безопасные зоны пунктуации, подавления, отладочные снимки, импортёры наборов данных и регрессионные фикстуры.

## Что уже умеет находить

Чтобы увидеть все реализованные возможности исследовательского уровня, запустите профиль `strict`:

```bash
cargo run -- check examples/bad.txt --rules rules --profile strict
```

Примеры уже работающих проверок:

```text
Согласно важному приказа, встреча перенесена.
→ конфликт управления предлога и именной группы

Два новых дом стояли рядом.
→ конфликт согласования числительного с короткой именной группой

Сто двадцать два новых дом стояли рядом.
→ типизированный компонент составного числительного выбирает управляющую часть

Красивый машина стояла рядом.
→ доказанный соседний конфликт определения и вершины с проверенным исправлением

Девочка пришёл.
→ несогласованность подлежащего и сказуемого

Он говорит о задачу.
→ валентностная рамка глагола: предложное дополнение требует заданного падежа

Он помогает проектом.
→ валентностная рамка глагола: прямое дополнение требует другого падежа

Он хочет разсказать и потом расбить лёд.
→ ассимиляция конечной з/с в приставке на основе модели словообразования

Из за дождя кое кто опоздал. Я то понял. Ну ка проверь.
→ дефисное написание составных предлогов, кое-, -то и -ка на основе модели

Он ушёл потому что устал. Конечно это риск.
→ пунктуация с безопасными зонами для границ частей предложения и вводных оборотов

Мaма сказала: я незнаю, но надо учится.
→ смешение алфавитов, частотное слитное написание не и эвристика -тся/-ться

Пол лимона осталось.
→ консервативная проверка дефиса после пол- перед л, гласной и именем собственным
```

Движок также хранит отрицательные фикстуры для контроля ложных срабатываний. Например, исправленные варианты из LORuGEC, RLC и RuSpellGold используются как регрессионные примеры, чтобы модельные грамматические правила не срабатывали на нормальных предложениях вроде `В один из летних вечеров...`, `От него целый год...` и `к потере слуха и зрения`.

## Принципы проекта

Долгосрочная цель — серьёзный проверяющий модуль для русской грамматики и орфографии с минимумом ML и максимумом явной лингвистической структуры. Регулярные выражения допустимы только для поверхностных явлений. Грамматические правила должны опираться на переиспользуемые модели:

- типизированную морфологию и унификацию признаков;
- рамки управления предлогов и глаголов;
- модели именных и количественных групп;
- границы частей предложения и синтаксические безопасные зоны;
- отладочные снимки с машиночитаемыми доказательствами;
- регрессионные тесты на основе наборов данных.

## Установка в Arch Linux

```bash
sudo pacman -S --needed rust cargo jq parallel python-pytest
```

## Запуск

```bash
cargo run -- check examples/bad.txt --rules rules
cargo run -- check examples/bad.txt --rules rules --profile strict
cargo run -- check examples/bad.txt --rules rules --format json | jq
```

Использование собственного морфологического TSV:

```bash
cargo run -- check input.txt --rules rules --morph-lexicon data/lexicon/demo_morph.tsv
```

Применение только проверенных непересекающихся замен:

```bash
# Исправленный текст выводится в STDOUT; input.txt не изменяется.
cargo run -- fix input.txt --rules rules --profile strict

# Записать результат в другой файл или атомарно заменить исходный.
cargo run -- fix input.txt --rules rules --profile strict --output corrected.txt
cargo run -- fix input.txt --rules rules --profile strict --in-place
```

Команда `fix` намеренно консервативна: она применяет только диагностики с точным `replacement`, прошедшие политику автоматических исправлений. Для исправления нужно либо применимое машинное доказательство уровня strong/certain без блокирующих условий, либо правило, явно помеченное как высоконадёжное и имеющее низкий риск ложных срабатываний. Команда проверяет границы UTF-8, отклоняет все правки в пересекающемся компоненте и выполняет один проход проверяющего модуля. Если модель не может доказать исправление, команда его не выдумывает.

Просмотр отладочного слоя:

```bash
cargo run -- debug input.txt --rules rules --profile strict | jq
```

Проверка корпуса правил:

```bash
cargo run -- validate --rules rules
```

Запуск встроенных примеров правил как исполняемых спецификаций:

```bash
cargo run -- test-examples --rules rules
```

Пакетная проверка через GNU Parallel:

```bash
find texts -type f -name '*.txt' -print0 | \
  parallel -0 'cargo run --quiet -- check {} --rules rules --format json > {.}.lint.json'
```

## Профили и фильтрация

По умолчанию запускаются только консервативные реализованные правила. Профиль `strict` включает все реализованные правила, в том числе стилистические, эвристические и расширенные демонстрационные или модельные проверки.

```bash
cargo run -- check examples/bad.txt --rules rules --profile default
cargo run -- check examples/bad.txt --rules rules --profile strict
cargo run -- check examples/bad.txt --rules rules --profile typography-only
cargo run -- list-rules --rules rules --all --status research
```

Точечные фильтры:

```bash
cargo run -- check examples/bad.txt --rules rules --domain punctuation --severity error
cargo run -- check examples/bad.txt --rules rules --rule-id ru.punctuation.no_space_before_mark
cargo run -- check examples/bad.txt --rules rules --exclude-rule ru.typography.hyphen_instead_of_dash
```

Подавления по умолчанию выключены. Встроенные директивы нужно разрешать явно:

```bash
cargo run -- check input.txt --rules rules --allow-inline-suppressions
cargo run -- check input.txt --rules rules --suppress-rule ru.punctuation.no_space_before_mark
```

JSON-контракт, синтаксис подавлений, режим измерения времени и пакетные примеры описаны в [`docs/CLI_USAGE.ru.md`](docs/CLI_USAGE.ru.md).

## Наборы данных для оценки

Локальные импортёры сейчас поддерживают:

- RLC annotated / RLC-GEC;
- LORuGEC;
- RuSpellGold.

Полные исходные корпуса по умолчанию не включаются в репозиторий. Используйте локальные архивы со своей машины:

```bash
python scripts/eval/run_benchmark.py \
  --dataset lorugec \
  --archive "$HOME/Downloads/LORuGEC-main.zip" \
  --checker-bin target/debug/orthos \
  --rules rules \
  --profile strict \
  --limit 100
```

Фикстура `testdata/fixtures/eval/gec_dataset_regressions.jsonl` хранит небольшой стабильный срез реальных ложноположительных примеров из наборов данных для обычной разработки.

## Полный морфологический кэш
В репозитории находится небольшой встроенный словарь `data/lexicon/demo_morph.tsv`, используемый тестами и примерами. Для рабочего режима предназначен релиз `morph-cache-v2`, построенный из OpenCorpora в нативном формате `RLM2/RLI3/RLL1`. Старый релиз `morph-cache-v1` (`RLM1/RLI2`) устарел.

```bash
mkdir -p data/lexicon
curl -L -o /tmp/opencorpora.rlm2.bincache.zst \
  https://github.com/xa9e/orthos/releases/download/morph-cache-v2/opencorpora.rlm2.bincache.zst
curl -L -o /tmp/opencorpora.rli3.idx.zst \
  https://github.com/xa9e/orthos/releases/download/morph-cache-v2/opencorpora.rli3.idx.zst
curl -L -o /tmp/opencorpora.rll1.lidx.zst \
  https://github.com/xa9e/orthos/releases/download/morph-cache-v2/opencorpora.rll1.lidx.zst

zstd -d /tmp/opencorpora.rlm2.bincache.zst -o data/lexicon/opencorpora.bincache
zstd -d /tmp/opencorpora.rli3.idx.zst -o data/lexicon/opencorpora.bincache.idx
zstd -d /tmp/opencorpora.rll1.lidx.zst -o data/lexicon/opencorpora.bincache.lidx
```

Скачайте из того же релиза `SHA256SUMS` и manifest, чтобы проверить целостность файлов и сигнатуры форматов. После установки `orthos` автоматически использует `data/lexicon/opencorpora.bincache`, если параметр `--morph-lexicon` не задан. Готовые вспомогательные индексы исключают дорогое индексирование при первом запуске и позволяют выборочно загружать словоформы и парадигмы лемм для проверенных исправлений.

Релиз строится непосредственно из `dict.opcorpora.xml(.zip/.bz2)`. Импортёр обрабатывает связи лексем как упорядоченные одноразовые перемещения до назначения идентификаторов лемм и парадигм. Благодаря этому личные формы глаголов, инфинитивы, причастия и деепричастия используют каноническую исходную лексему, но общая сравнительная форма не переподчиняется повторно. Manifest релиза содержит ревизию исходного словаря и SHA-256.

Воспроизводимая сборка из исходного словаря использует ограниченный объём памяти:

```bash
cargo build --release
python scripts/release/build_opencorpora_cache.py \
  --input /path/to/dict.opcorpora.xml.zip \
  --work-dir /tmp/orthos-opencorpora-build \
  --output-cache /tmp/opencorpora.bincache \
  --orthos-bin target/release/orthos
```

Сборщик дважды потоково читает XML, выполняет внешнюю сортировку нейтрального TSV и вызывает `compile-lexicon --sorted-tsv`; все пять миллионов записей не удерживаются в памяти одновременно. Рядом с кэшем создаётся файл происхождения `.build.json`.

Локальный кэш `RLM1` можно детерминированно обновить для совместимости или тестирования без исходного TSV. Однако в таком кэше отсутствует нормализация связанных лексем, поэтому релиз v2 из него не строится:

```bash
cargo run --release -- compile-lexicon \
  --input old-opencorpora.bincache \
  --output data/lexicon/opencorpora.bincache
```

Один запуск проверки на новом кэше создаст отсутствующие вспомогательные индексные файлы `RLI3`/`RLL1`; вместо этого можно установить все три готовых файла v2. Кэш получен из морфологического словаря OpenCorpora. Данные OpenCorpora распространяются по CC BY-SA 3.0, код проекта — по AGPL-3.0-or-later.

Подробнее об интеграции словарей: [`docs/morph-dictionaries.ru.md`](docs/morph-dictionaries.ru.md).

Проверка production morphology: `orthos morph-status --require-production`.
## Технический / IT-heavy текст
В Orthos есть safe-zone для `Node.js`, URL, email, кода, идентификаторов, IT-аббревиатур и английских вставок; русская морфология знает `хеш`/`хэш`, `коммит`, `токен`, `эндпоинт` и другие термины, а правило сложных слов исправляет `3D модель` → `3D-модель` и `API шлюз` → `API-шлюз`. Подробнее: [`docs/TECHNICAL_TEXT.ru.md`](docs/TECHNICAL_TEXT.ru.md).

## Тестирование

```bash
cargo fmt --check
cargo check
cargo test
cargo run -- validate --rules rules
cargo run -- test-examples --rules rules
python3 scripts/dev/project_health.py
python3 -m pytest -q tests/test_importers.py tests/dev_tools/test_project_health.py
git diff --check
```

## Реализованные семейства проверок

- пробелы, пробелы около знаков препинания, конечная пунктуация и строчная буква в начале предложения;
- повторяющиеся слова и знаки препинания;
- смешение кириллицы и латиницы с техническими safe-zone, словарными исправлениями омоглифов и дефисными IT-композитами;
- частотные орфографические ошибки и словари смешиваемых токенов;
- дефисное написание клитик и составных предлогов;
- раздельное написание `не + глагол/деепричастие/причастие`;
- контекстная эвристика `-тся/-ться`;
- консервативная проверка дефиса с `пол-`;
- ассимиляция конечной `з/с` и переход `и → ы` после русских приставок на согласную на основе модели словообразования;
- пропущенная запятая перед частотными подчинительными маркерами с подавлением в безопасных зонах;
- запятая после вводного оборота в начале предложения;
- позиции запятых в рядах однородных определений;
- согласование прилагательного с существительным и определения с вершиной именной группы;
- согласование подлежащего и сказуемого;
- падежное управление предлогов;
- управление предлога и именной группы;
- количественное согласование числительного с существительным и именной группой;
- согласование составных числительных и их типизированных компонентов;
- управление глаголов на основе начальных данных валентности;
- стилистические, плеонастические и управленческие phrase-map/seed-правила;
- генерация отладочных доказательств для модельных диагностик.

## Заметки для разработчиков

Сначала прочитайте `IDEA.md`. Направление проекта — rule-first и debug-first: каждое серьёзное грамматическое правило должно становиться небольшой проверяемой лингвистической моделью, а не одноразовым детектором.

Полезная документация:

- [`docs/CLI_USAGE.ru.md`](docs/CLI_USAGE.ru.md)
- [`docs/morph-dictionaries.ru.md`](docs/morph-dictionaries.ru.md)
- `docs/DATASETS.md`
- `docs/ARCHITECTURE.md`
- `docs/language-model/`
- `docs/debug-layer.md`

## Лицензия

Проект распространяется по GNU Affero General Public License версии 3 или любой более поздней версии (AGPL-3.0-or-later). Полный текст находится в `LICENSE`. Внешние наборы данных сохраняют собственные лицензии и не включаются в этот репозиторий; подробности — в `docs/DATASETS.md`.

## Работа через Git bundle

Создание переносимого bundle репозитория:
```bash
git bundle create orthos.bundle --all
git bundle verify orthos.bundle
```

Восстановление:
```bash
git clone orthos.bundle orthos
cd orthos
```

Архив только с исходным кодом, без истории Git:

```bash
git archive --format=tar HEAD | xz -T0 > orthos-source.tar.xz
```
