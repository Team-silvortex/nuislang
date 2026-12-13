#!/usr/bin/env bash
# The source file comes from a real presentation, not a host-generated pattern.
set -euo pipefail
scratch=$1 launcher=$2 stage0=$3 candidate=$4
window="$scratch/NativeWindow"
close_probe=${5:-}
check_output_case() {
  local outcome=$1 lane name
  for lane in stage0 candidate; do
    python3 -B scripts/check-native-window-apply-close.py "$scratch" "$lane" "${!lane}" "$close_probe" "$outcome"
  done
  for name in acks installed.rgba pending.ppm slot3-0.rgba slot3-1.rgba dispatch-0.txt dispatch-1.txt; do
    cmp "$scratch/stage0-apply-$outcome/$name" "$scratch/candidate-apply-$outcome/$name"
  done
  for name in acks installed.rgba saved.ppm slot3-0.rgba dispatch-0.txt; do
    cmp "$scratch/stage0-apply-$outcome-reopen/$name" "$scratch/candidate-apply-$outcome-reopen/$name"
  done
  echo "strict-apply-$outcome-live: both lanes discarded the completed draw and reopened cleanly"
}
check_output_pair() {
  check_output_case lost-close
  check_output_case host
  check_output_case sealed
  check_output_case output
}
if [[ ${6:-} == --reload-output-pair ]]; then
  check_output_pair
  exit
fi
outcomes=(complete adapter interrupt malformed stale)
if [[ ${6:-} == --reload-reject-pair ]]; then outcomes=(refuse); fi
inputs=(short header extra saved detail)
if [[ -n $close_probe ]]; then inputs=(saved detail); fi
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
  substr($_, 15+3*(5*160+6), 3) = "\x01\x02\x03";
  substr($_, 15+3*(32*160+42), 6) = "\x81\x43\x25\x11\x22\x33"' "$scratch/saved.ppm" >"$scratch/detail.ppm"
