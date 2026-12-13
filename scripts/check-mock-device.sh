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
mkdir "$scratch/chain" "$scratch/fork"
cp examples/device_fork_join.ns "$scratch/fork/source.ns"
(
    cd "$scratch/fork"
    unset NUIS_DEVICE_PROBE
    "$compiler" build-device source.ns app.nsb
    rm -- source.ns
)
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
