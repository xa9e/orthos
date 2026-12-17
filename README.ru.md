# Orthos

[![CI](https://github.com/xa9e/orthos/actions/workflows/ci.yml/badge.svg)](https://github.com/xa9e/orthos/actions/workflows/ci.yml)

**Русский** | [English](README.md)

Orthos — быстрый rule-first корректор русского текста на Rust. Он проверяет орфографию, пунктуацию, морфологию, согласование, управление, типографику и технический текст, при этом каждое срабатывание остаётся детерминированным и проверяемым.

CLI уже пригоден для практической работы: можно проверить один файл или целое дерево документации, подать текст через STDIN, получить JSON для автоматизации или применить только те исправления, безопасность которых Orthos смог доказать.


## Проверка текста при наборе

[Подключение Orthos на Android и Linux](integrations/README.md): системный корректор Android и локальная LSP-диагностика в редакторе на Linux.

## Быстрый старт

Нужны Rust 1.91+, Cargo, Git и Bash. Для установки словаря не нужны отдельные утилиты `curl`, `zstd` или `sha256sum`. В некоторых примерах для просмотра JSON используется `jq`.

```bash
git clone https://github.com/xa9e/orthos.git
cd orthos
```

**Выберите один вариант сборки:**

- `./scripts/setup/quickstart.sh` устанавливает полный словарь OpenCorpora (около 90 МиБ для скачивания и 1 ГиБ на диске). Он нужен для настроек CI, которые создаёт `orthos init`.
- `./scripts/setup/quickstart.sh --demo` использует небольшой словарь из репозитория. Скачивать полную морфологию не нужно, но часть грамматических ошибок проверка пропустит.

Оба варианта собирают бинарник в `target/release` этого репозитория (даже если задан другой `CARGO_TARGET_DIR`) и проверяют `examples/bad.txt` в профиле `strict`. Ошибки в этом файле намеренные. После сборки попробуйте проверить и исправить одну строку без записи в файл:

```bash
export PATH="$(pwd)/target/release:$PATH"
printf 'Привет , мир !\n' | orthos check --no-config
printf 'Привет , мир !\n' | orthos fix --no-config --quiet
# Привет, мир!
```

Первая команда Orthos укажет на лишние пробелы перед знаками препинания. Вторая выведет исправленный текст. Если полный словарь ещё не установлен, предупреждение о переходе на демонстрационный словарь ожидаемо.

Чтобы запускать `orthos` в новых сеансах, добавьте `--link` к выбранной команде сборки и убедитесь, что `~/.local/bin` входит в `PATH`. Это ссылка на сборку: если переместить или удалить репозиторий, она перестанет работать.

Для отдельной установки откройте новую оболочку в корне репозитория. Убедитесь, что каталог с командами Cargo входит в `PATH`, и выполните:

```bash
cargo install --path . --locked
orthos morph-install
orthos morph-status --require-production --require-indexes --require-release morph-cache-v2
```

Для нестандартной раскладки есть `ORTHOS_MORPH_CACHE=/path/cache.bincache`, `ORTHOS_HOME=/path/to/orthos`, `--morph-lexicon` и `--rules`.

## Применение в реальных задачах

| Задача | Команда |
| --- | --- |
| Проверить setup/resources | `orthos doctor` |
| Получить machine-readable config schema | `orthos config-schema` |
| Получить machine JSON/JSONL schema | `orthos protocol-schema` |
| Получить machine interface metadata | `orthos machine-info` |
| Проверить файл | `orthos check report.txt` |
| Проверить отслеживаемые документы в CI | `orthos check-tree --tracked --fail-on warning` |
| Проверить staged docs | `orthos check-tree --staged --allow-empty` |
| Получить JSON | `orthos check report.txt --format json` |
| Long-lived JSONL tooling | `orthos check-jsonl --profile strict` |
| Объяснить finding | `orthos explain ru.punctuation.no_space_before_mark` |
| Посмотреть безопасные исправления | `orthos fix report.txt` |
| Structured fix plan | `orthos fix report.txt --format json --quiet` |
| Применить безопасные исправления | `orthos fix report.txt --in-place` |

`orthos init` создаёт [`.orthos.yaml`](docs/PROJECT_CONFIG.ru.md) в Git root; generated `tree.paths: [.]` делает project gate просто `orthos check-tree`.

### Один документ

```bash
orthos check README.md
orthos check report.txt --profile strict
```

`default` — консервативный профиль. `strict` включает всю реализованную поверхность, в том числе больше эвристических, стилевых и модельных проверок. Для автоматической CI-проверки с минимумом шума обычно лучше начинать с `default`, а для интерактивной вычитки использовать `strict`.

### Репозиторий документации

`check-tree` рекурсивно проверяет `.md` и `.txt`, пропускает обычные каталоги зависимостей/сборки и symlinks и параллельно проверяет документы (auto CPU, максимум 8) без изменения порядка результата.

```bash
orthos check-tree docs README.md
orthos check-tree docs --profile strict
orthos check-tree docs --extension md,txt,rst --fail-on warning
orthos check-tree --staged --allow-empty --fail-on warning
orthos check-tree --changed-from origin/main --allow-empty --fail-on warning
```

Без `--fail-on` или `fail_on` в конфигурации найденные ошибки сами по себе не меняют код выхода. Для CI укажите порог явно: `--fail-on warning` возвращает код `2` при предупреждениях и ошибках.

```bash
orthos check-tree docs README.md --fail-on warning
```

### Текст из конвейера

Если путь к входному файлу не указан, `check` читает STDIN:

```bash
printf 'Согласно важному приказа, встреча перенесена.\n' | \
  orthos check --profile strict
```

Для сервисов и пакетной обработки, где один независимый документ уже лежит на каждой строке, `check-lines` выдаёт один JSON-массив диагностик на строку:

```bash
orthos check-lines documents.txt --profile strict --require-production --require-indexes --fail-on warning > diagnostics.jsonl
```


Для editor/workers/services, которые держат Orthos запущенным и передают многострочные документы, есть versioned request/response protocol:

```bash
printf '%s\n' '{"version":1,"id":"doc-42","text":"Первая строка.\nЯ незнаю."}' | \
  orthos check-jsonl --profile strict --require-production --require-indexes
# {"version":1,"id":"doc-42","issues":[...]}

orthos protocol-schema > orthos-machine-v1.schema.json
```

`id` возвращается без изменений, каждый response сразу flush'ится, а request
errors приходят структурированным JSON и не убивают long-lived stream. Для
**Конечного** CI/batch stream добавьте `--fail-on warning`: gate вычисляется на
EOF после выдачи всех response rows. Подробнее:
[streaming protocol](docs/STREAM_PROTOCOL.ru.md).

### Машиночитаемый результат

```bash
set -o pipefail
orthos check report.txt --profile strict --require-production --require-indexes --format json | jq
orthos check-tree docs --profile strict --format jsonl > orthos.jsonl
orthos check-tree docs --profile strict --format sarif > orthos.sarif
```

JSON/JSONL содержит стабильный id правила, координаты, severity, сообщение и кандидат замены. SARIF 2.1.0 добавляет metadata правил, file regions и replacement candidates для систем code scanning/аннотаций. `orthos machine-info` — versioned discovery document для transports, schemas, stream ownership и exit codes; `orthos protocol-schema` содержит v1 JSON Schema для check/fix/tree/status/plan/rule-catalog и streaming responses. Machine payload идёт в STDOUT, operational messages — в STDERR. Exit `0` означает успех, `1` — setup/runtime/protocol failure, `2` — достигнут настроенный threshold findings/changes после выдачи machine payload.

Реестр правил тоже можно получить машинно:

```bash
orthos list-rules --format json > orthos-rules.json
```

### Безопасные автоматические исправления

`fix` не переписывает вслепую каждую найденную проблему. Применяются только точные непересекающиеся замены, прошедшие политику автоисправлений и повторную проверку безопасности уже исправленного текста.

```bash
# Исправленный текст в STDOUT; исходный файл не меняется.
orthos fix report.txt --profile strict

# Structured in-memory result с verified stages и SHA-256.
orthos fix report.txt --profile strict --format json --quiet

# Записать в новый файл.
orthos fix report.txt --profile strict --output report.fixed.txt

# Атомарно заменить исходный файл.
orthos fix report.txt --profile strict --in-place
```

Для дерева файлов сначала можно посмотреть предварительный результат, затем явно разрешить запись:

```bash
orthos fix-tree docs --profile strict
orthos fix-tree docs --profile strict --in-place
```

Перед заменой файла `--in-place` сверяет его содержимое с проверенным текстом. Если обнаружены изменения, команда останавливается с кодом `1`. Проверьте актуальный текст и повторите команду. `fix-tree` также проверяет все файлы, которые собирается изменить, до первой записи. Это не блокировка и не общая транзакция: если кто-то сохранит файл во время записи, часть файлов уже может быть исправлена.

## Полная морфология OpenCorpora

Полный словарь публикуется отдельно от Git-репозитория (около 90 MiB в сжатом виде и около 1 GiB после установки):

```bash
orthos morph-install                         # отдельная/per-user установка
orthos morph-install --dest data/lexicon     # checkout/нестандартный каталог
orthos morph-status --require-production --require-indexes --require-release morph-cache-v2
```

Нативный установщик сам выполняет HTTPS-загрузку, SHA-256 и zstd-распаковку,
проверяет сигнатуры формата и связь индексов с кэшем, повторно использует
валидные downloads и активирует только полный комплект. Shell-установщик в
checkout остаётся для release/debug workflows. Другой каталог, зеркало и
пересборка из исходного XML OpenCorpora описаны в
[docs/MORPHOLOGY_CACHE.md](docs/MORPHOLOGY_CACHE.md).

## Что Orthos уже умеет находить

Поверхностные правила дополняются моделями морфологии, именных групп, валентности, количественных конструкций, синтаксических границ и техтекста.

```text
Согласно важному приказа, встреча перенесена.
→ управление предлога и именной группы
Два новых дом стояли рядом.
→ согласование числительного и именной группы
Красивый машина стояла рядом.   /   Девочка пришёл.
→ согласование определения/вершины и подлежащего/сказуемого
Он говорит о задачу.
→ падеж в валентностной рамке глагола
Из за дождя кое кто опоздал. Я то понял. Ну ка проверь.
→ дефисы в составном предлоге и клитиках
Он ушёл потому что устал. Конечно это риск.
→ пунктуация при границе частей предложения и вводном обороте
Мaма сказала: я незнаю, но надо учится.
→ смешение алфавитов, частотное написание с не и -тся/-ться
Сабака вошла в подезд. Празник закончился позно.
→ собака, подъезд, праздник, поздно: частые орфографические ошибки
Акуратный ученик сматрел на завот.
→ аккуратный, смотрел, завод: удвоенные согласные, безударные гласные, парные согласные
3D модель и API шлюз описаны в README.md.
→ технические сложные слова, при этом README.md остаётся безопасной зоной
```

Новый precision-first слой частых ошибок покрывает проверяемые/словарные безударные гласные, чередующиеся корни, парные звонкие/глухие, непроизносимые и удвоенные согласные, Ъ/Ь, И/Ы/Й, приставки, ПРЕ-/ПРИ-, шипящие/Ц, суффиксы, -тся/-ться, словарные Н/НН и НЕ/НИ, слитное/раздельное написание, дефисы, разговорную/заимствованную лексику и безопасные фразовые исправления. Словарный single-substitution detector предлагает fix только при единственном безопасном кандидате после замены одной гласной или парной согласной.

Также реализованы типографика, конструкции с числительными, punctuation safe zones, URL/code/identifier handling, кандидаты замен и структурированные debug-proofs. Regression slices LORuGEC, RLC и RuSpellGold защищают от очевидных false positives. Детали — в [каталоге правил](rules/) и [документации технического текста](docs/TECHNICAL_TEXT.ru.md).

## Измеренное качество

Последняя интеграция `common-errors24` измерялась относительно предыдущего чистого `main` (`ee7a1a7`) без изменения существующих gold fixtures; независимый common-error corpus готовился отдельно от реализаций rule packs.

| Проверка | До | Сейчас | Precision / контроль FP |
| --- | ---: | ---: | --- |
| Orthography spelling | 77/120 (64,2%) | **91/120 (75,8%)** | precision **100% → 100%**, target diagnostics **0 → 0** |
| Независимый common-error corpus | 5/104 (4,8%) | **40/104 (38,5%)** | precision **83,3% → 97,6%**, target diagnostics **1 → 1** |
| Linguistic / technical clean controls | 6 / 7 source diagnostics | **6 / 7** | target diagnostics без изменений: **6 / 7** |

Полный practical suite проходит: source hits в `orthography-spelling` выросли **77 → 91**, target diagnostics остальных slices не изменились. Главный известный recall-gap — ранее не встречавшиеся ошибки в безударных гласных: независимый mini-slice пока **0/8**. Интеграция также прошла `cargo test --workspace --all-targets`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, executable examples правил и 12/12 validator-тестов replacement maps/evaluation corpus.

## Профили и диагностика

`default` консервативен; `strict` включает всю реализованную поверхность. `typography-only` и `grammar-research` нужны для более узких workflow. Фильтры и suppressions работают по domain, severity и стабильным rule ids.

```bash
set -o pipefail
orthos check input.txt --profile strict
orthos check input.txt --domain punctuation --severity error
orthos check input.txt --rule-id ru.punctuation.no_space_before_mark
orthos debug input.txt --profile strict | jq
orthos plan --profile strict
orthos list-rules --all
orthos completions bash > ~/.local/share/bash-completion/completions/orthos
```

Completion scripts также генерируются для `zsh`, `fish`, `powershell` и `elvish`.

Полный contract selection/suppression/JSON: [docs/CLI_USAGE.ru.md](docs/CLI_USAGE.ru.md).

## Разработка и документация

```bash
cargo fmt --check
cargo test --workspace --all-targets
cargo clippy --workspace --all-targets --all-features -- -D warnings
python3 -m venv .venv
.venv/bin/python -m pip install -r requirements-dev.txt
.venv/bin/python scripts/dev/project_health.py
.venv/bin/python -m pytest -q
```

Подробнее: [автоматизация](docs/AUTOMATION.ru.md), [project config](docs/PROJECT_CONFIG.ru.md),
[CI/pre-commit](docs/CI_INTEGRATION.ru.md), [морфология](docs/MORPHOLOGY_CACHE.md),
[datasets/evaluation](docs/DATASETS.ru.md), [архитектура](docs/ARCHITECTURE.ru.md),
[технический текст](docs/TECHNICAL_TEXT.ru.md),
[написание правил](docs/rule-authoring-guide.ru.md) и [отладка](docs/debug-layer.ru.md).
Долгосрочное направление описано в `IDEA.md`.

## Лицензия

Код Orthos — [AGPL-3.0-or-later](LICENSE). Внешние наборы данных сохраняют свои лицензии; морфология на базе OpenCorpora — CC BY-SA 3.0.
