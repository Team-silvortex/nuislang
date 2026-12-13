# NS Nova Image Showcase

Nuis owns image generation, inline GPU image processing, and the three-frame
ns-nova application lifecycle. This complements, rather than replaces, the
small-uniform regression in `../ns_nova_showcase`.
An explicit registered window mode now keeps the same Nuis state and provider
connection across host events instead of replaying that three-frame program.
The same registrations can now be packaged with a separate
[headless scalar-script host](../../../../docs/reference/nuis-yir-application-scalar-script-v1.md).
It does not link AppKit; the real Metal regression verifies exact frame hashes,
normal completion and explicit provider drain. Ordinary `nuis build` selects
`--packaging-mode headless-aot-bundle`; `run-artifact --application-session window`
uses the same scalar script after capability and binary-identity admission.
The linked contract includes reproducible build, event, close and drain commands.

For a strictly native CPU callback with a live Metal draw, use the same project
and the `window` registration in explicit native-session mode:

```sh
cargo run -p nuis -- build examples/projects/domains/ns_nova_image_showcase target/showcase-window --packaging-mode native-session-aot-bundle:window
cargo run -p nuis -- run-artifact target/showcase-window --native-session window --open-args 160,120 --event-args 0,0 --event-args 9,0 --event-args 1,32 --close-args 1,0
```

Expect two draws and two presented 160x120 frames, with none on the ignored
middle event. `render_showcase_frame` owns the Buffer and snapshot; failed
pixel validation returns the input state before either pipe or pass. This
headless script requires a live provider and does not fall back to execution of YIR.

To try the strict desktop window on an Apple Silicon Mac, run
`bash scripts/check-native-window-presentation.sh --interactive`. Press **M**
to switch marker color and **Space** to redraw. The upper-left 20x5 marker
changes from magenta to black, stays black on subsequent redraws, and switches
back after another M and Space. M itself does not submit a draw.
**Command-S** exports the frame currently displayed to a new binary PPM file
at its native 160x120 resolution. Try M, Command-S, then Space: the file
keeps the old marker; only the subsequent redraw shows the edit. Export omits
alpha, does not send a session event and never replaces an existing file.
This is a window command, not the one-shot lifecycle export described below.
The showcase's `ShowcaseWindow` stores the packed source color alongside
`NovaAppState`; the portable lifecycle and the separate `image` registration
do not acquire an editor-specific field. Rebuild the window bundle for this
new callback state layout.

### Open a four-pixel image

```sh
printf 'P6\n2 2\n255\n\377\000\000\000\377\000\000\000\377\377\377\000' > tile.ppm
bash scripts/check-native-window-presentation.sh --ppm tile.ppm
```

This starts a separate strict native `tile` registration. It accepts exactly
the 11-byte header `P6\n2 2\n255\n` and 12 binary RGB bytes in row order.
For this red/green/blue/yellow input, the four visible quadrants are cyan,
magenta, yellow and blue. Space redraws and Command-S saves the displayed
160x120 result. A truncated file or the wrong header produces no draw.

The presenter reads a bounded regular file and passes its actual length and
four big-endian byte groups into the scalar callback. Nuis checks the header,
owns both RGB rows and expands them into the private shader input buffer;
there is no host image decoder. This first slice does not accept arbitrary PPM
headers or load files into an already-open document.

### Reopen the saved frame

Save a displayed frame using Command-S, then run:

```sh
bash scripts/check-native-window-presentation.sh --reload saved.ppm
```

The strict `reload` registration takes a read-only snapshot of the file at
launch, not packed pixel arguments. PixelMagic reads `P6\nW H\n255\n`:
positive ASCII decimals without leading zeroes, a single space between them,
and exactly `3 * W * H` RGB bytes. The whole snapshot must fit in 1 MiB.
Comments, alternative whitespace, other sample depths, truncated payloads
and trailing bytes are not accepted. Neither source axis is inferred from the other. The program
samples the document into its 32x24 texture and **inverts the sampled RGB**
on the GPU. It is not a lossless full-resolution editor. An edit
to the file on disk does not replace the open session's snapshot.

