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

### Пример GitHub Actions

Для pull request нужен полный Git history, чтобы `--changed-from` мог вычислить
merge-base. OpenCorpora assets удобно кэшировать отдельно, а выбор paths и gate
оставить самому Orthos:

```yaml
name: orthos
on:
  pull_request:

jobs:
  text:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          fetch-depth: 0
          persist-credentials: false

      - uses: actions/cache@55cc8345863c7cc4c66a329aec7e433d2d1c52a9 # v6.1.0
        with:
          path: |
            ~/.local/share/orthos/lexicon
            ~/.cache/orthos/morph-cache-v2
          key: orthos-morph-morph-cache-v2

      - name: Install Orthos
        run: cargo install --git https://github.com/xa9e/orthos --locked

      - name: Prepare production morphology
        run: orthos morph-install

      - name: Check changed documents
        run: |
          orthos doctor --require-production --require-indexes --require-release morph-cache-v2
          orthos check-tree --changed-from "origin/${{ github.base_ref }}" --allow-empty
```

Для воспроизводимого production CI pin'ьте Orthos на reviewed commit через
`--rev <sha>` (или выбранный release), а не отслеживайте `main`. Morphology
release независимо фиксируется project policy/`--require-release`.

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
set -o pipefail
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

Для GitHub code scanning сохраните findings-status как step output, загрузите
полный SARIF и только потом примените gate (workflow требуется
`security-events: write`):

```yaml
- id: orthos
  shell: bash
  run: |
    set +e
    orthos check-tree --tracked --format sarif --quiet --fail-on warning > orthos.sarif
    rc=$?
    set -e
    echo "status=$rc" >> "$GITHUB_OUTPUT"
    if [[ "$rc" -ne 0 && "$rc" -ne 2 ]]; then exit "$rc"; fi

- uses: github/codeql-action/upload-sarif@v4
  with:
    sarif_file: orthos.sarif
    category: orthos

- name: Enforce Orthos gate
  shell: bash
  run: test "${{ steps.orthos.outputs.status }}" -eq 0
```

GitHub code scanning принимает subset SARIF 2.1.0; во время разработки Orthos
SARIF дополнительно валидируется против OASIS 2.1.0 schema.

## Машиночитаемый результат

Если CI сам строит annotations:

```bash
orthos check-tree docs --format jsonl > orthos.jsonl
```

Каждая строка — file report с path и структурированными issues. Если downstream
consumer закроет pipe раньше времени, Orthos корректно обработает `EPIPE` без
panic.


Для stream-oriented workers protocol выбирается по форме record:

```bash
# Одна физическая строка = один независимый document.
orthos check-lines records.txt \
  --require-production --require-indexes --fail-on warning > issues.jsonl

# Correlated multi-line documents в одном long-lived process.
orthos check-jsonl \
  --require-production --require-indexes --require-release morph-cache-v2 \
  --fail-on warning < requests.jsonl > responses.jsonl

# Формальный request/response contract.
orthos protocol-schema > orthos-machine-v1.schema.json

# Discover всех machine transports/exit codes.
orthos machine-info > orthos-machine-info.json
```

`check-lines` сохраняет одну output row на input row. `check-jsonl` принимает
`{"version":1,"id":...,"text":...}` и возвращает тот же `id`; каждый response
сразу flush'ится. Оба command выдают полный machine output до findings status `2`
на EOF. Startup/protocol failures используют status `1`; точный error contract —
в [streaming protocol](STREAM_PROTOCOL.ru.md).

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
