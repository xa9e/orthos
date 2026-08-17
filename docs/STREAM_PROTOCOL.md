# JSONL streaming protocol

**English** | [Русский](STREAM_PROTOCOL.ru.md)

`orthos check-jsonl` is a long-lived request/response transport for editors,
benchmark runners, and other tools that need true multi-line documents without
starting Orthos for every buffer. Rules and project policy are parsed once. A
production RLM2 cache is queried through current RLI3/RLL1 only for forms needed by each request instead of loading the whole dictionary into memory. Streaming refuses a binary cache with missing/stale indexes rather than falling back to a full-cache load.

## Protocol v1

Send one UTF-8 JSON object per physical input line. Newlines inside `text` are
normal JSON escapes and remain real document boundaries after decoding:

```json
{"version":1,"id":"buffer-42","text":"Первая строка.\nЯ незнаю."}
```

`id` must be a JSON string or number and is echoed unchanged. A successful
response is one physical JSON line:

```json
{"version":1,"id":"buffer-42","issues":[...]}
```

Issue objects use the same schema and document-local line/column coordinates as
`orthos check --format json`. Output is flushed after every response, so a
client does not need to close stdin to receive results.

## Request errors

Malformed or unsupported requests produce a correlated error object when an id
is available:

```json
{"version":1,"id":"buffer-42","error":{"code":"unsupported_version","message":"..."}}
```

Protocol error codes are `invalid_json`, `invalid_utf8`, `invalid_request`,
`unsupported_version`, `request_too_large`, and `check_failed`. Orthos continues
reading later requests after a request-level error, but if stdin reaches EOF
after any such error the process exits non-zero. This keeps interactive clients
recoverable while making finite CI/batch streams fail closed.

The default maximum physical request line is 4 MiB. Change it with
`--max-request-bytes N`; oversized lines are drained without allocating their full size. Production streaming also retains at most 250,000 requested morphology forms by default (`--max-cached-morph-forms N`): cumulative overflow resets the partial lexicon to the current request, while one request larger than the ceiling fails closed. Unknown request fields are rejected, so protocol typos do not silently change semantics.

## Example client

```bash
printf '%s\n' \
  '{"version":1,"id":1,"text":"Я незнаю."}' \
  '{"version":1,"id":2,"text":"Первая строка.\nслово , тест."}' |
  orthos check-jsonl --profile strict
```

`check-jsonl` accepts the same profile, rule-selection, suppression,
execution-strategy, morphology, and project-config controls as `check-lines`.
For older checker adapters, benchmark `isolated-batch` still exposes
`--isolated-protocol legacy-lines`; current Orthos uses `check-jsonl` by default.
