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
launch, not packed pixel arguments. Nuis checks the exact header
`P6\n160 120\n255\n` and 57,600 RGB bytes; a short file, trailing data or
wrong header yields no frame. The program samples the top-left pixel of each
5x5 block into its existing 32x24 texture and **inverts it again** on the GPU.
This reopens the actual export; it is not a lossless 160x120 editor. An edit
to the file on disk does not replace the open session's snapshot.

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
3. `shader_storage_binding(3, snapshot)` requests one immutable u32 array.
   Shader checks each snapshot element fits u32 and serializes little-endian
   words. Nuis `Bytes` currently stores i64 Buffer elements, so this is an
   explicit checked conversion, not a reinterpretation of host memory.
4. The same window returned by the uplink is passed to the draw and bound by
   `shader_uniform_binding(2, gpu_packet)`. Its three exact integer values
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
