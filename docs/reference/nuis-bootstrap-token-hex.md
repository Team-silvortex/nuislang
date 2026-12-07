# Compiler ownership slices: source spans, comparisons and token records

Before parsing, the opt-in compiler uses
[`ascii_identifier.ns`](../../tools/nuisc/components/ascii_identifier.ns) to
recognize ASCII identifiers: letters or underscore first, with digits allowed
after the first byte. The scanner receives four source bytes, least significant
first, and a start/continuation flag. It returns the number accepted before
the first nonmatching byte. A partial final window is zero-padded; Rust checks
the count against the actual window and splits only on a UTF-8 boundary. No
source pointer crosses this ABI. Long words span any number of windows.

After an ASCII digit, [`decimal_span.ns`](../../tools/nuisc/components/decimal_span.ns)
recognizes `[0-9]+(\.[0-9]+)?`. The native function examines four bytes plus a
fifth lookahead byte, consumes at most four, and reports the count and whether
the span is fractional. For `123.4` the fourth byte belongs to the number;
for `123.` or `123..4` it does not. A sign is a separate token; exponent
and radix notation are not added. Fractions keep their original spelling.
Only complete integer spans enter [`decimal_i64.ns`](../../tools/nuisc/components/decimal_i64.ns):
it folds one to four digits at a time and checks the i64 bound before each
multiply and add. Leading zeros have no length limit. On overflow, the host
reports the original digit span, not just the window at which conversion stopped.
Stage0 and the handoff verifier independently convert integer spans in Rust.

After an opening double quote, [`quoted_string.ns`](../../tools/nuisc/components/quoted_string.ns)
finds the first unescaped closing quote. Each four-byte reply either identifies
the delimiter lane or carries one pending-escape bit into the next window.
Backslash runs can cross any number of windows; UTF-8 continuation bytes and
zero padding cannot be mistaken for delimiters. EOF without a real closing
quote still reports `unterminated string literal`. Only after the delimiter is
confirmed does [`string_unescape.ns`](../../tools/nuisc/components/string_unescape.ns)
decode the body. Plain strings bypass the decoder. At the first backslash the
adapter starts sending four UTF-8 bytes at a time; each nine-bit result either
emits a byte (including NUL) or suppresses the backslash and arms the next byte.
Only actual input lanes contribute output or carry. Unknown escapes preserve
the escaped scalar's UTF-8 bytes; only `\n`, `\r` and `\t` map to named
control characters. Rust checks the returned bytes as UTF-8 and resumes after
the closing quote. No string syntax changes.

The ordinary parser and the candidate handoff writer use the selected scanners.
The handoff verifier **always** retokenizes with the Rust reference scanners.
Stage0 and the verifier still decode strings in one Rust pass. Comments and
the contents of inline WGSL blocks also retain their existing rules.

At the comparison precedence level, the candidate calls
[`comparison_op.ns`](../../tools/nuisc/components/comparison_op.ns) with up to
two symbol scalars, not source bytes or AST pointers. The leaf returns no match,
`<`, `<=`, `>` or `>=`. The host checks the returned operator against the
available tokens before advancing the cursor, parses the right operand and
builds the same left-associated AST. Trivia already discarded by the lexer
does not separate a pair: `< /* gap */ =` is still `<=`. Generic argument
lookahead runs before this decision and is unchanged.

The next precedence level calls [`equality_op.ns`](../../tools/nuisc/components/equality_op.ns)
for `==` and `!=`. It uses the same two-symbol input and never consumes a
lone `=` or `!`. Statement assignment and prefix negation keep their own
parsers. For example, `flag = !other;` is an assignment, whereas
`flag == !other` compares against a negated operand. Stage0 recognizes both
relational and equality operators directly from the Rust token slice.

[`logical_op.ns`](../../tools/nuisc/components/logical_op.ns) recognizes
pairs of ampersands or pipes. The AND and OR parser levels consume only their
own operator, so `a || b && c` still groups as `a || (b && c)`. A lone
`|` in a match pattern never goes through the expression parser. Recognition
does not evaluate either operand.