In that same window, **Command-O** stages a bounded file without changing the
display. **Space** asks Nuis to validate and render the staged bytes. If the
PPM is invalid, nothing is drawn and the next ordinary redraw still uses the
old input. A successful redraw commits the new snapshot. If the current
selection still fits as a crop, its width, height and filter are preserved;
only an origin coordinate past the new right or bottom limit moves back
to that limit. Staging the file alone changes neither the exported source
rows nor the installed image. If the selection no longer fits as a crop
(for example, a default 80x60 selection on an 80x60 replacement), the new
document instead starts in full view, with no selection. Opening a larger file from that view does not
restore the old crop: press Z to start a new centered selection.
To work on the crop as a document **without a file**, press **Command-Return**
on a selection, then **Space**. Command-Return snapshots the selected source
rows, not the visible preview. Moving the selection before Space does not
change those bytes. The last staging action wins; with no selection,
Command-Return clears the pending input, so Space redraws the current source.
On success the captured region becomes the whole document. When the selection
has the same dimensions as that document, it clears; press **C** to select
again in the new document's coordinates. **Command-E**, **Command-O**, then
**Space** is still available when you also want to keep a P6 on disk.
**Command-S** always exports the installed image, even when a different file is staged.

If an 80x60 rectangle fits and is smaller than the source on at least one
axis, **Z** starts a centered 80x60 selection (2x). From full view, **C**
instead selects the centered half of each source axis, rounding down and
keeping a one-pixel axis at one. On a 63x141 source, for example, Z does
nothing but C selects 31x70 at (16,35). A 1x1 document has no smaller
selection. C leaves an existing selection alone; Z returns it to full view.
Neither action draws. **W/A/S/D** move the selection up, left,
down or right by 16 source pixels, stopping at the document edges.
**J/L** decrease/increase the width; **I/K** decrease/increase the height.
Sizing also steps by 16 source pixels, but never shifts the upper-left
corner or clamps the size: an out-of-bounds or empty rectangle is refused.
For one source pixel at a time, use **1/2** for left/right, **3/4** for
up/down, **5/6** for narrower/wider, and **7/8** for shorter/taller.
These keys edit directly; they do not toggle a mode or change the letter keys.
Pan and size keys have no effect at 1x. Press **Space** to redraw. If you save after
editing but before redrawing, Command-S still exports the previously
displayed pixels. A redraw samples the open document again; it does not
stretch the old frame or modify the input file.
Both views use the same 32x24 texture and 160x120 output.

**F** toggles a horizontal flip for the preview. Press **Space** to see it;
press F and Space again to restore the original orientation. This mirrors
the 32 sampled columns within the current view, not the source file. The
setting stays on when you pan, zoom or replace the document. Command-S
saves the orientation currently displayed, not a pending change.

**G** toggles grayscale independently of the flip. Press **Space** to apply
it; G and Space again restore color. The inline fragment shader computes
an 8-bit luma from the existing inverted RGB preview, rounding
`(77R + 150G + 29B) / 256` to the nearest byte. Alpha is unchanged.
Command-S saves the displayed colors; Command-E still exports the
original, full-color source selection.

**T** toggles a black-and-white threshold preview. The cutoff starts at 128;
while the filter is enabled, **[** lowers it by one and **]** raises it by
one, stopping at 0 and 255. Press **Space** to redraw. Pixels with preview
luma **at or above** the cutoff become white; the rest become black. For
example, a pixel of luma 128 is white at 128 and black at 129. Turning T
off reveals the current color/grayscale view; turning it on again reuses
the last cutoff. Neither the source RGB nor the frame alpha is modified.