# Convert output cells to source coordinates independently of the Nuis sampler.
check_view() {
  perl -0777 -ne '
    BEGIN { ($ox, $oy, $w, $h, $sw, $sh) = splice(@ARGV, 0, 6); }
    die "invalid saved P6" unless s/\AP6\n$sw $sh\n255\n// && length == 3*$sw*$sh;
    for $y (0..119) { for $x (0..159) {
      $sx = $ox + int(int($x/5)*$w/32);
      $sy = $oy + int(int($y/5)*$h/24);
      print pack("C4", (map {255-$_} unpack("C3", substr($_,3*($sy*$sw+$sx),3))), ($x<5 && $y<5 ? 213 : 255));
    }}' "$3" "$4" "$5" "$6" "${7:-160}" "${8:-120}" "$1" | cmp - "$2"
}
check_source_crop() {
  perl -0777 -ne 'BEGIN { ($x,$y)=splice(@ARGV,0,2) }
    die unless s/\AP6\n160 120\n255\n// && length == 57600;
    print "P6\n80 60\n255\n";
    for $row ($y..$y+59) { print substr($_,3*(160*$row+$x),240) }' \
    "$3" "$4" "$1" | cmp - "$2"
}
check_pan() {
  local dir="$scratch/$lane-pan" src="$scratch/pan.ppm" i name
  local frames=(full unchanged interior lower upper center)
  local saves=(before-interior interior before-lower lower before-upper upper before-center center)
  local saved_frames=(unchanged interior interior lower lower upper upper center)
  local opts=()
  mkdir "$dir"
  for name in "${frames[@]}"; do opts+=(--capture-installed "$dir/$name"); done
  for name in "${saves[@]}"; do opts+=(--save-to "$dir/$name.ppm"); done
  NUIS_TRACE_PROVIDER_REQUESTS=1 "$window" "$launcher" "$bundle" 160,120 --registration reload \
    --input-file "$src" --require-initial-frame "${opts[@]}" --check-keys \
    "export:$dir/no-selection.ppm" D:2 ' :49' Z:6 d:2 save \
    "open:$scratch/detail.ppm" "export:$dir/source-interior.ppm" "open:$src" ' :49' save \
    D:2 D:2 D:2 s:1 s:1 s:1 save "export:$dir/source-interior.ppm" "export:$dir/source-lower.ppm" ' :49' save \
    A:0 A:0 A:0 A:0 A:0 A:0 w:13 w:13 w:13 w:13 w:13 save ' :49' save \
    z:6 Z:6 save ' :49' save >"$dir/acks" 2>"$dir/log" || {
      cat "$dir/acks" "$dir/log" >&2; return 1;
    }
  grep '^nuis: provider_request=' "$dir/log" >"$dir/requests"
  printf 'nuis: provider_request=%s\n' connect dispatch:{0..5} finish:6 | diff -u - "$dir/requests"
  awk '/^responder-key=/ { redraw = ($0 == "responder-key=32"); pending = 1 }
       pending && /^ack=/ {
         if ((redraw && $2 !~ /^frame=/) || (!redraw && $2 != "no-frame")) exit 1
         pending = 0
       }
       END { if (pending) exit 1 }' "$dir/acks"
  grep -Fxq 'native-window-finished assignments=6' "$dir/acks"
  grep '^source-export=' "$dir/acks" >"$dir/exports"
  printf '%s\n' 'source-export=no-selection assignments=1' 'source-export=written assignments=2' \
    'source-export=write-failed assignments=3' 'source-export=written assignments=3' | diff -u - "$dir/exports"
  [[ ! -e "$dir/no-selection.ppm" ]]
  for name in interior lower; do
    local x=56 y=30
    if [[ $name == lower ]]; then x=80; y=60; fi
    check_source_crop "$src" "$dir/source-$name.ppm" "$x" "$y"
  done
  grep '^saved-presented ' "$dir/acks" >"$dir/saves"
  printf 'saved-presented assignment=%s\n' 2 3 3 4 4 5 5 6 | diff -u - "$dir/saves"
  check_view "$src" "$dir/full" 0 0 160 120
  cmp "$dir/full" "$dir/unchanged"
  check_view "$src" "$dir/interior" 56 30 80 60
  check_view "$src" "$dir/lower" 80 60 80 60
  check_view "$src" "$dir/upper" 0 0 80 60
  check_view "$src" "$dir/center" 40 30 80 60
  for i in "${!frames[@]}"; do
    cmp "$dir/${frames[i]}" "$(printf '%s/nuis.runtime.provider-result.%04d.bin' "$bundle" "$i")"
  done
  for i in "${!saves[@]}"; do
    perl -0777 -ne 'print "P6\n160 120\n255\n"; s/(...)./$1/gs; print' \
      "$dir/${saved_frames[i]}" | cmp - "$dir/${saves[i]}.ppm"
  done
}
check_reopened_crops() {
  local pan="$scratch/$lane-pan" name dir
  mv "$bundle"/nuis.runtime.provider-result.*.bin "$bundle/nuis.runtime.provider-result-stream.toml" "$pan/"
  for name in interior lower; do
    dir="$scratch/$lane-reopen-$name"
    mkdir "$dir"
    NUIS_TRACE_PROVIDER_REQUESTS=1 "$window" "$launcher" "$bundle" 160,120 --registration reload \
      --input-file "$pan/source-$name.ppm" --require-initial-frame --capture-installed "$dir/view" 0,0 \
      >"$dir/acks" 2>"$dir/log" || { cat "$dir/acks" "$dir/log" >&2; return 1; }
    grep '^nuis: provider_request=' "$dir/log" >"$dir/requests"
    printf 'nuis: provider_request=%s\n' connect dispatch:0 finish:1 | diff -u - "$dir/requests"
    grep -Fxq 'native-window-finished assignments=1' "$dir/acks"
    check_view "$pan/source-$name.ppm" "$dir/view" 0 0 80 60 80 60
    cmp "$dir/view" "$pan/$name"
    cmp "$dir/view" "$bundle/nuis.runtime.provider-result.0000.bin"
    mv "$bundle/nuis.runtime.provider-result.0000.bin" "$bundle/nuis.runtime.provider-result-stream.toml" "$dir/"
  done
}
check_preview_flip() {
  local dir="$scratch/$lane-flip" pan="$scratch/$lane-pan" i name
  local frames=("$pan/full" "$pan/interior" "$dir/mirror-interior" "$pan/interior" "$dir/mirror-lower" "$pan/lower")
  local saved_frames=(1 2 2 3 4 5)
  local opts=()
  mkdir "$dir"
  for name in interior lower; do
    # Mirror a verified installed image's RGB. The shader's alpha stamp stays in screen space.
    perl -0777 -ne 'die "short control" unless length == 4*160*120;
      for $y (0..119) { for $x (0..159) {
        print substr($_,4*(160*$y+159-$x),3), substr($_,4*(160*$y+$x)+3,1)
      }}' "$pan/$name" >"$dir/mirror-$name"
    if cmp -s "$dir/mirror-$name" "$pan/$name"; then echo "symmetric flip control" >&2; return 1; fi
  done
  for i in "${!frames[@]}"; do opts+=(--capture-installed "$dir/frame-$i"); done
  for i in "${!saved_frames[@]}"; do opts+=(--save-to "$dir/save-$i.ppm"); done
  NUIS_TRACE_PROVIDER_REQUESTS=1 "$window" "$launcher" "$bundle" 160,120 --registration reload \
    --input-file "$scratch/pan.ppm" --require-initial-frame "${opts[@]}" --check-keys \
    Z:6 D:2 ' :49' F:3 save z:6 Z:6 D:2 "export:$dir/pending.ppm" ' :49' save "export:$dir/flipped.ppm" \
    f:3 save ' :49' save F:3 "open:$pan/source-lower.ppm" ' :49' save f:3 ' :49' save \
    >"$dir/acks" 2>"$dir/log" || { cat "$dir/acks" "$dir/log" >&2; return 1; }
  grep '^nuis: provider_request=' "$dir/log" >"$dir/requests"
  printf 'nuis: provider_request=%s\n' connect dispatch:{0..5} finish:6 | diff -u - "$dir/requests"
  grep -Fxq 'native-window-finished assignments=6' "$dir/acks"
  awk -F'[ =]' '/^responder-key=/ { key=$2; next }
    key && /^ack=/ { print key, $3; key="" }' "$dir/acks" >"$dir/keys"
  printf '%s\n' '90 no-frame' '68 no-frame' '32 frame' '70 no-frame' '122 no-frame' '90 no-frame' '68 no-frame' '32 frame' '102 no-frame' \
    '32 frame' '70 no-frame' '32 frame' '102 no-frame' '32 frame' | diff -u - "$dir/keys"
  grep '^source-export=' "$dir/acks" >"$dir/exports"
  printf 'source-export=written assignments=%s\n' 2 3 | diff -u - "$dir/exports"
  cmp "$dir/pending.ppm" "$pan/source-interior.ppm"
  cmp "$dir/flipped.ppm" "$pan/source-interior.ppm"
  grep '^saved-presented ' "$dir/acks" >"$dir/saves"
  printf 'saved-presented assignment=%s\n' 2 3 3 4 5 6 | diff -u - "$dir/saves"
  for i in "${!frames[@]}"; do
    cmp "$dir/frame-$i" "${frames[i]}"
    cmp "$dir/frame-$i" "$(printf '%s/nuis.runtime.provider-result.%04d.bin' "$bundle" "$i")"
  done
  for i in "${!saved_frames[@]}"; do
    perl -0777 -ne 'print "P6\n160 120\n255\n"; s/(...)./$1/gs; print' \
      "$dir/frame-${saved_frames[i]}" | cmp - "$dir/save-$i.ppm"
  done
  mv "$bundle"/nuis.runtime.provider-result.*.bin "$bundle/nuis.runtime.provider-result-stream.toml" "$dir/"
}
check_mixed_replacement() {
  local dir="$scratch/$lane-mixed" pan="$scratch/$lane-pan" src="$scratch/pan.ppm" i
  local frames=(full interior interior lower lower full center)
  local save_frames=(interior interior lower lower lower full center)
  local opts=()
  mkdir "$dir"
  # The incoming compact document must not resemble the currently selected viewport.
  if cmp -s "$pan/interior" "$pan/lower"; then echo "indistinguishable viewport controls" >&2; return 1; fi
  head -c 14412 "$pan/source-lower.ppm" >"$dir/short-crop.ppm"
  for i in "${!frames[@]}"; do opts+=(--capture-installed "$dir/frame-$i"); done
  for i in "${!save_frames[@]}"; do opts+=(--save-to "$dir/save-$i.ppm"); done
  NUIS_TRACE_PROVIDER_REQUESTS=1 "$window" "$launcher" "$bundle" 160,120 --registration reload \
    --input-file "$src" --require-initial-frame "${opts[@]}" --check-keys Z:6 D:2 ' :49' \
    "open:$dir/short-crop.ppm" ' :49' save "export:$dir/retained.ppm" ' :49' \
    "open:$pan/source-lower.ppm" save "export:$dir/staged.ppm" ' :49' save \
    Z:6 A:0 "export:$dir/compact.ppm" "open:$scratch/header.ppm" ' :49' save \
    "export:$dir/refused.ppm" ' :49' "open:$src" save "export:$dir/pending.ppm" \
    ' :49' save "export:$dir/full.ppm" Z:6 "export:$dir/center.ppm" ' :49' save \
    >"$dir/acks" 2>"$dir/log" || { cat "$dir/acks" "$dir/log" >&2; return 1; }
  grep '^nuis: provider_request=' "$dir/log" >"$dir/requests"
  printf 'nuis: provider_request=%s\n' connect dispatch:{0..6} finish:7 | diff -u - "$dir/requests"
  grep -Fxq 'native-window-finished assignments=7' "$dir/acks"
  # Attribute each frame/no-frame ack to the actual key, including the two failed redraws.
  awk -F'[ =]' '/^responder-key=/ { key=$2; next }
    key && /^ack=/ { print key, $3; key="" }' "$dir/acks" >"$dir/keys"
  printf '%s\n' '90 no-frame' '68 no-frame' '32 frame' '32 no-frame' '32 frame' '32 frame' \
    '90 no-frame' '65 no-frame' '32 no-frame' '32 frame' '32 frame' '90 no-frame' '32 frame' | diff -u - "$dir/keys"
  grep '^source-export=' "$dir/acks" >"$dir/exports"
  printf '%s\n' 'source-export=written assignments=2' 'source-export=written assignments=3' \
    'source-export=no-selection assignments=4' 'source-export=no-selection assignments=4' \
    'source-export=no-selection assignments=5' 'source-export=no-selection assignments=6' \
    'source-export=written assignments=6' | diff -u - "$dir/exports"
  for i in compact refused pending full; do [[ ! -e "$dir/$i.ppm" ]] || return 1; done
  cmp "$dir/retained.ppm" "$pan/source-interior.ppm"
  cmp "$dir/staged.ppm" "$pan/source-interior.ppm"
  check_source_crop "$src" "$dir/center.ppm" 40 30
  for i in "${!frames[@]}"; do
    cmp "$dir/frame-$i" "$pan/${frames[i]}"
    cmp "$dir/frame-$i" "$(printf '%s/nuis.runtime.provider-result.%04d.bin' "$bundle" "$i")"
  done
  grep '^saved-presented ' "$dir/acks" >"$dir/saves"
  printf 'saved-presented assignment=%s\n' 2 3 4 4 5 6 7 | diff -u - "$dir/saves"
  for i in "${!save_frames[@]}"; do
    perl -0777 -ne 'print "P6\n160 120\n255\n"; s/(...)./$1/gs; print' \
      "$pan/${save_frames[i]}" | cmp - "$dir/save-$i.ppm"
  done
}
if [[ -z $close_probe ]]; then
  # Keep the saved image's blue channel; encode x/y in red/green to distinguish every origin.
  perl -0777 -pe 'for $y (0..119) { for $x (0..159) {
    substr($_,15+3*(160*$y+$x),2) = pack("CC",$x,$y);
  }}' "$scratch/detail.ppm" >"$scratch/pan.ppm"