An explicitly built candidate `nuisc` calls the native function in
[`token_hex.ns`](../../tools/nuisc/components/token_hex.ns) when writing the
canonical token handoff during an AOT build. Nuis owns every byte of all seven
record kinds: the label, TAB when present, payload and final LF. Text payloads
are lowercase hex, integers are signed decimal, symbols are unsigned Unicode
scalar values in decimal, and an arrow is just `arrow\n`. Empty text still
gets its TAB and LF. The stream header is separate and still Rust-owned.

The private scalar ABI takes the token kind (the same IDs as
`StdCompilerTokenEmit`), chunk index, numeric value, and next available byte
(-1 for end of input). The low 32 return bits are up to four ASCII bytes in
least-significant-byte-first order; the upper bits request continue (0),
consume one byte (1), or finish (2). Rust checks the cursor, validates and
appends the bytes, and bounds the number of calls by input length plus ten.
The input is never truncated to the bounded stdlib materializer's page size.
No buffers, pointers or allocator cross the boundary, and no additional
application runtime is linked.

Selection belongs to the **compiler builder**, not the application manifest.
The opt-in retains its original `NUISC_TOKEN_HEX_STAGE0` name.
An ordinary Cargo build still produces the Rust implementation without a
previous Nuis compiler or extra LLVM tools. In both compilers, the independent
Rust reader checks the written payload against source and canonical encoding.
The stage producer identity and on-disk protocol are unchanged. A cache hit
can restore an already verified handoff; it is not evidence of Nuis execution.
The rest of tokenization, parsing and the runtime are not transferred by these components.

## Reproduce or roll back

On a native macOS or Linux build host, start at the repository root with
compatible LLVM `opt` and `clang` on PATH (or set `NUISC_LLVM_BIN` to their
shared bin directory), and `ar` available. Cross-building the candidate is
not supported. Use the normal Cargo target directory; no second tree is needed.

```sh
export CARGO_INCREMENTAL=0
unset NUISC_TOKEN_HEX_STAGE0
cargo build --locked -j1 -p nuisc --bin nuisc
work=$(mktemp -d)
cp target/debug/nuisc "$work/stage0"
export NUISC_TOKEN_HEX_STAGE0="$work/stage0"
cargo test --locked -j1 -p nuisc --lib frontend::
cargo build --locked -j1 -p nuisc --bin nuisc
bash scripts/check-token-hex-bootstrap.sh "$work/stage0" target/debug/nuisc
unset NUISC_TOKEN_HEX_STAGE0
cargo build --locked -j1 -p nuisc --bin nuisc
```

Use a **frozen, trusted compiler**, not the binary Cargo is about to replace.
If selected component manufacture fails, the candidate build fails; it does
not silently fall back. The saved stage0 is immediately usable for rollback.
After rebuilding the default, the temporary stage0 copy can be discarded.

The smoke first runs `nuisc check` on the argv CLI, a float task and a text
output program. Traces must show native identifier, decimal and quote scans
and native integer conversion and escape decoding without record writing; a plain literal must
not invoke escape decoding. It compares diagnostics for an invalid identifier, an
overflowing integer followed by a dot, a zero-padded overflow after a minus
sign, and EOF immediately after an escaped quote. A separate trace checks that
the candidate actually reported overflow from the Nuis converter.
It then builds the CLI twice with the candidate and
once with stage0, each with its own empty project cache. It requires native
scans and a complete native record, verifies the build manifests, compares
the five canonical stage payloads and their handoff manifest byte-for-byte,
and executes all three applications. It also cold-builds the float-task source
with each compiler, compares the handoffs, and requires both native binaries to
return 29 after their f32/f64 tasks complete. For the text program it compares
cold handoffs and checks both executables' stdout against independently specified
bytes, including a quote, backslash, tab, carriage return, newline and unknown
ASCII/Unicode escapes. Both compilers also build the integer component's own
source from cold caches. Its handoff must encode the maximum i64 canonically,
and each executable appends the last digit at the cutoff and returns 7
(`i64::MAX % 100`). This tests handoff reproducibility, not
bit-identical platform executables or a self-compiling compiler. A second
standalone probe compiles the comparison component itself: both token widths
must appear in candidate traces, both executables must return 6, and malformed
comparisons must fail with the same full diagnostics as stage0.
The equality component's standalone entry mixes assignment, negation,
comparisons and both equality operators (with comments between their tokens).
Both compilers must produce identical handoffs and executables returning 12.
Lone infix `=` and `!`, and `!=` without a right operand, are rejected with
identical diagnostics.