**U** undoes the most recent effective filter edit in this window (F, G, T,
or a cutoff change). It restores settings, not pixels: Command-S still
saves the displayed frame until you press **Space**. For example, after
lowering 129 to 128 and redrawing, U followed by Space renders 129 again.
The current pan, zoom, document and raw export selection stay in place.
An ignored bracket key or a cutoff already at its limit does not use up the
undo. There is one slot, not a history stack: a second U does nothing.
The window translates keys to actions; the reusable [PixelMagic edit
model](../../../../stdlib/pixelmagic/lib/preview_edits.ns) owns the transition.
Neither applying an edit nor undoing one calls the renderer.

For batch processing, build the separate `batch` registration. It takes
semantic edits, not window key events. With a live draw provider and a
canonical 160x120 P6 input:

```sh
nuis build --packaging-mode native-session-aot-bundle:batch examples/projects/domains/ns_nova_image_showcase out
nuis run-artifact out --native-session batch --open-args 2,56,30 --input-file source.ppm \
  --event-command threshold=129 --event-command threshold=128 \
  --event-command undo --event-command render --close-args 0,0 \
  --presented-frame-output preview.ppm
```

Open arguments are zoom, source x and source y; use `1,0,0` for full view.
`threshold=N` enables threshold and clamps the cutoff to 0..255 as one
undoable edit. Repeating an unchanged cutoff preserves history. Only
`render` draws: here it uses the restored cutoff of 129 on the selection.
The interactive `reload` registration still accepts its positional key events.
Use `--event-command zoom=1` for the full document, or `--event-command zoom=2`
for the centered 80x60 selection at (40,30) on a 160x120 document. These
are absolute selections, not toggles. Neither draws, changes the filter's
undo slot, nor changes the last presented frame. Follow with
`--event-command render` when you want to draw. A compact document ignores
2x; a missing or malformed document or a zoom other than 1 or 2 is a no-op.

At 2x, `pan_x=N` moves the selection right by N source pixels and `pan_y=N`
moves it down; negative values move left or up. For example,
`--event-command zoom=2 --event-command pan_x=13 --event-command pan_y=-7 --event-command render`
draws the selection at (53,23) on a 160x120 source. Its origin stops at
`x=0..W-80` and `y=0..H-60`, even for extreme signed offsets. Full view and compact
documents ignore pan. As in the window, moving changes the source selection
immediately but not the displayed image or the filter undo slot.

Use `--export-source NEW.ppm` to copy the selection's **original RGB**
at that point in the script, without rendering. For example:

```sh
nuis run-artifact out --native-session batch --open-args 2,56,30 --input-file source.ppm \
  --export-source before.ppm --event-command threshold=129 --event-command render \
  --event-command pan_x=-3 --event-command pan_y=-7 --export-source after.ppm \
  --close-args 0,0 --presented-frame-output displayed.ppm
```

`before.ppm` and `after.ppm` contain unfiltered 80x60 crops at (56,30)
and (53,23). Only `render` draws: `displayed.ppm` is the 160x120 threshold
preview from **before** the pan. The two source queries use script slots,
not callbacks. Each output needs a distinct new path. If there is no
selection (for example at 1x), that query creates no file; accepted
outputs are still written after a successful close and provider Finish,
and the command reports the refusal. A completed GPU draw alone is not
enough: if the final provider receipt is lost, the session reports a
transport interruption and neither file is published. Reopen the same
bundle with the same output paths to run the batch again; it does not
retry automatically.

For just the original pixels, omit both `render` and `--presented-frame-output`:

```sh
nuis run-artifact out --native-session batch --open-args 2,56,30 --input-file source.ppm \
  --event-command pan_x=11 --event-command pan_y=-13 --export-source selection.ppm --close-args 0,0
```

This writes the 80x60 source crop at (67,17). Reusing a bundle that drew
earlier does not deliver its old frame. The strict `batch` registration
still connects to its live provider, but closes with `Finish(0)` rather
than submitting a draw.

If no draw provider is available, build the separate `crop` registration:

```sh
nuis build --packaging-mode native-session-aot-bundle:crop examples/projects/domains/ns_nova_image_showcase crop-out
nuis run-artifact crop-out --native-session crop --open-args 56,30,80,60 --input-file source.ppm \
  --event-args 11,-13 --export-source raw-selection.ppm --close-args 0,0
```

Open takes `x,y,width,height` in source pixels, not the batch registration's
`zoom,x,y`. The rectangle must fit and be smaller than the source on at
least one axis; an invalid opening rectangle has nothing to export. The
`dx,dy` event clamps each axis without changing the dimensions. This
example exports the same 80x60 crop at (67,17), with no provider
connection, replay, or preview. It is not a
fallback for `batch`: choose the registration when building the artifact.

To preview that exact crop, pass its P6 directly to the draw-capable
`batch` bundle built above. The compact document is already cropped, so
open it at 1x rather than applying the original viewport a second time:

```sh
nuis run-artifact out --native-session batch --open-args 1,0,0 --input-file raw-selection.ppm \
  --event-command render --close-args 0,0 --presented-frame-output selection-preview.ppm
```

Only this second process needs a live provider. Its single draw samples
the crop into a 32x24 RGBA upload and produces the 160x120 inverted-color
preview. Use a new path for the preview; the source P6 remains unfiltered.
For example, a 197x93 original can export its bottom-right 80x60 at
(117,33). The row stride is 591 bytes in the original and 240 in the
exported P6; neither changes the 3,072-byte shader upload.

For a 63x141 original, use `--open-args 5,7,37,109` and
`--event-args 999,999` to export its bottom-right 37x109 pixels at
(26,32). No 80x60 intermediate selection is required. Pass that file
unchanged to the same 1x batch command.

To preview the **whole original** without running `crop`, pass its path to
the same 1x batch session:

```sh
nuis run-artifact out --native-session batch --open-args 1,0,0 --input-file original.ppm \
  --event-command render --close-args 0,0 --presented-frame-output full-preview.ppm
```

For a 197x93 original, the last of the 32x24 texels samples (190,89).
Both axes use the full source extent; the 160x120 output is still a preview,
not a full-resolution export.

In a 1x batch, each `--event-file` is read with its own dimensions. For
example, replacing that landscape document with a 93x197 portrait changes
the RGB row stride from 591 to 279 bytes even when the two files contain
the exact same raster bytes. To edit that portrait in the same session:

```sh
nuis run-artifact out --native-session batch --open-args 1,0,0 \
  --event-file original.ppm --event-frame-output landscape-preview.ppm --event-command render \
  --event-file portrait.ppm --event-frame-output portrait-preview.ppm --event-command render \
  --event-command zoom=2 --event-command pan_x=999 --event-command pan_y=999 \
  --export-source edge-source.ppm --event-frame-output edge-preview.ppm --event-command render \
  --close-args 0,0
```

On the 93x197 portrait, 2x starts at (6,68) and the pan stops at (13,137).
`--export-source` captures those 80x60 **unfiltered** source pixels before
the redraw; the file is published after a successful Finish. The last
`render` presents the filtered preview without reopening the file.

In the batch registration, `crop_width=N` and `crop_height=N` resize a
2x selection in source pixels without moving its upper-left corner or
submitting a draw. For example, on that same portrait, start at (6,68),
set width to 37 and height to 109, then pan to the bottom right: the
selection stops at (56,88). At that origin, width 38 or height 0 leaves
the previous rectangle untouched. An export writes the selected rows
at their original resolution; `render` samples them into 32x24 as before.
This command edits an existing selection: switching from 1x to 2x still
requires the default 80x60 rectangle to fit. The dedicated provider-free
`crop` registration instead takes its dimensions at open.

For two crops on one provider connection, attach each exported file and
its own destination to its render event. With `raw-selection.ppm` from
above, this adds a crop at (13,41) and writes the previews in order:

```sh
nuis run-artifact crop-out --native-session crop --open-args 56,30,80,60 --input-file source.ppm \
  --event-args -43,11 --export-source second-selection.ppm --close-args 0,0
nuis run-artifact out --native-session batch --open-args 1,0,0 \
  --event-file raw-selection.ppm --event-frame-output first-preview.ppm --event-command render \
  --event-file second-selection.ppm --event-frame-output second-preview.ppm --event-command render \
  --close-args 0,0
```

Named commands bind to the built registration. If using raw `--event-args`
after rebuilding this example, the fourteen scalars are
`do_threshold,arg_threshold,do_undo,do_render,do_zoom,arg_zoom,do_pan_x,arg_pan_x,do_pan_y,arg_pan_y,do_crop_width,arg_crop_width,do_crop_height,arg_crop_height`.
Both size flags may be set in one raw event to validate and apply a pair
atomically. Do not combine a size edit with another command.
`--presented-frame-output` writes the last **presented** RGBA8 frame as P6 (without alpha)
after a successful close and provider Finish. It never overwrites a file,
opens a window, reads an earlier result stream, or runs a second draw.
A session that presents nothing has no preview P6 to save.

To process successive documents with the same edit settings and provider
connection, bind each input and new output path to its own render event:

```sh
nuis run-artifact out --native-session batch --open-args 2,56,30 \
  --event-command threshold=129 \
  --event-file source.ppm --event-frame-output selection.ppm --event-command render \
  --event-file crop.ppm --event-frame-output compact-preview.ppm --event-command render \
  --event-file source.ppm --event-frame-output full-preview.ppm --event-command render \
  --close-args 0,0
```

Here `source.ppm` is 160x120 and `crop.ppm` is 80x60. The first render
uses the 2x selection at (56,30). Successfully rendering the compact document
sets the viewport to 1x at (0,0); the last render therefore shows the entire
original, not the earlier selection. Output remains 160x120 throughout.
Threshold and its undo slot survive the switch. A rejected compact document
does not reset the view. Rendering alone never repairs an invalid opening viewport.

Each render reads a bounded snapshot and can deliver only its own frame.
If Nuis rejects a readable but malformed P6, its output is absent, the
previous input stays selected, and later documents still run. After a
successful close and provider Finish, accepted outputs are written in order;
the command exits nonzero if any document produced no frame. A provider
failure before Finish publishes none of the queued outputs. An unreadable
or oversized input also aborts the session rather than reaching Nuis as a
malformed image. Output files
are created individually, not as an atomic filesystem transaction. Do not
combine these per-event paths with `--presented-frame-output`.
Use standalone events for edits: attaching document paths to `zoom` produces
no frame, so neither the proposed document nor the edit is committed.

At 2x, **Command-E** exports the selected region at its current size from the open
document as a new P6 file. It uses the current Nuis viewport immediately,
even before Space, and copies the original RGB triplets without sampling
or shader inversion. A file staged with Command-O is not the document
being exported, and flipping the preview never reverses the exported rows.
At 1x there is no crop to export; an existing
destination is never overwritten. Command-S still saves the displayed frame.

To open that selection as a document, run the same `--reload` command with
the Command-E file instead of `saved.ppm`. Its first draw shows the same
pixels as the original selected view, on the same 160x120 output. On an
80x60 document, use C (not Z) to select a further 40x30 crop.

## Data Path

