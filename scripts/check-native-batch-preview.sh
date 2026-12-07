#!/usr/bin/env bash
# Use the already checked reload-window pixels and arguments, never its key events.
set -euo pipefail
root=$1 launcher=$2 stage0=$3 candidate=$4
perl -e 'print "P6\n160 120\n255\n", "\xff" x (160*120*3)' >"$root/white.ppm"
perl -e 'print "P6\n160 120\n255\n", "\0" x (160*120*3)' >"$root/black-expected.ppm"
for lane in stage0 candidate; do
  bundle=${!lane}
  dir="$root/$lane/batch"
  mkdir "$dir"
  args=(run-artifact "$bundle" --native-session batch --open-args 2,56,30 --input-file "$root/color.ppm")
  if NUIS_TRACE_PROVIDER_REQUESTS=1 "$launcher" "${args[@]}" --event-command render --event-command typo \
      --close-args 0,0 --presented-frame-output "$dir/bad.ppm" >"$dir/bad-log" 2>&1; then
    echo "unknown batch command was accepted" >&2; exit 1
  fi
  grep -Fq 'unknown native event command `typo`' "$dir/bad-log"
  if grep -q '^nuis: provider_request=' "$dir/bad-log" || [[ -e "$dir/bad.ppm" ]]; then exit 1; fi
  NUIS_TRACE_PROVIDER_REQUESTS=1 "$launcher" "${args[@]}" --event-command threshold=129 \
    --event-command threshold=128 --event-command threshold=128 --event-command undo --event-command render \
    --close-args 0,0 --presented-frame-output "$dir/result.ppm" >"$dir/summary" 2>"$dir/log" || {
      cat "$dir/summary" "$dir/log" >&2; exit 1;
    }
  grep '^nuis: provider_request=' "$dir/log" >"$dir/requests"
  printf 'nuis: provider_request=%s\n' connect dispatch:0 finish:1 | diff -u - "$dir/requests"
  grep -Fxq '  native_draw_provider_invocations: 1' "$dir/summary"
  [[ $(grep -c '^nuis: native_session_frame=' "$dir/log") -eq 1 ]]
  grep '^[[:space:]]*dispatch_arguments = ' "$bundle/nuis.runtime.provider-result-stream.toml" \
    | diff -u "$root/$lane/headless/window-args" -
  cmp "$bundle/nuis.runtime.provider-result.0000.bin" "$root/expected-11"
  cmp "$bundle/nuis.runtime.provider-result.0000.bin" "$root/$lane/frame-11"
  cmp "$dir/result.ppm" "$root/$lane/save-14.ppm"
  mv "$bundle"/nuis.runtime.provider-result.*.bin "$bundle/nuis.runtime.provider-result-stream.toml" "$dir/"
  for mode in valid mixed; do
    out="$dir/$mode"
    mkdir "$out"
    opts=(--event-file "$root/color.ppm" --event-frame-output "$out/color.ppm" --event-command render)
    bad=(--event-file "$root/$lane/headless/truncated.ppm")
    if [[ $mode == mixed ]]; then
      opts+=("${bad[@]}" --event-frame-output "$out/bad-middle.ppm" --event-command render)
    fi
    opts+=(--event-file "$root/white.ppm" --event-frame-output "$out/white.ppm" --event-command render)
    if [[ $mode == mixed ]]; then
      opts+=("${bad[@]}" --event-frame-output "$out/bad-last.ppm" --event-command render)
    fi
    rc=0
    NUIS_TRACE_PROVIDER_REQUESTS=1 "$launcher" run-artifact "$bundle" --native-session batch \
      --open-args 2,56,30 --event-command threshold=129 "${opts[@]}" --close-args 0,0 \
      >"$out/summary" 2>"$out/log" || rc=$?
    if [[ $mode == valid ]]; then
      [[ $rc == 0 ]] || { cat "$out/log" >&2; exit 1; }
      grep -Fxq '  native_draw_provider_invocations: 2' "$out/summary"
    else
      [[ $rc != 0 ]] && grep -Fq '2 document event(s) did not present a frame' "$out/log" || {
        cat "$out/log" >&2; exit 1;
      }
    fi
    grep '^nuis: provider_request=' "$out/log" >"$out/requests"
    printf 'nuis: provider_request=%s\n' connect dispatch:0 dispatch:1 finish:2 | diff -u - "$out/requests"
    [[ $(grep -c '^nuis: native_session_frame=' "$out/log") -eq 2 ]]
    cmp "$out/color.ppm" "$dir/result.ppm"
    cmp "$out/white.ppm" "$root/black-expected.ppm"
    [[ ! -e "$out/bad-middle.ppm" && ! -e "$out/bad-last.ppm" ]]
    if [[ $mode == valid ]]; then
      mv "$bundle"/nuis.runtime.provider-result.*.bin "$bundle/nuis.runtime.provider-result-stream.toml" "$out/"
    fi
  done
done
echo 'strict-preview-batch-live: both semantic batch clients matched window bindings, RGBA and P6 in one draw; an unknown command after render never connected'
echo 'strict-preview-documents-live: both compilers delivered only the two accepted documents on one connection, including across two rejected replacements'
