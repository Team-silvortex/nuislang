#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd -P "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
if [ "$#" -ne 0 ]; then
  echo 'Usage: scripts/disk-audit.sh (read-only, current workspace only)' >&2
  exit 2
fi
echo '== Workspace filesystem =='
df -h "$ROOT_DIR"
echo '== Largest workspace directories =='
du -h -d 2 "$ROOT_DIR" | sort -h | tail -30
echo '== Cargo dependency storage (allocated KiB, not deletion candidates) =='
for profile in debug release; do
  dir="$ROOT_DIR/target/$profile"
  if [ -L "$ROOT_DIR/target" ] || [ -L "$dir" ] || [ -L "$dir/deps" ] || [ ! -d "$dir/deps" ]; then
    continue
  fi
  # One du per profile counts hard links once. Classify direct children
  # only: a nested directory already includes the space of its contents.
  (
    cd "$dir/deps"
    du -ak . | awk -F/ -v profile="$profile" '
      NF == 2 && $1 ~ /^[[:space:]]*[0-9]+[[:space:]]+\.$/ {
        if (/\.(rlib|a|lib|so|dylib|dll)$/) libraries += $1
        else if (/\.(o|obj)$/) objects += $1
        else if (/\.(rmeta|d)$/) metadata += $1
        else other += $1
      }
      END {
        printf "target/%s/deps: libraries=%d objects=%d metadata=%d other=%d\n",
          profile, libraries, objects, metadata, other
      }'
  )
done
echo '== Regeneratable workspace outputs =='
bash "$ROOT_DIR/scripts/disk-clean-safe.sh" --build-binaries --test-objects
echo 'Use disk-clean-safe.sh --build-binaries --test-objects --verbose to inspect candidate paths.'