1. `PixelMagicPixels.fill_checkerboard` fills a 32x24 image using packed RGBA8
   integer pixels. Two composed scalar Nuis helpers compute coordinates and color
   selection as actual YIR calls. Nested unit-step Nuis row/pixel loops fill caller-owned storage
   with guarded `if`/`else` color writes through private registered YIR helpers;
   unselected arms perform no pixel access, replacing the recursive workaround.
   Scalar division/remainder and buffer indices are checked; the acyclic scalar
   helpers also use branch-local input guards before coordinate division and
   distinct early-return/fallthrough paths for the two phases. Nested
   `if`/`else` and early returns lower to typed guarded blocks with shared suffixes.
   The underlying fill-and-statistics API carries two i64 totals between iterations:
   red-pixel count and packed-pixel sum. Red count changes only inside the red write
   branch, with an untaken guard preserving its seed; the sum updates after either
   color arm. Its red-count/boolean wrappers retain their
   previous contract. Native/reference tests compare both statistics and pixels.
   The native multi-carry helper currently allocates/releases one aggregate each iteration.
   The loop returns
   ordinary LoopState fields, not a PixelMagic-specific runtime result.
   Private row-range helpers clamp partial rows, and inner counters reset each row.
   Inner loops remain actual function-body YIR loops and share callback fuel.
   The app then calls `PixelMagicPixels.recolor_run` on the first row, marking its
   first same-color run green by default, or white with the alternate marker.
   A guarded `break` stops at the first different pixel:
   exactly four pixels are written and the fifth helper invocation exits at index 4.
   The callback checks all three returned fields before submitting the image.
   The range is linear; the app supplies a row boundary rather than teaching the
   library or CPU driver about this particular image. Arbitrary loop carries,
   step-before-break and unstepped continue remain outside the admitted subset.
2. `copy_bytes` creates an owned snapshot. The app overwrites the original first
   pixel and frees the original Buffer before binding the snapshot.
3. `shader_storage_binding(PixelMagicImageSurface.STORAGE_SLOT, snapshot)`
   requests one immutable u32 array at the shader's storage slot (default 3).
   Shader checks each snapshot element fits u32 and serializes little-endian
   words. Nuis `Bytes` currently stores i64 Buffer elements, so this is an
   explicit checked conversion, not a reinterpretation of host memory.
4. The same window returned by the uplink is passed to the draw and bound by
   `shader_uniform_binding(PixelMagicImageSurface.UNIFORM_SLOT, gpu_packet)`
   (default 2). Its three exact integer values
   occupy the first three lanes of the fragment uniform; the fourth is zero.
   In the live headless bundle this conversion runs as a linked, site-specific
   LLVM routine. It holds the resulting uniform on the stack and calls the
   registered host continuation once to submit this draw. It does not take
   ownership of the Data window or the pixel snapshot. The replay path
   computes the uniform independently and does not invoke the native submitter.
   The 3,072-byte pixel payload travels outside the combined descriptor
   (at most 512 bytes) in bounded IPC v4. An inherited-FD carrier forwards it
   to Metal; application paths and pointers cannot select device resources.
5. `PixelMagicImageSurface` reads the array and inverts RGB in inline WGSL.
   Generated MSL bounds-checks array reads, returning zero outside the array.
   Reflection checks both read-only slots, their types and sizes before upload.
6. Full/clear/full GPU frames return through ns-nova completion, presentation,
   and commit. The first and third images invert complementary checkerboards,
   each with a 20x5 magenta marker at the top left. The first 5x5 pixels encode
   the three received packet fields in alpha (213 and 243 on the two full
   frames), so readback also checks that the GPU consumed this frame's packet.

## Verify

Run from the repository root:

```sh
CARGO_INCREMENTAL=0 cargo run -q -p nuis -j 1 -- check examples/projects/domains/ns_nova_image_showcase
CARGO_INCREMENTAL=0 NUIS_TEST_QUIET_SUCCESS_LOGS=1 cargo test -q -p nuis --bin nuis artifact_device_sample_shader_render -j 1 -- --test-threads=1
```

The bounded pixel-loop regressions compare native/reference generator output and,
on an Apple Silicon Metal host, the actual headless CLI build/run-artifact path:

The Nuis generator uses nested row/pixel loops. Red pixels update both statistics,
explicitly step and `continue`; the remaining blue write is skipped. This exercises
iteration-local control through ordinary YIR functions, not a PixelMagic runtime opcode.
The subsequent recoloring operation exercises a real early exit. The packaged YIR
must retain its `scoped_call_i64_carries_break` action; direct-session replay checks
five helper invocations, stop index 4 and four marker writes in each callback.
The independent output oracle includes the marker, so skipping the operation or
continuing into a later same-color run changes the expected image.