fi
for lane in stage0 candidate; do
  bundle=${!lane}
  for name in "${inputs[@]}"; do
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
      check_view "$scratch/$name.ppm" "$dir/view" 0 0 160 120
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
  if [[ -n $close_probe ]]; then
    for outcome in "${outcomes[@]}"; do
      if [[ $outcome != adapter ]]; then
        bash scripts/check-native-window-reload-close.sh "$scratch" "$lane" "$bundle" "$close_probe" "$outcome"
      fi
      python3 -B scripts/check-native-window-apply-close.py "$scratch" "$lane" "$bundle" "$close_probe" "$outcome"
    done
    continue
  fi
  # Z changes the viewport, but Save still sees the last explicit redraw.
  dir="$scratch/$lane-replace"
  mkdir "$dir"
  NUIS_TRACE_PROVIDER_REQUESTS=1 "$window" "$launcher" "$bundle" 160,120 --registration reload \
    --input-file "$scratch/saved.ppm" --require-initial-frame \
    --capture-installed "$dir/first" --capture-installed "$dir/retained" \
    --capture-installed "$dir/replaced" --capture-installed "$dir/persisted" \
    --capture-installed "$dir/zoomed" --capture-installed "$dir/restored" \
    --save-to "$dir/original.ppm" --save-to "$dir/refused.ppm" \
    --save-to "$dir/staged.ppm" --save-to "$dir/committed.ppm" \
    --save-to "$dir/before-zoom.ppm" --save-to "$dir/zoomed.ppm" \
    --save-to "$dir/before-reset.ppm" --save-to "$dir/restored.ppm" \
    --check-keys save "open:$scratch/header.ppm" ' :49' save ' :49' \
    "open:$scratch/detail.ppm" save ' :49' save ' :49' \
    Z:6 save ' :49' save z:6 save ' :49' save >"$dir/acks" 2>"$dir/log" || {
      cat "$dir/acks" "$dir/log" >&2; exit 1;
    }
  cat "$dir/acks"
  grep '^nuis: provider_request=' "$dir/log" >"$dir/requests"
  printf 'nuis: provider_request=%s\n' connect dispatch:{0..5} finish:6 | diff -u - "$dir/requests"
  grep -Fxq 'ack=2 no-frame assignments=1' "$dir/acks"
  grep -Fxq 'ack=6 no-frame assignments=4' "$dir/acks"
  grep -Fxq 'ack=8 no-frame assignments=5' "$dir/acks"
  grep -Fxq 'ack=10 no-frame assignments=6' "$dir/acks"
  grep -Fxq 'native-window-finished assignments=6' "$dir/acks"
  grep '^saved-presented ' "$dir/acks" >"$dir/saves"
  printf 'saved-presented assignment=%s\n' 1 1 2 3 4 5 5 6 | diff -u - "$dir/saves"
  for name in first retained; do cmp "$dir/$name" "$scratch/$lane-saved/view"; done
  for name in replaced persisted restored; do cmp "$dir/$name" "$scratch/$lane-detail/view"; done
  check_view "$scratch/detail.ppm" "$dir/zoomed" 40 30 80 60
  if cmp -s "$dir/zoomed" "$dir/restored"; then echo "viewport controls indistinguishable" >&2; exit 1; fi
  i=0
  for name in first retained replaced persisted zoomed restored; do
    cmp "$dir/$name" "$(printf '%s/nuis.runtime.provider-result.%04d.bin' "$bundle" "$i")"
    i=$((i+1))
  done
  for item in 'original first' 'refused first' 'staged retained' 'committed replaced' \
    'before-zoom persisted' 'zoomed zoomed' 'before-reset zoomed' 'restored restored'; do
    perl -0777 -ne 'print "P6\n160 120\n255\n"; s/(...)./$1/gs; print' \
      "$dir/${item#* }" | cmp - "$dir/${item% *}.ppm"
  done
  mv "$bundle"/nuis.runtime.provider-result.*.bin "$bundle/nuis.runtime.provider-result-stream.toml" "$dir/"
  check_pan
  check_reopened_crops
  check_preview_flip
  check_mixed_replacement
