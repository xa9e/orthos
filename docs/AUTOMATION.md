# Automation and machine interfaces

**English** | [Русский](AUTOMATION.ru.md)

Orthos is designed to run non-interactively. Machine payloads go to STDOUT;
normal summaries plus operational warnings/errors go to STDERR. For tree commands, add
`--quiet` when STDERR must contain errors only.

## Pick the interface

| Workload | Input | Output | Recommended command |
| --- | --- | --- | --- |
| One multiline document | file or raw STDIN | JSON issue array | `orthos check --format json` |
| Many one-line records | file or raw STDIN | one JSON issue array per input line | `orthos check-lines` |
| Long-lived client / multiline records | JSONL file or STDIN | correlated JSONL responses | `orthos check-jsonl` |
| Repository / path set | paths, Git selection, path list | JSONL or SARIF 2.1.0 | `orthos check-tree` |
| Safe-fix planning | paths / tracked files | JSONL plan rows | `orthos fix-tree --format jsonl` |

Use `check-jsonl` when a process should stay warm or when each independent
request can contain real newlines. Its protocol is versioned, responses preserve
input order, and each response is flushed immediately. `check-lines` also
preserves input order; tree JSONL uses deterministic path order. Every tree JSONL
row carries `content_sha256` for the exact checked bytes (including staged/HEAD
snapshot content), and SARIF emits the same SHA-256 in `run.artifacts`. `check-lines` is positional and now streams/flushes one bounded UTF-8 record at a
time (`--max-line-bytes`, 4 MiB by default; LF/CRLF delimiter bytes are excluded) without reading the whole input into
memory. Use `check-jsonl` when explicit correlation ids or structured per-request
errors are required; its framing error responses are part of protocol v1. `check-jsonl` intentionally processes transport requests serially to preserve correlation/order; for document-level parallelism, run a small pool of long-lived Orthos workers and shard requests by `id`.

## Exit codes

Orthos keeps machine output and gating separate:

- `0`: command completed and no requested gate was reached;
- `1`: setup, input, protocol, or execution error;
- `2`: findings/fix threshold requested by `--fail-on` or `--fail-on-changes`.

A gate still emits the complete JSON/JSONL/SARIF payload before returning `2`.
When a shell pipeline post-processes that payload (`| jq`, upload/filter tools, etc.), enable
`set -o pipefail` or inspect `${PIPESTATUS[0]}`; otherwise the downstream command can hide
Orthos exit `1`/`2`. Plain output redirection does not have this problem.
For finite `check-jsonl` streams, request/protocol errors take precedence over a
findings threshold and return `1` after structured error responses are emitted.
Startup/config/resource failures happen before request processing, produce no
JSONL response, and fail the process with diagnostics on STDERR.
Status probes are deliberately different: `doctor --format json` and
`morph-status --format json` emit their diagnostic report before returning `1` when a
`--require-*` assertion fails (`machine-info` reports this as `report-then-exit-1`).

## Single-document JSON

```bash
printf 'Я незнаю , что делать.\n' |
  orthos check --profile strict --format json --fail-on warning
```

The output is a JSON array. Issue objects use stable rule ids and contain
severity, message, a half-open UTF-8 byte `span`, one-based Unicode-scalar
`start`/`end` positions, excerpt, and optional replacement/proof metadata.

## JSONL protocol v1

Request (one physical line):

```json
{"version":1,"id":"buffer-42","text":"Первая строка.\nЯ незнаю."}
```

Success response:

```json
{"version":1,"id":"buffer-42","issues":[]}
```

Request error:

```json
{"version":1,"id":"buffer-42","error":{"code":"invalid_request","message":"..."}}
```

String ids are recommended when an upstream system uses integer identifiers
outside JavaScript's exact integer range. A minimal reusable Python worker is in
[`examples/check_jsonl_client.py`](../examples/check_jsonl_client.py). See
[STREAM_PROTOCOL.md](STREAM_PROTOCOL.md) for limits, lifecycle, and all error codes.

## Reproducible installation in another repository

Until you consume a packaged release, CI can install Orthos directly from Git.
Pin a tag or commit instead of floating on `main`:

```bash
ORTHOS_REV='YOUR_TAG_OR_COMMIT'
cargo install --git https://github.com/xa9e/orthos.git \
  --rev "$ORTHOS_REV" --locked
orthos morph-install
orthos doctor --require-production --require-indexes
```

