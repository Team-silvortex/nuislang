#!/usr/bin/env bash
# Called by the paired cold-build gate with a compiled presenter and two bundles.
set -euo pipefail
scratch=$1 launcher=$2 stage0=$3 candidate=$4
printf 'P6\n2 2\n255\n\000\043\012\377\001\177\020\200\360\125\252\063' >"$scratch/input.ppm"
head -c 22 "$scratch/input.ppm" >"$scratch/truncated.ppm"
{ printf P3; tail -c +3 "$scratch/input.ppm"; } >"$scratch/header.ppm"
perl -0777 -ne '
  @rgb = unpack("C*", substr($_, 11));
  for $y (0..119) { for $x (0..159) {
    $i = 3 * (2 * int($y / 60) + int($x / 80));
    print pack("C4", (map {255 - $_} @rgb[$i..$i+2]), $x < 5 && $y < 5 ? 213 : 255)
  }}' "$scratch/input.ppm" >"$scratch/expected.rgba"
for lane in stage0 candidate; do
  bundle=${!lane}
  for sample in truncated header input; do
    dir="$scratch/$lane-$sample"
    mkdir "$dir"
    rc=0
    NUIS_TRACE_PROVIDER_REQUESTS=1 "$scratch/NativeWindow" "$launcher" "$bundle" \
      --open-bytes "$scratch/$sample.ppm" 6,5,6,6 --registration tile --require-initial-frame \
      --capture-installed "$dir/view.rgba" 0,0 >"$dir/acks" 2>"$dir/log" || rc=$?
    echo "tile: $lane/$sample (exit $rc)"
    cat "$dir/acks"
    grep '^nuis: provider_request=' "$dir/log" >"$dir/requests" || { cat "$dir/log" >&2; exit 1; }
    if [[ $sample == input ]]; then
      [[ $rc == 0 ]] || { cat "$dir/log" >&2; exit 1; }
      diff -u <(printf 'nuis: provider_request=%s\n' connect dispatch:0 finish:1) "$dir/requests"
      cmp "$scratch/expected.rgba" "$dir/view.rgba"
      cmp "$dir/view.rgba" "$bundle/nuis.runtime.provider-result.0000.bin"
      grep -Fxq 'native-window-finished assignments=1' "$dir/acks"
    else
      [[ $rc == 1 && ! -e "$dir/view.rgba" && ! -e "$bundle/nuis.runtime.provider-result.0000.bin" ]]
      grep -Fxq 'initial callback returned without a required frame' "$dir/log"
      grep -Fxq 'ack=2 no-frame assignments=0' "$dir/acks"
      diff -u <(printf 'nuis: provider_request=%s\n' connect finish:0) "$dir/requests"
    fi
    stream="$bundle/nuis.runtime.provider-result-stream.toml"
    if [[ -e $stream ]]; then mv "$stream" "$dir/result.toml"; fi
  done
done
cmp "$scratch/stage0-input/view.rgba" "$scratch/candidate-input/view.rgba"
echo 'strict-tile-live: four imported texels, one Metal draw; invalid inputs issued no draw in either lane'