The [short-circuit CLI](../../scripts/bootstrap/fixtures/logical_effects.ns)
uses the actual argument count to choose its left operand. With no extra
argument it writes exactly `O` and exits 0; with one it writes exactly `A`
and exits 3. Both bytes and exit statuses are checked independently of stage0.
This exercises guarded native calls: a leading `if` tests a bool parameter
against an `@noinline` bool-returning helper with scalar arguments. The write
is inside the helper. This does not admit arbitrary inline FFI expressions,
speculative writes or resource captures on a logical RHS.

Append `--showcase-window` to the smoke command to cold-build the full ns-nova
showcase's strictly native `window` registration with both compilers, compare
their handoffs and verify the candidate manifest with stage0. This does not
run a graphics provider.

### Live window comparison

With the two frozen compilers above, run this on an Apple Silicon Mac with a
desktop session and Metal:

```sh
bash scripts/check-token-hex-bootstrap.sh "$STAGE0" "$CANDIDATE" --showcase-window-live
```

The gate requires independent cold builds, candidate-only native frontend
traces, matching handoffs and LLVM IR, and manifests verified by stage0. It
passes those **exact two bundles**, not a rebuilt example, to the same AppKit
presenter. Each bundle is launched four times:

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
disabled, restored and no-redo cutoff checks without a window or provider;
the emitted LLVM and stage handoffs must agree. The window imports the same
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

For a headless mixed-size check on M2, run the same bootstrap script with
`--showcase-batch-live`. Each compiler cold-builds the strict `batch`
registration. On one connection it switches between full-size and compact
documents, then explicitly selects centered and full views of the committed
source. Six render events must each present one frame; the filter and zoom
edits must present none, including the last edit before close. The check
independently derives the upload hash, threshold uniform and Metal RGBA for
every draw, plus the three document P6s. It requires dispatches 0..5 and
Finish 6. A separate launch deliberately pairs a staged compact input with
a zoom edit: that output must be absent and the next render must still match
the original off-center selection (one dispatch, Finish 1, nonzero exit).
Both checks need Metal but no window.

Use `--showcase-reload-close-live` to isolate the close race. Each strict
bundle first renders the original and replacement through the ordinary
launcher as separate controls. In the race, the test launcher pauses after
decoding dispatch 1, before forwarding it to the real Metal provider. While
that request is outstanding the window saves the first frame, queues another
Space and requests close twice. Only then is dispatch 1 released unchanged.
The gate compares the saved PPM with the original RGB and the drained frame
with the replacement control. It also checks the original image object's
identity and bytes after drain, exactly two dispatches, one Finish and one
close acknowledgement. This orders host close intent against the provider
request; it does not establish GPU preemption or physical compositor timing.

The same gate then reopens each unchanged bundle with the successful
provider results moved out of its output directory. After close intent the
replacement draw again runs on Metal. The test adapter checks both complete
pixel buffers against the successful run and requires the second physical
clock to advance. Three independent launches distinguish transport failure
from completion failure:

| Replacement reply delivered after close intent | Required exit |
| --- | --- |
| Genuine header and fence, socket closed one payload byte early | 87 (interrupted transport) |
| Complete pixels, damaged completion tag | 88 (invalid completion) |
| Complete pixels, first frame's fence replayed | 88 (invalid completion) |

