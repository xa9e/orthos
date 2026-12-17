# JSONL streaming protocol

**Русский** | [English](STREAM_PROTOCOL.md)

`orthos check-jsonl` — долгоживущий request/response transport для editors,
benchmark runners и других tools, которым нужны настоящие multi-line documents
без нового процесса Orthos на каждый buffer. Rules и project policy разбираются
один раз. Production RLM2 cache запрашивается только через current RLI3/RLL1 для форм текущего request, а не загружается целиком в память. Отсутствующий полный кэш или устаревшие индексы блокируют запуск. Тестовый словарь разрешён только при явном выборе.

## Protocol v1

Формальный JSON Schema bundle доступен и из репозитория, и из установленного
binary:

```bash
orthos protocol-schema > orthos-machine-v1.schema.json
```

В нём есть `$defs` для `request`, `successResponse`, `errorResponse`, `issue`,
`checkOutput`, `checkLinesRow` и `checkTreeRow`, поэтому один bundle валидирует и
streaming directions, и основные JSON/JSONL diagnostics без зависимости от
Rust-кода.

На каждую физическую строку input передаётся один UTF-8 JSON object. Newline
внутри `text` кодируется обычным JSON escape и после decode остаётся границей
строк документа:

```json
{"version":1,"id":"buffer-42","text":"Первая строка.\nЯ незнаю."}
```

`id` должен быть JSON string или number и возвращается без изменений. Успешный
response занимает одну физическую JSON-строку:

```json
{"version":1,"id":"buffer-42","issues":[]}
```

Issue schema и document-local line/column coordinates совпадают с
`orthos check --format json`. STDOUT зарезервирован только под protocol
envelopes и flush происходит после каждого response, поэтому client не должен
закрывать stdin для получения результата. При этом действует обычный pipe backpressure:
нельзя бесконечно писать requests и совсем не читать STDOUT. Используйте request→response
как в `examples/check_jsonl_client.py` либо отдельные writer/reader loops. Startup failures
(CLI/config/rules/morphology) происходят до request loop: diagnostics идут в
STDERR, exit status — `1`, fake protocol response не создаётся. После успешного
startup request-local failures используют JSONL error envelope ниже.

Для двух слов, одинаково близких по клавишам, используется прежняя структура доказательства: одно информационное замечание без `replacement`, `proof.kind == "lexical_conflict"` и `proof.conflict.kind == "keyboard_neighbor_choices"`. Две строки в `proof.conflict.expected` — равноправные, взаимоисключающие варианты для ручного выбора на том же диапазоне и версии текста. Первый вариант не является исправлением по умолчанию.

## Request errors

Malformed/unsupported request получает error object; при доступном id он
сохраняет correlation:

```json
{"version":1,"id":"buffer-42","error":{"code":"unsupported_version","message":"..."}}
```

`invalid_json` используется только для сломанного JSON syntax. Валидный JSON,
который не соответствует request schema (missing/wrong/unknown fields), получает
`invalid_request`; если `id` уже читается как string/number, он сохраняется для
correlation.

Коды: `invalid_json`, `invalid_utf8`, `invalid_request`, `unsupported_version`,
`request_too_large`, `check_failed`. После request-level ошибки Orthos продолжает
читать следующие requests, но при EOF процесс завершится non-zero, если хотя бы
одна ошибка была. Interactive client может восстановиться, а конечный CI/batch
stream остаётся fail-closed.

Default maximum request payload — 4 MiB; изменить его можно через
`--max-request-bytes N`. Лимит считает UTF-8 bytes payload и не включает LF/CRLF framing delimiter. Oversized line дренируется без allocation полного payload. Production streaming по умолчанию удерживает максимум 250 000 requested morphology forms (`--max-cached-morph-forms N`): cumulative overflow сбрасывает partial lexicon к текущему request, а один request больше ceiling завершается fail-closed. Unknown request fields отклоняются, чтобы typo не менял semantics молча.

## Example client

```bash
printf '%s\n' \
  '{"version":1,"id":1,"text":"Я незнаю."}' \
  '{"version":1,"id":2,"text":"Первая строка.\nслово , тест."}' |
  orthos check-jsonl --profile strict
```

`check-jsonl` принимает те же profile, rule-selection, suppression,
execution-strategy, morphology и project-config controls, что `check-lines`.
Для standalone production worker morphology можно сделать fail-closed прямо при
startup процесса:

```bash
orthos check-jsonl \
  --require-production \
  --require-indexes \
  --require-release morph-cache-v2
```

Эти проверки выполняются один раз до первого request. В repository-managed
service эквивалентную policy можно задать через project config.

Для конечного CI/batch stream `--fail-on info|warning|error` проверяет все
successful responses, всё равно выдаёт и flush'ит каждый response, а на EOF
возвращает status `2`, если threshold достигнут. Request/protocol errors имеют
приоритет и после structured error responses дают status `1`.
Для старых checker adapters benchmark `isolated-batch` оставляет
`--isolated-protocol legacy-lines`; текущий Orthos по умолчанию использует
`check-jsonl`.
