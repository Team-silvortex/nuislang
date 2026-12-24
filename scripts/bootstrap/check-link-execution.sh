#!/usr/bin/env bash
# Run the Data graph, not the CPU-only LLVM slice that defers its Data nodes.
set -euo pipefail
if [[ $# -lt 2 ]]; then
    echo "usage: bash scripts/bootstrap/check-link-execution.sh STAGE0 CANDIDATE ..." >&2
    exit 2
fi
root=$(cd "$(dirname "$0")/../.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
unset NUISC_TOKEN_HEX_STAGE0 NUIS_DEVICE_PROBE
# Use Cargo's reported paths even with a private target directory.
cargo build --locked -j1 -p yir-run -p nsld -p nuis-host-runner \
    --message-format=json-render-diagnostics >"$work/tools.jsonl"
tool() {
    jq -ser --arg name "$1" 'map(select(.reason == "compiler-artifact" and
        .target.name == $name and .executable != null)) |
        if length == 1 then .[0].executable else error("missing tool: " + $name) end' "$work/tools.jsonl"
}
runner=$(tool yir-run)
linker=$(tool nsld)
host=$(tool nuis-host-runner)
# shellcheck source=statement-entry.sh
source "$root/scripts/bootstrap/statement-entry.sh"
# shellcheck source=link-statements.sh
source "$root/scripts/bootstrap/link-statements.sh"
# shellcheck source=module-headers.sh
source "$root/scripts/bootstrap/module-headers.sh"

check_graph() {
    local dir=$1 stem=$2
    "$dir/nuisc" dump-yir "$root/scripts/bootstrap/fixtures/$stem.ns" >"$dir/$stem.yir"
    if [[ $lane != 0 ]]; then cmp "$work/0/$stem.yir" "$dir/$stem.yir"; fi
    "$runner" "$dir/$stem.yir" >"$dir/run"
    # Keep effect order and multiplicity, not host ISA or generated node numbers.
    awk '
        /^  effect (data\.|cpu\.print )/ {
            op = $2
            sub(/^  effect [^ ]+ @[^ ]+ \[[^]]+\]: /, "")
            print op, $0
        }
        /^  data_marker_[0-9]+ = / { print $3 }
    ' "$dir/run" >"$dir/observed"
    cmp "$work/$stem.expected" "$dir/observed" || { cat "$dir/observed" >&2; return 1; }
}
printf '%s\n' 'data.output_pipe pipe[output 23]' 'data.input_pipe 23' \
    'data.output_pipe pipe[output 50]' 'data.input_pipe 50' 'cpu.print 51' \
    'marker[link_start]' 'marker[link_next]' >"$work/link_roundtrip.expected"
printf '%s\n' 'data.output_pipe pipe[output 16]' 'data.input_pipe 16' 'cpu.print 8' 'cpu.print 19' \
    'marker[statement_entry]' >"$work/statement_links.expected"

# Change only the CPU import list after both device modules. A malformed
# update must never replace the sealed image we are about to run.
reject_device_update() {
    local dir=$1 fault=$2 expected=$3 rc=0
    awk -v fault="$fault" '
        /^use / && ++imports == 2 {
            if (fault == "missing-semi") sub(/;$/, "")
            if (fault == "split-imports") print "/// End of imports."
            if (fault == "duplicate") print
        }
        { print }
    ' "$dir/device_chain.ns" >"$dir/rejected.ns"
    (unset NUISC_TRACE_TOKEN_HEX; "$dir/nuisc" build-device "$dir/rejected.ns" "$dir/app.nsb") \
        >"$dir/rejected.log" 2>&1 || rc=$?
    printf '%s\n' "$expected" >"$dir/rejected.expected"
    if [[ $rc != 1 ]] || ! cmp "$dir/rejected.expected" "$dir/rejected.log"; then
        echo "wrong device header rejection for $fault in lane $lane (exit $rc)" >&2
        cat "$dir/rejected.log" >&2
        return 1
    fi
    cmp "$dir/committed.nsb" "$dir/app.nsb"
}

check_device() {
    local dir=$1 input value result action
    # build-device finds nsld beside the compiler. Never change the caller's bin directory.
    ln -s "$linker" "$dir/nsld"
    cp "$root/examples/device_chain.ns" "$dir/device_chain.ns"
    if ! NUISC_TRACE_TOKEN_HEX=1 "$dir/nuisc" build-device \
        "$dir/device_chain.ns" "$dir/app.nsb" >"$dir/build.log" 2>&1; then
        cat "$dir/build.log" >&2; return 1
    fi
    cp "$dir/app.nsb" "$dir/committed.nsb"
    reject_device_update "$dir" missing-semi 'expected `;`, found identifier `mod`'
    reject_device_update "$dir" split-imports 'expected `mod`, found identifier `use`'
    reject_device_update "$dir" duplicate 'duplicate device import'
    rm -- "$dir/device_chain.ns" "$dir/rejected.ns" "$dir/committed.nsb"
    # Deliver only the sealed image, never the directory the linker wrote into.
    mkdir "$dir/image"
    mv "$dir/app.nsb" "$dir/image/app.nsb"
    if [[ $lane == 0 ]]; then
        if grep -Fq -e "$link_marker " -e "$statement_entry_marker " -e "$module_header_marker " "$dir/build.log"; then
            echo "link device reference unexpectedly used a candidate" >&2; return 1
        fi
    else
        check_no_unselected_readers "$dir/build.log"
        for action in "${module_header_imports[@]}"; do
            grep -Fxq "$action" "$dir/build.log" || {
                echo "device chain missed $action in lane $lane" >&2; return 1
            }
        done
        grep -Fxq "$statement_entry_marker link" "$dir/build.log"
        for action in name annotation assign output input finish; do
            grep -Fxq "$link_marker $action" "$dir/build.log" || {
                echo "link device build missed $action in lane $lane" >&2; return 1
            }
        done
        cmp "$work/0/image/app.nsb" "$dir/image/app.nsb"
    fi
    for input in 0 6 -2; do
        value=$((11 - input * 7 + 3))
        result=$(cd "$dir/image" && "$host" --invoke-yir --nsb app.nsb --input "$input")
        [[ $result == "input=$input value=$value clock="*".mock.data_commit,"*".delta.submit,"*".delta.data_commit effects=8" ]] || {
            echo "unexpected link result in lane $lane: $result" >&2; return 1
        }
        printf '%s\n' "$result" >>"$dir/results"
    done
    if [[ $lane != 0 ]]; then cmp "$work/0/results" "$dir/results"; fi
}

lane=0
for compiler in "$@"; do
    dir="$work/$lane"
    mkdir "$dir"
    cp "$compiler" "$dir/nuisc"
    check_graph "$dir" link_roundtrip
    check_graph "$dir" statement_links
    check_device "$dir"
    lane=$((lane + 1))
done
echo "module-headers: $lane compilers rejected three device updates without replacing the committed NSB"
echo "link-execution: $lane compilers, markers and Data 23/50 -> 51; identical NSB, host inputs 0/6/-2 -> 14/-28/28"
echo "statement-entry: $lane compilers, marker[statement_entry], Data 16 -> 16, print 8 then 19"
