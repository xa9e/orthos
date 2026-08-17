#!/usr/bin/env bash
set -euo pipefail

if [[ -n "${ORTHOS_INSTALLER_PROJECT_ROOT:-}" ]]; then
  PROJECT_ROOT=$ORTHOS_INSTALLER_PROJECT_ROOT
else
  script_path=${BASH_SOURCE[0]}
  case "$script_path" in
    */*) script_dir=${script_path%/*} ;;
    *) script_dir=. ;;
  esac
  SCRIPT_DIR=$(cd -- "$script_dir" && pwd)
  PROJECT_ROOT=$(cd -- "$SCRIPT_DIR/../.." && pwd)
fi

VERSION="${ORTHOS_MORPH_CACHE_VERSION:-morph-cache-v2}"
DEST="${ORTHOS_MORPH_CACHE_DEST:-}"
CACHE_DIR="${ORTHOS_MORPH_DOWNLOAD_CACHE:-}"
BASE_URL="${ORTHOS_MORPH_CACHE_BASE_URL:-}"
USER_INSTALL=false
DEST_FROM_OPTION=false
CHECK_TOOLS_ONLY=false

usage() {
  cat <<'USAGE'
Install the checksum-verified OpenCorpora morphology cache used by Orthos.

Usage:
  scripts/setup/install_morph_cache.sh [OPTIONS]

Options:
  --dest DIR       Install the decompressed cache into DIR.
  --user           Install into the per-user data directory for detached binaries.
  --version TAG    GitHub release tag (default: morph-cache-v2).
  --cache-dir DIR  Keep downloaded compressed assets in DIR for reuse.
  --base-url URL   Download assets from URL instead of the GitHub release.
  --check-tools    Verify installer prerequisites without downloading anything.
  -h, --help       Show this help.

Environment overrides:
  ORTHOS_MORPH_CACHE_DEST
  ORTHOS_MORPH_CACHE_VERSION
  ORTHOS_MORPH_DOWNLOAD_CACHE
  ORTHOS_MORPH_CACHE_BASE_URL

The default destination and download cache are anchored to the Orthos checkout,
so this script can be invoked from any current working directory.
USAGE
}

require_value() {
  local option=$1 count=$2
  if ((count < 2)); then
    echo "$option requires a value" >&2
    usage >&2
    exit 2
  fi
}

while (($#)); do
  case "$1" in
    --dest)
      require_value "$1" "$#"
      DEST=$2
      DEST_FROM_OPTION=true
      shift 2
      ;;
    --user)
      USER_INSTALL=true
      shift
      ;;
    --version)
      require_value "$1" "$#"
      VERSION=$2
      shift 2
      ;;
    --cache-dir)
      require_value "$1" "$#"
      CACHE_DIR=$2
      shift 2
      ;;
    --base-url)
      require_value "$1" "$#"
      BASE_URL=$2
      shift 2
      ;;
    --check-tools)
      CHECK_TOOLS_ONLY=true
      shift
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

case "$VERSION" in
  ""|*[!A-Za-z0-9._-]*)
    echo "invalid morphology release tag: $VERSION" >&2
    exit 2
    ;;
esac

if [[ "$USER_INSTALL" == true ]]; then
  if [[ "$DEST_FROM_OPTION" == true ]] || [[ -n "${ORTHOS_MORPH_CACHE_DEST:-}" ]]; then
    echo "--user cannot be combined with --dest or ORTHOS_MORPH_CACHE_DEST" >&2
    exit 2
  fi
  if [[ -n "${XDG_DATA_HOME:-}" && "$XDG_DATA_HOME" == /* ]]; then
    user_data_home=$XDG_DATA_HOME
  elif [[ -n "${HOME:-}" ]]; then
    user_data_home="$HOME/.local/share"
  else
    echo "--user requires XDG_DATA_HOME or HOME" >&2
    exit 2
  fi
  DEST="$user_data_home/orthos/lexicon"
  if [[ -z "$CACHE_DIR" ]]; then
    if [[ -n "${XDG_CACHE_HOME:-}" && "$XDG_CACHE_HOME" == /* ]]; then
      CACHE_DIR="$XDG_CACHE_HOME/orthos/$VERSION"
    elif [[ -n "${HOME:-}" ]]; then
      CACHE_DIR="$HOME/.cache/orthos/$VERSION"
    fi
  fi
fi

if [[ -z "$DEST" ]]; then
  DEST="$PROJECT_ROOT/data/lexicon"
fi
if [[ -z "$CACHE_DIR" ]]; then
  CACHE_DIR="$PROJECT_ROOT/.cache/$VERSION"
fi
if [[ -z "$BASE_URL" ]]; then
  BASE_URL="https://github.com/xa9e/orthos/releases/download/$VERSION"
fi

required_tools=(curl zstd awk head mktemp mv od dd wc tr mkdir rm cat)
for tool in "${required_tools[@]}"; do
  command -v "$tool" >/dev/null || {
    echo "required tool is missing: $tool" >&2
    exit 2
  }
done

if [[ -n "${ORTHOS_SHA256_TOOL:-}" ]]; then
  case "$ORTHOS_SHA256_TOOL" in
    sha256sum|shasum|openssl) SHA256_TOOL=$ORTHOS_SHA256_TOOL ;;
    *) echo "unsupported ORTHOS_SHA256_TOOL: $ORTHOS_SHA256_TOOL" >&2; exit 2 ;;
  esac
  command -v "$SHA256_TOOL" >/dev/null || {
    echo "configured SHA-256 tool is missing: $SHA256_TOOL" >&2
    exit 2
  }
elif command -v sha256sum >/dev/null; then
  SHA256_TOOL=sha256sum
elif command -v shasum >/dev/null; then
  SHA256_TOOL=shasum
elif command -v openssl >/dev/null; then
  SHA256_TOOL=openssl
else
  echo "required SHA-256 tool is missing: install sha256sum, shasum, or openssl" >&2
  exit 2
fi

if [[ "$CHECK_TOOLS_ONLY" == true ]]; then
  printf 'morphology installer prerequisites: ready (sha256=%s)\n' "$SHA256_TOOL"
  exit 0
fi

sha256_file() {
  case "$SHA256_TOOL" in
    sha256sum) sha256sum "$1" | awk '{print $1}' ;;
    shasum) shasum -a 256 "$1" | awk '{print $1}' ;;
    openssl) openssl dgst -sha256 "$1" | awk '{print $NF}' ;;
  esac
}

mkdir -p "$DEST" "$CACHE_DIR"

assets=(
  opencorpora.rlm2.bincache.zst
  opencorpora.rli3.idx.zst
  opencorpora.rll1.lidx.zst
)

fetch() {
  local url=$1 output=$2 tmp
  tmp=$(mktemp "${output}.part.XXXXXX")
  echo "downloading ${output##*/}" >&2
  curl_args=(-fL --retry 3 --retry-delay 1 --connect-timeout 15)
  if [[ -t 2 ]]; then
    curl_args+=(--progress-bar)
  else
    curl_args+=(-sS)
  fi
  if ! curl "${curl_args[@]}" --output "$tmp" "$url"; then
    rm -f "$tmp"
    return 1
  fi
  mv -f "$tmp" "$output"
}

