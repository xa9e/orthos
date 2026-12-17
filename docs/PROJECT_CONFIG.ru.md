# Конфигурация проекта

**Русский** | [English](PROJECT_CONFIG.md)

Orthos умеет хранить стабильные настройки проекта и CI в `.orthos.yaml`. Файл
необязателен: без него поведение CLI остаётся прежним. Безопасный starter,
который не перезапишет существующий файл:

```bash
orthos init
```

Из вложенного каталога config по умолчанию создаётся в корне enclosing Git
worktree; вне Git — в текущем каталоге. `--path` позволяет явно выбрать локальное
или нестандартное расположение.

## Минимальный пример

```yaml
version: 1
profile: default
fail_on: warning

morphology:
  require_production: true
  require_indexes: true
  release: morph-cache-v2

tree:
  paths: [.]                 # default inputs без CLI paths
  extensions: [md, txt, rst]
  exclude_dirs: [generated, build]
```

После этого repository-level проверка сокращается до:

```bash
orthos check-tree
```

Starter config требует production morphology и актуальные native-индексы, поэтому
эта команда при плохом setup завершается ошибкой вместо тихого перехода на
маленький demo-lexicon. Если `orthos doctor` сообщает, что production morphology
не готова, выполните `orthos morph-install`. Для экспериментов остаётся явный
`--no-config`.

Orthos ищет `.orthos.yaml` от текущего каталога вверх и останавливается на корне enclosing Git worktree, чтобы config внешнего проекта не протекал во вложенный repository. При необходимости можно
явно выбрать файл или отключить автопоиск:

```bash
orthos check --config configs/orthos.yaml report.txt
orthos check --no-config report.txt
```

`--config` и `--no-config` — глобальные параметры, поэтому их можно указывать и
после подкоманды, как в примерах выше. Фактически найденную конфигурацию можно
проверить отдельно:

```bash
orthos config-status
orthos config-status --format json
```

JSON отдельно показывает raw `config`, встроенные `defaults` и нормализованный
`effective` policy, включая полный список tree exclusions и фактически выбранное
число workers.

## Схема

Текущая схема специально небольшая и fail-closed. Точный bundled JSON Schema
для editor/tooling выдаёт `orthos config-schema`:


```yaml
version: 1
profile: strict             # default | chat | strict | typography-only | grammar-research
fail_on: warning            # info | warning | error

domains: [grammar]          # domain-filter по умолчанию
include_rules:              # optional allow-list; CLI --rule-id имеет приоритет
  - ru.some.focused.rule
exclude_rules:              # постоянные исключения правил проекта
  - ru.some.rule
suppress_rules:             # file-level suppressions
  - ru.some.contextual.rule

morphology:
  require_production: true   # запрещает явно указанный тестовый словарь для реальных проверок
  require_indexes: true      # требует актуальные native RLI3/RLL1 indexes
  release: morph-cache-v2    # optional pin; удалите для custom cache

tree:
  paths: [docs, README.md]  # default inputs без CLI paths/Git selector
  extensions: [md, txt]     # когда --extension не задан
  exclude_dirs: [generated] # дополняют встроенные исключения
  jobs: 4                   # optional tree concurrency; иначе auto CPU, максимум 8
```

`tree.paths` разрешаются относительно каталога config, не могут выходить выше
него и используются только без positional path, `--files-from` или Git selector.
Неизвестный ключ, неверное enum-значение, неподдерживаемая `version` и неизвестные
selected/excluded rule id приводят к ошибке обычной проверки. `orthos doctor`
также сверяет configured suppressions с выбранным corpus. Опечатка в CI-policy
не должна молча отключать настройку.

## Правила объединения

Явный CLI имеет приоритет для одиночных настроек:

- `--profile` перекрывает `profile`;
- `--fail-on` перекрывает `fail_on`;
- `--domain` перекрывает `domains`;
- `--rule-id` перекрывает `include_rules`;
- positional paths / `--files-from` / Git selectors перекрывают `tree.paths`;
- `--extension` перекрывает `tree.extensions`.

`exclude_rules`, `suppress_rules` и `tree.exclude_dirs` из проекта складываются
с CLI-настройками. Встроенные исключения каталогов (`.git`, `target`,
`node_modules`, `.venv`, `vendor`, cache-каталоги Python tooling, `dist`, `build`
и `_build`) всегда остаются активными при рекурсивном обходе; явный file path
при этом всё равно проверяется. Config-исключения добавляются к встроенным при
обходе.

Пути к ресурсам намеренно не смешиваются с политикой проекта. Для размещения
морфологии и rule corpus используйте `ORTHOS_MORPH_CACHE`, `ORTHOS_HOME`,
`--morph-lexicon` и `--rules`, а не machine-specific пути в `.orthos.yaml`.

## Snapshot-safe Git gates

`check-tree --staged` и `check-tree --changed-from REF` привязывают автоматически
найденный `.orthos.yaml` к тому же Git snapshot, что и проверяемый текст. Если
локальная working-tree policy отличается от index/`HEAD`, Orthos fail-closed
завершает проверку. Явный `--config PATH` — осознанный override; `--no-config`
полностью отключает project policy.

## Пример для CI

```yaml
# .orthos.yaml
version: 1
profile: default
fail_on: warning
tree:
  paths: [docs, README.md, README.ru.md]
  extensions: [md, txt]
  exclude_dirs: [generated]
```

```bash
orthos morph-status --require-production --require-indexes --require-release morph-cache-v2
orthos check-tree
```

Перед кодом возврата `2` Orthos всё равно печатает полный набор диагностик,
поэтому в CI-логе остаётся содержательная причина падения.