```sh
CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1 cargo test -p nuisc --test pixelmagic_buffer_loop -j 1 -- --test-threads=1
CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1 cargo build -p yir-pack-aot -p yir-runtime-host -j 1
CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1 cargo test -p nuis --test headless_image_loop -j 1 -- --test-threads=1
```

The headless test also checks direct-session replay, executable/YIR identity drift,
argument admission and failure without successful close on exhausted replay.
This is embedded-YIR callback execution with a real GPU, not a native callback ABI.

## Run The Compiled Artifact

The default AOT route below now passes its LLVM checkpoint and compiled-image
regression: owned-Bytes cleanup returns pack the declared aggregate return layout.
This fix does not switch the regression to `headless-aot-bundle`. The resulting
window-capable bundle still runs CPU callbacks through embedded YIR, so a passing
compiled host plus real Metal is not a claim of fully native CPU callback dispatch.

On an Apple Silicon host with the registered Metal adapter, run from the repository
root. `CARGO_BUILD_JOBS=1` also bounds the packer's nested runtime build:

```sh
CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1 cargo run -q -p nuis -- build examples/projects/domains/ns_nova_image_showcase build/ns-nova-image
CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1 cargo run -q -p nuis -- run-artifact --export-frame build/ns-nova-image/result.ppm build/ns-nova-image
```

The executable runs one complete Nuis lifecycle without opening a window and
exports the last presented frame as native-resolution 160x120 binary PPM.
All three GPU dispatches, completion gates and GLM releases still execute.
Startup derives missing provider registration from the verified artifact plan;
it does not require a preceding `--json` inspection and does not overwrite an
existing registration to hide invalid evidence.
The output path must be new; use another filename for a subsequent export.
`--json` is inspection-only and cannot be combined with this execution option.
Missing or ambiguous IPC/replay sources fail rather than using reference pixels.

The device regression now launches this compiled binary through `run-artifact`,
not a test executable. It checks every GPU pixel
against the image algorithm, live/replay byte equality, compiled binding authority,
physical completion, graph release, and single-worker executable-cache reuse.
Replay stores input descriptors, not another image payload; changed input content
or layout must not consume an old frame. The same binary also exports identity-checked
replay with the external `.yir` file temporarily absent, proving embedded execution.
Failed dispatch does not create a partial output; existing files are not overwritten.

## Registered Window

After the same build, launch the event-driven path explicitly:

```sh
CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1 cargo run -q -p nuis -- run-artifact --window-session window build/ns-nova-image
# Initial redraw, space, one ignored non-BMP logical input, then explicit close:
CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1 cargo run -q -p nuis -- run-artifact --window-session window --window-events 32,128578 build/ns-nova-image
# Explicit Nuis parent receives the child outcome before its own cleanup:
CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1 cargo run -q -p nuis -- run-artifact --window-session window --window-parent-session parent --window-events 32,128578 build/ns-nova-image
```

