#!/usr/bin/env bash
set -euo pipefail

if [[ $# != 1 || -z "$1" ]]; then
  echo "usage: bash scripts/stage-site.sh NEW_DIRECTORY" >&2
  exit 2
fi

root="$(cd "$(dirname "$0")/.." && pwd)"
out="$1"
# Refuse to overwrite an existing site or mix in an old release.
mkdir -p -- "$(dirname "$out")"
mkdir -- "$out"
mkdir "$out/nuis-logo"
cp "$root/nuis-logo/Nuis_Logo.svg" "$root/nuis-logo/Nuis_Social.png" "$out/nuis-logo/"
cp "$root/site/site.css" "$root/site/orbit.js" "$root/site/examples.js" "$out/"
for page in "$root/site/index.html" "$root/site"/*-[0-9]*.html; do
  # Keep assets inside the publication root, including on a project subpath.
  sed 's|"\.\./nuis-logo/|"nuis-logo/|g' "$page" > "$out/${page##*/}"
done
