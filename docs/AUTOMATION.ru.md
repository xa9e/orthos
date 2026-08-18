# Автоматизация и machine interfaces

[English](AUTOMATION.md) | **Русский**

Orthos рассчитан на неинтерактивный запуск. Machine payload идёт в STDOUT;
обычные summary и operational warnings/errors — в STDERR. Для tree-команд добавьте
`--quiet`, если STDERR должен содержать только ошибки.

## Какой интерфейс выбрать

| Задача | Вход | Выход | Команда |
| --- | --- | --- | --- |
| Один multiline document | файл или raw STDIN | JSON-массив issues | `orthos check --format json` |
| Много однострочных records | файл или raw STDIN | JSON-массив на каждую строку | `orthos check-lines` |
| Long-lived client / multiline records | JSONL-файл или STDIN | correlated JSONL responses | `orthos check-jsonl` |
| Репозиторий / path set | paths, Git selection, path list | JSONL или SARIF 2.1.0 | `orthos check-tree` |
| План safe fixes | paths / tracked files | JSONL plan rows | `orthos fix-tree --format jsonl` |

`check-jsonl` нужен, когда процесс должен оставаться прогретым или каждый request
содержит настоящие переводы строк. Protocol versioned, responses сохраняют input
order и сразу flush'ятся. `check-lines` тоже сохраняет input order; tree JSONL
идёт в deterministic path order. `check-lines` positional и теперь streaming: читает/flush'ит по одному bounded
UTF-8 record (`--max-line-bytes`, default 4 MiB; LF/CRLF delimiter в лимит не входит), не загружая весь input в RAM.
Для explicit correlation ids или structured per-request framing errors используйте
`check-jsonl`: эти error responses входят в protocol v1. Transport requests там намеренно обрабатываются serially для сохранения correlation/order; для document-level parallelism запустите небольшой pool long-lived Orthos workers и шардируйте requests по `id`.

## Exit codes

Machine output отделён от gating:

- `0`: команда выполнилась, запрошенный gate не достигнут;
- `1`: setup/input/protocol/execution error;
- `2`: достигнут findings/fix threshold из `--fail-on` или `--fail-on-changes`.

При status `2` полный JSON/JSONL/SARIF всё равно выдаётся. Если shell pipeline затем
обрабатывает payload, например через `jq` или upload/filter tool, включайте `set -o pipefail`
или проверяйте `${PIPESTATUS[0]}`: иначе downstream-команда может скрыть Orthos exit `1`/`2`.
Для конечного `check-jsonl` stream request/protocol errors имеют приоритет и дают `1` после
выдачи structured error responses. Startup/config/resource failure происходит до
request processing: JSONL response ещё нет, process падает с diagnostic в STDERR.
Status probes работают иначе: `doctor --format json` и `morph-status --format json`
сначала выдают diagnostic report, а затем возвращают `1`, если не выполнен `--require-*`;
в `machine-info` это обозначено как `report-then-exit-1`.

## JSON одного документа

```bash
printf 'Я незнаю , что делать.\n' |
  orthos check --profile strict --format json --fail-on warning
```

Выход — JSON-массив. В issue есть стабильный rule id, severity, message,
half-open UTF-8 byte `span`, one-based Unicode-scalar `start`/`end`, excerpt и
optional replacement/proof metadata.

## JSONL protocol v1

Request (одна физическая строка):

```json
{"version":1,"id":"buffer-42","text":"Первая строка.\nЯ незнаю."}
```

Успешный response:

```json
{"version":1,"id":"buffer-42","issues":[]}
```

Request error:

```json
{"version":1,"id":"buffer-42","error":{"code":"invalid_request","message":"..."}}
```

String ids предпочтительнее, если upstream использует integer ids за пределами
точного integer range JavaScript. Минимальный reusable Python worker находится в
[`examples/check_jsonl_client.py`](../examples/check_jsonl_client.py). Limits,
lifecycle и error codes описаны в [STREAM_PROTOCOL.ru.md](STREAM_PROTOCOL.ru.md).

## Воспроизводимая установка в другом репозитории

Пока вы не используете packaged release, CI может установить Orthos прямо из
Git. Лучше pin'ить tag/commit, а не плавающий `main`:

```bash
ORTHOS_REV='YOUR_TAG_OR_COMMIT'
cargo install --git https://github.com/xa9e/orthos.git \
  --rev "$ORTHOS_REV" --locked
orthos morph-install
orthos doctor --require-production --require-indexes
```

Если startup cost важен, кешируйте Cargo downloads и установленную morphology в
CI. Не считайте случайный unverified dictionary production cache: оставляйте в
job `doctor`/morphology requirements.

