#!/usr/bin/env bash
set -euo pipefail

VERSION="${ORTHOS_MORPH_CACHE_VERSION:-morph-cache-v2}"
DEST="${ORTHOS_MORPH_CACHE_DEST:-data/lexicon}"
CACHE_DIR="${ORTHOS_MORPH_DOWNLOAD_CACHE:-.cache/${VERSION}}"
BASE_URL="${ORTHOS_MORPH_CACHE_BASE_URL:-https://github.com/xa9e/orthos/releases/download/${VERSION}}"

usage() {
  cat <<'USAGE'
Install Orthos production morphology cache with checksum verification.

Usage: scripts/setup/install_morph_cache.sh [--dest DIR] [--version TAG] [--cache-dir DIR]

Environment overrides:
  ORTHOS_MORPH_CACHE_DEST
  ORTHOS_MORPH_CACHE_VERSION
  ORTHOS_MORPH_DOWNLOAD_CACHE
  ORTHOS_MORPH_CACHE_BASE_URL
USAGE
}

while (($#)); do
  case "$1" in
    --dest) DEST=${2:?--dest requires DIR}; shift 2 ;;
    --version) VERSION=${2:?--version requires TAG}; BASE_URL="https://github.com/xa9e/orthos/releases/download/${VERSION}"; shift 2 ;;
    --cache-dir) CACHE_DIR=${2:?--cache-dir requires DIR}; shift 2 ;;
    -h|--help) usage; exit 0 ;;
    *) echo "unknown argument: $1" >&2; usage >&2; exit 2 ;;
  esac
done

for tool in curl sha256sum zstd; do
  command -v "$tool" >/dev/null || { echo "required tool is missing: $tool" >&2; exit 2; }
done

mkdir -p "$DEST" "$CACHE_DIR"
assets=(
  opencorpora.rlm2.bincache.zst
  opencorpora.rli3.idx.zst
  opencorpora.rll1.lidx.zst
  SHA256SUMS
)
for asset in "${assets[@]}"; do
  tmp="$CACHE_DIR/.${asset}.part"
  echo "fetching ${asset}" >&2
  curl -fL --retry 3 --retry-delay 1 -o "$tmp" "$BASE_URL/$asset"
  mv -f "$tmp" "$CACHE_DIR/$asset"
done

(
  cd "$CACHE_DIR"
  grep -E ' (opencorpora\.rlm2\.bincache\.zst|opencorpora\.rli3\.idx\.zst|opencorpora\.rll1\.lidx\.zst)$' SHA256SUMS > SHA256SUMS.selected
  sha256sum -c SHA256SUMS.selected
)

install_one() {
  local source=$1 target=$2
  local tmp="$DEST/.${target}.part"
  zstd -q -d -f "$CACHE_DIR/$source" -o "$tmp"
  mv -f "$tmp" "$DEST/$target"
}
install_one opencorpora.rlm2.bincache.zst opencorpora.bincache
install_one opencorpora.rli3.idx.zst opencorpora.bincache.idx
install_one opencorpora.rll1.lidx.zst opencorpora.bincache.lidx

printf 'installed morphology cache: %s/opencorpora.bincache\n' "$DEST"
printf 'verify with: orthos morph-status --require-production\n'
