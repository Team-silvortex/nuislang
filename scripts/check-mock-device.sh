#!/usr/bin/env bash
# The positive path uses only the three ordinary binaries, not the test executables.
set -euo pipefail
cd "$(dirname "$0")/.."
parent=$(cd -P -- "${TMPDIR:-/tmp}" && pwd)
scratch=$(mktemp -d "$parent/nuis-device.XXXXXXXX")
trap 'rm -rf -- "$scratch"' EXIT
cargo build --locked -j "${CARGO_BUILD_JOBS:-2}" -p nuisc -p nsld -p nuis-host-runner
bin=$(cd -P -- "${CARGO_TARGET_DIR:-target}/debug" && pwd)
runner="$bin/nuis-host-runner"
compiler="$bin/nuisc"
if [[ -x "$runner.exe" ]]; then runner="$runner.exe"; compiler="$compiler.exe"; fi
build_image() (
    mkdir "$scratch/$1"
    cp "examples/$2.ns" "$scratch/$1/source.ns"
    cd "$scratch/$1"
    unset NUIS_DEVICE_PROBE
    "$compiler" build-device source.ns app.nsb
    rm -- source.ns
)
build_image pipeline device_window_pipeline
build_image handoff device_window_handoff
build_image fork device_fork_join
mkdir "$scratch/chain"
cp examples/device_chain.ns "$scratch/chain/source.ns"
(
    cd "$scratch/chain"
    unset NUIS_DEVICE_PROBE
    "$compiler" build-device source.ns app.nsb
    sed -e 's/11 - value/17 - value/' -e 's/coefficient = 7/coefficient = 5/' \
        -e 's/adjusted + 3/adjusted + 8/' -e 's/reflect(/transform(/g' source.ns > changed.ns
    "$compiler" build-device changed.ns changed.nsb
    sed 's/reflect(returned)/reflect(product)/' source.ns > missing.ns
    if "$compiler" build-device missing.ns app.nsb 2>"$scratch/error"; then
        echo 'compiler accepted direct cross-domain arguments' >&2
        exit 1
    fi
    grep -Fq 'must arrive through Data' "$scratch/error"
    rm -- source.ns changed.ns missing.ns
    changed=$("$runner" --invoke-yir --nsb changed.nsb --input 6)
    [[ "$changed" == "input=6 value=-5 "* ]]
    rm -- changed.nsb
)

run_probe() {
    local name=$1
    shift
    # A stale filter must not look like a successful round trip.
    cargo test --locked -j "${CARGO_BUILD_JOBS:-2}" "$@" "$name" -- --ignored --exact |
        tee "$scratch/test.log"
    grep -Fq 'test result: ok. 1 passed;' "$scratch/test.log"
}

export NUIS_DEVICE_PROBE="$scratch/build"
mkdir "$NUIS_DEVICE_PROBE" "$scratch/images"
program=lowering::bootstrap::tests_mock_device::program
run_probe "$program::emit_device_link_inputs" -p nuisc --lib
run_probe main_device_roundtrip_tests::link_device_roundtrip -p nsld --bin nsld
for variant in base changed; do
    mv "$NUIS_DEVICE_PROBE/$variant/app.nsb" "$scratch/images/$variant.nsb"
done
for variant in missing-edge missing-delta missing-mock serial; do
    mv "$NUIS_DEVICE_PROBE/$variant/app.nsb" "$scratch/images/$variant.nsb"
done
rm -rf -- "$scratch/build"
export NUIS_DEVICE_PROBE="$scratch/images"

reject_clock() {
    local image="$scratch/images/$1.nsb"
    if "$runner" --invoke-yir --nsb "$image" --input 6 \
        >"$scratch/stdout" 2>"$scratch/stderr"; then
        echo "host unexpectedly accepted $1" >&2
        exit 1
    fi
    grep -Fq "$2" "$scratch/stderr"
    [[ ! -s "$scratch/stdout" ]]
    rm -- "$image"
}
reject_clock missing-edge 'missing Data commit before consumer submit'
reject_clock missing-delta 'missing Data commit before CPU join: delta'
reject_clock missing-mock 'missing Data commit before CPU join: mock'
reject_clock serial 'independent device mock must wait on bootstrap'
run_probe "$program::replay_device_link_outputs" -p nuisc --lib

