#!/usr/bin/env bash
# Opt-in desktop witness: opens a window and needs a live Apple Metal provider.
set -euo pipefail
registration=window
slot_mode=
if [[ $# == 3 && $1 == --reload-retry-pair ]]; then
  slot_mode=--retry-pair
  set -- --reload-slots-pair "$2" "$3"
elif [[ $# == 3 && $1 == --reload-return-pair ]]; then
  slot_mode=--return-pair
  set -- --reload-slots-pair "$2" "$3"
elif [[ $# == 3 && $1 == --reload-recovery-pair ]]; then
  slot_mode=--recovery-pair
  set -- --reload-slots-pair "$2" "$3"
elif [[ $# == 3 && $1 == --reload-mismatch-pair ]]; then
  slot_mode=--mismatch-pair
  set -- --reload-slots-pair "$2" "$3"
elif [[ $# == 3 && ( $1 == --reload-grow-stream-install-pair || $1 == --reload-short-stream-install-pair ||
                     $1 == --reload-stream-install-pair ||
                     $1 == --reload-partial-receipt-pair ||
                     $1 == --reload-interrupt-pair || $1 == --reload-lost-frame-pair ||
                     $1 == --reload-lost-gray-pair || $1 == --reload-lost-finish-pair ||
                     $1 == --reload-lost-finish-restart-pair || $1 == --reload-lost-finish-restart-gray-pair ) ]]; then
  slot_mode=--${1#--reload-}
  set -- --reload-slots-pair "$2" "$3"
fi
if [[ $# == 5 && $1 == --reload-grid-pair ]]; then
  tall0=$(cd "$4" && pwd -P)
  tall1=$(cd "$5" && pwd -P)
  set -- "$1" "$2" "$3"
fi
if [[ $# == 5 && ( $1 == --batch-pair || $1 == --crop-filter-pair ) ]]; then
  batch0=$(cd "$4" && pwd -P)
  batch1=$(cd "$5" && pwd -P)
  [[ ! "$batch0" -ef "$batch1" ]] || { echo "expected independent batch bundles" >&2; exit 2; }
  mode=$1
  if [[ $mode == --batch-pair ]]; then mode=--reload-gray-pair; fi
  set -- "$mode" "$2" "$3"
fi
if [[ $# == 2 && ( $1 == --ppm || $1 == --reload ) ]]; then
  tile_input=$(cd "$(dirname "$2")" && pwd -P)/$(basename "$2")
  registration=tile
  if [[ $1 == --reload ]]; then registration=reload; fi
elif [[ $# == 3 && ( $1 == --bundle-pair || $1 == --rejection-pair || $1 == --disconnect-pair || $1 == --completion-pair || $1 == --tile-pair || $1 == --reload-pair || $1 == --reload-size-pair || $1 == --reload-gray-pair || $1 == --crop-filter-pair || $1 == --reload-close-pair || $1 == --reload-grid-pair || $1 == --reload-slots-pair || $1 == --reload-output-pair || $1 == --reload-reject-pair ) ]]; then
  stage0=$(cd "$2" && pwd -P)
  candidate=$(cd "$3" && pwd -P)
  [[ ! "$stage0" -ef "$candidate" ]] || { echo "expected two independently built bundles" >&2; exit 2; }
elif [[ $# -gt 1 || ( $# -eq 1 && $1 != --interactive ) ]]; then
  echo "usage: bash scripts/check-native-window-presentation.sh [--interactive | --ppm FILE | --reload FILE | {--bundle-pair|--tile-pair|--reload-pair|--reload-size-pair|--reload-gray-pair|--crop-filter-pair|--reload-close-pair|--reload-grid-pair|--reload-slots-pair|--reload-output-pair|--reload-reject-pair|--rejection-pair|--disconnect-pair|--completion-pair} STAGE0_OUT CANDIDATE_OUT]" >&2
  echo "       {--batch-pair|--crop-filter-pair} RELOAD_STAGE0 RELOAD_CANDIDATE BATCH_STAGE0 BATCH_CANDIDATE" >&2
  echo "       --reload-grid-pair WIDE_STAGE0 WIDE_CANDIDATE [TALL_STAGE0 TALL_CANDIDATE]" >&2
  echo "       --reload-retry-pair STAGE0_DELIVERY CANDIDATE_DELIVERY" >&2
  echo "       --reload-return-pair STAGE0_INSTALL CANDIDATE_INSTALL" >&2
  echo "       {--reload-partial-receipt-pair|--reload-stream-install-pair|--reload-short-stream-install-pair|--reload-grow-stream-install-pair} STAGE0_RETRY CANDIDATE_RETRY" >&2
  echo "       {--reload-recovery-pair|--reload-mismatch-pair|--reload-interrupt-pair|--reload-lost-frame-pair|--reload-lost-gray-pair|--reload-lost-finish-pair|--reload-lost-finish-restart-pair|--reload-lost-finish-restart-gray-pair} STAGE0_RETRY CANDIDATE_RETRY" >&2
  exit 2
fi
if [[ $(uname -s) != Darwin ]]; then
  echo "requires macOS with a WindowServer session and Apple Metal" >&2
  exit 1
fi
cd "$(dirname "$0")/.."
export CARGO_INCREMENTAL=0
unset NUIS_YIR_PROVIDER_DISPATCH_SOCKET NUIS_YIR_PROVIDER_RESULT_STREAM
target=${CARGO_TARGET_DIR:-target}
scratch=$(mktemp -d "${TMPDIR:-/tmp}/nuis-native-window.XXXXXXXX")
trap 'rm -rf "$scratch"' EXIT
cargo build --locked -j1 -p nuis -p yir-runtime-host --lib --bin nuis
preview=tools/yir-preview-macos
xcrun swiftc -swift-version 5 -module-cache-path "$scratch/modules" \
  -import-objc-header "$preview/native-window.h" "$preview/NativeWindow.swift" "$preview/NativeWindowSession.swift" \
  "$target/debug/libyir_runtime_host.a" -framework AppKit -liconv -o "$scratch/NativeWindow"
if [[ $# != 3 ]]; then
  stage0="$scratch/out"
  project=examples/projects/domains/ns_nova_image_showcase
  mkdir "$scratch/project"
  cp "$project"/*.ns "$project"/*.toml "$scratch/project/"
  cargo build --locked -j1 -p nuisc --bin nuisc
  "$target/debug/nuisc" compile "$scratch/project" "$stage0" --packaging-mode "native-session-aot-bundle:$registration" \
    >"$scratch/compile.log" || { cat "$scratch/compile.log" >&2; exit 1; }
fi
if [[ ${1:-} == --reload ]]; then
  "$scratch/NativeWindow" "$target/debug/nuis" "$stage0" 160,120 --registration reload \
    --input-file "$tile_input" --require-initial-frame --interactive
  exit
fi
build_wire_probe() {
  cargo rustc --locked -j1 -p nuis --example window_wire_probe --features live-window-probes -- --cfg nuis_window_wire_probe
}
if [[ ${1:-} == --reload-slots-pair || ${1:-} == --reload-grid-pair ]]; then
  if [[ $slot_mode == --recovery-pair || $slot_mode == --mismatch-pair ]]; then
    # Use the actual CLI for both attempts, with no provider wire probe.
    python3 -B scripts/check-native-window-slots.py "$slot_mode" "$scratch" "$target/debug/nuis" "$stage0" "$candidate"
    exit
  fi
  build_wire_probe
  if [[ $slot_mode == --grow-stream-install-pair ]]; then
    cargo build --locked -j1 -p nuis --example reload_replay
  fi
  args=("$scratch" "$target/debug/examples/window_wire_probe" "$stage0" "$candidate")
  if [[ $slot_mode == --interrupt-pair || $slot_mode == --lost-*-pair ||
        $slot_mode == --partial-receipt-pair || $slot_mode == --stream-install-pair ||
        $slot_mode == --short-stream-install-pair || $slot_mode == --grow-stream-install-pair ]]; then
    args=("$slot_mode" "$target/debug/nuis" "${args[@]}")
  elif [[ -n $slot_mode ]]; then
    args=("$slot_mode" "${args[@]}")
  elif [[ $1 == --reload-grid-pair ]]; then
    if [[ -n ${tall0:-} ]]; then
      args=(--grids "${args[@]}" "$tall0" "$tall1")
    else
      args=(--grid "${args[@]}")
    fi
  fi
  python3 -B scripts/check-native-window-slots.py "${args[@]}"
  exit
fi
if [[ ${1:-} == --reload-output-pair ]]; then
  build_wire_probe
  bash scripts/check-native-window-reload.sh "$scratch" "$target/debug/nuis" "$stage0" "$candidate" \
    "$target/debug/examples/window_wire_probe" "$1"
  exit
fi
if [[ ${1:-} == --reload-size-pair ]]; then
  build_wire_probe
  python3 -B scripts/check-native-window-selection-size.py "$scratch" "$target/debug/nuis" "$stage0" "$candidate" \
    "$target/debug/examples/window_wire_probe"
  exit
fi
if [[ ${1:-} == --reload-gray-pair || ${1:-} == --reload-pair ]]; then
  bash scripts/check-native-window-gray.sh "$scratch" "$target/debug/nuis" "$stage0" "$candidate"
  if [[ -n ${batch0:-} ]]; then
    bash scripts/check-native-batch-preview.sh "$scratch/gray" "$target/debug/nuis" "$batch0" "$batch1"
  fi
fi
if [[ ${1:-} == --reload-gray-pair || ${1:-} == --crop-filter-pair ]]; then
  build_wire_probe
  set -- "$stage0" "$candidate"
  if [[ -n ${batch0:-} ]]; then set -- "$@" "$batch0" "$batch1"; fi
  python3 -B scripts/check-native-window-crop-filter.py "$scratch" "$target/debug/examples/window_wire_probe" \
    "$@"
  exit 0
fi
if [[ ${1:-} == --reload-pair || ${1:-} == --reload-close-pair || ${1:-} == --reload-reject-pair ]]; then
  cargo build --locked -j1 -p nuisc --bin nuisc
  mkdir "$scratch/project"
  cp examples/projects/domains/ns_nova_image_showcase/*.{ns,toml} "$scratch/project/"
  "$target/debug/nuisc" compile "$scratch/project" "$scratch/seed" --packaging-mode native-session-aot-bundle:window >"$scratch/compile.log"
  probe=
  if [[ $1 != --reload-pair ]]; then
    build_wire_probe
    probe="$target/debug/examples/window_wire_probe"
  fi
  bash scripts/check-native-window-reload.sh "$scratch" "$target/debug/nuis" "$stage0" "$candidate" "$probe" "$1"
  exit
fi
if [[ ${1:-} == --ppm ]]; then
  "$scratch/NativeWindow" "$target/debug/nuis" "$stage0" --open-bytes "$tile_input" 6,5,6,6 \
    --registration tile --require-initial-frame --interactive
  exit
fi
if [[ ${1:-} == --tile-pair ]]; then
  bash scripts/check-native-window-tile.sh "$scratch" "$target/debug/nuis" "$stage0" "$candidate"
  exit
fi
if [[ ${1:-} == --interactive ]]; then
  "$scratch/NativeWindow" "$target/debug/nuis" "$scratch/out" 160,120 --interactive
  exit
fi
check_acks() {
  if [[ $1 == present ]]; then
    diff -u - "$2" <<'EXPECTED'
ack=0 no-frame assignments=0
ack=1 frame=160x120 rgba8=93b89f8a81019ec7 assignments=1
ack=2 no-frame assignments=1
ack=3 no-frame assignments=1
native-window-finished assignments=1
EXPECTED
  elif [[ $1 == close ]]; then
    diff -u - "$2" <<'EXPECTED'
ack=0 no-frame assignments=0
responder-key=65
ack=1 no-frame assignments=0
responder-key=32
responder-key=32
close-requested outstanding=event
ack=2 drained=160x120 assignments=0
ack=3 no-frame assignments=0
native-window-finished assignments=0
EXPECTED
  elif [[ $1 == reopen ]]; then
    diff -u - "$2" <<'EXPECTED'
ack=0 no-frame assignments=0
ack=1 frame=160x120 rgba8=93b89f8a81019ec7 assignments=1
responder-key=32
ack=2 frame=160x120 rgba8=6596dae1f893a161 assignments=2
ack=3 no-frame assignments=2
native-window-finished assignments=2
EXPECTED
  elif [[ $1 == wrapped-close ]]; then
    diff -u - "$2" <<'EXPECTED'
ack=0 no-frame assignments=0
ack=1 frame=160x120 rgba8=93b89f8a81019ec7 assignments=1
responder-key=32
ack=2 frame=160x120 rgba8=6596dae1f893a161 assignments=2
responder-key=77
ack=3 no-frame assignments=2
responder-key=32
responder-key=32
close-requested outstanding=event
ack=4 drained=160x120 assignments=2
ack=5 no-frame assignments=2
retained-second-pixels bytes=76800
retained-second-image assignments=2
native-window-finished assignments=2
EXPECTED
  elif [[ $1 == marker ]]; then
    diff -u - "$2" <<'EXPECTED'
ack=0 no-frame assignments=0
ack=1 frame=160x120 rgba8=93b89f8a81019ec7 assignments=1
responder-key=77
ack=2 no-frame assignments=1
saved-presented assignment=1
responder-key=65
ack=3 no-frame assignments=1
responder-key=32
ack=4 frame=160x120 rgba8=6ca2f5c647e9f8f1 assignments=2
responder-key=32
ack=5 frame=160x120 rgba8=c5b5c3dd31949d17 assignments=3
responder-key=109
ack=6 no-frame assignments=3
saved-presented assignment=3
responder-key=32
ack=7 frame=160x120 rgba8=6596dae1f893a161 assignments=4
ack=8 no-frame assignments=4
native-window-finished assignments=4
EXPECTED
  else
    diff -u - "$2" <<'EXPECTED'
ack=0 no-frame assignments=0
ack=1 frame=160x120 rgba8=93b89f8a81019ec7 assignments=1
responder-key=32
responder-key=32
close-requested outstanding=event
ack=2 drained=160x120 assignments=1
ack=3 no-frame assignments=1
retained-first-image assignments=1
native-window-finished assignments=1
EXPECTED
  fi
}

expected_draws() {
  local index=0 hash
  printf 'frame_count = %d\n' "$#"
  for hash in "$@"; do
    printf '%s\n' '[[frame]]' 'provider_family = "metal:apple-silicon-gpu"' 'instruction = "draw_instanced"'
    printf 'index = %d\npayload_path = "nuis.runtime.provider-result.%04d.bin"\n' "$index" "$index"
    printf 'payload_byte_length = 76800\npayload_hash = "0x%s"\n' "$hash"
    index=$((index + 1))
  done
}

check_draws() {
  local stream=$1 field previous=0 fences=0
  shift
  local keys='^(frame_count =|\[\[frame\]\]|(provider_family|instruction|index|payload_path|payload_byte_length|payload_hash) =)'
  local wire='^completion_wire = "nuis-yir-provider-physical-completion-v1\|shader\.clock\.frame\.v1\|apple\.mach-continuous\.v1\|metal\.command-buffer\.completed\|([1-9][0-9]*)"$'
  diff -u <(expected_draws "$@") <(grep -E "$keys" "$stream")
  while IFS= read -r field; do
    [[ $field =~ $wire ]]
    (( BASH_REMATCH[1] > previous ))
    previous=${BASH_REMATCH[1]}
    fences=$((fences + 1))
  done < <(grep '^completion_wire =' "$stream")
  [[ $fences -eq $# ]]
}

check_window_pool() {
  # The final close has no reservation. Every earlier command borrows once,
  # including no-frame events. Only accepted physical fences can supply pixels.
  awk 'BEGIN { n=0 }
       /^ack=/ { seq[n]=$1; kind[n++]=$2 }
       END {
         for (i=0; i<n; ++i) {
           sub(/^ack=/, "seq=", seq[i])
           if (i+1<n) print "reserve", seq[i]
           if (kind[i] == "no-frame") print "empty", seq[i]
           else {
             print "fence"
             print (seen++ ? "reuse" : "allocate"), seq[i]
             print (kind[i] ~ /^drained=/ ? "drained" : "presented"), seq[i]
           }
           if (i+1<n) print "return", seq[i]
         }
       }' "$1/acks" >"$1/expected-pool"
  sed -n 's/^nuis: window_pool=//p' "$1/launcher.log" |
    sed -E 's/^fence clock=[1-9][0-9]*$/fence/' >"$1/observed-pool"
  diff -u "$1/expected-pool" "$1/observed-pool"
}

check_metal_pool() {
  # One completion per ticket. Only count CPU work as overlap if it was
  # consumed by the following draw, not discarded at the session boundary.
  sed -nE 's/^completion_wire = ".*\|([0-9]+)"$/\1/p' "$2" >"$1/fences"
  sed -n 's/^nuis: metal_pool=//p' "$1/launcher.log" >"$1/metal-pool"
  awk -F: -v sample="$1/overlap" '
    NR == FNR { clock[NR] = $1; total++; next }
    {
      if (++draw == 1) pid = $1
      reuse = draw > 2 ? 1 : 0
      if (NF != 15 || pid !~ /^[1-9][0-9]*$/ || $1 != pid || $2 != draw ||
          $3 != (draw-1)%2 || $4 != reuse || $5 != reuse || $6 != reuse ||
          "t" $7 != "t" clock[draw] || $8 != int((draw+1)/2) || $9 != int(draw/2) ||
          $10 != (draw>1) || $11 != 1 || $12 <= 0 || $13 < $12 ||
          $14 <= 0 || $15 < $14) bad = 1
      if ($10 == 1 && previous > 0) { overlap++; ns += previous }
      start = $12 > $14 ? $12 : $14
      stop = $13 < $15 ? $13 : $15
      previous = stop - start
      if (draw < total)
        printf "metal-pool: draw %d GPU %.0f ns, next CPU prep [%+.0f,%+.0f] ns from GPU start\n",
               draw, $15-$14, $12-$14, $13-$14
    }
    END {
      if (!total || bad || draw != total) exit 1
      print overlap + 0 > sample
      printf "metal-pool: %d draws, A/B returns %d/%d, consumed overlaps %d (%.0f ns)\n",
             draw, int((draw+1)/2), int(draw/2), overlap, ns
    }
  ' "$1/fences" "$1/metal-pool" || {
    echo "unexpected Metal slot, generation, preparation, clock or return count" >&2
    cat "$1/metal-pool" >&2
    return 1
  }
}

check_black_marker() {
  local rc=0
  LC_ALL=C cmp -l "$1" "$2" >"$3" || rc=$?
  [[ $rc -eq 1 ]] || { echo "expected different complete bitmaps" >&2; return 1; }
  # cmp lists every differing byte (one-based offset, octal values). Only red
  # and blue may change in the top-left 20x5 marker; alpha carries the stamp.
  awk '{
    pixel = int((NR-1)/2)
    pos = 1 + 4*(int(pixel/20)*160 + pixel%20) + 2*((NR-1)%2)
    if ($1 != pos || $2+0 != 377 || $3+0 != 0) exit 1
  } END { if (NR != 200) exit 1 }' "$3"
}

check_saved_ppm() {
  # Independent oracle: project the actual view readback into P6, including
  # the exact header. Do not consult Nuis state or the export encoder.
  perl -0777 -ne 'die "wrong readback size" unless length == 160*120*4;
    print "P6\n160 120\n255\n"; print $1 while /(...)./gs' "$1" | cmp - "$2"
}

run_lane() {
  local lane=$1 bundle=$2 scenario dir stream payload index
  local -a events hashes captures
  stream="$bundle/nuis.runtime.provider-result-stream.toml"
  shift 2
  for scenario in "$@"; do
    dir="$scratch/$lane/$scenario"
    mkdir -p "$dir"
    if [[ -e "$stream" ]] || compgen -G "$bundle/nuis.runtime.provider-result.*.bin" >/dev/null; then
      echo "$lane/$scenario requires a bundle without prior runtime results" >&2; return 1
    fi
    hashes=(93b89f8a81019ec7)
    captures=(--capture-installed "$dir/installed.rgba" --capture-drained "$dir/drained.rgba")
    case $scenario in
      present) events=(0,0 1,65) ;;
      close) events=(--check-pending-close) ;;
      second-close) events=(--check-second-draw-close); hashes+=(6596dae1f893a161) ;;
      wrapped-close)
        events=(--check-wrapped-slot-close)
        hashes+=(6596dae1f893a161 c5b5c3dd31949d17)
        captures+=(--capture-installed "$dir/second.rgba")
        ;;
      reopen)
        events=(--check-visible-redraw)
        hashes+=(6596dae1f893a161)
        captures+=(--capture-installed "$dir/redraw.rgba")
        ;;
      marker)
        events=(--check-keys M:46 save A:0 ' :49' ' :49' m:46 save ' :49')
        captures+=(--save-to "$dir/before-redraw.ppm" --save-to "$dir/before-restore.ppm")
        hashes+=(6ca2f5c647e9f8f1 c5b5c3dd31949d17 6596dae1f893a161)
        for index in 1 2 3; do captures+=(--capture-installed "$dir/key-$index.rgba"); done
        ;;
    esac
    echo "native-window: $lane/$scenario"
    NUIS_TRACE_WINDOW_POOL=1 NUIS_TRACE_PROVIDER_REQUESTS=1 "$scratch/NativeWindow" "$target/debug/nuis" "$bundle" 160,120 \
      "${captures[@]}" "${events[@]}" 2>"$dir/launcher.log" | tee "$dir/acks" || {
        cat "$dir/launcher.log" >&2; return 1
      }
    check_acks "$scenario" "$dir/acks"
    check_draws "$stream" "${hashes[@]}"
    check_window_pool "$dir"
    check_metal_pool "$dir" "$stream"
    # Keep the exact same executable for the next launch, but no prior draw evidence.
    mv "$stream" "$dir/result.toml"
    for index in "${!hashes[@]}"; do
      printf -v payload '%s/nuis.runtime.provider-result.%04d.bin' "$bundle" "$index"
      [[ $(wc -c <"$payload") -eq 76800 ]]
      mv "$payload" "$dir/provider-$index.rgba"
    done
    if [[ $scenario == close ]]; then
      [[ ! -e "$dir/installed.rgba" ]]
      cmp "$dir/drained.rgba" "$dir/provider-0.rgba"
      cmp "$dir/drained.rgba" "$scratch/$lane/present/installed.rgba"
    else
      cmp "$dir/installed.rgba" "$dir/provider-0.rgba"
      if [[ $scenario == second-close ]]; then
        cmp "$dir/installed.rgba" "$scratch/$lane/present/installed.rgba"
        cmp "$dir/drained.rgba" "$dir/provider-1.rgba"
        if cmp -s "$dir/installed.rgba" "$dir/drained.rgba"; then
          echo "second draw replayed the installed frame" >&2; return 1
        fi
      elif [[ $scenario == wrapped-close ]]; then
        cmp "$dir/second.rgba" "$dir/provider-1.rgba"
        cmp "$dir/second.rgba" "$scratch/$lane/second-close/drained.rgba"
        cmp "$dir/drained.rgba" "$dir/provider-2.rgba"
        cmp "$dir/drained.rgba" "$scratch/$lane/marker/key-2.rgba"
        if cmp -s "$dir/installed.rgba" "$dir/drained.rgba"; then
          echo "wrapped slot replayed its first upload" >&2; return 1
        fi
      elif [[ $scenario == marker ]]; then
        [[ ! -e "$dir/drained.rgba" ]]
        for index in 1 2 3; do cmp "$dir/key-$index.rgba" "$dir/provider-$index.rgba"; done
        cmp "$dir/installed.rgba" "$scratch/$lane/present/installed.rgba"
        cmp "$dir/key-3.rgba" "$scratch/$lane/second-close/drained.rgba"
        check_black_marker "$dir/key-3.rgba" "$dir/key-1.rgba" "$dir/phase-1.diff"
        check_black_marker "$dir/installed.rgba" "$dir/key-2.rgba" "$dir/phase-0.diff"
        check_saved_ppm "$dir/installed.rgba" "$dir/before-redraw.ppm"
        check_saved_ppm "$dir/key-2.rgba" "$dir/before-restore.ppm"
        diff -u - <(grep '^nuis: provider_request=' "$dir/launcher.log") <<'EXPECTED'
nuis: provider_request=connect
nuis: provider_request=dispatch:0
nuis: provider_request=dispatch:1
nuis: provider_request=dispatch:2
nuis: provider_request=dispatch:3
nuis: provider_request=finish:4
EXPECTED
      elif [[ $scenario == reopen ]]; then
        [[ ! -e "$dir/drained.rgba" ]]
        cmp "$dir/installed.rgba" "$scratch/$lane/stale/installed.rgba"
        cmp "$dir/redraw.rgba" "$dir/provider-1.rgba"
        cmp "$dir/redraw.rgba" "$scratch/$lane/second-close/drained.rgba"
        diff -u - <(grep '^nuis: provider_request=' "$dir/launcher.log") <<'EXPECTED'
nuis: provider_request=connect
nuis: provider_request=dispatch:0
nuis: provider_request=dispatch:1
nuis: provider_request=finish:2
EXPECTED
      else
        [[ ! -e "$dir/drained.rgba" ]]
      fi
    fi
  done
}

run_failed_draw() {
  local lane=$1 bundle=$2 dir="$scratch/$1/$3" rc=0
  local launcher="$target/debug/nuis" code=83 reason='Metal unbound draw count exceeds admitted vertex/instance budget'
  if [[ $3 == disconnect ]]; then
    launcher="$target/debug/examples/window_wire_probe"
    code=87
    reason='native draw provider: window probe disconnected before dispatch 1 reply'
  elif [[ $3 == malformed || $3 == stale ]]; then
    launcher="$target/debug/examples/window_wire_probe"
    code=88
    case $3 in
      malformed) reason='window probe delivered Malformed completion sequence=1' ;;
      stale) reason='window probe delivered Stale completion sequence=1' ;;
    esac
  fi
  mkdir -p "$dir"
  echo "native-window: $lane/$3"
  NUIS_TEST_WINDOW_WIRE=$3 NUIS_TEST_WINDOW_CONTROLS="$scratch/$lane/second-close" \
    NUIS_TRACE_PROVIDER_REQUESTS=1 "$scratch/NativeWindow" "$launcher" "$bundle" 160,120 \
    --capture-installed "$dir/installed.rgba" --capture-drained "$dir/drained.rgba" --check-second-draw-close \
    >"$dir/acks" 2>"$dir/errors" || rc=$?
  cat "$dir/acks"
  if [[ $rc != "$code" ]] || ! grep -Fq "$reason" "$dir/errors" || grep -Fq 'nuis: native_session_completed=' "$dir/errors"; then
    cat "$dir/errors" >&2; echo "expected $3 ($code), got $rc" >&2; return 1
  fi
  diff -u - "$dir/acks" <<EXPECTED
ack=0 no-frame assignments=0
ack=1 frame=160x120 rgba8=93b89f8a81019ec7 assignments=1
responder-key=32
responder-key=32
close-requested outstanding=event
retained-first-image assignments=1
native-window-failed missing-ack child-status=$code assignments=1
EXPECTED
  diff -u - <(grep '^nuis: provider_request=' "$dir/errors") <<'EXPECTED'
nuis: provider_request=connect
nuis: provider_request=dispatch:0
nuis: provider_request=dispatch:1
EXPECTED
  cmp "$dir/installed.rgba" "$scratch/$lane/present/provider-0.rgba"
  [[ ! -e "$dir/drained.rgba" && ! -e "$bundle/nuis.runtime.provider-result-stream.toml" ]]
  if compgen -G "$bundle/nuis.runtime.provider-result.*.bin" >/dev/null; then
    echo "failed session published a provider payload" >&2; return 1
  fi
}

if [[ ${1:-} == --rejection-pair || ${1:-} == --disconnect-pair || ${1:-} == --completion-pair ]]; then
  failures=(rejection)
  controls=(present)
  if [[ $1 != --rejection-pair ]]; then
    failures=(disconnect)
    if [[ $1 == --completion-pair ]]; then failures+=(malformed stale); fi
    controls+=(second-close)
    build_wire_probe
  fi
  for lane in stage0 candidate; do
    run_lane "$lane" "${!lane}" "${controls[@]}"
    for failure in "${failures[@]}"; do run_failed_draw "$lane" "${!lane}" "$failure"; done
    # The failed window process has exited. Start the ordinary launcher on the
    # very same bundle, without rebuilding, restoring results or enabling a probe.
    if [[ $1 == --completion-pair ]]; then run_lane "$lane" "${!lane}" reopen; fi
  done
  for failure in "${failures[@]}"; do
    cmp "$scratch/stage0/$failure/installed.rgba" "$scratch/candidate/$failure/installed.rgba"
    echo "strict-window-$failure: both lanes retained exactly one image; two dispatches, no retry or successful close"
  done
  if [[ $1 == --completion-pair ]]; then
    for file in acks installed.rgba redraw.rgba; do
      cmp "$scratch/stage0/reopen/$file" "$scratch/candidate/reopen/$file"
    done
    echo "strict-window-reopen: both fresh windows installed the first frame and a distinct redraw, then closed once"
  fi
  exit 0
fi
check_double_buffer() {
  run_lane "$1" "$2" present close second-close marker wrapped-close
  # Tiny frames may finish outside the measured CPU interval. Never relabel
  # them as overlapping or submit extra draws just to obtain a sample.
  if [[ $NUIS_REQUIRE_METAL_OVERLAP == 1 ]] &&
      ! awk '{ n += $1 } END { exit !(n > 0) }' "$scratch/$1"/*/overlap; then
    echo "no consumed Metal preparation overlapped GPU execution in $1" >&2
    return 1
  fi
}
NUIS_REQUIRE_METAL_OVERLAP=${NUIS_REQUIRE_METAL_OVERLAP:-0}
check_double_buffer stage0 "$stage0"
if [[ ${1:-} == --bundle-pair ]]; then
  check_double_buffer candidate "$candidate"
  cmp "$scratch/stage0/present/installed.rgba" "$scratch/candidate/present/installed.rgba"
  for scenario in present close second-close wrapped-close; do
    cmp "$scratch/stage0/$scenario/acks" "$scratch/candidate/$scenario/acks"
  done
  cmp "$scratch/stage0/second-close/drained.rgba" "$scratch/candidate/second-close/drained.rgba"
  cmp "$scratch/stage0/wrapped-close/second.rgba" "$scratch/candidate/wrapped-close/second.rgba"
  cmp "$scratch/stage0/wrapped-close/drained.rgba" "$scratch/candidate/wrapped-close/drained.rgba"
  for file in acks installed.rgba key-{1,2,3}.rgba before-{redraw,restore}.ppm; do
    cmp "$scratch/stage0/marker/$file" "$scratch/candidate/marker/$file"
  done
  echo "strict-window-marker: both compiler lanes toggled, retained and restored the Nuis marker; four visible draws"
  echo "strict-window-save: both pending edits saved the installed pixels; no extra draw or delivery in either lane"
  echo "strict-window-live: first image retained, distinct second draw drained, one close in both lanes"
fi
