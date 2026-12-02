#!/usr/bin/env bash
# Compare two built compilers without sharing project caches or rebuilding Cargo.
set -euo pipefail
if [[ $# -lt 2 || $# -gt 3 || ( $# -eq 3 && $3 != --showcase-window ) ]]; then
    echo "usage: bash scripts/check-token-hex-bootstrap.sh STAGE0 CANDIDATE [--showcase-window]" >&2
    exit 2
fi
root=$(cd "$(dirname "$0")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
name=argv_runtime_demo
demo="$root/examples/projects/tooling/$name"
marker='token-handoff: completed nuis/token_record_chunk_v1'

cold_compile() {
    local compiler=$1 dir=$2
    shift 2
    if ! NUISC_TRACE_TOKEN_HEX=1 "$compiler" compile "$dir/project" "$dir/out" "$@" >"$dir/log" 2>&1; then
        cat "$dir/log" >&2
        return 1
    fi
    grep -q '^compile_cache: miss ' "$dir/log" || { echo "not a cold build: $dir" >&2; return 1; }
}

require_native() {
    grep -Fxq "$marker" "$1/log" || { echo "no native encoder invocation: $1" >&2; return 1; }
}

build() {
    local compiler=$1 lane=$2 dir="$work/$2"
    mkdir -p "$dir/project"
    cp "$demo/main.ns" "$demo/nuis.toml" "$dir/project/"
    cold_compile "$compiler" "$dir"
    if [[ "$lane" == candidate* ]]; then
        require_native "$dir"
    elif grep -q '^token-handoff:' "$dir/log"; then
        echo "rollback compiler unexpectedly used the Nuis encoder" >&2
        return 1
    fi
    "$compiler" verify-build-manifest "$dir/out/nuis.build.manifest.toml" >/dev/null
    "$dir/out/$name" token-smoke
}

build "$2" candidate-a
build "$2" candidate-b
build "$1" rollback
for file in "$name".{source.ns,tokens.txt,ast.txt,nir.txt,yir} nuis.compiler-stage-handoff.toml; do
    cmp "$work/rollback/out/$file" "$work/candidate-a/out/$file"
    cmp "$work/candidate-a/out/$file" "$work/candidate-b/out/$file"
done
echo "token-hex: two cold native writes and one stage0 rollback; handoffs identical; three CLIs ran"

if [[ ${3:-} == --showcase-window ]]; then
    demo="$root/examples/projects/domains/ns_nova_image_showcase"
    dir="$work/showcase-window"
    mkdir -p "$dir/project"
    cp "$demo"/*.ns "$demo"/*.toml "$dir/project/"
    cold_compile "$2" "$dir" --packaging-mode native-session-aot-bundle:window
    require_native "$dir"
    "$1" verify-build-manifest "$dir/out/nuis.build.manifest.toml" >/dev/null
    echo "token-hex: strict showcase window cold build verified by stage0 (no GPU execution)"
fi