In all three cases the window must retain the first image and saved PPM
with no retry, drain, Finish, successful close receipt or partial replay.
Correct pixels alone are not proof that this dispatch completed.

`--showcase-reload-reject-live` repeats that ordering with a temporary Nuis
source variant. The first draw still requests one instance. After that frame
commits, the replacement requests 258 (the provider admits at most 256).
The barrier delays the request without editing it or manufacturing an error.
Each file must still render when opened by itself. In the held session the
required outcome is a provider budget diagnostic and exit 83, not a lost
connection or successful close. The original bitmap and the pending save
must survive unchanged; there must be no retry, drained pixels, Finish,
close acknowledgement or published partial replay.

To exercise a real provider refusal with the same close interleaving, run:

```sh
bash scripts/check-token-hex-bootstrap.sh "$STAGE0" "$CANDIDATE" --showcase-window-reject-live
```

Both compilers cold-build the same private copy of the showcase. Only the
frame-dependent instance count changes: the first draw is within the Metal
budget and the second exceeds it. Each bundle first presents normally to
establish its pixel baseline, then runs the visible-first close probe. On M2,
both runs retained the original image (one assignment; all 76,800 bytes
matched the baseline). The client attempted one connection and dispatches 0
and 1 only. The second draw was explicitly rejected, not drained: no second
event or close acknowledgement, no partial result stream, and no successful
close. The presenter propagated launcher exit **83**. Missing acknowledgement
alone is not a rejection code: even a zero child exit without the required
acknowledgement is a window failure. The ordering tested here is close intent
before the host consumes the event reply, not GPU cancellation.

To distinguish transport loss from an explicit refusal, use the unmodified
showcase and the same two frozen compilers:

```sh
bash scripts/check-token-hex-bootstrap.sh "$STAGE0" "$CANDIDATE" --showcase-window-disconnect-live
```

Each exact bundle first runs with the ordinary launcher: the first bitmap is
installed, and a valid second draw can be drained on close. The disconnect
run uses a separately built test launcher with the same manifest checks and
supervisor. Its request reader serves dispatch 0 normally, then half-closes
the provider socket after reading dispatch 1, before executing it or writing
any reply. The bundle and presenter are unchanged; ordinary builds have no
fault-injection switch. On M2 both compiler lanes exit **87** (transport
interrupted), keep the original image and publish neither a second event nor
a successful close. The gate checks the wire attempts, all installed bytes
against the successful first result, and absence of a drain or partial output.

For a complete reply with invalid completion evidence, run:

```sh
bash scripts/check-token-hex-bootstrap.sh "$STAGE0" "$CANDIDATE" --showcase-window-completion-live
```

For each unchanged bundle the gate first records both successful Metal results,
then checks disconnect (87), a malformed completion tag (88), and replay of
frame 0's otherwise valid completion on frame 1 (88). For the last two cases
the test launcher checks both original pixel buffers against that bundle's
normal installed and drained bitmaps and requires the physical clock to have
advanced. Only then does it change the completion field and flush the full
second reply. The window must keep the first image with one assignment, send
no retry, and exit without acknowledging the failed event or close. This is
failure after device execution, not cancellation of the GPU draw.

After the stale-completion process exits with 88, the same gate explicitly
opens a new window on the **same bundle and output directory**, using ordinary
`nuis`. This is not a retry by the failed session. The new view starts with
zero assignments. Its initial redraw installs the first image; a Space event
through the AppKit responder asks the Nuis callback for the next one. The gate
reads back both installed bitmaps and compares each with its own new Metal
result and with the corresponding pre-failure pixels. It requires a new
connection, dispatches 0 and 1, one Finish at 2, a single close acknowledgement
and exit 0. Neither frame is drain-only in this launch.

### Strict image registration

From the repository root, with two frozen compilers, run:

```sh
bash scripts/check-token-hex-bootstrap.sh "$STAGE0" "$CANDIDATE" --showcase-image
```

The strict [showcase registration](../../examples/projects/domains/ns_nova_image_showcase/nuis.toml)
previously failed in [`NovaAppRuntime.close`](../../stdlib/ns-nova/lib/app_runtime.ns):
inlining `reason_failure` left a literal `NovaCloseReason.Requested` and a
match, but no private call carrying that enum's layout. The compiler now keeps
the complete source declaration as [YIR metadata](yir-langref.md#3-module-structure).
The [predicate check](../../crates/yir-lower-llvm/src/native_session/unit_enums.rs)
requires matching nominal evidence for every possible input, not just the
selected arm. The strict callback's public state and ABI do not change.

On the macOS arm64 host, stage0 and two successive seeded candidates cold-built
`native-session-aot-bundle:image`; the five stage payloads, handoff manifest
and LLVM IR matched byte-for-byte, and stage0 verified each build manifest.
Without a live draw provider all binaries refused to start, without publishing
state or falling back. This is a packaging and admission check, **not** a GPU
frame. Use `bash scripts/check-frontend-generations.sh --showcase-image` to
exercise the same gate across two successive seeds.

### Live image delivery

On an Apple Silicon Mac with Metal and local Unix sockets available, opt in
to a separate execution check. It keeps the missing-provider rejection above
and then runs the **same two freshly built bundles** through the same
`nuis run-artifact --native-session image` front door. It never supplies a
replay stream. The build-only flag remains usable without device access.

```sh
bash scripts/check-token-hex-bootstrap.sh "$STAGE0" "$CANDIDATE" --showcase-image-live
```

On M2, stage0 and one stage0-seeded candidate each opened with
`640,400,60,0`, received inputs `0` and `2`, and closed at tick `17`.
For **each** input the [execution test](../../tools/nuis/tests/headless_image_loop/strict_image.rs)
requires exactly one packet output/input pair, one provider draw, one frame
output/input pair, one presentation and one state commit, in that order. It
checks the bound uniform and storage upload, reads back all 76,800 RGBA8 bytes
per frame against the expected 160x120 checkerboard, and matches the published
frame to the provider receipt. The two pixel hashes in input order were
`0x93b89f8a81019ec7` and `0x6596dae1f893a161` for both compilers.

Metal command-buffer completion clocks must increase **within** each launch;
their absolute values are not compared across launches. The Nuis receipt
identity and complete state are compared: two presentations, no drops, logical
completion ticks 2 and 4, and stopped status preserving the second receipt.
This is headless hardware execution, not an on-screen window, a performance
measurement, other-backend coverage, or evidence of additional self-hosting.

## Seed the next generation

From the repository root, with the same native LLVM tools and `jq` available:

```sh
bash scripts/check-frontend-generations.sh --showcase-window
```

This check freezes the default Rust stage0, builds candidate 1 with it, then
uses **candidate 1**, not stage0, to compile the component sources linked into
candidate 2. Cargo still builds the surrounding Rust executable. A test-only
wrapper records the seed's actual invocations inside those builds. For each
component the check requires a cache miss in both generations, native frontend
traces only in the second seed pass, and byte-identical source, tokens, AST,
NIR, YIR, handoff manifest and LLVM IR. When manufacturing the comparison
component, the second seed pass must itself use both single- and paired-token
comparisons. While manufacturing the equality component, and while cold-building
the selected strict showcase registration, the candidate must recognize both `==` and `!=`.
Likewise both logical operators must be consumed during manufacture of their
own component and while compiling the showcase.
A fresh Cargo artifact alone is not
evidence that the seed ran.

Both candidates must separately pass the application smoke against the same
frozen Rust stage0. The check uses one Cargo target tree, deletes its temporary
receipts and rebuilds the ordinary compiler on exit. This demonstrates
two-generation manufacture of the linked frontend components, **not** full
compiler self-hosting, identical platform executable bytes, or GPU execution.