Cache Cargo downloads and the installed morphology directory in your CI system
when startup cost matters. Do not cache an unverified ad-hoc dictionary as if it
were production; keep the `doctor`/morphology requirements in the job.

## Repository and CI input

```bash
# Version-controlled documents only.
orthos check-tree --tracked --format jsonl --fail-on warning --quiet

# What would be committed. Reads the Git index snapshot.
orthos check-tree --staged --allow-empty --format jsonl --fail-on warning --quiet

# Committed PR-style diff. Reads HEAD snapshots for selected files.
orthos check-tree --changed-from origin/main --allow-empty \
  --format sarif --fail-on warning --quiet > orthos.sarif
```

For another path producer, `--files-from - --null` accepts a NUL-delimited path
stream. JSONL tree rows include both display-oriented `path` and URI-safe
`path_uri` so non-UTF-8 Unix path bytes are not lost. Inside a Git worktree,
`path_uri` is Git-root-relative when possible; external absolute files use a
`file://` URI. `check-tree` is deliberately batch-safe: it reads/checks the complete
selected document set before emitting JSONL/SARIF, so a read/check failure does not leave a
partial report. Use `check-jsonl` instead for unbounded streaming workloads.

## Fail closed on production morphology

Grammar-sensitive check **or fix** automation should not silently fall back to the bundled demo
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

For streaming (`check-lines`/`check-jsonl`), an RLM2 production cache must have
current native `.idx` and `.lidx` sidecars. If a discovered production cache
exists but is broken/stale, the stream fails rather than silently using demo
morphology.

The same policy can be committed in `.orthos.yaml` for repository-managed jobs.
Run `orthos morph-install` to install the verified OpenCorpora-derived cache.
`fix`, `fix-tree`, and JSON `debug` accept the same explicit morphology guarantees,
so automated rewrites/debug captures can fail closed too.

For one in-memory document, request a structured result without writing files:

```bash
printf 'Текст  с пробелом.\n' | \
  orthos fix --format json --quiet --fail-on-changes > orthos-fix.json
```

For a repository-wide machine-readable safe-fix gate:

```bash
orthos fix-tree --tracked --format jsonl --quiet \
  --require-production --require-indexes --fail-on-changes > orthos-fixes.jsonl
```

Status `2` means at least one verified change is available; JSONL is emitted first.
With `--in-place`, Orthos plans every document before writing, then atomically replaces each
changed file individually; the whole tree is deliberately **not** advertised as one filesystem
transaction. Each changed row also contains `stage_fixes`: sequential verified edits with
`rule_id`, UTF-8 byte `span`, `replacement`, and SHA-256 of each stage source and
result. A consumer can therefore replay fixes in reverse-span order within each
stage and verify both hashes without letting Orthos write the file itself.

## Discover contracts programmatically

```bash
orthos machine-info > orthos-machine-info.json
orthos protocol-schema > orthos-machine-v1.schema.json
orthos config-schema > orthos-config.schema.json
```

`machine-info` is versioned JSON describing interfaces, exit codes, coordinate
semantics, protocol limits, schema pointers, and SHA-256 digests of the exact embedded machine/project-config schema bytes. `protocol-schema` emits Draft
2020-12 JSON Schema definitions for check/fix/tree/status/plan/debug/explain/rule-catalog
payloads, plus protocol-v1 request/success/error envelopes. Machine contract
v1 uses the immutable schema id `urn:orthos:schema:machine:v1`; the schema's
`x-orthos-source` is only a source-location hint and is not the contract identity.

Contract versioning is deliberately strict: consumers may validate with
`additionalProperties: false`, so changing/removing a field, adding a field to a
closed v1 object, changing coordinate semantics, or changing an exit-code meaning
requires a new machine-contract version/schema id. Human CLI wording and diagnostic/error
`message` prose are not identity fields; automation should key on stable `rule_id`, structured
error `code`, schema fields, hashes, and exit-code meanings instead.
`machine-info.interfaces.*.stability` makes this boundary explicit: all advertised
machine interfaces are `machine-v1` and expose a schema contract. `debug` keeps a stable
top-level envelope while its nested analysis/engine snapshots are intentionally extensible;
`explain` fixes its wrapper and core rule fields while allowing additional corpus metadata.
Breaking those stable envelopes/core fields requires a new machine-contract version.

For GitHub/pre-commit examples see [CI_INTEGRATION.md](CI_INTEGRATION.md).
