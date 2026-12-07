#!/usr/bin/env bash
# Two fresh strict reload bundles, one real window per compiler.
set -euo pipefail
scratch=$1 launcher=$2 stage0=$3 candidate=$4
root="$scratch/gray"
for bundle in "$stage0" "$candidate"; do
  for artifact in "$bundle"/nuis.runtime.provider-result.*.bin "$bundle/nuis.runtime.provider-result-stream.toml"; do
    [[ ! -e $artifact ]] || { echo "expected a fresh bundle; existing provider output: $artifact" >&2; exit 1; }
  done
done
mkdir "$root"
src="$root/color.ppm"
perl -e 'print "P6\n160 120\n255\n"; %edge=(56=>127,58=>128,61=>129);
  for $y (0..119) { for $x (0..159) {
  @rgb=($x,$y,(3*$x+5*$y)%256);
  if ($y==30 && exists $edge{$x}) {
    $l=$edge{$x}; @rgb=map {255-$_} ($l+11,$l-4,$l-8);
  }
  print pack("C3", @rgb);
}}' >"$src"
perl -0777 -ne 'print "P6\n80 60\n255\n"; for $y (30..89) {
  print substr($_,15+3*(160*$y+56),240);
}' "$src" >"$root/crop.ppm"

# Compute output bytes from the input file, never from another rendered image.
expected_view() {
  perl -0777 -ne 'BEGIN { ($crop,$flip,$gray,$cutoff) = splice(@ARGV,0,4); }
    die unless s/\AP6\n160 120\n255\n// && length == 57600;
    for $y (0..119) { for $x (0..159) {
      $col=int($x/5); $col=31-$col if $flip;
      $sx=$crop ? 56+int($col*80/32) : $col*5;
      $sy=$crop ? 30+int(int($y/5)*60/24) : int($y/5)*5;
      @v=map {255-$_} unpack("C3",substr($_,3*(160*$sy+$sx),3));
      if ($gray || $cutoff>=0) {
        $l=int((77*$v[0]+150*$v[1]+29*$v[2]+128)/256);
        $l=($l >= $cutoff ? 255 : 0) if $cutoff>=0; @v=($l,$l,$l);
      }
      print pack("C4",@v,($x<5 && $y<5 ? 213 : 255));
    }}' "$@" "$src"
}
crop=(0 1 1 1 1 1 1 1 1 1 1 1 1)
flip=(0 0 0 1 1 0 0 0 0 0 0 0 0)
gray=(0 0 1 1 0 0 0 0 0 0 0 0 0)
cutoff=(-1 -1 -1 -1 -1 -1 128 129 -1 129 128 129 129)
saved=(1 2 3 3 4 5 5 6 6 7 8 9 10 10 11 12)
for i in "${!gray[@]}"; do
  expected_view "${crop[i]}" "${flip[i]}" "${gray[i]}" "${cutoff[i]}" >"$root/expected-$i"
