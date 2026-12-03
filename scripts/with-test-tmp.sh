#!/usr/bin/env bash
# Give test fixtures a per-invocation lifetime without changing Cargo's cache.
set -euo pipefail
if [[ $# -eq 0 ]]; then
    echo "usage: bash scripts/with-test-tmp.sh COMMAND [ARGS...]" >&2
    exit 2
fi
parent=$(cd -P -- "${TMPDIR:-/tmp}" && pwd)
scratch=$(mktemp -d "$parent/nuis-test.XXXXXXXX")
trap 'rm -rf -- "$scratch"' EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
TMPDIR="$scratch" TEMP="$scratch" TMP="$scratch" "$@"