## Repository/CI input

```bash
# Только version-controlled документы.
orthos check-tree --tracked --format jsonl --fail-on warning --quiet

# То, что реально попадёт в commit: читается Git index snapshot.
orthos check-tree --staged --allow-empty --format jsonl --fail-on warning --quiet

# Committed PR-style diff: для выбранных файлов читается HEAD snapshot.
orthos check-tree --changed-from origin/main --allow-empty \
  --format sarif --fail-on warning --quiet > orthos.sarif
```

Для внешнего producer `--files-from - --null` принимает NUL-delimited path
stream. JSONL tree row содержит display-oriented `path` и URI-safe `path_uri`,
поэтому non-UTF-8 Unix path bytes не теряются. В Git worktree `path_uri` по
возможности считается от Git root; внешний absolute file получает `file://` URI.
`check-tree` намеренно batch-safe: весь selected document set читается и проверяется до
выдачи JSONL/SARIF, поэтому read/check failure не оставляет partial report. Для unbounded
streaming workload используйте `check-jsonl`.

## Fail-closed production morphology

Grammar-sensitive check/fix automation не должна незаметно переходить на bundled demo
lexicon:

```bash
orthos doctor \
  --require-production \
  --require-indexes \
  --require-release morph-cache-v2

orthos check-jsonl \
  --require-production \
  --require-indexes \
  --require-release morph-cache-v2
```

Для streaming (`check-lines`/`check-jsonl`) RLM2 production cache должен иметь
актуальные native `.idx` и `.lidx` sidecars. Если обнаруженный production cache
существует, но сломан/stale, stream падает вместо тихого перехода на demo
morphology.

Ту же policy можно commit'ить в `.orthos.yaml`. `orthos morph-install`
устанавливает проверенный OpenCorpora-derived cache. `fix`, `fix-tree` и JSON
`debug` принимают те же explicit morphology guarantees, поэтому automated rewrite
или debug capture тоже может быть fail-closed.

Для одного in-memory документа можно получить structured result без записи:

```bash
printf 'Текст  с пробелом.\n' | \
  orthos fix --format json --quiet --fail-on-changes > orthos-fix.json
```

Для repository-wide machine-readable safe-fix gate:

```bash
orthos fix-tree --tracked --format jsonl --quiet \
  --require-production --require-indexes --fail-on-changes > orthos-fixes.jsonl
```

Status `2` означает, что найден хотя бы один verified change; payload выдаётся
первым. С `--in-place` Orthos сначала планирует все документы, затем атомарно заменяет
каждый изменённый файл отдельно; всё дерево намеренно **не** объявляется одной filesystem
transaction. `fix` JSON и changed rows `fix-tree` содержат SHA-256 source/result и
`stage_fixes`: verified edits с `rule_id`, UTF-8 byte `span` и `replacement`.
Consumer может replay'ить fixes внутри каждого stage в обратном span-порядке и
проверять hashes без записи файла самим Orthos.

## Machine-readable discovery

```bash
orthos machine-info > orthos-machine-info.json
orthos protocol-schema > orthos-machine-v1.schema.json
orthos config-schema > orthos-config.schema.json
```

`machine-info` — versioned JSON с interfaces, exit codes, coordinate semantics,
protocol limits, schema pointers и SHA-256 exact embedded bytes machine/project-config schemas. `protocol-schema` выдаёт Draft 2020-12 JSON
Schema для check/fix/tree/status/plan/debug/explain/rule-catalog payloads и protocol-v1
request/success/error envelopes. Machine contract v1 имеет immutable schema id
`urn:orthos:schema:machine:v1`; `x-orthos-source` — только подсказка расположения
source, а не identity контракта.

Versioning контракта намеренно строгий: consumers могут валидировать closed
objects с `additionalProperties: false`, поэтому удаление/изменение поля,
добавление поля в закрытый v1 object, смена coordinate semantics или смысла exit
code требует новой версии machine contract/schema id. Формулировки human CLI и текст
diagnostic/error `message` не являются identity fields: automation должна опираться на
stable `rule_id`, structured error `code`, schema fields, hashes и semantics exit codes.
Поле `machine-info.interfaces.*.stability` делает границу явной: все advertised
machine interfaces имеют `machine-v1` и schema contract. У `debug` стабилен верхний
envelope, а вложенные analysis/engine snapshots намеренно расширяемы; у `explain`
стабильны wrapper и core rule fields, а дополнительные corpus metadata разрешены.
Breaking change этих стабильных частей требует новой версии machine contract.

GitHub/pre-commit examples: [CI_INTEGRATION.ru.md](CI_INTEGRATION.ru.md).
