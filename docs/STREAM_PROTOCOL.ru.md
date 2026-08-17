# JSONL streaming protocol

**Русский** | [English](STREAM_PROTOCOL.md)

`orthos check-jsonl` — долгоживущий request/response transport для editors,
benchmark runners и других tools, которым нужны настоящие multi-line documents
без нового процесса Orthos на каждый buffer. Rules и project policy разбираются
один раз. Production RLM2 cache запрашивается только через current RLI3/RLL1 для форм текущего request, а не загружается целиком в память. При missing/stale indexes streaming fail-closed отклоняет cache вместо full-cache fallback.

## Protocol v1

На каждую физическую строку input передаётся один UTF-8 JSON object. Newline
внутри `text` кодируется обычным JSON escape и после decode остаётся границей
строк документа:

```json
{"version":1,"id":"buffer-42","text":"Первая строка.\nЯ незнаю."}
```

`id` должен быть JSON string или number и возвращается без изменений. Успешный
response занимает одну физическую JSON-строку:

```json
{"version":1,"id":"buffer-42","issues":[...]}
```

Issue schema и document-local line/column coordinates совпадают с
`orthos check --format json`. Output flush происходит после каждого response,
поэтому client не должен закрывать stdin, чтобы получить результат.

## Request errors

Malformed/unsupported request получает error object; при доступном id он
сохраняет correlation:

```json
{"version":1,"id":"buffer-42","error":{"code":"unsupported_version","message":"..."}}
```

Коды: `invalid_json`, `invalid_utf8`, `invalid_request`, `unsupported_version`,
`request_too_large`, `check_failed`. После request-level ошибки Orthos продолжает
читать следующие requests, но при EOF процесс завершится non-zero, если хотя бы
одна ошибка была. Interactive client может восстановиться, а конечный CI/batch
stream остаётся fail-closed.

Default maximum одной физической request line — 4 MiB; изменить его можно через
`--max-request-bytes N`. Oversized line дренируется без allocation полного payload. Production streaming по умолчанию удерживает максимум 250 000 requested morphology forms (`--max-cached-morph-forms N`): cumulative overflow сбрасывает partial lexicon к текущему request, а один request больше ceiling завершается fail-closed. Unknown request fields отклоняются, чтобы typo не менял semantics молча.

## Example client

```bash
printf '%s\n' \
  '{"version":1,"id":1,"text":"Я незнаю."}' \
  '{"version":1,"id":2,"text":"Первая строка.\nслово , тест."}' |
  orthos check-jsonl --profile strict
```

`check-jsonl` принимает те же profile, rule-selection, suppression,
execution-strategy, morphology и project-config controls, что `check-lines`.
Для старых checker adapters benchmark `isolated-batch` оставляет
`--isolated-protocol legacy-lines`; текущий Orthos по умолчанию использует
`check-jsonl`.
