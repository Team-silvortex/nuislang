#!/usr/bin/env bash
# A second open cannot accidentally succeed with newer entry bytes.
set -euo pipefail
if [[ $# -lt 2 ]]; then
    echo "usage: bash scripts/bootstrap/check-entry-snapshot.sh STAGE0 CANDIDATE ..." >&2
    exit 2
fi
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
entry="$work/main.ns"
feeder=
cleanup() {
    if [[ -n $feeder && -p $entry ]]; then
        kill "$feeder" 2>/dev/null || true
        wait "$feeder" 2>/dev/null || true
    fi
    rm -rf "$work"
}
trap cleanup EXIT
printf '%s\n' 'name = "snapshot"' 'entry = "main.ns"' 'modules = ["main.ns"]' >"$work/nuis.toml"

lane=0
for compiler in "$@"; do
    mkfifo "$entry"
    # The shell opens the FIFO before entering the subshell. Unlink it
    # before sending any bytes, while the compiler holds the only reader.
    (
        rm "$entry"
        cat "$here/fixtures/arithmetic_ops.ns"
    ) >"$entry" &
    feeder=$!
    if ! NUISC_TRACE_TOKEN_HEX=1 "$compiler" dump-nir "$work" >"$work/out" 2>"$work/log"; then
        cat "$work/log" >&2
        exit 1
    fi
    [[ ! -p $entry ]] || { echo "compiler skipped the entry" >&2; exit 1; }
    wait "$feeder"
    feeder=
    sed -n '/^nir mod /,$p' "$work/out" >"$work/$lane.nir"
    grep -Eq '^[[:space:]]+return 23$' "$work/$lane.nir" || {
        echo "entry-snapshot: expected folded return 23 from $compiler" >&2; exit 1
    }
    if [[ $lane == 0 ]]; then
        if grep -Fq 'expression-parse: selected nuis/' "$work/log"; then
            echo "entry-snapshot: expected a Rust stage0 reference" >&2; exit 1
        fi
    else
        grep -Fq 'expression-parse: selected nuis/infix_step_v1 reduce-tighter' "$work/log" || {
            echo "entry-snapshot: missing Nuis reduction from $compiler" >&2; exit 1
        }
        cmp "$work/0.nir" "$work/$lane.nir"
    fi
    lane=$((lane + 1))
done
echo "entry-snapshot: $lane compilers lowered one read each to identical NIR returning 23"
