#!/usr/bin/env bash
# Manufacture two generations in a single Cargo target tree, keeping the seeds
# immutable and all evidence private to this run.
set -euo pipefail
if [[ $# -gt 1 || ( $# -eq 1 && $1 != --showcase-window && $1 != --showcase-window-live && $1 != --showcase-window-reject-live && $1 != --showcase-window-disconnect-live && $1 != --showcase-window-completion-live && $1 != --showcase-image && $1 != --showcase-image-live ) ]]; then
    echo "usage: bash scripts/check-frontend-generations.sh [--showcase-window|--showcase-window-live|--showcase-window-reject-live|--showcase-window-disconnect-live|--showcase-window-completion-live|--showcase-image|--showcase-image-live]" >&2
    exit 2
fi
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
command -v jq >/dev/null || { echo "jq is required to locate Cargo's actual binary" >&2; exit 1; }
work=$(mktemp -d)
export CARGO_INCREMENTAL=0
unset NUISC_TOKEN_HEX_STAGE0
restore=0
cleanup() {
    local rc=$?
    unset NUISC_TOKEN_HEX_STAGE0
    if [[ $restore == 1 ]]; then
        if ! cargo build --locked -j1 -p nuisc --bin nuisc; then
            echo "failed to restore default build; frozen Rust stage0 retained in $work/stage0" >&2
            exit 1
        fi
    fi
    rm -rf "$work"
    exit "$rc"
}
trap cleanup EXIT

freeze_build() {
    local dest=$1 binary
    mkdir -p "$dest/receipts"
    cargo build --locked -j1 -p nuisc --bin nuisc --message-format=json-render-diagnostics >"$work/cargo.jsonl"
    binary=$(jq -ser 'map(select(.reason == "compiler-artifact" and .target.name == "nuisc" and .executable != null)) | if length == 1 then .[0].executable else error("expected one nuisc binary") end' "$work/cargo.jsonl")
    cp "$binary" "$dest/nuisc"
    cp scripts/bootstrap/capture-seed.sh "$dest/seed"
    chmod +x "$dest/seed"
}
freeze_build "$work/stage0"
restore=1
NUISC_TOKEN_HEX_STAGE0="$work/stage0/seed" freeze_build "$work/gen1"
NUISC_TOKEN_HEX_STAGE0="$work/gen1/seed" freeze_build "$work/gen2"

count=0
for source in tools/nuisc/components/*.ns; do
    name=$(basename "$source" .ns)
    base="$work/stage0/receipts/$name"
    native="$work/gen1/receipts/$name"
    if [[ ! -f "$base/log" || ! -f "$native/log" ]]; then
        echo "missing seed invocation for $name" >&2
        exit 1
    fi
    if grep -Eq '^(token-(scan|decode|handoff)|(expression|statement)-parse):' "$base/log"; then
        echo "stage0 unexpectedly used Nuis frontend components for $name" >&2
        exit 1
    fi
    for marker in 'token-scan: selected nuis/ascii_identifier_span_v1' \
        'token-scan: selected nuis/ascii_symbol_v1 symbol' \
        'token-scan: selected nuis/ascii_symbol_v1 arrow' \
        'token-handoff: verified nuis/token_record_chunk_v1 header' \
        'token-handoff: completed nuis/token_record_chunk_v1'; do
        grep -Fxq "$marker" "$native/log" || { echo "missing seed evidence for $name: $marker" >&2; exit 1; }
    done
    if [[ $name == ascii_identifier ]]; then
        grep -Fxq 'expression-parse: selected nuis/unary_op_v1 not' "$native/log" || {
            echo "missing native logical negation while manufacturing $name" >&2; exit 1;
        }
    fi
    if [[ $name == token_hex ]]; then
        grep -Fxq 'expression-parse: selected nuis/unary_op_v1 neg' "$native/log" || {
            echo "missing native numeric negation while manufacturing $name" >&2; exit 1;
        }
    fi
    if [[ $name == comparison_op ]]; then
        for kind in word number symbol quote space line doc; do
            grep -Fxq "token-scan: selected nuis/ascii_token_start_v1 $kind" "$native/log" || {
                echo "missing native token start $kind while manufacturing $name" >&2; exit 1;
            }
        done
        for step in bare call type-args restore; do
            grep -Fxq "expression-parse: selected nuis/name_suffix_v1 $step" "$native/log" || {
                echo "missing native name suffix step $step while manufacturing $name" >&2; exit 1;
            }
        done
        for width in 1 2; do
            grep -Fxq "expression-parse: selected nuis/comparison_op_v1 width=$width" "$native/log" || {
                echo "missing native comparison of width $width while manufacturing $name" >&2; exit 1;
            }
        done
        for op in xor add sub mul div rem; do
            grep -Fxq "expression-parse: selected nuis/arithmetic_op_v1 $op" "$native/log" || {
                echo "missing native $op while manufacturing $name" >&2; exit 1;
            }
        done
    fi
    if [[ $name == equality_op ]]; then
        for op in eq ne; do
            grep -Fxq "expression-parse: selected nuis/equality_op_v1 $op" "$native/log" || {
                echo "missing native $op while manufacturing $name" >&2; exit 1;
            }
        done
        for op in assign add sub mul div rem; do
            grep -Fxq "statement-parse: selected nuis/assignment_op_v1 $op" "$native/log" || {
                echo "missing native assignment $op while manufacturing $name" >&2; exit 1;
            }
        done
    fi
    if [[ $name == logical_op ]]; then
        for op in and or; do
            grep -Fxq "expression-parse: selected nuis/logical_op_v1 $op" "$native/log" || {
                echo "missing native $op while manufacturing $name" >&2; exit 1;
            }
        done
    fi
    for file in "$name".{source.ns,tokens.txt,ast.txt,nir.txt,yir,ll} nuis.compiler-stage-handoff.toml; do
        cmp "$base/$file" "$native/$file"
    done
    echo "frontend-generations: $name: both seed calls cold, canonical handoff and LLVM identical"
    count=$((count + 1))
done
for gen in gen1 gen2; do
    echo "frontend-generations: verifying $gen applications against Rust stage0"
    bash scripts/check-token-hex-bootstrap.sh "$work/stage0/nuisc" "$work/$gen/nuisc" "$@"
done
echo "frontend-generations: verified $count components and both candidates; restoring default compiler"
