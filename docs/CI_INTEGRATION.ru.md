# Интеграция с CI и pre-commit

**Русский** | [English](CI_INTEGRATION.md)

Orthos рассчитан на один процесс на repository/shard: rules и morphology
загружаются один раз, а `check-tree` параллельно проверяет документы и сохраняет
детерминированный порядок результата.

## Полная проверка документации

Один раз создайте project policy:

```bash
orthos init
orthos config-status
```

Сгенерированный `.orthos.yaml` использует консервативный `default` и падает на
warning. CI-step после этого может быть таким:

```bash
orthos doctor --require-production --require-indexes
orthos check-tree docs README.md README.ru.md
```

`check-tree` возвращает код `2`, когда достигнут configured/CLI `fail_on`.
Ошибки конфигурации или runtime дают обычный failure status, поэтому CI может
отличать найденные проблемы от сломанного setup.

## Только изменённые файлы

Для обычного pre-commit/PR workflow Orthos может сам получить path set из Git:

```bash
# Staged paths.
orthos check-tree --staged --allow-empty

# Committed diff текущего HEAD относительно base ref.
orthos check-tree --changed-from origin/main --allow-empty
```

`--staged` проверяет ACMR paths именно из **index snapshot**, который попадёт в
commit. `--changed-from REF` проверяет committed `HEAD` версии, выбранные через
three-dot diff `REF...HEAD`. Оба
режима сохраняют Orthos filters и работают от Git root даже из вложенного cwd.

Для других producers остаётся generic NUL-safe `--files-from`:

```bash
git diff --name-only -z --diff-filter=ACMR origin/main...HEAD | \
  orthos check-tree \
    --files-from - \
    --null \
    --allow-empty
```

Git-root-relative entries распознаются и из вложенного каталога. `--allow-empty`
намеренный: code-only change не должен падать из-за отсутствия docs. Реально
пустой shard не загружает morphology; при первом выбранном документе project
morphology policy снова проверяется полностью. Без `--allow-empty` пустая выборка
fail-closed.

## Pre-commit hook

Для staged-файлов используйте встроенный selector:

```bash
#!/usr/bin/env bash
set -o pipefail

orthos check-tree --staged --allow-empty --fail-on warning
```

`--staged` выбирает ACMR-пути из Git index и проверяет именно staged snapshot,
поэтому более поздние unstaged-изменения не подменяют содержимое pre-commit
gate. Имена с пробелами и non-UTF-8 имена на Unix не требуют промежуточного
text pipeline.

Автоматически найденный `.orthos.yaml` тоже snapshot-safe: в `--staged` его
working-tree содержимое должно совпадать с Git index, а в `--changed-from` — с
committed `HEAD`. При policy drift Orthos fail-closed завершает gate. Явные
`--config` и `--no-config` считаются осознанным override.

Если CI уже формирует список путей сам, остаётся `--files-from PATH`; с Git NUL
списками используйте `--null`.

## SARIF / code scanning

Если CI понимает SARIF 2.1.0, сформируйте единый отчёт по репозиторию. Каждый
run также содержит `ruleCorpusSha256` и provenance morphology backend/readiness/
release, поэтому archived finding можно связать с точными policy resources:

```bash
orthos check-tree docs README.md --format sarif > orthos.sarif
```

SARIF сохраняет стабильные id правил Orthos, severity, source regions, metadata
правил, replacement candidates, SHA-256 rule corpus и active morphology metadata; пути по возможности считаются от
Git root. С `--fail-on` полный документ записывается до возврата findings-кода
`2`. В fail-fast shell сохраните код явно, чтобы upload успел выполниться:

```bash
set +e
orthos check-tree docs README.md --format sarif > orthos.sarif
orthos_status=$?
set -e
# здесь загрузить orthos.sarif
exit "$orthos_status"
```

## Машиночитаемый результат

Если CI сам строит annotations:

```bash
orthos check-tree docs --format jsonl > orthos.jsonl
```

Каждая строка — file report с path и структурированными issues. Если downstream
consumer закроет pipe раньше времени, Orthos корректно обработает `EPIPE` без
panic.

## Существующий repository с накопленным шумом

Начинайте с консервативного профиля и исключайте только необходимое:

```yaml
version: 1
profile: default
fail_on: warning
morphology:
  require_production: true
  require_indexes: true
  release: morph-cache-v2
exclude_rules:
  - ru.some.project_specific_rule
tree:
  extensions: [md, txt]
  exclude_dirs: [generated]
```

Resource placement (`ORTHOS_MORPH_CACHE`, `ORTHOS_HOME`) лучше не смешивать с
committed project policy. Правила merge описаны в
[документации конфигурации проекта](PROJECT_CONFIG.ru.md), остальные selection/suppression
параметры — в [CLI](CLI_USAGE.ru.md).
