#!/usr/bin/env bash
# The source file comes from a real presentation, not a host-generated pattern.
set -euo pipefail
scratch=$1 launcher=$2 stage0=$3 candidate=$4
window="$scratch/NativeWindow"
"$window" "$launcher" "$scratch/seed" 160,120 --save-to "$scratch/saved.ppm" \
  --check-keys M:46 save >"$scratch/seed.acks"
grep -Fxq 'saved-presented assignment=1' "$scratch/seed.acks"
[[ $(wc -c <"$scratch/saved.ppm") -eq 57615 ]]
head -c 57614 "$scratch/saved.ppm" >"$scratch/short.ppm"
{ printf P3; tail -c +3 "$scratch/saved.ppm"; } >"$scratch/header.ppm"
{ cat "$scratch/saved.ppm"; printf '\0'; } >"$scratch/extra.ppm"
# Put a distinctive sub-block detail into a second full-size input. A pass
# pretending to preserve full resolution must fail the nearest-sample oracle.
perl -0777 -pe 'substr($_, 15+3*(5*160+5), 3) = "\x11\x82\xf3";
  substr($_, 15+3*(5*160+6), 3) = "\x01\x02\x03"' "$scratch/saved.ppm" >"$scratch/detail.ppm"
for lane in stage0 candidate; do
  bundle=${!lane}
  for name in short header extra saved detail; do
    dir="$scratch/$lane-$name"
    mkdir "$dir"
    rc=0
    NUIS_TRACE_PROVIDER_REQUESTS=1 "$window" "$launcher" "$bundle" 160,120 --registration reload \
      --input-file "$scratch/$name.ppm" --require-initial-frame --capture-installed "$dir/view" 0,0 \
      >"$dir/acks" 2>"$dir/log" || rc=$?
    echo "reload: $lane/$name (exit $rc)"
    cat "$dir/acks"
    grep '^nuis: provider_request=' "$dir/log" >"$dir/requests" || { cat "$dir/log" >&2; exit 1; }
    if [[ $name == saved || $name == detail ]]; then
      [[ $rc == 0 ]] || { cat "$dir/log" >&2; exit 1; }
      diff -u <(printf 'nuis: provider_request=%s\n' connect dispatch:0 finish:1) "$dir/requests"
      perl -0777 -ne '
        die "invalid saved P6" unless s/\AP6\n160 120\n255\n// && length == 57600;
        for $y (0..119) { for $x (0..159) {
          $p = 3*(int($y/5)*5*160 + int($x/5)*5);
          print pack("C4", (map {255-$_} unpack("C3", substr($_,$p,3))), ($x<5 && $y<5 ? 213 : 255));
        }}' "$scratch/$name.ppm" | cmp - "$dir/view"
      cmp "$dir/view" "$bundle/nuis.runtime.provider-result.0000.bin"
      mv "$bundle/nuis.runtime.provider-result.0000.bin" "$dir/provider"
      grep -Fxq 'native-window-finished assignments=1' "$dir/acks"
    else
      [[ $rc == 1 && ! -e "$dir/view" && ! -e "$bundle/nuis.runtime.provider-result.0000.bin" ]]
      grep -Fxq 'initial callback returned without a required frame' "$dir/log"
      grep -Fxq 'ack=2 no-frame assignments=0' "$dir/acks"
      diff -u <(printf 'nuis: provider_request=%s\n' connect finish:0) "$dir/requests"
    fi
    stream="$bundle/nuis.runtime.provider-result-stream.toml"
    if [[ -e $stream ]]; then mv "$stream" "$dir/stream.toml"; fi
  done
done
for name in saved detail; do cmp "$scratch/stage0-$name/view" "$scratch/candidate-$name/view"; done
echo 'strict-reload-live: both cold builds rendered the saved PPM; three invalid files per build issued no draw'
