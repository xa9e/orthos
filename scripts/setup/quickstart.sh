#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
PROJECT_ROOT=$(cd -- "$SCRIPT_DIR/../.." && pwd)
CALLER_CWD=$(pwd -P)
DEMO_ONLY=false
RUN_SMOKE=true
LINK_DIR=""
MORPH_VERSION=${ORTHOS_MORPH_CACHE_VERSION:-morph-cache-v2}

usage() {
  cat <<'USAGE'
Build Orthos, prepare morphology, and run a smoke check.

Usage:
  scripts/setup/quickstart.sh [--demo] [--no-smoke] [--link | --link-dir DIR]

Options:
  --demo          Skip the OpenCorpora download and use the small demo lexicon.
  --no-smoke      Build/setup only; do not check examples/bad.txt at the end.
  --link           Symlink `orthos` into ~/.local/bin after setup.
  --link-dir DIR   Symlink `orthos` into DIR after setup.
  -h, --help      Show this help.
USAGE
}

while (($#)); do
  case "$1" in
    --demo)
      DEMO_ONLY=true
      shift
      ;;
    --no-smoke)
      RUN_SMOKE=false
      shift
      ;;
    --link)
      if [[ -z "${HOME:-}" ]]; then
        echo "--link requires HOME to be set; use --link-dir DIR instead" >&2
        exit 2
      fi
      LINK_DIR="$HOME/.local/bin"
      shift
      ;;
    --link-dir)
      if (($# < 2)); then
        echo "--link-dir requires DIR" >&2
        usage >&2
        exit 2
      fi
      LINK_DIR=$2
      shift 2
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "unknown argument: $1" >&2
      usage >&2
      exit 2
      ;;
  esac
done

if [[ -n "$LINK_DIR" ]] && [[ "$LINK_DIR" != /* ]]; then
  LINK_DIR="$CALLER_CWD/$LINK_DIR"
fi

if [[ -n "$LINK_DIR" ]]; then
  link_path="$LINK_DIR/orthos"
  if [[ -e "$link_path" ]] && [[ ! -L "$link_path" ]]; then
    echo "refusing to replace non-symlink: $link_path" >&2
    exit 2
  fi
fi

command -v cargo >/dev/null || {
  echo "required tool is missing: cargo" >&2
  exit 2
}

cd "$PROJECT_ROOT"
echo "==> building Orthos (release)"
# Keep the binary under this checkout so it discovers the matching rules and
# dictionary even when Cargo uses a shared target directory by default.
TARGET_DIR="$PROJECT_ROOT/target"
cargo build --release --locked --target-dir "$TARGET_DIR"
ORTHOS="$TARGET_DIR/release/orthos"

if [[ "$DEMO_ONLY" == true ]]; then
  echo "==> debug-only demo lexicon (not suitable for production proofreading)"
  MORPH_ARGS=(--morph-lexicon "$PROJECT_ROOT/data/lexicon/demo_morph.tsv")
  echo "==> verifying embedded/checkout rules and demo morphology"
  "$ORTHOS" doctor --no-config "${MORPH_ARGS[@]}"
else
  echo "==> preparing OpenCorpora production morphology"
  MORPH_INSTALL_ARGS=(
    --dest "$PROJECT_ROOT/data/lexicon"
    --version "$MORPH_VERSION"
  )
  if [[ -n "${ORTHOS_MORPH_CACHE_BASE_URL:-}" ]]; then
    MORPH_INSTALL_ARGS+=(--base-url "$ORTHOS_MORPH_CACHE_BASE_URL")
  fi
  if ! "$ORTHOS" morph-install "${MORPH_INSTALL_ARGS[@]}"; then
    echo "OpenCorpora setup failed. Use --demo only for a debug smoke test; production checks need the full dictionary." >&2
    exit 1
  fi
  echo "==> verifying rules and production morphology"
  "$ORTHOS" doctor --no-config \
    --require-production \
    --require-indexes \
    --require-release "$MORPH_VERSION"
  MORPH_ARGS=()
fi

if [[ "$RUN_SMOKE" == true ]]; then
  echo "==> checking examples/bad.txt with the strict profile"
  "$ORTHOS" check "$PROJECT_ROOT/examples/bad.txt" \
    --no-config \
    --profile strict \
    "${MORPH_ARGS[@]}"
fi

if [[ -n "$LINK_DIR" ]]; then
  mkdir -p "$LINK_DIR"
  ln -sfn "$ORTHOS" "$LINK_DIR/orthos"
  "$LINK_DIR/orthos" validate >/dev/null
  printf 'Linked command: %s\n' "$LINK_DIR/orthos"
  case ":${PATH:-}:" in
    *":$LINK_DIR:"*) ;;
    *) printf 'Note: add %s to PATH to invoke orthos by name.\n' "$LINK_DIR" ;;
  esac
fi

printf '\nOrthos is ready: %s\n' "$ORTHOS"
printf "For this shell: export PATH=%q:\"\$PATH\"\n" "$TARGET_DIR/release"
printf 'Example for another project: %q check /path/to/document.md\n' "$ORTHOS"
