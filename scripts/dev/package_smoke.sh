#!/usr/bin/env bash
set -euo pipefail

PROJECT_ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$PROJECT_ROOT"

version=$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml", "rb"))["package"]["version"])')
package_dir=${1:-"$PROJECT_ROOT/target/package/orthos-$version"}
if [[ ! -f "$package_dir/Cargo.toml" ]]; then
  echo "package source directory is missing: $package_dir (run cargo package first)" >&2
  exit 2
fi

tmp=$(mktemp -d "${TMPDIR:-/tmp}/orthos-package-smoke.XXXXXX")
trap 'rm -rf "$tmp"' EXIT
install_root="$tmp/install"
run_dir="$tmp/run"
mkdir -p "$run_dir"

cargo install --path "$package_dir" --locked --root "$install_root" --force >/dev/null
bin="$install_root/bin/orthos"
[[ -x "$bin" ]]

(
  cd "$run_dir"
  "$bin" --version
  "$bin" validate >/dev/null
  "$bin" machine-info > machine-info.json
  "$bin" protocol-schema > protocol-schema.json
  "$bin" config-schema > config-schema.json
  "$bin" init >/dev/null
  "$bin" config-status --format json > config-status.json
)

cmp "$package_dir/data/protocol/orthos-machine-v1.schema.json" "$run_dir/protocol-schema.json"
cmp "$package_dir/data/config/orthos-config.schema.json" "$run_dir/config-schema.json"

python3 - \
  "$run_dir/machine-info.json" \
  "$run_dir/protocol-schema.json" \
  "$run_dir/config-schema.json" \
  "$run_dir/config-status.json" <<'PY'
import json
import sys

info = json.load(open(sys.argv[1], encoding="utf-8"))
machine_schema = json.load(open(sys.argv[2], encoding="utf-8"))
config_schema = json.load(open(sys.argv[3], encoding="utf-8"))
config_status = json.load(open(sys.argv[4], encoding="utf-8"))
assert info["machine_contract_version"] == 1
assert info["interfaces"]["check_jsonl"]["protocol_version"] == 1
assert machine_schema["$id"] == "urn:orthos:schema:machine:v1"
assert config_schema["$id"] == "urn:orthos:schema:project-config:v1"
assert config_status["loaded"] is True
assert config_status["config"]["version"] == 1
PY

demo="$package_dir/data/lexicon/demo_morph.tsv"
[[ -f "$demo" ]]
set +e
(
  cd "$run_dir"
  "$bin" morph-status \
    --morph-lexicon "$demo" \
    --format json \
    --require-production \
    > demo-status.json 2> demo-status.err
)
demo_rc=$?
set -e
[[ "$demo_rc" -eq 1 ]]
python3 - "$run_dir/demo-status.json" <<'PY'
import json
import sys

status = json.load(open(sys.argv[1], encoding="utf-8"))
assert status["backend"] == "demo-explicit"
assert status["production_ready"] is False
PY

printf '%s\n' '{"version":1,"id":"package-smoke","text":"Я незнаю."}' | \
  "$bin" check-jsonl --no-config --morph-lexicon "$demo" > "$run_dir/stream.jsonl"
python3 - "$run_dir/stream.jsonl" <<'PY'
import json
import sys

response = json.loads(open(sys.argv[1], encoding="utf-8").read())
assert response["version"] == 1
assert response["id"] == "package-smoke"
assert response["issues"]
PY

echo "package smoke: ok ($bin)"