checksum_file="$CACHE_DIR/SHA256SUMS"
fetch "$BASE_URL/SHA256SUMS" "$checksum_file"

for asset in "${assets[@]}"; do
  expected=$(awk -v asset="$asset" '$2 == asset && $1 ~ /^[[:xdigit:]]{64}$/ { print $1; exit }' "$checksum_file")
  if [[ -z "$expected" ]]; then
    echo "SHA256SUMS does not contain a checksum for $asset" >&2
    exit 1
  fi
  cached="$CACHE_DIR/$asset"

  if [[ -f "$cached" ]] && [[ $(sha256_file "$cached") == "$expected" ]]; then
    echo "using verified cached $asset" >&2
    continue
  fi

  fetch "$BASE_URL/$asset" "$cached"
  actual=$(sha256_file "$cached")
  if [[ "$actual" != "$expected" ]]; then
    rm -f "$cached"
    echo "checksum mismatch for $asset" >&2
    echo "expected: $expected" >&2
    echo "actual:   $actual" >&2
    exit 1
  fi
done


echo "decompressing and validating OpenCorpora morphology cache" >&2
stage_dir=$(mktemp -d "$DEST/.opencorpora-install.XXXXXX")
cleanup_stage() {
  rm -rf "$stage_dir"
}
trap cleanup_stage EXIT

stage_one() {
  local source=$1 target=$2 expected_magic=$3
  local staged="$stage_dir/$target"
  zstd -q -d -f "$CACHE_DIR/$source" -o "$staged"
  local actual_magic
  actual_magic=$(head -c 4 "$staged")
  if [[ "$actual_magic" != "$expected_magic" ]]; then
    echo "unexpected format magic for $source: expected $expected_magic" >&2
    exit 1
  fi
}

# Validate the entire release set before replacing any active morphology file.
stage_one opencorpora.rlm2.bincache.zst opencorpora.bincache RLM2
stage_one opencorpora.rli3.idx.zst opencorpora.bincache.idx RLI3
stage_one opencorpora.rll1.lidx.zst opencorpora.bincache.lidx RLL1

read_le_uint() {
  local file=$1 offset=$2 count=$3 value=0 shift=0 byte
  for byte in $(dd if="$file" bs=1 skip="$offset" count="$count" 2>/dev/null | od -An -tu1); do
    value=$((value + (byte << shift)))
    shift=$((shift + 8))
  done
  printf '%s\n' "$value"
}

read_u64_le() {
  read_le_uint "$1" "$2" 8
}

read_u32_le() {
  read_le_uint "$1" "$2" 4
}

