# Project configuration

**English** | [Русский](PROJECT_CONFIG.ru.md)

Orthos can keep stable project/CI defaults in `.orthos.yaml`. The file is
optional; without it, CLI behavior stays the same as before. Create a safe
starter without overwriting an existing file:

```bash
orthos init
```

From a nested directory, the default target is the enclosing Git worktree root;
outside Git it is the current directory. Use `--path` for an intentional local
or nonstandard config location.

## Minimal example

```yaml
version: 1
profile: default
fail_on: warning

morphology:
  require_production: true
  require_indexes: true
  release: morph-cache-v2

tree:
  paths: [.]                 # default inputs when check-tree/fix-tree get no CLI paths
  extensions: [md, txt, rst]
  exclude_dirs: [generated, build]
```

Now a repository-level gate can be just:

```bash
orthos check-tree
```

The generated starter requires production morphology and current native indexes,
so this one command fails as setup error rather than silently falling back to the
small demo lexicon. Run `orthos morph-install` when `orthos doctor` reports that
production morphology is not ready. `--no-config` remains the explicit escape
hatch for experiments.

Orthos searches for `.orthos.yaml` from the current directory upward and stops at the enclosing Git worktree root, so a parent project config cannot leak into a nested repository. Use an
explicit file or disable discovery when needed:

```bash
orthos check --config configs/orthos.yaml report.txt
orthos check --no-config report.txt
```

`--config` and `--no-config` are global flags and may be written after the
subcommand as in the examples above. To see exactly what Orthos discovered:

```bash
orthos config-status
orthos config-status --format json
```

The JSON form separates the raw loaded `config`, built-in `defaults`, and the
normalized `effective` policy (including full built-in tree exclusions and the
actual resolved worker count).

## Schema

The current schema is deliberately small and fail-closed. Editors/tooling can
obtain the exact bundled JSON Schema with `orthos config-schema`:


```yaml
version: 1
profile: strict             # default | chat | strict | typography-only | grammar-research
fail_on: warning            # info | warning | error

domains: [grammar]          # optional default domain filter
include_rules:              # optional focused allow-list; CLI --rule-id overrides it
  - ru.some.focused.rule
exclude_rules:              # additive project-wide rule exclusions
  - ru.some.rule
suppress_rules:             # additive file-level suppressions
  - ru.some.contextual.rule

morphology:
  require_production: true   # reject explicit test lexicons for real checks
  require_indexes: true      # also require current RLI3/RLL1 native indexes
  release: morph-cache-v2    # optional reproducibility pin; omit for custom caches

tree:
  paths: [docs, README.md]  # default inputs when CLI paths/Git selector are absent
  extensions: [md, txt]     # used when --extension is absent
  exclude_dirs: [generated] # added to built-in safe exclusions
  jobs: 4                   # optional tree concurrency; otherwise auto CPU, capped at 8
```

`tree.paths` entries are resolved relative to the config directory, must stay
below it, and are used only when no positional path, `--files-from`, or Git
selector was supplied. Unknown keys, invalid enum values, unsupported `version`
values, and unknown selected/excluded rule ids are errors in normal checks. `orthos doctor` also
validates configured suppressions against the selected corpus. This prevents a
misspelled CI policy from silently doing nothing.

## Merge rules

CLI intent wins where a command has a natural single-value override:

- `--profile` overrides configured `profile`;
- `--fail-on` overrides configured `fail_on`;
- `--domain` overrides configured `domains`;
- `--rule-id` overrides configured `include_rules`;
- positional paths / `--files-from` / Git selectors override `tree.paths`;
- `--extension` overrides `tree.extensions`.

Project `exclude_rules`, `suppress_rules`, and `tree.exclude_dirs` are additive.
The built-in directory exclusions (`.git`, `target`, `node_modules`, `.venv`,
`vendor`) always remain active during recursive traversal.

Resource locations are intentionally separate from project policy. Use
`ORTHOS_MORPH_CACHE`, `ORTHOS_HOME`, `--morph-lexicon`, and `--rules` for
morphology/rule-corpus placement rather than committing machine-specific paths
to `.orthos.yaml`.

## Snapshot-safe Git gates

`check-tree --staged` and `check-tree --changed-from REF` bind auto-discovered
`.orthos.yaml` to the same Git snapshot as the selected text. If the local
working-tree policy differs from the index/`HEAD` policy, Orthos fails closed.
Use explicit `--config PATH` only for an intentional policy override, or
`--no-config` to disable project policy.

## CI example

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

The diagnostics are still printed before exit status `2`, so CI logs contain
the complete findings rather than only a failing status.
