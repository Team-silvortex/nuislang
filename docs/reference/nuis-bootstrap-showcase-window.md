# Frontend comparison: window editing and batch delivery

Use the [compiler pair setup](nuis-bootstrap-token-hex.md#reproduce-or-roll-back) and the
[three-generation driver](nuis-bootstrap-token-hex.md#seed-the-next-generation). Commands
below that use `$STAGE0` and `$CANDIDATE` compare **one** pair. Results
are bounded to the named test runs and hardware; adding a component
does not rerun every historical probe.

See also: [Shader bindings, cache and delivery](nuis-bootstrap-showcase-bindings.md).

## Live window comparison

With the two frozen compilers, run this on an Apple Silicon Mac with a
desktop session and Metal:

```sh
bash scripts/check-token-hex-bootstrap.sh "$STAGE0" "$CANDIDATE" --showcase-window-live
```

The gate requires independent cold builds, candidate-only native frontend
traces, matching handoffs and LLVM IR, and manifests verified by stage0. It
passes those **exact two bundles**, not a rebuilt example, to the same AppKit
presenter. Each bundle is launched five times:

- **Present:** capture the 160x120 RGBA8 bitmap from the image installed in
  the view. Compare all 76,800 bytes with the single Metal result and with the
  other compiler's installed bitmap. The following ignored key and close must
  leave the assignment count at one.
- **Close during a draw:** after the draw command is written but before its
  reply is consumed, queue another Space and request close twice. Require one
  completed Metal draw, one drained frame, no installed bitmap, one close
  acknowledgement, and successful process exit. The entire acknowledgement
  sequence must match across compilers.
- **Close during the second draw:** wait until the first image is installed in
  the visible view before sending Space. Once that command is written, queue
  another Space and request close twice, as above. Require exactly two ordered
  Metal results: the installed pixels match result 0 and the drain-only pixels
  match result 1, byte for byte. They must be different. At the sole close
  acknowledgement the view must still hold the original image object, with
  exactly one image assignment since open. Compare the drained bytes and
  acknowledgement sequence across both builds.
- **Edit a persistent image parameter:** after the initial draw, send M, A,
  Space, Space, m, Space through the responder. M/m change the marker setting
  without drawing; A does nothing. Compare the four installed bitmaps with
  their Metal payloads. At each checkerboard phase the black and magenta
  versions must differ only in red and blue within the 20x5 marker, including
  identical alpha stamps. Restoring the default must reproduce the control
  pixels. After each M/m acknowledgement, invoke the window's Command-S
  action *before* its next redraw. Validate the complete P6 header and RGB
  payload against the then-installed RGBA8 readback (assignments 1 and 3).
  The two saves add no event, image assignment or provider request. Four
  dispatches and one Finish are allowed.
- **Close after slot reuse:** present two frames, change the marker, then
  request close during the third draw. The third result must match the
  marker reference rather than the slot's first upload. Drain it without
  replacing the second image. Compare both images and the close sequence
  across compilers; the two Metal slots return twice and once respectively.

Each launch starts without prior provider output. Pixel bytes and observable
lifecycle events are compared, not absolute Metal fence timestamps or display
compositor refreshes. The build-only `--showcase-window` needs no desktop.

Use `--showcase-tile-live` instead to cold-build the separate `tile`
registration and exercise real file input. The gate compares every installed
RGBA8 byte with the Metal result and an independent transform of four distinct
file pixels, including the shader's alpha stamp. A truncated payload and a P3
header each require zero provider dispatches and zero image assignments. This
is canonical 2x2 P6 input only, not general image decoding or full-size reload.

`--showcase-reload-live` builds the two strict `reload` artifacts. Its input
is a real Command-S export from the default window. Each lane draws that file
and a variant with adjacent unequal pixels, and checks all installed RGBA
bytes against both Metal and the 32x24 nearest-sampling rule. Short, extra
and wrong-header files must close without a dispatch or image assignment.
The same gate then keeps each window open: stage the bad header, press Space,
save, redraw the original, stage the valid detail image, save before Space,
then redraw and save the replacement. One final ordinary redraw must use the
committed input. On that same input, Z selects a centered 80x60 source
rectangle, Space redraws, z selects the full source again and Space restores
it. Neither zoom key may draw. The six installed frames (initial, old, new,
new, zoomed, restored) must match their Metal outputs. The test independently
maps display cells back into each source rectangle, including a pair of
unequal neighboring source pixels not sampled by the full view. All eight
PPM saves must contain the RGB values installed at the moment of saving,
even between a zoom edit and its redraw.

A separate window in each lane checks panning. Its input encodes the source
x/y coordinates in red/green so a repeating image cannot hide a wrong
origin. At 1x a pan key followed by Space must reproduce the full frame.
At 2x the script checks an interior origin (56,30), repeated keys past the
bottom-right and top-left edges (80,60 and 0,0), then re-entry at (40,30).
Only Space may submit another draw. The six Metal payloads, installed pixels
and eight saves are compared with their expected source or displayed image.
The same session also issues Command-E at 1x (no file), after panning with
a different input staged, and at the lower edge before redraw. It rejects
overwriting the first crop and compares each new file with a 13-byte P6
header and 60 original 240-byte RGB rows. The six-draw trace must not change.

Each compiler lane then opens its own two Command-E files in separate
fresh windows. Each file must yield one dispatch (0), one image assignment
and Finish (1). The gate compares all 76,800 installed RGBA bytes with three
controls: a coordinate sampler reading the compact P6 with its 80-pixel row
stride, the selected view in the originating window, and the fresh Metal
payload. It also compares both lanes' results. This checks the installed
bitmap, not a screenshot of the OS compositor.

The mixed-size case keeps **one window** per lane. Starting in the panned
interior of the large document, it tries a truncated compact file, commits
the distinct lower-edge export, tries a malformed large file, then returns
to the full document. The expected installed views are full, interior,
interior again, lower edge, lower edge again, full, then newly centered.
The repeated frames come from ordinary redraws **after** refusal, not from
the rejected replacements. The gate checks each key acknowledgement, all
seven Metal payloads and seven Command-S saves. Command-E must still export
the old interior before the compact commit, produce no file on the compact
document, and export the new centered selection only after Z on the large one.

The flip case uses an asymmetric interior selection. F/f must return without
a frame; Space renders the new orientation once. The test mirrors RGB rows
of the independently verified installed control while leaving the screen-space
alpha stamp in place. It compares every installed byte against that oracle
and Metal, checks saves before and after redraw, and compares source exports
before and after the flipped draw with the original crop. A second toggle
restores the original view; the same transform also applies when opening the
compact document in that window.

To isolate color-mode changes, use `--showcase-reload-gray-live` (also run by
`--showcase-reload-live`). G/g edits only Nuis state; Space sends the mode in
bit 16 of the PixelMagic color word through Data to fragment uniform 2.
For thirteen draws in each lane the gate checks all four uniform words and the
Metal and installed RGBA bytes against a source-coordinate oracle. Switching
color mode at a fixed orientation must keep the same storage upload identity,
including for a horizontally flipped selection. Grayscale uses rounded
integer weights 77/150/29 on the displayed RGB bytes, not linear-light
luminance. Saves follow the installed image; raw crop exports stay in color.
Three non-gray input texels have displayed luma 127, 128 and 129. At cutoff
128 their outputs must be black/white/white; at 129, black/black/white.
T and the bracket keys produce no frame. The next Space carries the enable
bit and cutoff in uniform y, retaining the same pixel upload. Turning T off
and on must retain 129, and lowering it to 128 must restore the earlier
pixels. U then restores the prior cutoff of 129 without dispatching. Saving
before Space must still capture 128; the explicit redraw must reproduce the
earlier 129 uniform and Metal pixels. A second U must not redo the edit.
Across the session the gate checks sixteen saves and six raw source exports.
The ordinary bootstrap comparison also builds the
[headless edit client](../../scripts/bootstrap/fixtures/preview_edits/main.ns)
twice in `native-cpu-llvm` mode. Each binary must complete the enabled,
disabled, restored and no-redo cutoff checks without a window or provider.
It also toggles grayscale and checks undo without redo. In a second path,
turning on horizontal flip over grayscale and undoing it must leave
grayscale enabled. In the reverse order, undo must leave horizontal flip
enabled in color. Neither sequence permits a second undo to reach the first edit.
Turning the inherited flip off must create a new undo entry; consuming it
restores flipped color without changing the threshold or cutoff.
Starting instead from mirrored gray, turning flip off also saves the
mirror. This differs from undoing the flip, which consumes the only slot.
The [five-draw check](nuis-artifact-file-publication-v1.md#same-frame-different-history)
observes that distinction in both the live window and read-only replay.
The [six-draw check](nuis-artifact-file-publication-v1.md#replacing-the-document-before-undo)
stages a portrait P6 after the fourth draw. Open alone does not advance
the window. Space commits the new document; U changes only the filter
history. The next Space must sample the portrait in both windows.
Repeat with a [truncated replacement](nuis-artifact-file-publication-v1.md#replaying-a-refused-replacement)
between the portrait and U. The window must acknowledge the Space but
keep the fifth image installed. Save that image before the next edit;
the sixth draw must match the same path without the bad input.
The [seven-draw check](nuis-artifact-file-publication-v1.md#third-document-after-refusal)
instead opens a third P6 before U. It has the same dimensions and byte
count as the portrait but different source pixels. Space commits it
on draw six. U + Space redraws that document without an attachment;
the consumed-undo path stays gray, the second-flip path mirrors it.
Check slot 7 independently of the readback and require one `Finish(7)`.

The emitted LLVM and stage handoffs must agree. The window imports the same
PixelMagic module. The live gate also relaunches each strict reload bundle
without a window and sends edits before the only redraw. Its one Metal
dispatch must have the same arguments (including uniform and storage) as
the window's redraw after undo. Compare every RGBA byte with the independent
oracle and the installed image, and the scripted P6 with the window save.
A fresh launch with a truncated input must make no dispatch and publish no
P6. This `--presented-frame-output` route exports a scripted native delivery;
it does not invoke the embedded-YIR `--export-frame` renderer.

The isolated gray gate additionally cold-builds a strict `batch` registration
with each compiler. It sends `threshold=129`, `threshold=128`, the same
cutoff again, `undo` and `render` without calling the window's key handler.
Both batches must match the window's restored draw arguments, RGBA and P6.
A typo after `render` must reject the whole script before provider connection.
For native scalar sessions, `nuis run-artifact --event-command NAME[=VALUE]`
uses the verified event signature: each non-state parameter must be a bool
`do_NAME` or its optional scalar `arg_NAME`. Only the selected flag is true;
unselected payloads are zero. The launcher expands these commands in order
and validates the resulting ordinary scalar script before execution. The
launcher has no image vocabulary; the binary keeps its positional scalar ABI.

The same gate runs two distinct documents in one scripted native session,
then repeats with truncated replacements between them and at the end. Each
`--event-file` / `--event-frame-output` pair belongs only to the following
event. Each lane must produce the color control and the thresholded solid
image on exactly two dispatches and one Finish. The mixed batch must exit
nonzero, leave both rejected output paths absent, and still publish both
accepted P6s. Provider termination before Finish is a different outcome:
no queued document output is published.

**Undo grayscale across an in-memory crop.** Run the paired color-mode
gate on an Apple Silicon desktop:

```sh
bash scripts/check-token-hex-bootstrap.sh "$STAGE0" "$CANDIDATE" --showcase-reload-gray-live
```

After the batch controls, [the crop/filter check](../../scripts/check-native-window-crop-filter.py)
opens the same strict `reload` bundles in fresh windows. From a generated
63x141 P6, capture a 30x71 selection at (17,34), enable G, then pan left.
Export must now read (16,34) and Save must still see the opening image.
The first Space must apply the captured (17,34) source with the *live*
grayscale setting. There is no remaining selection. U must not draw:
Save still sees the grayscale image until Space redraws the crop in
color. Pressing C and exporting again must yield the original 15x35 RGB
region at (24,52), not a crop of the full portrait or the live neighbor.

For both cropped draws, compare the decoded 32x24 storage payload with
the original coordinates, not just its checksum. Verify all four
little-endian f32 components and the hash of fragment uniform 2, then
compare the rest of the dispatch arguments without masking any scalar
or storage binding. Independently compare Metal readbacks, installed
RGBA and saved P6s against source-derived pixels. This verifies identical
upload **contents**, not reuse of a GPU allocation or elimination of a
transfer. Completion clocks must advance within each session.

**Crop/filter witness, 2026-12-12.** Apple M2, base `6263f57f` plus
working-tree checks, same frozen stage0 and seeded candidate hashes as
the staged refusal table below. The combined gate passed its batch controls
but the first comparison tried to read the launcher's working directory
as a file. After limiting comparison to the 12 named captures, two fresh
cold builds matched on the entire handoff and LLVM. Stage0 verified both
manifests. The paired window rerun passed via
`bash scripts/check-native-window-presentation.sh --reload-gray-pair "$STAGE0_OUT" "$CANDIDATE_OUT"`.
The extended CPU edit client passed separately with both compilers.

| Window ack | View | Storage 3 FNV-1a | Uniform 2 (f32) | Installed RGBA FNV-1a |
| --- | --- | --- | --- | --- |
| 1 | Portrait | `0x16442e365f3dcc03` | (4109, 266, 134, 0) | `0xcad421c9dad50d41` |
| 11 | Applied crop, gray | `0x91a2c6423de20e49` | (69645, 266, 134, 0) | `0xab9a5cd5ef877ae5` |
| 14 | Same crop, color | `0x91a2c6423de20e49` | (4109, 266, 134, 0) | `0x41343781bd95dabf` |

Each window made only dispatches 0/1/2 and Finish(3), closing at 17.
The last physical ticks were `153475620269544` and `153476399988551`,
respectively. Both builds agreed byte for byte on the three uploads,
three installations, four saves and two raw exports, as well as all
acknowledgements and draw arguments. Selecting again exported (24,52)
in the original. No file was created for the empty selection after apply.

**Undo only the horizontal flip.** The same paired window check reopens
each bundle and inserts F after G, before the left pan. The first Space
must apply the captured crop in mirrored grayscale. U changes no installed
pixels until the next Space. That redraw must reproduce the unmirrored
gray draw of the G-only control, including its complete dispatch arguments,
decoded upload, installed RGBA and saved P6.

The two cropped draws must differ only in storage 3. Reverse the order of
the 32 four-byte texels in each of the 24 sampled rows, not the bytes of
a texel or the 30 columns of the original selection. Apply the grayscale
oracle to the displayed RGB after inversion, leaving the screen-space alpha
stamp in place. Compare the entire uniform 2, its hash and every other
draw argument unchanged. Both raw exports must stay in source coordinates
and color, including the nested (24,52) export after undo.

**Flip-only witness, 2026-12-12.** On the same M2, base `6263f57f` with
working-tree checks, the frozen stage0 and seeded candidate each cold-built
a strict `reload` bundle. Stage0 verified both manifests; the handoffs and
LLVM matched. Both the CPU edit client and the paired `--reload-gray-pair`
window check above passed.

| Window ack | Crop orientation | Storage 3 FNV-1a | Installed RGBA FNV-1a |
| --- | --- | --- | --- |
| 12 | Mirrored gray | `0xa5ea123fb87dd639` | `0xcd0a386704c21a2d` |
| 15 | Unmirrored gray | `0x91a2c6423de20e49` | `0xab9a5cd5ef877ae5` |

All 3,072 upload bytes matched the required row order. Both draws used
the same 16-byte uniform (69645, 266, 134, 0), hash `0xef2d37299df759e5`.
U at 14 did not draw; Save before Space still returned the mirrored image.
The restored draw matched the G-only control at 11. Each session issued
three dispatches including open, then Finish(3) and one close ack at 18.
The last Metal ticks were `153496631059008` and `153498690042106`,
respectively. All 12 named outputs, acks and bindings matched across
builds, including the original 15x35 RGB export at (24,52).

**Undo only grayscale on a mirrored crop.** The paired check opens a
third window per build. Capture the same selection, press F then G, pan
away and apply. Before undo, this draw must match G then F byte for byte:
dispatch arguments, decoded upload, installed RGBA and saved P6. U must
leave that image installed until Space. The redraw must keep all 3,072
bytes of the mirrored upload and change only the grayscale bit in uniform
2 x and its resulting content hash. Compare the color image against the
mirrored source samples, not a reversal of the installed frame: the alpha
stamp stays in screen coordinates. A new selection still exports the
unfiltered, unmirrored RGB region at (24,52).

**Mirrored color witness, 2026-12-12.** On M2, base `6263f57f` plus
working-tree checks, stage0 and the seeded candidate independently
cold-built strict `reload` bundles. Both manifests verified; the handoffs
and LLVM matched. The paired `--reload-gray-pair` run and the separate
headless CPU edit check passed with both compilers.

| Window ack | Mirrored crop | Storage 3 FNV-1a | Uniform 2 (f32) | Installed RGBA FNV-1a |
| --- | --- | --- | --- | --- |
| 12 | Gray | `0xa5ea123fb87dd639` | (69645, 266, 134, 0) | `0xcd0a386704c21a2d` |
| 15 | Color | `0xa5ea123fb87dd639` | (4109, 266, 134, 0) | `0x5071cc0edb08283f` |

U at 14 issued no draw; Save still returned the gray frame. Before the
reload extension below, each window issued exactly three draws including
open, then Finish(3) and one close ack at 18. The final Metal ticks
were `153519474489716` (stage0) and
`153521809623536` (candidate). All 12 captures, bindings and replies
matched across builds, including the 15x35 raw source export.

**Reopen the mirrored color save in place.** The F-then-G window now
continues after ack 15. Open the just-saved 160x120 P6, without closing
the session. Save must still see the installed color frame. C and Export
must still read the 15x35 selection from the old document. Z returns to
full view; only the next Space commits the staged file and draws. A new
C and Export must yield the unfiltered 80x60 RGB rectangle at (40,30)
in the saved file.

Check the saved P6 against the original crop oracle before using its
RGB bytes as the new source. PixelMagic samples that document to 32x24
on the CPU with horizontal flip still active. Compare all 3,072 bytes
uploaded to Metal, not just the storage hash. The upload and result must
differ from every preceding draw, while the color uniform and all other
dispatch arguments stay fixed. Check Metal completion, installed RGBA
and the fresh Save independently. Open, crop, undo redraw and replacement
must account for exactly four draws on one connection.

**Same-window reload witness, 2026-12-12.** On M2, base `6263f57f` plus
working-tree checks, the paired `--reload-gray-pair` run passed with
independently cold-built strict stage0 and candidate bundles. Both
manifests verified; handoffs and LLVM matched. At ack 19, storage 3
changed from `0xa5ea123fb87dd639` to `0x419335546ee58f51`. All 768
texels differed. Uniform 2 remained (4109, 266, 134, 0). The replacement
RGBA digest was `0xf360fdff7ea6d82f`; all 19,200 readback pixels changed
on each build. Before the edit extension below, both windows had one
replacement dispatch, Finish(4) and one close ack at 22. Final Metal ticks: `153544449498761`
and `153546816580959`, respectively. The four uploads, four installations,
six saves and three raw exports matched across builds.

**Flip off and undo in the reopened document.** To run just the crop
and filter controls, use two fresh `native-session-aot-bundle:reload`
output directories, one per compiler, without provider results:

```sh
bash scripts/check-native-window-presentation.sh --crop-filter-pair "$STAGE0_OUT" "$CANDIDATE_OUT"
```

The broader `--reload-gray-pair` also runs these controls. In the F-then-G
window, return to full view with Z after exporting the new center. Press
F, Save, Space, Save, then U, Save, Space, Save. F and U each leave the
current frame installed; each Space must deliver one new frame. Repeating
C and Export must produce the same unfiltered center as before the edits.

Derive both upload orders from the saved P6. With F off, use the file's
sampled column order, not that of the original portrait. Undo must restore
the reload draw's complete arguments, uploaded bytes, installed pixels and
Save. The entire color uniform and draw scalars must stay fixed throughout.
Even identical pixels require a new dispatch, a strictly later physical
Metal completion and a new window assignment.

**Reopened flip witness, 2026-12-12.** On M2, base `6263f57f` plus
working-tree checks, the independently cold-built stage0 and candidate
bundles passed `--crop-filter-pair`. Both manifests verified and the
headless edit clients passed. The first run stopped in the test's
pixel-uniqueness check on an unhashable byte array; the rerun compared
immutable byte strings with fresh provider streams.

| Ack | Reopened view | Storage 3 FNV-1a | Installed RGBA FNV-1a | Stage0 Metal tick | Candidate Metal tick |
| --- | --- | --- | --- | --- | --- |
| 19 | Inherited flip | `0x419335546ee58f51` | `0xf360fdff7ea6d82f` | 153566553891169 | 153571254903244 |
| 24 | Flip off | `0x22a6b9aa52de6521` | `0x687454efc70242b7` | 153566559976787 | 153571257923642 |
| 26 | Undo | `0x419335546ee58f51` | `0xf360fdff7ea6d82f` | 153566566407237 | 153571261137450 |

All three draws used uniform 2 (4109, 266, 134, 0). F at 23 and U at
25 returned no frame. Each following Space added exactly one dispatch
and one installation. Each session ended with Finish(6) and one close
ack at 29. The builds matched on six uploads, six installations, ten
saves and four raw exports.

**Reject a truncated replacement without losing undo.** The same
`--crop-filter-pair` check repeats the F-then-G workflow in a fresh window
per build. After disabling flip on the reopened document and redrawing,
select the center and pan right by one pixel. Export the 80x60 rectangle
at (41,30). Stage a different 160x120 P6 lacking only its last byte.
The attachment arrives in full; the P6 header and all the selected rows
are present, but the document is invalid. This is neither a transport
failure nor a provider refusal.

Save before and after pressing Space. That Space must acknowledge no
frame, leave the fifth installation visible and issue no draw. Export
again without reselecting: both exports must equal the shifted RGB rows
of the previously saved document, not its center or the incoming pixels.
Return to full view, undo and redraw. Compare the first six dispatch argument
lists, decoded uploads and installed images with the uninterrupted
control. Require a fresh Metal completion for the undo redraw.

**Rejected replacement witness, 2026-12-12.** On M2, base `6263f57f`
plus working-tree checks, both cold-built strict `reload` bundles passed
`--crop-filter-pair`. The 57,614-byte P6 produced `ack=28 no-frame
assignments=5`. Saves on either side matched the unflipped image. Both
shifted exports had FNV-1a `0xc192d506f7647e39` and matched every byte of
the expected P6. U at 31 issued no draw. Space at 32 restored storage 3
from `0x22a6b9aa52de6521` to `0x419335546ee58f51` with unchanged color
uniform. The final Metal ticks were `153583003548128` (stage0) and
`153587643453953` (candidate). Both sessions matched all six control
draws and, before the recovery extension, ended with Finish(6) and a
single close ack at 35.

**Load a complete document after rejection.** Both the uninterrupted
and rejection windows in `--crop-filter-pair` now continue after undo.
Stage a complete 197x93 P6 in the same session. Save and Export must
still return the sixth installed frame and the old 80x60 center. Return
to full view with Z. One Space must replace the document and install
exactly one new frame. Export must report no selection and write no file;
after C it must return the new 98x46 RGB region at (49,23).

Derive the 32x24 upload from the new dimensions and the restored
horizontal flip. Keep the entire color uniform and draw scalars unchanged.
Compare the fresh Metal readback, installed RGBA and saved P6 against
the source-derived result, then compare the first seven draws to the run
without a rejection. The original gate ended at Finish(7); the extended
gate keeps the same provider connection open for the in-memory crop below.

**Recovery witness, 2026-12-12.** On M2, base `6263f57f` plus working-tree
checks, stage0 and the seeded candidate independently cold-built the
strict `reload` registration. Both manifests verified, the handoffs and
LLVM matched, and `--crop-filter-pair` passed. The complete replacement
produced exactly one new draw at ack 31 in the control and ack 37 after
rejection. With uniform 2 still (4109, 266, 134, 0), storage 3 changed
from `0x419335546ee58f51` to `0xe8ab6c1420844229`. Both installations
matched RGBA `0x8e860b3601850cff`; the raw center P6 matched
`0x0856dafe7e981626`. The recovered sessions completed at Metal ticks
`153601750134486` and `153605822509252`, respectively, with one Finish(7)
and one close ack at 41.

**Apply the recovered selection in memory.** In each F-then-G window,
stage the 98x46 selection at (49,23). Pan right and down one pixel with
2 and 4. Export must read the live (50,24) rectangle, but Save must still
read the installed full-document preview. Neither action may submit work.
Space applies the captured rows directly, without opening either export.

For upload column `i` and row `j`, use the 197x93 original at
`x = 49 + floor((31 - i) * 98 / 32)` and `y = 23 + floor(j * 46 / 24)`.
The horizontal flip reverses sampled columns, not the original 98 columns.
Check all 3,072 upload bytes, the unchanged color uniform, a single fresh
Metal completion, all 76,800 installed RGBA bytes and the saved P6. The old
selection must be empty. C must select 49x23 at (24,11) in the new document,
so the raw export starts at (73,34) in the original and is not mirrored.
The original gate ended with Finish(8). The extended gate keeps the
same session open after dispatch 7 to apply the nested selection below.

**Recovered crop witness, 2026-12-12.** On M2, base `6263f57f` plus
working-tree checks, both independent cold builds of `reload` verified
41 artifacts and seven project metadata entries each. Source, tokens,
AST, NIR, YIR, handoff manifest and all three LLVM files matched. In
`--crop-filter-pair`, both lanes matched on all eight draws with and
without the earlier rejected input. The eighth upload was
`0x32812173649ae445`, not the live rectangle's `0x98eccac61d0f65a5`.
Uniform 2 stayed (4109, 266, 134, 0). The installed image matched
`0x0dfd2e943ee3ce47`, Save matched `0x40a1f6c101174473` and the raw
49x23 P6 matched `0x98e2958c1257754d` (FNV-1a over the full files).

| Window | Apply ack | Close ack | Stage0 final Metal tick | Candidate final Metal tick |
| --- | --- | --- | --- | --- |
| Uninterrupted | 39 | 43 | 153672898305408 | 153676350322060 |
| After rejected P6 | 45 | 49 | 153673795935849 | 153677148852357 |

**Two consecutive crops without a file round trip.** In both F-then-G
windows, capture the 49x23 selection and use Z to leave selection mode.
Export must report no selection, while Save still sees installation 8.
Space must apply the captured rows, not redraw the previous full view.
No Open is allowed between crops. Save now sees installation 9. Export
must still report no selection until C requests a 24x11 center at (12,6),
which starts at (85,40) in the original 197x93 P6.

Compute the ninth upload directly from that original:
`x = 73 + floor((31 - i) * 49 / 32)`, `y = 34 + floor(j * 23 / 24)`.
Source row 34 fills the first two sample rows, followed by rows 35 through
56 once each. Require the same color uniform, one new physical completion,
one install, and one Finish(9) after dispatches 0 through 8. The raw
export stays unmirrored. The [portable fixture test](../../scripts/tests/test_native_crop_scenario.py)
checks the event order and the expected bytes independently of Metal;
only the live paired run establishes device execution and window delivery.

**Consecutive crop witness, 2026-12-12.** On M2, base `6263f57f` plus
working-tree checks, the stage0 and seeded candidate cold builds of
`reload` each verified 41 artifacts and seven metadata entries. The
frontend handoff, its five payloads and three LLVM files matched. Both
`--crop-filter-pair` lanes matched every upload, installation, Save,
raw export and acknowledgement. The extra draw retained uniform 2
(4109, 266, 134, 0) and matched storage 3 `0x5c6775666f17fd65`.
The installed RGBA matched `0x2ae3beff7126a183`, the saved preview P6
`0x84bb34e8ff94f9c3` and the 805-byte raw P6 `0x564ef8d3d47afc73`.
Both paths ended with Finish(9), without a retry on the rejected input.

| Window | Second apply ack | Close ack | Stage0 final Metal tick | Candidate final Metal tick |
| --- | --- | --- | --- | --- |
| Uninterrupted | 46 | 50 | 153690169582588 | 153694467061865 |
| After rejected P6 | 52 | 56 | 153691075904904 | 153695386724258 |

## Window-to-batch handoff

With independently cold-built `reload` and `batch` pairs, run the focused
check on a Mac with a desktop session and Metal. The two-bundle form remains
window-only. The full `--showcase-reload-gray-live` gate includes the handoff
through `--batch-pair`.

```bash
bash scripts/check-native-window-presentation.sh --crop-filter-pair \
  "$RELOAD_STAGE0" "$RELOAD_CANDIDATE" "$BATCH_STAGE0" "$BATCH_CANDIDATE"
```

After both windows finish, each compiler's strict `batch` opens its own two
`inner-center.ppm` files in separate sessions. These are the unmodified
raw exports, not the saved 160x120 previews. For sample (i,j) use
`x = 85 + floor(i * 24 / 32)`, `y = 40 + floor(j * 11 / 24)` in the
original 197x93 raster. Neither axis inherits the window's sampling grid
or flip. Check the complete 3,072-byte upload, color uniform (4109, 266,
134, 0), 76,800-byte Metal result and presented P6 against that oracle.
The [shared batch check](../../scripts/native_batch_preview.py) requires
one connect, dispatch 0, one delivery and Finish(1). Each completion must
postdate both windows and any preceding batch in the lane. Equal hashes
alone would also accept replay of the first batch.

**M2, 2026-12-12, base `6263f57f` plus working tree.** All four manifests
verified. For each registration the handoff manifest, five stage payloads
and three LLVM files matched across compilers. The seeded compiler reported
`nuis/token_record_chunk_v1` on both cold builds. The two histories in each
lane agreed: raw P6 `0x564ef8d3d47afc73`, storage 3 `0x3a986bde48ee4175`,
Metal RGBA `0x6417969e6a5f49eb`. No batch reused a window upload or image.

| Compiler | Last window tick | Batch from control | Batch after rejected P6 |
| --- | ---: | ---: | ---: |
| Stage0 | 153719822412091 | 153720703523510 | 153721483878236 |
| Seeded candidate | 153724761493955 | 153725619036809 | 153726418226870 |

These are ordering checks on one device, not a timing benchmark, dynamic
texture support or a second hardware backend.

**Reflected layout rerun, 2026-12-12.** With the [shared fragment layout](nuis-native-ns-nova-image-showcase.md#reflected-fragment-bindings)
preflight enabled, all four cold manifests verified. Each pair also matched
the render codegen table and emitted Metal asset, in addition to the nine
handoff and LLVM files. Per compiler, the two short windows, control and
recovery windows and their two independent batch launches reported
Finish counts 3, 3, 9, 9, 1 and 1. Across those 12 sessions all 52 incoming
targets and canonical argument descriptors matched their indexed results,
physical completion order and delivered pixels. The four batch launches
retained the three hashes above. This successful-delivery check does not
cover the separate in-flight drain or failure cases.

## Headless batch checks

For a headless mixed-size check on M2, run the same bootstrap script with
`--showcase-batch-live`. Each compiler cold-builds the strict `batch`
registration. On one connection it switches between full-size and compact
documents, then explicitly selects centered and full views of the committed
source. It pans by (13,-7) from center and checks saturation at the top-right
and bottom-left corners with signed 64-bit extremes. Nine render events must
each present one frame; filter, zoom and pan edits must present none,
including the last edit before close. The check
independently derives the upload hash, threshold uniform and Metal RGBA for
every draw, plus the three document P6s. It requires dispatches 0..8 and
Finish 9. Before redrawing, it also exports the unfiltered source at (53,23)
and at the clamped edge (80,0), comparing both P6s byte for byte with
independent crops. A one-draw launch exports once before the first render
and once after an unrendered pan: the selected rows must change while the
last presented P6 still matches the sole draw. A third launch pairs a
staged compact input with a zoom edit, then requests a source export at
1x. Both refused paths must remain absent; the intervening render must
still publish the original off-center preview (one dispatch, Finish 1,
nonzero exit). These checks need Metal but no window.

The same gate tests loss of the final receipt. Its test-only launcher
forwards the real Metal frame, checks that the two requested paths are
absent when `Finish(1)` arrives, and disconnects just as the provider
sends `Closed(1)`. The provider has already recorded its device result;
that record is **not** permission to publish the batch's source crop or
preview. The session must report transport interruption (exit 87) with
both paths still absent. The ordinary launcher then reruns the exact
script on the unchanged bundle and paths, without clearing device results.
The check requires a newer physical completion and compares both P6s with
independent source and preview pixels. Each launch gets just one dispatch.

After that successful draw, the gate keeps the provider result stream
and RGBA payload in place and reopens the same bundle. Two pan commands
move the viewport from (56,30) to (67,17); a source query is the only
output. It must match the independently cropped RGB rows. The provider
must see only connect and `Finish(0)`; neither a draw, a presentation
nor a frame delivery is allowed. The previous device evidence must remain
byte-for-byte unchanged. This tests zero dispatch, not provider-free startup.

Use `--showcase-crop` instead to test provider-free startup. Both
compilers build the non-drawing `crop` registration and a separate
draw-capable `batch` control from the same project. With the provider and
replay variables unset, both the ordinary launcher and a standalone copy
of the crop executable must export the original 80x60 pixels at (67,17).
The standalone run has no bundle sidecars or tool search path. The batch
executable must refuse to open in that environment, even for an export
script that requests no render. No Metal device is exercised by this gate.

On Apple Silicon, `--showcase-crop-live` adds a strict preview using
the P6 written by each lane's standalone `crop`. The `batch` process
opens that file as an 80x60 compact document and renders once. A test-only
observer records the actual fragment slot 3 bytes and forwards the
unchanged request to the Metal provider. From the original 160x120 RGB
at (67,17), the gate independently predicts all 3,072 upload bytes,
the 160x120 RGBA readback and the presented P6. It requires exactly one
dispatch, one physical Metal completion, one delivered frame and
`Finish(1)`; the upstream crop still has no provider or replay.

The same gate exports a second crop at (13,41) in an independent
provider-free process. It then reopens the batch bundle and attaches the
two P6s to two render events on one connection. For each event the
captured slot 3 bytes, Metal RGBA, delivered frame hash and destination
P6 must match that region of the original, in order. The two physical
completions must be fresh and increasing, and the only wire requests
after connect must be dispatch 0, dispatch 1 and `Finish(2)`.

The variable-extent case starts from a 197x93 P6, pans to its lower-right
80x60 rectangle at (117,33), and exports without a provider. A fresh batch
session renders that file once and closes with `Finish(1)`. Expected bytes
for the exported RGB rows, slot 3, device readback and delivered P6 come
from coordinates in the 197x93 original, not from decoding the exported crop.

The sized case uses a 63x141 original, narrower than the default batch
selection. The copied executable opens `crop` at `5,7,37,109`, pans to
(26,32) and exports the original RGB rows, without a draw provider or
sidecars. Reopening one column out of bounds must not publish a stale
selection. The live gate passes the successful 37x109 P6 to `batch` at
1x. The expected texel at (c,r) uses the original pixel
`(26 + c * 37 // 32, 32 + r * 109 // 24)`; the slot-3 upload, Metal
readback and delivered P6 must match, ending with one dispatch and `Finish(1)`.

To test the original directly on Metal, use `--showcase-batch-full-live`.
It cold-builds only the `batch` showcase registration in each lane. Each
fresh bundle opens the same 197x93 P6 at 1x and receives one render command;
no crop is created or consumed. Expected texel (c,r) reads original pixel
`(c * 197 // 32, r * 93 // 24)`. The gate compares the slot-3 upload, the
160x120 inverted RGBA readback, and the delivered P6. It requires one draw,
one presentation, a physical Metal completion, and `Finish(1)` in each lane.

The gate then starts a second session on each bundle. Two render events
load 197x93 and 93x197 P6s, respectively. The RGB payloads are identical,
so only the new header can account for the different expected slot-3 bytes.
Each event must produce its own Metal RGBA, delivered frame and saved P6;
both physical completion ticks must be fresh and increasing on the same
connection, with dispatch 0, dispatch 1, then `Finish(2)`.

A third session renders that same pair, then edits the committed portrait
without supplying another file. Selecting 2x captures the original 80x60
rows at (6,68); panning beyond both edges captures the rows at (13,137).
Zoom and both pan callbacks must produce no draw or delivery; querying the
source adds no callback. The final explicit render must use the 279-byte
source stride. Slot 3, Metal readback and the presented P6 are compared
with coordinates in the original portrait raster, not either exported file.
The connection must close with three dispatches and `Finish(3)`.
The final `--event-frame-output` has no `--event-file`: it requests only
the frame from the following ordinary callback, leaving its input snapshot
alone. If the callback presents nothing, that path is reported missing;
the session does not reuse an earlier frame. As with replacement renders,
the path must be new and publication waits for successful Finish.

The same gate also opens the 93x197 portrait directly and resizes the 2x
selection to 37x109, keeping the origin (6,68). Panning past both edges
must stop at (56,88); width 38 at that origin and height zero are refused.
The gate compares both source exports to independently sliced RGB rows.
All seven edits must be draw-free. Only the explicit render may upload
32x24 RGBA8 words to slot 3, submit one Metal draw and deliver one frame;
its readback and delivered pixels must match the selected source before
the connection ends at `Finish(1)`.

On an Apple Silicon desktop, `--showcase-reload-size-live` cold-builds the
strict `reload` registration twice. On a 157x113 original, Z, J and K
select a 64x76 rectangle at (38,26); a second K would cross the bottom
edge and must leave it unchanged. Before Space, Command-E must export
that rectangle while Command-S still saves the installed full view.
The first Space installs the selected view. Staging a 90x139 document
must still export the old region until Space commits it at (26,26).
A truncated replacement must leave that image and its source rows intact
without dispatching. A valid 143x89 replacement then moves only Y, to
(26,13). The gate compares the original RGB rows, all four installed
RGBA buffers, the saved P6s and slot-3 upload digests against independent
source-coordinate expectations. The provider sees four dispatches and `Finish(4)`.

Each bundle then opens a fresh window on a 63x141 portrait. Z cannot
select 80x60 and must not create an export. C must immediately export
the centered 31x70 original RGB rows at (16,35), without changing the
installed full frame. After Space installs this crop, keys 2, 3, 5 and 8
move it right one pixel, up one, shrink its width by one and grow its height
by one. Command-E must now export 30x71 source rows at (17,34), while
Command-S must still save the installed 31x70 selection's preview. Only the
next Space installs the edited preview.

In that same window, move left one pixel and redraw before staging the
actual 30x71 P6 from Command-E. This leaves a distinguishable neighbor at
(16,34) on screen. A save and a source export must still match that
neighbor until Space commits the file. The next frame must reproduce the
exported region at (17,34), with a fresh Metal completion and no inherited
selection: Command-E reports no selection and creates no file. Pressing C
now exports 15x35 at (7,18) in the reopened document, or (24,52) in the
original, without a draw. The gate compares source rows, saves, slot-3
digests, installed RGBA and device readbacks. One connection serves the
initial draw and four explicit redraws, then `Finish(5)`.

The in-memory control uses the same original but stages (17,34;30x71)
with Command-Return, then moves the live selection left. The pending
source export must follow the new origin while saving still returns the
full preview. One Space applies the captured bytes: its upload and RGBA
must match the file-reopen control, and selecting again must read from
the new origin. No intermediate file is supplied to the session.
The paired no-frame control applies a staged selection to a filter edit
rather than a redraw: both proposed state and replacement are discarded.

**File over a staged selection.** The same size gate stages the 30x71
selection, moves left, then opens a different 30x71 P6 before Space.
The two candidate documents have the same header and length. Compare
their pixels, not just their dimensions. Two checks are complementary:

* In one window, Command-E still exports the old (16,34) rows and
  Command-S still saves the original full preview before Space. The
  first Space must install the file and clear the selection; the second
  Space must redraw that file with a later physical completion. Check all
  three decoded uploads, Metal frames, installations and saves. Pressing
  C then exports the new file's 15x35 rows at (7,18) without another draw.
* The window sends an ordinary event on the second Space. To test the
  runtime slot independently, a separate strict stdin session sends
  `replace` with the new P6 followed directly by `apply-staged 1,32`.
  This session starts with edits only, not an opening draw. Both frame
  replies must contain the new document, never the superseded crop.

**Supersession witness, 2026-12-12.** Apple M2, macOS arm64, base
`6263f57f` plus the working-tree tests. The two frozen compiler hashes
match the staged refusal table below. Reproduce with:

```sh
bash scripts/check-token-hex-bootstrap.sh "$STAGE0" "$CANDIDATE" --showcase-reload-size-live
```

Both builds had identical cold handoffs and LLVM; stage0 verified both
manifests. The window traces were `connect → dispatch:0 → dispatch:1 →
dispatch:2 → finish:3`. The pending save contained the full portrait,
while the pending export contained its (16,34) neighbor. The replacement
upload on each redraw was `0x90994aff023edf35` (slot-3 FNV-1a), not the
staged `0x91a2c6423de20e49` or the neighbor `0x648282f4c6786ba5`. Both
lanes matched all upload bytes, device and installed RGBA, three saves
and the nested source export. Repeated pixels had advancing Metal clocks.
The separate stdin sessions each delivered the new frame at sequences 8
and 9, closed at 10 and reported exactly two provider invocations after
the close acknowledgement. No fallback or retry was needed.

**Short raster over a staged crop, 2026-12-12.** The same gate, M2 and
compiler hashes also passed with the last RGB byte removed. All 6402
declared attachment bytes arrived; this is a P6 validation failure, not
an interrupted wire transfer. The two strict builds agreed:

* The stdin replacement acknowledged sequence 8 with zero frames and the
  same State as sequence 7. Forced `apply-staged` at 9 produced the only
  frame, from (16,34), not the retired (17,34) snapshot. The provider
  saw only `connect → dispatch:0 → finish:1`.
* In the window the first Space installed nothing. Saves on either side
  matched the original full preview, and both exports matched the live
  30x71 rows at (16,34). Only the second Space redrew those rows
  (slot 3 `0x648282f4c6786ba5`), with a fresh Metal completion and matching
  readback, installation and save. One further left pan exported (15,34)
  from the original without drawing. Including the opening draw, the
  provider saw `connect → dispatch:0 → dispatch:1 → finish:2`.

**Selection over a pending file.** Reverse the order in the same size
gate. Open the very same valid 30x71 P6 used by the file-wins control,
then press Command-Return before Space. Open only stages bytes in the
window. Staging the selection instead chooses a snapshot from the still
committed portrait. This tests input choice before submission, not
cancellation of a running draw.

Move left before the first Space. The pending source export must follow
(16,34), while Save still returns the full portrait. Both Spaces must
render the captured (17,34) crop, not the pending file or the live
neighbor. The first redraw clears the selection. After the second,
pressing C and exporting must yield 15x35 at (24,52) in the portrait,
not (7,18) in the superseded file. Compare the two compilers' window
transcripts, source exports, decoded uploads, installed images and saves
byte for byte; check physical completion order separately in each lane.

**Reverse-order witness, 2026-12-12.** On the same M2, base revision
and frozen compiler pair above, `--showcase-reload-size-live` passed in
both orders. Each reverse run issued only `connect`, dispatches 0, 1,
2 and `finish:3`. Both redraws matched the snapshot upload
`0x91a2c6423de20e49`, not the file or the neighbor. All three Metal
readbacks matched the source-derived images with advancing clocks (last
ticks: stage0 `153342215213335`, candidate `153352376716975`).
All 12 outputs matched across lanes: the transcript, two source exports,
three uploads, three installed RGBA images and three saved P6s. The first
redraw left no selection and created no extra export.

**Two snapshots before redraw.** In the same size gate, capture 30x71
at (17,34), pan left, capture again at (16,34), then pan left to (15,34).
All three regions have distinct pixels. Use two complementary checks:

* In the window, both captures acknowledge without a frame. Export reads
  (15,34) while Save still sees the full 63x141 portrait. Both Spaces
  must present the second capture at (16,34). The first Space clears the
  selection; after the second, C and Export must return 15x35 at (23,52)
  in the original. Compare uploads, installed images, exports, saves and
  acknowledgements across builds.
* In strict stdin, neither capture (sequences 6 and 8) may change State.
  Force `apply-staged 1,32` at 10, select inside the result with C at 11,
  then force another apply at 12. Only the first apply should replace the
  input. The second must draw the nested 15x35 region, distinguishing an
  empty slot from both a queued older crop and a replay of the winner.
  Compare the full reply streams, including State and frame bytes.

The device-independent `event_stream::commit_tests` also exercises a
zero-frame first apply. Its callback sees the second snapshot, but the
next apply must see the original input and commit as an ordinary event.

**Restaging witness, 2026-12-12.** The same M2 and frozen compiler hashes
passed `--showcase-reload-size-live` on base `6263f57f` with the working
tree changes. Cold handoffs and LLVM matched; stage0 verified both
manifests. In both windows, acks 7 and 9 carried no frame. Acks 12 and
14 installed the second capture (slot 3 `0x648282f4c6786ba5`) with
distinct Metal completions. The last ticks were `153377902251304`
(stage0) and `153392367178608` (candidate). Ack 17 closed the window
once. The only requests were connect, dispatches 0/1/2 and Finish(3).
All 12 window outputs matched across builds, including the pending
(15,34) and nested (23,52) source exports.

The strict stdin sessions had no opening draw. The entire reply streams
matched: sequence 10 drew the second capture, 12 drew the nested region
(`0xce428dc8147d34f7`), and 13 closed. Both reported Finish(2).
This establishes last-write-wins before submission and one-time consumption,
not cancellation of a draw in flight or a measurement of memory release.

**Explicitly clearing a staged selection.** In the size gate, capture
30x71 at (17,34) in the 63x141 portrait, pan left, then exit selection
mode with Z. Compare the first forced apply in two strict stdin sessions:

* Without another capture, sequence 9 must still present (17,34). The
  zoom reset alone must not discard the snapshot.
* Insert `stage-selection` at 9. It must return zero frames and unchanged
  State. The apply at 10 must now present the original portrait. Press C
  at 11 and force another apply at 12: the result must be 31x70 at (16,35)
  in the original, not a crop of the retired snapshot.

In the window, both the pending export and the export after the first
Space must report no selection and create no file. Compare every upload,
installed image and save with the full portrait, including both redraws.
Repeated pixels still require fresh physical completions. A new C selection
must export the original 31x70 rows without drawing. The device-free
`only_explicit_empty_staging_discards_the_captured_selection` test also
queries the empty descriptor on both paths and checks state commits on
zero-frame applies, where comparing displayed pixels alone cannot help.

**Empty capture witness, 2026-12-12.** On M2, base `6263f57f` with the
working-tree checks and the same frozen compiler hashes above, both builds
passed `--showcase-reload-size-live`. Stage0 verified both manifests;
cold handoffs and LLVM matched. The two strict reply streams in each lane
matched their counterparts byte for byte:

| After Z | Slot 3 upload(s), in order | Provider end |
| --- | --- | --- |
| Apply without recapture | (17,34) `0x91a2c6423de20e49` | Finish(1) |
| Empty capture, apply, C, apply | full `0x16442e365f3dcc03`, (16,35) `0x6c8ccb0a94f89535` | Finish(2) |

In both windows the empty capture at 10 installed nothing. Acks 1, 12
and 14 installed identical portrait pixels with advancing Metal clocks
(final ticks: stage0 `153418425313070`, candidate `153432487987994`).
Only dispatches 0/1/2 ran; close at 17 and Finish(3) occurred once.
All 11 outputs matched: the transcript, one fresh source export, three
decoded uploads, three installed RGBA images and three saved P6s.
Neither empty query created a file.