Space toggles the GPU-processed checkerboard. The window's close button waits for
Nuis close and the provider acknowledgement. Scripted input traverses the actual
AppKit event queue as logical events, not synthesized physical keys. No application
names, fields or image policy are embedded in the generic host adapter.
The optional parent registration selects `parent_open`, `parent_event` and
`parent_close` in this Nuis source. It records the child's canonical terminal
status/cleanup/failure and outcome count. It opens once before the child, with
CPU-only, callback-rooted initialization, then processes the one outcome on a
separate worker. Successful parent cleanup cannot clear a failed child exit.
This is a one-child profile, not a general supervisor or native parent ABI; see
the [parent contract](../../../../docs/reference/nuis-yir-application-outcome-pump-v1.md).
Without `--window-session`, the old preview route is unchanged. This first window
profile still has the provider's 256-dispatch and 64 MiB replay limits. It can wait
idle between inputs without reconnecting or resetting clocks/budgets; an incoming
request has a 120-second deadline from its first byte, with separate reply/write
timeouts. It does not support general IME, pointer input or unlimited dispatches.
Replay capacity is reserved from the registered output extent before GPU work.
Loading checks the complete 64 MiB aggregate and bounded files before consuming
pixels; invalid replacement evidence no longer erases a prior valid replay.
The live session test includes idle gaps longer than an injected short request
deadline, retaining the same Metal worker and clock lineage. This is not yet a
long-duration window soak test or peer-failure recovery mechanism.
Window profile v3 calls `window_close(state, reason: i64, failure: i64)`. Nuis decodes
close intent and the separately observed failure category, saves the first fault
in `NovaAppState.failure_kind`, and marks failed status without replaying a frame
or clearing an earlier failure. Successful cleanup is not successful
execution: the host reports both separately, and late Finish failure still fails
the run without repeating close. Provider failure gets a five-second supervised
cleanup grace, not a retry or fresh budget. Rebuild older v1/v2 bundles, state
artifacts and close helpers together. The compiled-window test injects a provider reader failure and
verifies completed cleanup, failed execution and unchanged prior replay evidence.
It also exhausts a two-frame replay with a third draw in the same compiled binary.
IPC v4 carries typed rejection phase/sequence/code; categories are not guessed
from diagnostic wording, and late Finish errors do not re-enter Nuis cleanup.
The bare aggregate-call return guard limitation remains; the event helper uses an
equivalent supported leading guard. See the
[window contract](../../../../docs/reference/nuis-yir-window-session-v3.md).

## Cancellation Boundary

`WindowSession::cancel` and `nuis_window_session_cancel` now forward an independent
host cancellation ticket, including while work is pending. Its generic poll/free
ABI can observe retirement after the window is freed, without executing implicit
Nuis close or creating a terminal outcome for the parent. A late worker fault can
appear in the ticket without rewriting the window's last observed state.

The packaged host now exposes an explicit scripted cancellation route:

```sh
cargo run -p nuis -- run-artifact --window-session window --window-events '32,128578' --window-cancel-after-events target/ns-nova-image
```

Use the output directory from your build. This requires `--window-events`
(an empty script is allowed after the initial redraw) and rejects a parent
session before launch. Rebuild older bundles: cancellation support must be
declared in `bundle.txt`. No new Nuis intrinsic or CFFI signature grant is added.

After the last event reply, the host requests cancellation, frees the window,
and polls the independent ticket. It logs `window_session_host_retired` only on
receipt and exits with code 130, or 1 if that receipt is lost. It does not run
close, publish a terminal application outcome or deliver to a parent. The close
button and ordinary quit still use explicit close/Finish, not this option.

This command deliberately remains **non-successful**: the live provider sees EOF
without Finish and `run-artifact` reports that incomplete provider lifecycle.
There is no provider cancellation/drain message yet, and old replay evidence is
preserved. Compiled live Metal tests exercise one/two rendered frames before
cancellation; compiled replay also verifies exit 130. Gated host fixtures test
pending, late-fault and missing receipts without claiming device interruption.
Host retirement does not certify that GPU resources are drained or reusable. See the
[cancellation contract](../../../../docs/reference/nuis-yir-application-cancellation-v1.md).

## Remaining Limits

This is a **native host executable with an embedded YIR lifecycle runtime**, not
fully native CPU lowering, a self-contained Nsld image or a stable interactive app.
`nuis run-artifact` still supplies the registered provider session and artifact
sidecars. The compiler/runtime remain pre-self-host Rust; the existing Metal and
AppKit adapters remain OS compatibility glue, not implementations of the image app.
One fixed-size read-only array, one target, and one render stage pair are admitted.
Texture samplers, mixed bindings, persistent GPU contexts, dynamic extent, and
self-contained host-runner result injection remain open.
