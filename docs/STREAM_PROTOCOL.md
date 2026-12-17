# JSONL streaming protocol

**English** | [Русский](STREAM_PROTOCOL.ru.md)

`orthos check-jsonl` is a long-lived request/response transport for editors,
benchmark runners, and other tools that need true multi-line documents without
starting Orthos for every buffer. Rules and project policy are parsed once. A
production RLM2 cache is queried through current RLI3/RLL1 only for forms needed by each request instead of loading the whole dictionary into memory. Streaming requires production morphology by default. A missing cache or stale indexes fail startup; a demo lexicon can only be selected explicitly for tests.

## Protocol v1

The formal JSON Schema bundle is available from both the repository and the
installed binary:

```bash
orthos protocol-schema > orthos-machine-v1.schema.json
```

It contains named `$defs` for `request`, `successResponse`, `errorResponse`,
`issue`, `checkOutput`, `checkLinesRow`, and `checkTreeRow`. The same bundle can
therefore validate both streaming directions and the main JSON/JSONL diagnostic
outputs without depending on Rust implementation details.

Protocol v1 envelopes are closed objects: unknown request fields are errors and
unknown response fields are not part of v1. A breaking envelope/issue-shape
change therefore requires a new protocol/machine-contract version rather than a
silent change under the same schema id.

Send one UTF-8 JSON object per physical input line. Newlines inside `text` are
normal JSON escapes and remain real document boundaries after decoding:

```json
{"version":1,"id":"buffer-42","text":"Первая строка.\nЯ незнаю."}
```

`id` must be a JSON string or number and is echoed unchanged. A successful
response is one physical JSON line:

```json
{"version":1,"id":"buffer-42","issues":[]}
```

Issue objects use the same schema and document-local line/column coordinates as
`orthos check --format json`. STDOUT is reserved for protocol envelopes and is
flushed after every response, so a client does not need to close stdin to receive
results. Standard pipe backpressure still applies: a client must not enqueue an unbounded
request stream while leaving STDOUT unread. Either use request→response sequencing (as in
`examples/check_jsonl_client.py`) or drain responses concurrently with a writer loop.
Startup failures (CLI/config/rules/morphology) happen before the request
loop: they write diagnostics to STDERR, return exit status `1`, and do not invent
a protocol response. Once startup succeeds, request-local failures use the JSONL
error envelope below.

A keyboard-neighbor ambiguity uses the existing proof shape: a single informational diagnostic with no `replacement`, `proof.kind == "lexical_conflict"` and `proof.conflict.kind == "keyboard_neighbor_choices"`. Its two `proof.conflict.expected` strings are equally ranked, mutually exclusive manual choices for the same issue span and document version. Never take the first as a default edit.

## Request errors

Malformed or unsupported requests produce a correlated error object when an id
is available:

```json
{"version":1,"id":"buffer-42","error":{"code":"unsupported_version","message":"..."}}
```

`invalid_json` is reserved for malformed JSON syntax. A syntactically valid JSON
value that does not match the request schema (missing/wrong/unknown fields) uses
`invalid_request`; when its `id` is already a string/number, that id is preserved
for correlation.

Protocol error codes are `invalid_json`, `invalid_utf8`, `invalid_request`,
`unsupported_version`, `request_too_large`, and `check_failed`. Orthos continues
reading later requests after a request-level error, but if stdin reaches EOF
after any such error the process exits non-zero. This keeps interactive clients
recoverable while making finite CI/batch streams fail closed.

The default maximum request payload is 4 MiB. Change it with
`--max-request-bytes N`; the limit counts UTF-8 payload bytes and excludes the LF/CRLF framing delimiter. Oversized lines are drained without allocating their full size. Production streaming also retains at most 250,000 requested morphology forms by default (`--max-cached-morph-forms N`): cumulative overflow resets the partial lexicon to the current request, while one request larger than the ceiling fails closed. Unknown request fields are rejected, so protocol typos do not silently change semantics.

## Example client

```bash
printf '%s\n' \
  '{"version":1,"id":1,"text":"Я незнаю."}' \
  '{"version":1,"id":2,"text":"Первая строка.\nслово , тест."}' |
  orthos check-jsonl --profile strict
```

`check-jsonl` accepts the same profile, rule-selection, suppression,
execution-strategy, morphology, and project-config controls as `check-lines`.
For a standalone production worker, make morphology fail-closed at process startup:

```bash
orthos check-jsonl \
  --require-production \
  --require-indexes \
  --require-release morph-cache-v2
```

These checks happen once before the first request. A project config with the same
morphology policy is equivalent for repository-managed services.

For a finite CI/batch stream, `--fail-on info|warning|error` evaluates all
successful responses, still emits and flushes every response, then returns exit
status `2` at EOF if the threshold was reached. Request/protocol errors take
precedence and return status `1` after their structured error responses are
emitted.
For older checker adapters, benchmark `isolated-batch` still exposes
`--isolated-protocol legacy-lines`; current Orthos uses `check-jsonl` by default.
