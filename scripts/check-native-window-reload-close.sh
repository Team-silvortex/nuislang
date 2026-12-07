#!/usr/bin/env bash
# Release the original request after close intent. Change a reply only after
# its complete device pixels and fresh physical fence have been checked.
set -euo pipefail
scratch=$1 lane=$2 bundle=$3 probe=$4 outcome=$5
wire=hold-dispatch
dir="$scratch/$lane-replace-close"
controls=$dir
case $outcome in
  complete) status=0; instances=1 ;;
  refuse) status=83; instances=258 ;;
  interrupt) status=87; instances=1; wire=hold-truncated; dir="$scratch/$lane-replace-interrupt" ;;
  malformed|stale) status=88; instances=1; wire="hold-$outcome"; dir="$scratch/$lane-replace-$outcome" ;;
  *) echo "unknown replacement close outcome: $outcome" >&2; exit 2 ;;
esac
mkdir "$dir"
stream="$bundle/nuis.runtime.provider-result-stream.toml"
if [[ -e $stream ]] || compgen -G "$bundle/nuis.runtime.provider-result.*.bin" >/dev/null; then
  echo "replacement probe must start without provider artifacts" >&2; exit 1
fi
rc=0
NUIS_TEST_WINDOW_WIRE="$wire" NUIS_TEST_WINDOW_BARRIER="$dir" NUIS_TEST_WINDOW_CONTROLS="$controls" NUIS_TRACE_PROVIDER_REQUESTS=1 \
  "$scratch/NativeWindow" "$probe" "$bundle" 160,120 --registration reload \
  --input-file "$scratch/saved.ppm" --require-initial-frame --capture-installed "$dir/installed" \
  --capture-drained "$dir/drained" --save-to "$dir/pending.ppm" --check-replacement-close "$scratch/detail.ppm" \
  >"$dir/acks" 2>"$dir/log" || rc=$?
echo "replacement close: $lane/$outcome (exit $rc)"
cat "$dir/acks"
if [[ $rc != "$status" ]]; then cat "$dir/log" >&2; exit 1; fi
[[ -f "$dir/received" && -f "$dir/closing" ]]
grep -Fxq "window probe: released dispatch 1 instance_count=$instances" "$dir/log"
first=$(grep '^ack=1 frame=' "$scratch/$lane-saved/acks")
{
  printf '%s\n' 'ack=0 no-frame assignments=0' "$first" 'responder-key=32' \
    'saved-presented assignment=1' 'responder-key=32' 'close-requested outstanding=event'
  if [[ $outcome == complete ]]; then
    printf '%s\n' 'ack=2 drained=160x120 assignments=1' 'ack=3 no-frame assignments=1'
  fi
  printf '%s\n' 'retained-first-pixels bytes=76800' 'retained-first-image assignments=1'
  if [[ $outcome == complete ]]; then
    echo 'native-window-finished assignments=1'
  else
    echo "native-window-failed missing-ack child-status=$status assignments=1"
  fi
} | diff -u - "$dir/acks"
requests=(connect dispatch:0 dispatch:1)
if [[ $outcome == complete ]]; then
  requests+=(finish:2)
  grep -Fxq 'frame_count = 2' "$stream"
  cmp "$dir/installed" "$bundle/nuis.runtime.provider-result.0000.bin"
  cmp "$dir/drained" "$bundle/nuis.runtime.provider-result.0001.bin"
  cmp "$dir/drained" "$scratch/$lane-detail/view"
  # Preserve both independent controls for a second launch on this same bundle;
  # stale provider results must never make an interrupted run look complete.
  mv "$bundle/nuis.runtime.provider-result.0000.bin" "$dir/installed.rgba"
  mv "$bundle/nuis.runtime.provider-result.0001.bin" "$dir/drained.rgba"
  mv "$stream" "$dir/control.toml"
else
  case $outcome in
    interrupt) grep -Fxq 'window probe: truncated verified frame sequence=1 missing_bytes=1' "$dir/log" ;;
    malformed|stale)
      tag=Malformed
      if [[ $outcome == stale ]]; then tag=Stale; fi
      grep '^window probe delivered ' "$dir/log" >"$dir/mutations"
      printf 'window probe delivered %s completion sequence=1\n' "$tag" | diff -u - "$dir/mutations"
      ;;
    refuse) grep -Fq 'Metal unbound draw count exceeds admitted vertex/instance budget' "$dir/log" ;;
  esac
  if grep -Fq 'nuis: native_session_completed=' "$dir/log" || [[ -e "$dir/drained" || -e $stream ]] ||
     compgen -G "$bundle/nuis.runtime.provider-result.*.bin" >/dev/null; then
    echo "failed replacement claimed completion or published partial output" >&2; exit 1
  fi
fi
grep '^nuis: provider_request=' "$dir/log" >"$dir/requests"
printf 'nuis: provider_request=%s\n' "${requests[@]}" | diff -u - "$dir/requests"
cmp "$dir/installed" "$scratch/$lane-saved/view"
if cmp -s "$dir/installed" "$scratch/$lane-detail/view"; then echo "indistinguishable controls" >&2; exit 1; fi
perl -0777 -ne 'print "P6\n160 120\n255\n"; print $1 while /(...)./gs' \
  "$dir/installed" | cmp - "$dir/pending.ppm"
