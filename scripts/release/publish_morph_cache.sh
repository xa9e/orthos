#!/usr/bin/env bash
set -euo pipefail

usage() {
  cat <<'EOF'
Usage: scripts/release/publish_morph_cache.sh <assets-dir> [tag]

Environment:
  GH_REPO  GitHub repository in OWNER/REPO form (default: xa9e/orthos)

The tag must already exist locally and on origin. The assets directory must be
created by package_morph_cache.py and contain RELEASE_NOTES.md, SHA256SUMS, the
manifest, and all three RLM2/RLI3/RLL1 zstd assets.
EOF
}

if [[ $# -lt 1 || $# -gt 2 ]]; then
  usage >&2
  exit 2
fi

assets_dir=$(cd "$1" && pwd)
tag=${2:-morph-cache-v2}
repo=${GH_REPO:-xa9e/orthos}

required=(
  RELEASE_NOTES.md
  SHA256SUMS
  opencorpora-morph-cache-v2.manifest.json
  opencorpora.rlm2.bincache.zst
  opencorpora.rli3.idx.zst
  opencorpora.rll1.lidx.zst
)
for name in "${required[@]}"; do
  if [[ ! -f "$assets_dir/$name" ]]; then
    echo "missing release file: $assets_dir/$name" >&2
    exit 1
  fi
done

command -v gh >/dev/null || { echo "gh is required" >&2; exit 1; }
command -v zstd >/dev/null || { echo "zstd is required" >&2; exit 1; }
command -v sha256sum >/dev/null || { echo "sha256sum is required" >&2; exit 1; }

gh auth status --hostname github.com >/dev/null

git rev-parse --verify "refs/tags/$tag" >/dev/null
if [[ -z $(git ls-remote --tags origin "refs/tags/$tag") ]]; then
  echo "tag $tag is not present on origin; run: git push origin refs/tags/$tag" >&2
  exit 1
fi

(
  cd "$assets_dir"
  sha256sum -c SHA256SUMS
  zstd -t opencorpora.rlm2.bincache.zst
  zstd -t opencorpora.rli3.idx.zst
  zstd -t opencorpora.rll1.lidx.zst
)

if gh release view "$tag" --repo "$repo" >/dev/null 2>&1; then
  gh release edit "$tag" \
    --repo "$repo" \
    --verify-tag \
    --title "OpenCorpora morphology cache v2" \
    --notes-file "$assets_dir/RELEASE_NOTES.md" \
    --latest
else
  gh release create "$tag" \
    --repo "$repo" \
    --verify-tag \
    --title "OpenCorpora morphology cache v2" \
    --notes-file "$assets_dir/RELEASE_NOTES.md" \
    --latest
fi

gh release upload "$tag" \
  --repo "$repo" \
  --clobber \
  "$assets_dir/opencorpora.rlm2.bincache.zst" \
  "$assets_dir/opencorpora.rli3.idx.zst" \
  "$assets_dir/opencorpora.rll1.lidx.zst" \
  "$assets_dir/opencorpora-morph-cache-v2.manifest.json" \
  "$assets_dir/SHA256SUMS"

gh release view "$tag" --repo "$repo"