done
for lane in stage0 candidate; do
  bundle=${!lane}
  dir="$root/$lane"
  mkdir "$dir"
  opts=()
  for i in "${!gray[@]}"; do opts+=(--capture-installed "$dir/frame-$i"); done
  for i in "${!saved[@]}"; do opts+=(--save-to "$dir/save-$i.ppm"); done
  NUIS_TRACE_PROVIDER_REQUESTS=1 "$scratch/NativeWindow" "$launcher" "$bundle" 160,120 --registration reload \
    --input-file "$src" --require-initial-frame "${opts[@]}" --check-keys Z:6 D:2 ' :49' \
    G:5 save "export:$dir/pending.ppm" ' :49' save "export:$dir/gray.ppm" \
    F:3 ' :49' save g:5 save ' :49' save f:3 ' :49' save \
    T:17 save "export:$dir/pending-threshold.ppm" ' :49' save ']:30' save ' :49' save \
    "export:$dir/threshold.ppm" t:17 ' :49' save T:17 ' :49' save '[:33' ' :49' save \
    u:32 save "export:$dir/pending-undo.ppm" ' :49' save "export:$dir/undone.ppm" U:32 ' :49' save \
    >"$dir/acks" 2>"$dir/log" || {
      cat "$dir/acks" "$dir/log" >&2; exit 1;
    }
  grep '^nuis: provider_request=' "$dir/log" >"$dir/requests"
  printf 'nuis: provider_request=%s\n' connect dispatch:{0..12} finish:13 | diff -u - "$dir/requests"
  grep -Fxq 'native-window-finished assignments=13' "$dir/acks"
  awk -F'[ =]' '/^responder-key=/ { key=$2; next } key && /^ack=/ { print key,$3; key="" }' "$dir/acks" >"$dir/keys"
  printf '%s\n' '90 no-frame' '68 no-frame' '32 frame' '71 no-frame' '32 frame' '70 no-frame' \
    '32 frame' '103 no-frame' '32 frame' '102 no-frame' '32 frame' '84 no-frame' '32 frame' \
    '93 no-frame' '32 frame' '116 no-frame' '32 frame' '84 no-frame' '32 frame' \
    '91 no-frame' '32 frame' '117 no-frame' '32 frame' '85 no-frame' '32 frame' | diff -u - "$dir/keys"
  grep '^saved-presented ' "$dir/acks" >"$dir/saves"
  printf 'saved-presented assignment=%s\n' 2 3 4 4 5 6 6 7 7 8 9 10 11 11 12 13 | diff -u - "$dir/saves"
  for name in pending gray pending-threshold threshold pending-undo undone; do cmp "$dir/$name.ppm" "$root/crop.ppm"; done
  for i in "${!gray[@]}"; do
    cmp "$root/expected-$i" "$dir/frame-$i"
    cmp "$dir/frame-$i" "$(printf '%s/nuis.runtime.provider-result.%04d.bin' "$bundle" "$i")"
  done
  for i in "${!saved[@]}"; do
    perl -0777 -ne 'print "P6\n160 120\n255\n"; s/(...)./$1/gs; print' \
      "$root/expected-${saved[i]}" | cmp - "$dir/save-$i.ppm"
  done
  # The three named source texels must straddle each cutoff, including equality.
  perl -0777 -ne '@w=($ARGV =~ /frame-6$/ ? (0,255,255) : (0,0,255));
    for $i (0..2) { die "cutoff boundary at sample $i" unless
      substr($_,20*$i,3) eq pack("C3",($w[$i]) x 3); }' "$dir/frame-6" "$dir/frame-7"
  # Grayscale changes x; the numeric threshold changes only y, never the pixel upload.
  perl -ne 'next unless /^\s*dispatch_arguments = /;
    /\|fragment\.uniform\.2:immutable-le:f32:4:[^:]+:([0-9a-f]{32})(?=[|"])/ or die "missing uniform";
    $mode=($n==2 || $n==3); @levels=(-1,-1,-1,-1,-1,-1,128,129,-1,129,128,129,129);
    $level=$levels[$n]; $want=pack("f<4",4109+65536*$mode,266+($level<0 ? 0 : 32768+65536*$level),134,0);
    die "wrong uniform on draw $n" unless pack("H*", $1) eq $want;
    /\|fragment\.storage\.3:immutable-upload-le:u32:768:3072:(0x[0-9a-f]{16})(?=[|"])/ or die "missing storage";
    push @uploads,$1; ++$n;
    END { die "wrong storage or draw count" unless $n==13 && $uploads[1] eq $uploads[2] &&
      $uploads[3] eq $uploads[4] && $uploads[1] eq $uploads[5] && $uploads[2] ne $uploads[3];
      for $i (6..12) { die "threshold or undo changed pixel upload" if $uploads[$i] ne $uploads[5]; } }' \
    "$bundle/nuis.runtime.provider-result-stream.toml"
  mv "$bundle"/nuis.runtime.provider-result.*.bin "$bundle/nuis.runtime.provider-result-stream.toml" "$dir/"
  # No initial window/redraw: edit the same snapshot and request just the restored frame.
  off="$dir/headless"
  mkdir "$off"
  NUIS_TRACE_PROVIDER_REQUESTS=1 "$launcher" run-artifact "$bundle" --native-session reload \
    --open-args 160,120 --input-file "$src" --event-args 1,90 --event-args 1,68 \
    --event-args 1,84 --event-args 1,93 --event-args 1,91 --event-args 1,85 \
    --event-args 1,32 --close-args 0,0 --presented-frame-output "$off/result.ppm" \
    >"$off/summary" 2>"$off/log" || { cat "$off/summary" "$off/log" >&2; exit 1; }
  grep '^nuis: provider_request=' "$off/log" >"$off/requests"
  printf 'nuis: provider_request=%s\n' connect dispatch:0 finish:1 | diff -u - "$off/requests"
  grep -Fxq '  native_draw_provider_invocations: 1' "$off/summary"
  [[ $(grep -c '^nuis: native_session_frame=' "$off/log") -eq 1 ]]
  grep -Fxq 'nuis: native_session_completed=1' "$off/log"
  stream=nuis.runtime.provider-result-stream.toml
  # The twelfth installed window frame is the explicit redraw following U.
  grep '^[[:space:]]*dispatch_arguments = ' "$dir/$stream" | sed -n '12p' >"$off/window-args"
  grep '^[[:space:]]*dispatch_arguments = ' "$bundle/$stream" | diff -u "$off/window-args" -
  cmp "$bundle/nuis.runtime.provider-result.0000.bin" "$dir/frame-11"
  cmp "$bundle/nuis.runtime.provider-result.0000.bin" "$root/expected-11"
  cmp "$off/result.ppm" "$dir/save-14.ppm"
  mv "$bundle"/nuis.runtime.provider-result.*.bin "$bundle/$stream" "$off/"
  head -c 20 "$src" >"$off/truncated.ppm"
  if NUIS_TRACE_PROVIDER_REQUESTS=1 "$launcher" run-artifact "$bundle" --native-session reload \
      --open-args 160,120 --input-file "$off/truncated.ppm" --event-args 1,32 --close-args 0,0 \
      --presented-frame-output "$off/rejected.ppm" >"$off/bad-summary" 2>"$off/bad-log"; then
    echo "unexpected export from truncated P6" >&2; exit 1
  fi
  grep -Fq 'native session did not present a frame' "$off/bad-log" || { cat "$off/bad-log" >&2; exit 1; }
  grep '^nuis: provider_request=' "$off/bad-log" >"$off/bad-requests"
  printf 'nuis: provider_request=%s\n' connect finish:0 | diff -u - "$off/bad-requests"
  [[ ! -e "$off/rejected.ppm" && ! -e "$bundle/nuis.runtime.provider-result.0000.bin" ]]
  if [[ -e "$bundle/$stream" ]]; then mv "$bundle/$stream" "$off/rejected-stream.toml"; fi
done
cmp "$root/stage0/acks" "$root/candidate/acks"
echo 'strict-preview-gray-live: both native windows matched thirteen Metal frames, sixteen saves and six source exports; undo restored cutoff 129 only on redraw, without redo or a changed upload'
echo 'strict-preview-headless-live: both scripted clients exported the restored cutoff with one Metal draw; bindings, RGBA and P6 matched the window'