# The same runner must not assume a fixed device count or a particular coefficient.
single=$("$runner" --invoke-yir --nsb "$scratch/images/changed.nsb" --input 6)
[[ "$single" == 'input=6 value=38 clock=t0001.mock.submit,t0001.mock.complete,t0001.mock.data_commit effects=5' ]]
rm -rf -- "$scratch/images"
export NUIS_DEVICE_PROBE="$scratch/fork"
run_probe "$program::chain::replay_device_fork" -p nuisc --lib
run_probe "$program::chain::replay_shared_device_fork" -p nuisc --lib
run_probe "$program::chain::windows::replay_device_windows" -p nuisc --lib
run_probe "$program::chain::windows::replay_exclusive_windows" -p nuisc --lib
run_probe "$program::chain::windows::replay_mixed_fork" -p nuisc --lib
(
    cd "$scratch/fork"
    unset NUIS_DEVICE_PROBE
    submitted=t0001.delta.submit,t0002.mock.submit
    a=t0001.delta.complete,t0001.delta.data_commit
    b=t0002.mock.complete,t0002.mock.data_commit
    actual=$("$runner" --invoke-yir --nsb app.nsb --input 6 --input 6 --input -2 --input 0)
    printf '%s\n' "$actual"
    # Either receipt may arrive first. Never require the order to alternate.
    expected=("input=6 value=47" "input=6 value=47" "input=-2 value=-1" "input=0 value=11")
    i=0
    while IFS= read -r row; do
        prefix="${expected[i]} clock=$submitted"
        [[ "$row" == "$prefix,$a,$b,cpu.join.answer effects=10" ||
           "$row" == "$prefix,$b,$a,cpu.join.answer effects=10" ]]
        i=$((i + 1))
    done <<< "$actual"
    [[ "$i" -eq 4 ]]
    # A single NSB accepts scalar and immutable resource-backed arguments.
    shared=$("$runner" --invoke-yir --nsb app.nsb --input-buffer 1:77,6,99 \
        --input-bytes 2:33,55,-2 --input 0 --json)
    [[ "$shared" == *'"input":6,"value":47'*'shared[Buffer:1]'*'"input":-2,"value":-1'*'shared[Bytes:2]'*'"input":0,"value":11'* ]]
    windows=$("$runner" --invoke-yir --nsb app.nsb \
        --input-buffer-windows mock=1..3,delta=3..6:71,2,5,-1,8,4,99 \
        --input-buffer-windows delta=2..6,mock=1..4:71,2,5,-1,8,4,99 --json)
    [[ "$windows" == *'nuis-host-device-image-v2'*'"value":49,'*'shared[Buffer:windows]'*'"value":37,'* ]]
    writes=$("$runner" --invoke-yir --nsb app.nsb \
        --input-buffer-writes mock=1..3,delta=3..6:71,2,5,-1,8,4,99 \
        --input-buffer-writes delta=1..3,mock=4..6:71,2,5,-1,8,4,99 --json)
    [[ "$writes" == *'"writes":['*'"value":49,"buffer":[71,49,49,0,0,0,99]'*'"value":88,"buffer":[71,4,4,-1,84,84,99]'* ]]
    mixed=$("$runner" --invoke-yir --nsb app.nsb --input-buffer-mixed \
        mock/write=1..3,delta/read=3..6:71,2,5,-1,8,4,99 --json)
    [[ "$mixed" == *'"mixed":['*'"value":49,"buffer":[71,49,49,-1,8,4,99]'* ]]
    if "$runner" --invoke-yir --nsb app.nsb --input-buffer-mixed \
        delta/write=1..4,mock/read=2..6:71,2,5,-1,8,4,99 --json \
        >"$scratch/stdout" 2>"$scratch/stderr"; then
        echo 'host unexpectedly ordered a conflicting fork' >&2
        exit 1
    fi
    grep -Fq 'GLM: unordered Buffer read/write overlap' "$scratch/stderr"
    [[ ! -s "$scratch/stdout" ]]
    for invalid in 'mock=1..4,delta=2..6:71,2,5,-1,8,4,99' 'mock=1..3,delta=3..6:0,2,3,9223372036854775807,1,0'; do
        if "$runner" --invoke-yir --nsb app.nsb --input-buffer-writes "$invalid" --input 9 --json \
            >"$scratch/stdout" 2>"$scratch/stderr"; then
            echo 'host unexpectedly accepted a failed write fork' >&2
            exit 1
        fi
        if [[ "$invalid" == mock=1..4,* ]]; then
            grep -Fq 'GLM: overlapping Buffer write windows' "$scratch/stderr"
        else
            grep -Fq 'device window sum overflow' "$scratch/stderr"
        fi
        [[ ! -s "$scratch/stdout" ]]
    done
    if "$runner" --invoke-yir --nsb app.nsb --input-buffer-windows \
        mock=1..4,delta=2..6:0,9223372036854775807,2,-2,3,9 --input 9 --json \
        >"$scratch/stdout" 2>"$scratch/stderr"; then
        echo 'host unexpectedly joined a failed window fork' >&2
        exit 1
    fi
    grep -Fq 'device window sum overflow' "$scratch/stderr"
    [[ ! -s "$scratch/stdout" ]]
    if "$runner" --invoke-yir --nsb app.nsb --input-buffer 1:1,6 \
        --input-bytes 0:9223372036854775807 --input 9 --json \
        >"$scratch/stdout" 2>"$scratch/stderr"; then
        echo 'host unexpectedly joined a failed resource fork' >&2
        exit 1
    fi
    grep -Fq 'scalar program overflow' "$scratch/stderr"
    [[ ! -s "$scratch/stdout" ]]
    # A failed second call cannot return a partial batch or poison a new session.
    if "$runner" --invoke-yir --nsb app.nsb --input 6 --input 9223372036854775807 --input 9 --json \
        >"$scratch/stdout" 2>"$scratch/stderr"; then
        echo 'host unexpectedly joined a failed fork' >&2
        exit 1
    fi
    grep -Fq 'scalar program overflow' "$scratch/stderr"
    [[ ! -s "$scratch/stdout" ]]
    reopened=$("$runner" --invoke-yir --nsb app.nsb --input 9)
    [[ "$reopened" == "input=9 value=65 clock=$submitted,$a,$b,cpu.join.answer effects=10" ||
       "$reopened" == "input=9 value=65 clock=$submitted,$b,$a,cpu.join.answer effects=10" ]]
)
export NUIS_DEVICE_PROBE="$scratch/handoff"
run_probe "$program::chain::handoff::replay_ordered_windows" -p nuisc --lib
(
    cd "$scratch/handoff"
    unset NUIS_DEVICE_PROBE
    ordered=$("$runner" --invoke-yir --nsb app.nsb \
        --input-buffer-mixed delta/write=1..4,mock/read=2..6:71,2,5,-1,8,4,99 \
        --input-buffer-mixed mock/write=2..6,delta/read=1..4:71,2,5,-1,8,4,99 --json)
    [[ "$ordered" == *'"mixed":['*'"value":113,"buffer":[71,5,5,5,8,4,99]'*'"value":83,"buffer":[71,2,80,80,80,80,99]'* ]]
)
export NUIS_DEVICE_PROBE="$scratch/pipeline"
run_probe "$program::chain::windows::pipeline::replay_window_pipeline" -p nuisc --lib
run_probe "$program::chain::windows::frames::replay_continuous_frames" -p nuisc --lib
run_probe "$program::chain::windows::pool::replay_frame_buffer_pool" -p nuisc --lib
(
    cd "$scratch/pipeline"
    unset NUIS_DEVICE_PROBE
    routes=delta/write=1..4,mock/read=2..6,bias/read=0..3
    pooled=$("$runner" --invoke-yir --nsb app.nsb --frames-in-flight 3 --repeat-pooled 128 \
        --input-buffer-mixed "$routes:71,2,5,-1,8,4,99" --json)
    [[ "$pooled" == '{"protocol":"nuis-host-buffer-pool-v1","frames":128,"slots":3,"distinct_buffers":3,"reuses":125,"last_value":196}' ]]
    if "$runner" --invoke-yir --nsb app.nsb --input-buffer-mixed \
        "$routes:9223372036854775797,2,5,-1,8,4,99" --json \
        >"$scratch/stdout" 2>"$scratch/stderr"; then
        echo 'host unexpectedly joined a failed downstream reader' >&2
        exit 1
    fi
    grep -Fq 'bias program overflow' "$scratch/stderr"
    [[ ! -s "$scratch/stdout" ]]
    pipeline=$("$runner" --invoke-yir --nsb app.nsb \
        --input-buffer-mixed "$routes:71,2,5,-1,8,4,99" \
        --input-buffer-mixed "$routes:71,2,5,0,8,4,99" --json)
    [[ "$pipeline" == *'"value":196,"buffer":[71,5,5,5,8,4,99]'*'"cpu.join.answer"'*'"value":163,"buffer":[71,4,4,4,8,4,99]'*'"cpu.join.answer"'* ]]
    if "$runner" --invoke-yir --nsb app.nsb --frames-in-flight 2 \
        --input-buffer-mixed "$routes:71,2,5,-1,8,4,99" \
        --input-buffer-mixed "$routes:9223372036854775797,2,5,-1,8,4,99" \
        --input 6 --json >"$scratch/stdout" 2>"$scratch/stderr"; then
        echo 'host unexpectedly delivered a failed frame stream' >&2
        exit 1
    fi
    grep -Fq 'frame 1: bias program overflow' "$scratch/stderr"
    [[ ! -s "$scratch/stdout" ]]
    frames=$("$runner" --invoke-yir --nsb app.nsb --frames-in-flight 2 \
        --input-buffer-mixed "$routes:71,2,5,-1,8,4,99" \
        --input-buffer-mixed "$routes:71,2,5,0,8,4,99" \
        --input-buffer-mixed "$routes:71,2,5,1,8,4,99" --json)
    [[ "$frames" == *'"nuis-host-device-image-v3"'*'"frame":0,'*'"value":196,"buffer":[71,5,5,5,8,4,99]'*'"frame":1,'*'"value":163,"buffer":[71,4,4,4,8,4,99]'*'"frame":2,'*'"value":134,"buffer":[71,3,3,3,8,4,99]'* ]]
)
export NUIS_DEVICE_PROBE="$scratch/chain"
run_probe "$program::chain::replay_device_chain" -p nuisc --lib

(
    cd "$scratch/chain"
    unset NUIS_DEVICE_PROBE
    clock=t0001.mock.submit,t0001.mock.complete,t0001.mock.data_commit,t0002.delta.submit,t0002.delta.complete,t0002.delta.data_commit
    actual=$("$runner" --invoke-yir --nsb app.nsb --input 6 --input -2 --input 0)
    printf '%s\n' "$actual"
    [[ "$actual" == "input=6 value=-28 clock=$clock effects=8
input=-2 value=28 clock=$clock effects=8
input=0 value=14 clock=$clock effects=8" ]]
    if "$runner" --invoke-yir --nsb app.nsb --input 9223372036854775807 --input 0 \
        >"$scratch/stdout" 2>"$scratch/stderr"; then
        echo 'host unexpectedly accepted an overflowing device call' >&2
        exit 1
    fi
    grep -Fq 'scalar program overflow' "$scratch/stderr"
    [[ ! -s "$scratch/stdout" ]]
)