done
for name in saved detail; do cmp "$scratch/stage0-$name/view" "$scratch/candidate-$name/view"; done
if [[ -n $close_probe ]]; then
  for outcome in "${outcomes[@]}"; do
    case $outcome in
      complete|refuse) suffix=close ;;
      *) suffix=$outcome ;;
    esac
    replace=(acks installed pending.ppm)
    apply=(acks installed.rgba pending.ppm slot3-0.rgba slot3-1.rgba dispatch-0.txt dispatch-1.txt)
    if [[ $outcome == complete ]]; then replace+=(drained); apply+=(drained.rgba); fi
    if [[ $outcome != adapter ]]; then
      for name in "${replace[@]}"; do
        cmp "$scratch/stage0-replace-$suffix/$name" "$scratch/candidate-replace-$suffix/$name"
      done
    fi
    for name in "${apply[@]}"; do
      cmp "$scratch/stage0-apply-$suffix/$name" "$scratch/candidate-apply-$suffix/$name"
    done
  done
  if [[ ${outcomes[0]} == complete ]]; then
    for name in acks installed.rgba saved.ppm slot3-0.rgba dispatch-0.txt; do
      cmp "$scratch/stage0-apply-reopen/$name" "$scratch/candidate-apply-reopen/$name"
      cmp "$scratch/stage0-apply-adapter-reopen/$name" "$scratch/candidate-apply-adapter-reopen/$name"
    done
    echo 'strict-apply-adapter-live: both workers exited after Metal stage lookup failure, released the upload and reopened cleanly'
    check_output_pair
    echo 'strict-apply-reopen-live: both bundles reopened after stale reply with only the new document, Finish(1)'
    echo 'strict-apply-replies-live: both staged crops matched uploads, retained pixels, saves and acks; interrupted 87, malformed and replayed 88'
    echo 'strict-replace-close-live: both windows saved and retained frame 0, drained only the replacement, and acknowledged close once'
    echo 'strict-replace-interrupt-live: both windows kept frame 0 and exited 87 on incomplete replacement delivery; no retry, drain or close receipt'
    echo 'strict-replace-fence-live: both windows kept frame 0 and exited 88 for complete malformed and replayed replacement fences; no retry, drain or close receipt'
  else
    echo 'strict-replace-reject-live: both windows saved and retained frame 0; the refused replacement exited 83 without retry, drain, Finish or close acknowledgement'
  fi
  exit 0
