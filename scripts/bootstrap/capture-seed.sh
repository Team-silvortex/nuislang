#!/usr/bin/env bash
# Installed beside a frozen nuisc by check-frontend-generations.sh. Cargo's
# production build script still invokes its seed normally and consumes its LLVM.
set -euo pipefail
lane=$(cd "$(dirname "$0")" && pwd)
if [[ $# -ne 5 || $1 != compile || $4 != --packaging-mode || $5 != native-cpu-llvm ]]; then
    echo "unexpected compiler seed invocation: $*" >&2
    exit 1
fi
module=$(basename "$2" .ns)
[[ $module == "$3" && $module != */* ]] || exit 1
# A frozen compiler may have outlived the checkout it was built in.
registry="$(dirname "$2")/../../../nustar-packages"
if [[ ! -f nustar-packages/index.toml || ! nustar-packages -ef "$registry" ]]; then
    echo "seed scratch directory lacks the current checkout's NuStar packages" >&2
    exit 1
fi
receipt="$lane/receipts/$module"
mkdir "$receipt" # A second manufacture of the same component is not a cold single pass.
if ! NUISC_TRACE_TOKEN_HEX=1 "$lane/nuisc" "$@" >"$receipt/log" 2>&1; then
    cat "$receipt/log" >&2
    exit 1
fi
grep -q '^compile_cache: miss ' "$receipt/log" || { echo "not a cold seed compile: $module" >&2; exit 1; }
for file in "$module".{source.ns,tokens.txt,ast.txt,nir.txt,yir,ll} nuis.compiler-stage-handoff.toml; do
    cp "$3/$file" "$receipt/$file"
done
cat "$receipt/log"