primary="$stage_dir/opencorpora.bincache"
form_index="$stage_dir/opencorpora.bincache.idx"
lemma_index="$stage_dir/opencorpora.bincache.lidx"
primary_size=$(wc -c < "$primary" | tr -d '[:space:]')
form_size=$(read_u64_le "$form_index" 4)
form_secs=$(read_u64_le "$form_index" 12)
form_nanos=$(read_u32_le "$form_index" 20)
form_buckets=$(read_u32_le "$form_index" 24)
lemma_size=$(read_u64_le "$lemma_index" 4)
lemma_secs=$(read_u64_le "$lemma_index" 12)
lemma_nanos=$(read_u32_le "$lemma_index" 20)
lemma_buckets=$(read_u32_le "$lemma_index" 24)

if [[ "$form_size" != "$primary_size" ]] \
  || [[ "$lemma_size" != "$primary_size" ]] \
  || [[ "$form_secs" != "$lemma_secs" ]] \
  || [[ "$form_nanos" != "$lemma_nanos" ]] \
  || [[ "$form_buckets" != "65536" ]] \
  || [[ "$lemma_buckets" != "65536" ]]; then
  echo "morphology cache/index headers do not describe the same RLM2 source" >&2
  exit 1
fi

# RLI3/RLL1 intentionally bind to the source cache by size + mtime. Download
# and decompression timestamps are transport metadata, so restore the source
# timestamp recorded in the checksum-verified index headers before activation.
set_exact_mtime() {
  local path=$1 secs=$2 nanos=$3
  printf -v nanos_padded '%09d' "$nanos"
  if [[ "${ORTHOS_FORCE_RUST_MTIME_HELPER:-0}" != "1" ]] \
    && touch -d "@${secs}.${nanos_padded}" "$path" 2>/dev/null; then
    return 0
  fi

  if [[ -n "${ORTHOS_MTIME_HELPER_BIN:-}" ]]; then
    "$ORTHOS_MTIME_HELPER_BIN" __set-mtime "$path" "$secs" "$nanos"
    return 0
  fi

  if [[ "${ORTHOS_DISABLE_RUSTC_MTIME_FALLBACK:-0}" == "1" ]]; then
    echo "exact cache timestamp restoration could not use GNU touch or the Orthos helper binary" >&2
    exit 2
  fi
  command -v rustc >/dev/null || {
    echo "exact cache timestamp restoration needs GNU touch, an Orthos helper binary, or rustc" >&2
    exit 2
  }
  local source="$stage_dir/set_mtime.rs" helper="$stage_dir/set_mtime"
  cat > "$source" <<'RS'
use std::env;
use std::fs::{FileTimes, OpenOptions};
use std::time::{Duration, UNIX_EPOCH};

fn main() -> std::io::Result<()> {
    let mut args = env::args().skip(1);
    let path = args.next().expect("path");
    let secs: u64 = args.next().expect("seconds").parse().expect("seconds");
    let nanos: u32 = args.next().expect("nanoseconds").parse().expect("nanoseconds");
    let modified = UNIX_EPOCH + Duration::new(secs, nanos);
    let file = OpenOptions::new().write(true).open(path)?;
    file.set_times(FileTimes::new().set_modified(modified))
}
RS
  rustc --edition=2021 "$source" -o "$helper"
  "$helper" "$path" "$secs" "$nanos"
}

set_exact_mtime "$primary" "$form_secs" "$form_nanos"

# The primary cache is the commit point. Install both matching indexes first;
# if the process is interrupted early, their embedded cache stamp makes them
# safely stale for the still-active old cache. Move the new primary last.
printf '%s\n' "$VERSION" > "$stage_dir/opencorpora.bincache.version"
mv -f "$stage_dir/opencorpora.bincache.idx" "$DEST/opencorpora.bincache.idx"
mv -f "$stage_dir/opencorpora.bincache.lidx" "$DEST/opencorpora.bincache.lidx"
mv -f "$stage_dir/opencorpora.bincache" "$DEST/opencorpora.bincache"
mv -f "$stage_dir/opencorpora.bincache.version" "$DEST/opencorpora.bincache.version"

cache_path="$DEST/opencorpora.bincache"
printf 'installed OpenCorpora morphology cache: %s\n' "$cache_path"
if [[ "$USER_INSTALL" == true ]]; then
  printf 'per-user cache discovery is automatic for detached/cargo-installed Orthos binaries\n'
fi

verify_with_orthos() {
  local orthos_bin=$1
  local status_args=(
    morph-status
    --morph-lexicon "$cache_path"
    --require-production
  )
  local status_help
  status_help=$("$orthos_bin" morph-status --help 2>/dev/null || true)
  if [[ "$status_help" == *"--require-indexes"* ]]; then
    status_args+=(--require-indexes)
  fi
  "$orthos_bin" "${status_args[@]}"
}

if [[ "${ORTHOS_SKIP_BINARY_VERIFY:-0}" == "1" ]]; then
  :
elif [[ -x "$PROJECT_ROOT/target/release/orthos" ]]; then
  verify_with_orthos "$PROJECT_ROOT/target/release/orthos"
elif [[ -x "$PROJECT_ROOT/target/debug/orthos" ]]; then
  verify_with_orthos "$PROJECT_ROOT/target/debug/orthos"
else
  printf 'verify after building with: cargo run -- morph-status --morph-lexicon %q --require-production --require-indexes\n' "$cache_path"
fi