fi
echo 'strict-reload-live: both cold builds rendered the saved PPM; three invalid files per build issued no draw'
echo 'strict-replace-live: both windows retained the original input after refusal and committed new bytes only on explicit redraw'
echo 'strict-viewport-live: both windows zoomed and restored on explicit redraw only; all installed and saved pixels matched their source-coordinate controls'
cmp "$scratch/stage0-pan/acks" "$scratch/candidate-pan/acks"
echo 'strict-pan-live: both windows matched the interior, both clamped corners and recentered crop; only explicit redraws installed pixels and all eight saves matched'
echo 'strict-source-export-live: both windows exported exact source RGB before redraw, ignored staged input, and preserved the earlier file without an extra draw'
for name in interior lower; do cmp "$scratch/stage0-reopen-$name/view" "$scratch/candidate-reopen-$name/view"; done
echo 'strict-reopen-crop-live: both compilers reopened both 80x60 source exports in fresh windows; exactly one draw, matching the source coordinates and the original selected view'
cmp "$scratch/stage0-mixed/acks" "$scratch/candidate-mixed/acks"
cmp "$scratch/stage0-flip/acks" "$scratch/candidate-flip/acks"
echo 'strict-preview-flip-live: both windows mirrored the drawn crop and compact document, restored the original pixels, and exported unmodified source rows; flip keys issued no draws'
echo 'strict-mixed-replace-live: both edited windows switched full to compact and back; two malformed replacements preserved the committed view, selection and input; seven Metal frames and saves matched'
