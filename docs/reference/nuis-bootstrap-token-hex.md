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

The same source supplies a second leaf, `arithmetic_op_v1`, for the three
tighter levels in a comparison operand. It takes one symbol scalar and a
level (1 for `^`, 2 for `+` or `-`, 3 for `*`, `/` or `%`). Zero leaves the
cursor in place. Tags 1 through 6 select those operators in order. Rust
checks the spelling and level before consuming a token and still builds the
left-associated tree. Prefix negation and dereference keep their own
parsers. A speculative expression parse can be rolled back
before an assignment, so a trace alone does not establish the final AST.
Both leaves come from one cold seed invocation. This is a private compiler
interface and leaves the bootstrap language subset and stage handoff intact.

The next precedence level calls [`equality_op.ns`](../../tools/nuisc/components/equality_op.ns)
for `==` and `!=`. It uses the same two-symbol input and never consumes a
lone `=` or `!`. For example, `flag = !other;` is an assignment, whereas
`flag == !other` compares against a negated operand. Stage0 recognizes both
relational and equality operators directly from the Rust token slice.

After a potential assignment target the seeded statement parser calls
`assignment_op_v1` from the same equality module. It returns zero for
no match, including `==` and `!=`. Tags 1 through 6 select `=`, `+=`, `-=`,
`*=`, `/=` and `%=` in order. Rust checks the full spelling before advancing,
including the second token when the leaf selects a single `=`. The parser
uses the same selection after a full expression, so `x + 1 = 3;` reaches
the original invalid-target diagnostic through the native leaf. Rust still
checks the target and expands compound assignment. The
`statement-parse` trace distinguishes this selection from expression
lookahead. The two leaves share one seed compilation.

[`logical_op.ns`](../../tools/nuisc/components/logical_op.ns) recognizes
pairs of ampersands or pipes. The AND and OR parser levels consume only their
own operator, so `a || b && c` still groups as `a || (b && c)`. A lone
`|` in a match pattern never goes through the expression parser. Recognition
does not evaluate either operand.

An explicitly built candidate `nuisc` calls the native function in
[`token_hex.ns`](../../tools/nuisc/components/token_hex.ns) when writing the
canonical token handoff during an AOT build. Nuis writes the complete
`nuis-token-stream-v1` header with its LF, including for an empty token
sequence. It also writes every byte of all seven record kinds, including the
label, TAB when present, payload and final LF. Text payloads
are lowercase hex, integers are signed decimal, symbols are unsigned Unicode
scalar values in decimal, and an arrow is just `arrow\n`. Empty text still
gets its TAB and LF.

The private scalar ABI uses selector zero for the header with no payload.
Selectors 1 through 7 keep the token kind IDs of `StdCompilerTokenEmit`.
Rust checks the returned header against the protocol before appending
records. Header and record completion have separate trace lines. The
remaining arguments are the chunk index, numeric value, and next available byte
(-1 for end of input). The low 32 return bits are up to four ASCII bytes in
least-significant-byte-first order; the upper bits request continue (0),
consume one byte (1), or finish (2). Rust checks the cursor, validates and
appends the bytes, and bounds the number of calls by input length plus ten.
The input is never truncated to the bounded stdlib materializer's page size.
No buffers, pointers or allocator cross the boundary, and no additional
application runtime is linked.

Selection belongs to the **compiler builder**, not the application manifest.
The opt-in retains its original `NUISC_TOKEN_HEX_STAGE0` name.
The builder uses ordinary `nuisc compile` for these private leaves. Their
`@export` names remain outside the [v8 allowlist](nuis-bootstrap-language-subset.md)
and `bootstrap-check` still rejects them with `NBS004`.
An ordinary Cargo build still produces the Rust implementation without a
previous Nuis compiler or extra LLVM tools. In both compilers, the independent
Rust reader checks the written payload against source and canonical encoding.
The stage producer identity and on-disk protocol are unchanged. A cache hit
can restore an already verified handoff; it is not evidence of Nuis execution.
The rest of tokenization, parsing and the runtime are not transferred by these components.

## Reproduce or roll back

On a native macOS or Linux build host, start at the repository root with
compatible LLVM `opt` and `clang` on PATH (or set `NUISC_LLVM_BIN` to their
absolute shared bin directory), and `ar` available. Cross-building the candidate is
not supported. Use the normal Cargo target directory; no second tree is needed.

To check the directory override, leave both tools off PATH for the commands
below. The build and both checks put the selected directory first for the
frozen compiler, which invokes `clang` by name. Standalone `nuisc compile`
outside these steps still needs `clang` on PATH.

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
python3 -B scripts/check-compile-cache-relocation.py "$work/stage0" target/debug/nuisc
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
The [arithmetic probe](../../scripts/bootstrap/fixtures/arithmetic_ops.ns)
requires all six selections during both `check` and cold `compile`. Both
executables must return 23, with identical handoffs and LLVM IR. Each
operator missing its right operand must give the same diagnostic on both paths.
The equality component's standalone entry mixes all six assignments, negation,
comparisons and both equality operators (including comments between tokens).
Both compilers must produce identical handoffs and executables returning 12.
The check compares diagnostics for assignment with a missing value, lone
infix `=` and `!`, and `!=` without a right operand.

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
disabled, restored and no-redo cutoff checks without a window or provider.
It also toggles grayscale and checks undo without redo. In a second path,
turning on horizontal flip over grayscale and undoing it must leave
grayscale enabled. In the reverse order, undo must leave horizontal flip
enabled in color. Neither sequence permits a second undo to reach the first edit.
Turning the inherited flip off must create a new undo entry; consuming it
restores flipped color without changing the threshold or cutoff.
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

### Window-to-batch handoff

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

### Headless batch checks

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

### Relocated fragment slots

Use the [compiler pair](#reproduce-or-roll-back) on an Apple Silicon desktop.

```sh
bash scripts/check-token-hex-bootstrap.sh "$STAGE0" "$CANDIDATE" --showcase-reload-slots-live
```

The [slot check](../../scripts/check-native-window-slots.py) gives each compiler a private
project and Galaxy tree. It changes only `UNIFORM_SLOT` and `STORAGE_SLOT` in
[PixelMagicImageSurface](../../stdlib/pixelmagic/lib/image_surface.ns) from 2/3 to 11/7
before compiling. Both CPU sources must match the original. Host arguments and inline
`nuis_const(NAME, slot)` declarations must agree. Manifests and emitted assets stay intact.

Each subshell selects its own `stdlib` and relative paths. Source builds require Cargo and
the toolchain sources. [nuisc](../../tools/nuisc/src/aot_native_runner.rs) and
[yir-pack-aot](../../tools/yir-pack-aot/src/host_runtime_library.rs) use their own manifests,
so an application may live outside the repo or inside an unrelated Cargo workspace.

The check tracks the YIR bind set and packet through normalized WGSL, Metal asset hash,
reflection, buffer parameters and dispatch. For fresh bundles without a result stream,
skip [cache invalidation](#shader-only-cache-invalidation) and run the window check alone.

```sh
bash scripts/check-native-window-presentation.sh --reload-slots-pair "$STAGE0_OUT" "$CANDIDATE_OUT"
```

Each row starts a fresh session. In the first two the probe records the request and changes
one resource name before preflight. Only successful worker dispatch sends count.

| Live arguments | Worker sends | Window outcome |
| --- | ---: | --- |
| Uniform 2, storage 7 | 0 | Uniform rejection, exit 83 |
| Uniform 11, storage 3 | 0 | Storage rejection, exit 83 |
| Uniform 11, storage 7 | 2 | Color, G then Space for gray, save, `Finish(2)` |

**M2, 2026-12-13.** Stage0 verified both cold builds on `e62d911b` with local edits.
Handoffs, LLVM, render projection and Metal source matched. Both refusals in each lane
ended at dispatch 0 without retry, upload carrier, installation, save or publication.
The same bundles rendered a 197x93 P6 twice. Independent 32x24 samples matched
(3072 bytes, FNV-1a `0x6243173e17d201a9`). Only the gray bit changed. Metal asset `0x9ce1fa445fb90c78`
produced matching replies, receipts and installed 160x120 pixels. The second completion
advanced and Save wrote gray. These ticks identify the fresh run after the Cargo workspace fix.

| Compiler | SHA-256 | Last Metal completion tick |
| --- | --- | ---: |
| Stage0 | `be43e41b0b9e113318be2518e32ed7b56f121f716f38e85ecfeb3cdd74a910c4` | `154683153428033` |
| Component-seeded candidate | `ee212cbbb1754e024751125868b10f04e11a89860f994713abbaac01b902aba5` | `154684191424341` |

### Shared slot declarations

**M2, 2026-12-13.** Fresh [slot checks](#relocated-fragment-slots) changing only the two
shader constants reproduced the 11/7 Metal asset, upload and all three outcomes above.
Both CPU sources, cold handoffs and LLVM matched. Stage0 verified both manifests.
For the separate [recovery and replay check](nuis-artifact-file-publication-v1.md#replaying-the-recovered-pair)
use the same compiler pair with the stream growth flags.

| Compiler | SHA-256 | Last Metal completion tick |
| --- | --- | ---: |
| Stage0 | `e760883236bc513bbaafd8d88c1a3e5a11f9e66433b72b8091aaf75086c4290a` | 154763174706135 |
| Component-seeded candidate | `8105c6eb656ee0fefe9fd25d3156c121933f2ac3ee017db6c5d51abdadd3a145` | 154764165128269 |

These were fresh builds. Reopening an executable by itself does not test
whether a shader-only edit invalidates an existing compiler cache entry.

### Shader-only cache invalidation

The full [slot check](#relocated-fragment-slots) keeps the independent
11/7 cold builds as controls. It also gives each compiler one private
project, one cache and one reusable output directory:

1. Compile the default 2/3 layout into the reusable directory. Restore it
   into an empty control directory. Require a miss then a hit at key A.
2. Change only `UNIFORM_SLOT` and `STORAGE_SLOT` in the imported shader
   to 11/7. Keep the CPU source, compiler, project directory and registration
   unchanged. Rebuild in place and restore into a second empty directory.
   Require a miss then a hit at key B, with A still present.
3. Verify every manifest with stage0. Match its cache state, key and root
   against the compiler log and project cache. The imported shader must be
   listed in the verbose cache inputs. A and B must differ in key, YIR
   identity and Metal asset, not just in log output.
4. Compare the restored executable with its own miss. Compare source,
   tokens, AST, NIR, YIR, LLVM, handoff, render table and Metal bytes both
   within each layout and against the independent clean 11/7 control for B.
5. [Roll back and reapply in place](#in-place-slot-switching). Require hits
   on A and B and compare each result with its own empty-directory control.
6. [Move the first output aside and repair a damaged entry](#detached-cache-restoration).
   Remove the private cache and source tree. Run the stale-slot checks and
   the color/gray window against the hit on B's repaired entry, not the
   rebuild or the clean control.
7. [Keep only the compiled artifact](#standalone-slot-delivery) for each
   lane. Remove both application trees and restore to new directories.
8. [Test post-restore drift](#post-restore-shader-drift), repair in place,
   then [switch standalone images](nuis-artifact-file-publication-v1.md#standalone-image-replacement)
   and [reject an inconsistent upgrade](nuis-artifact-file-publication-v1.md#rejected-render-upgrade).
9. With debug tools and `NUIS_TEST_UPGRADE_ROLLBACK=1`, interrupt the
   [manifest write](nuis-artifact-file-publication-v1.md#failed-upgrade-rollback)
   and verify rollback in both installers. Then interrupt the materializer
   [after shader retirement](nuis-artifact-file-publication-v1.md#rollback-after-shader-retirement)
   and check the original files, including the handwritten Metal file and note.
10. [Block the incoming Metal path](nuis-artifact-file-publication-v1.md#occupied-upgrade-destination)
    and verify the original windows without repair. In rollback mode, also
    [retry 2/3 in place](nuis-artifact-file-publication-v1.md#retry-after-retirement-rollback)
    in separate fixtures, compare with clean installs, then
    [upgrade the launched applications](nuis-artifact-file-publication-v1.md#upgrade-after-a-live-session) to 11/7.
    To interrupt only the final provider reply after both presentations,
    combine rollback mode with [`NUIS_TEST_LOST_FINISH=1`](nuis-artifact-file-publication-v1.md#lost-finish-receipt).
    To also interrupt the next session before its first delivery, select
    [`NUIS_TEST_LOST_FINISH_RESTART=1`](nuis-artifact-file-publication-v1.md#interrupted-restart-after-lost-finish)
    instead. To present new color and interrupt the gray reply, use
    [`NUIS_TEST_LOST_FINISH_RESTART_GRAY=1`](nuis-artifact-file-publication-v1.md#lost-gray-after-restart).
    For a write error rather than transport loss, use
    [`NUIS_TEST_PARTIAL_PROVIDER_RECEIPT=1`](nuis-artifact-file-publication-v1.md#partial-provider-receipt-write).
    To fail the final rename after installing both new frames and their receipt, use
    [`NUIS_TEST_PROVIDER_STREAM_INSTALL=1`](nuis-artifact-file-publication-v1.md#provider-stream-install-rollback).
    To switch from two frames to one and fail after retiring the second
    frame, use [`NUIS_TEST_SHORT_PROVIDER_STREAM=1`](nuis-artifact-file-publication-v1.md#short-provider-stream-rollback).
    For the reverse transition from a successful `Finish(1)`, use
    [`NUIS_TEST_GROW_PROVIDER_STREAM=1`](nuis-artifact-file-publication-v1.md#growing-provider-stream-rollback).
    Select only one receipt scenario per run.

For a device-independent check, run
`cargo test --locked -j1 -p nuisc --lib imported_shader_slot_content_changes_the_project_cache_key`.
It holds the resolved project and imported module path fixed and changes a
single digit (2 to 9 and back). The key must change and then return to A.
This checks content sensitivity, not native execution or reuse of a populated
output directory.

**Earlier fresh-directory run, M2, 2026-12-13.** Using the
[same compiler images](#shared-slot-declarations),
both lanes passed `miss -> hit -> miss -> hit`. Each key below identifies both
the miss and the subsequent hit for that layout. Cache keys are local to
the compiler and project inputs; they are not portable golden values.

| Layout | Stage0 key | Candidate key | Metal asset in both lanes |
| --- | --- | --- | --- |
| Uniform 2, storage 3 | `dce612db90627d89` | `aec893a77fb9d888` | `0x17e2aa9bcee3e0f0` |
| Uniform 11, storage 7 | `1a7ef95cfd9f5f9b` | `322e9f54387a1eb2` | `0x9ce1fa445fb90c78` |

Both restored 11/7 bundles rejected each stale slot before a worker send
(exit 83, no frame). Both then reopened, uploaded the same 3072 bytes
(`0x6243173e17d201a9`) for color and gray, installed the expected pixels
after one Metal draw per frame, saved the gray P6 and ended at `Finish(2)`.
Last completion ticks were 154788842741393 for stage0 and 154790004911574
for the candidate. No cache eviction or in-place output replacement is
implied by these fresh-directory restores.

### In-place slot switching

The same `--showcase-reload-slots-live` command now exercises
`2/3 -> 11/7 -> 2/3 -> 11/7` in one destination per compiler. A handwritten
Metal file with a similar name and a nested note exist before the first
build. The note changes after both cache entries are written. Neither file
may enter either cache or either clean restore. Both must survive in place,
including the edit. Each manifest must name only the selected project Metal
asset, and the previous generated asset must disappear from disk.

`nuisc compile` copies only declared outputs and the required native host
inputs across the cache boundary. It retires a superseded project render
asset only after a successful build, using the previous manifest's kind,
content-derived name, length and hash. It does not sweep a filename pattern.
Still-referenced assets, modified files and symlinks are not retired.
This is not a transaction over the entire directory or a guarantee that
user files at the exact paths needed for new build outputs are protected.

For the file-level tests without a window, run:

```sh
cargo test --locked -j1 -p nuisc --lib -- cache:: native_compile_embeds_real_relocatable_host_objects --test-threads=1
python3 -B -m unittest discover -s scripts/tests -p test_native_window_slots.py
```

**M2, 2026-12-13.** Each lane passed the two misses, two clean control
hits and two in-place hits. The rollback and reapplication matched their
respective control executables byte for byte. The Metal hashes matched
the earlier fresh-directory run above.

| Compiler | Default key, including rollback | Relocated key, including reapplication |
| --- | --- | --- |
| Stage0 | `ac746ed474850f7e` | `e7912da50b5ceb60` |
| Component-seeded candidate | `ade129af1ebbfce6` | `05b6a2aaa44342e4` |

After the private caches were removed, each restored 11/7 bundle rejected
the stale uniform and storage slots separately (exit 83, zero worker sends
and no frame). Each then uploaded the expected 3072 bytes
(`0x6243173e17d201a9`) twice, drew color and gray once each on Metal,
installed both expected RGBA frames, saved the expected gray P6 and closed
at `Finish(2)`. Final completion ticks: 154818764344010 (stage0) and
154819754644613 (candidate).

### Detached cache restoration

Previously the verifier read paths recorded by the first build. Moving that
directory caused a miss even at an unchanged key. Leaving it intact could
hide a damaged cache copy. The cache now checks its own files **before**
copying outputs. It uses the old paths only to identify direct children of
the recorded output directory. The manifest, including its embedded copy,
is regenerated for the destination and verified there before reporting a hit.

The cache-only `nuis.compile-cache.v1.fnv1a64` covers the key, ordered local
filenames, lengths, Unix execution bits and file contents, including host
objects, shim, manifest, envelope and compiled artifact. Missing or mismatched
records cause a rebuild. This local checksum detects accidental damage; it
does not authenticate a publisher or replace the AOT verifier. It is not
copied into the application. Extra user files are outside its inventory.

With the [two compiler images](#reproduce-or-roll-back), the CLI control
requires no GPU:

```sh
python3 -B scripts/check-compile-cache-relocation.py "$STAGE0" "$CANDIDATE"
```

For each compiler the control builds `argv_runtime_demo`, moves its output
aside, and restores into an empty directory. It puts the good original back,
flips one bit in the cached LLVM file and requires a miss at the same key.
It moves the repair directory aside before demanding another hit. The
executable, LLVM, YIR and both host objects match their producing build.
Stage0 verifies every new manifest and each CLI invocation must return zero.

**M2, 2026-12-13.** Both lanes passed `miss -> hit -> miss -> hit` at one
key per compiler (stage0 `50dca6857e09be98`, candidate `707a2a549c7debd4`).
These are observations, not portable expected keys.

The [strict slots gate](#relocated-fragment-slots) also moves the original
11/7 output aside, requires a hit into an empty directory, then flips one
bit in the cached Metal source. It requires the restored source bytes to
match the clean control after rebuilding. Moving the repair directory aside
must not prevent the final hit, whose executable must match the repair.

**Strict 11/7 run, M2, 2026-12-13.** Stage0 (`e30e9e50d00f09b2`) and the
candidate (`2e3880589f3d139a`) each recorded `hit -> miss -> hit` for
detached restore, damage and recovery. Both recovered Metal sources hashed
to `0x9ce1fa445fb90c78`. With the private source and cache removed, both
rejected each stale slot before dispatch (exit 83, zero sends, no frame).
The valid sessions uploaded identical 3072-byte samples
(`0x6243173e17d201a9`), installed color and gray once each, saved the
expected gray P6 and ended at `Finish(2)` after two Metal draws. Last ticks:
154840509978928 (stage0) and 154841508730647 (candidate). These launches
used restored output trees, not just the standalone compiled artifact.

### Standalone slot delivery

The last phase of `--showcase-reload-slots-live` tests what the application
producer must ship. Each delivery directory starts with one regular file,
`nuis.compiled.artifact`. Both temporary application projects, their imported
sources, builds and caches are gone before either application is restored.
The previous 2/3 artifacts for the rollback check stay in separate directories.

The receiving toolchain runs `nuis materialize-artifact` with an empty
`PATH`. Its inputs are the embedded checkpoints, not files at the original
build paths. This does **not** mean the artifact is stripped of source or
that the consumer can dispense with the Nuis toolchain and its registered
backends. The executable is restored, not recompiled. The same domain writer
as a normal build regenerates the project shader from verified YIR and
checks the render table, project Metal and contribution table against the
embedded manifest by kind, filename, length and FNV-1a. The output paths
for the clock protocol and heterogeneous plan must point into the new tree.

The corresponding compiler verifies each restored manifest. The JSON file
list must match the entire new directory, without a cache stamp or provider
results. Each window then repeats both stale-slot refusals and the two real
draws. The gate compares SHA-256 receipts over the executable, YIR, LLVM,
handoff, shader assets and plans, both dispatch descriptions, both storage
uploads, both installed RGBA frames and the saved P6. Request IDs and
completion ticks are checked per session, not compared across launches.
The independent pixel oracle still checks both runs against the input.

**M2, 2026-12-13.** Both compilers' repaired hits restored **44 files**
apiece. The 197x93 input, 32x24 storage grid and 160x120 output gave
these identical FNV-1a values in all four successful sessions:

| Checked bytes | Hash |
| --- | --- |
| Project Metal, uniform 11 and storage 7 | `0x9ce1fa445fb90c78` |
| Both 3072-byte uploads | `0x6243173e17d201a9` |
| Installed RGBA, color | `0x51d1cfabdc988757` |
| Installed RGBA, grayscale | `0x8216fe21a8837896` |
| Saved grayscale P6 | `0x4de7eb99101f22ca` |

Each session completed two Metal draws, installed each frame once and
closed with `Finish(2)`. Each stale uniform or storage probe exited 83
without a worker send or a frame. The combined SHA-256 matched before
and after within each lane (prefixes: stage0 `42e8019c04f1bff5`, candidate
`93fa0a47eef2edfa`). These receipts include the lane's own executable;
the cross-compiler comparison checks the target, asset, wires and pixels.

### Post-restore shader drift

The `--materialize` phase of the slot check now tests the strict launcher
as well as the restored manifest. Only files freshly created inside the
test delivery are modified. Each case changes exactly one byte:

| File | Change | Expected artifact kind |
| --- | --- | --- |
| Project Metal | `buffer(11)` to `buffer(10)` | `domain_code_asset_shader_render_0` |
| Render table | Last hex digit of `content_hash` | `domain_codegen_table_shader_render` |

Run `nuis run-artifact` with registration `reload`, a valid P6 and request
tracing. Require exit 1, no stdout, no connection attempt, no provider
results and a single error naming the file, kind and both independently
calculated hashes. The bad bytes must still be present. This is a local
manifest failure, not the stale binding rejection (83) after connection.

After **each** failure, materialize from the unchanged delivery file over
the same output directory. Verify its manifest with the producing compiler,
compare the repaired bytes with the original and recheck the delivery
file's SHA-256. The final window pair follows both repairs and the in-place upgrade.

**M2, 2026-12-13, focused run.** Independent stage0 and candidate builds
passed the initial window pair. After both project trees were removed,
all four changed-file launches exited 1 before connection. Every repair
restored the 44-file inventory. The final pair matched the original
uploads, installed frames and saved P6 at `Finish(2)` (receipt prefixes
`3b238617b429e94c` and `e00cc3bbe88a907c` respectively). This run used
fresh builds directly, not the longer cache-switch sequence.

### Resized preview grid

Use the same Apple Silicon desktop and compiler setup as for the
[slot check](#relocated-fragment-slots). Run the full comparison or, for
fresh pairs built with `--prepare-grid` and `--prepare-transposed`, just the
window phase (omit the last pair for the original 40x20 check):

```sh
bash scripts/check-token-hex-bootstrap.sh "$STAGE0" "$CANDIDATE" --showcase-reload-grid-live
bash scripts/check-native-window-presentation.sh --reload-grid-pair \
  "$WIDE_STAGE0" "$WIDE_CANDIDATE" "$TALL_STAGE0" "$TALL_CANDIDATE"
```

Both private variants keep uniform 11, storage 7, the 197x93 P6 and the
160x120 presentation. Between variants only the two public grid constants in
[the shader module](../../stdlib/pixelmagic/lib/image_surface.ns) change.
The runner compares the CPU source files byte for byte. Each compiler
must resolve the dimensions in CPU code and expand `nuis_const` in inline
WGSL before YIR; the window check inspects the emitted Metal index as well.
The [Nuis sampler](../../stdlib/pixelmagic/lib/pixels.ns) and the
[independent pixel check](../../scripts/native_preview_pixels.py) sample
column `floor(x * 197 / grid_w)` and row `floor(y * 93 / grid_h)`. Each texel
covers 4x6 display pixels at 40x20 and 8x3 at 20x40. The checker also verifies the reflected
count, emitted Metal array and guarded read bound, and the bytes released
at each reply. The default showcase still samples 32x24.

**M2, 2026-12-13.** Both cold builds produced identical handoffs and LLVM;
stage0 verified both manifests. The Metal asset was `0x133618d751182ccb`.
In the first session the probe replaced only the storage upload with a
separately sampled 32x24 image and its valid descriptor (3072 bytes,
`0x6243173e17d201a9`). Both lanes rejected it at dispatch 0 with exit 83,
zero worker sends, no upload carrier, no retry and no installed or saved frame.
Neither published a result stream.

Reopening the same bundles without the substitution delivered color and gray.
Each frame used the same 3200 upload bytes (`0xb7246411287dc26d`), one
worker send, one advancing Metal completion and one installation. The saved
P6 matched the gray preview. Both windows ended at `Finish(2)`.

| Compiler | SHA-256 | Last Metal completion tick |
| --- | --- | ---: |
| Stage0 | `011f9f515b73c602a7fe106d4ed62edc5a270581aae31bde63bab42de02b0b33` | `154712500555738` |
| Component-seeded candidate | `1f136718d1f192c6eee321e7f5ddf52159cab96bbe286f40440c7b5dca3bf9bd` | `154713218382140` |

### Equal-length grid comparison

**M2, 2026-12-13, shared constants.** Both compiler lanes rebuilt both
layouts from source. Handoffs and LLVM matched within each pair, and stage0
verified all four manifests. Each bundle rejected the valid old 3072-byte
upload before a worker send (exit 83, no frame). Reopening delivered one
color and one gray frame, one draw per frame, then `Finish(2)`.

| Grid | Metal asset | Uploaded bytes (FNV-1a 64) | Last tick, stage0 | Last tick, candidate |
| --- | --- | --- | ---: | ---: |
| 40x20 | `0x133618d751182ccb` | `0xb7246411287dc26d` | 154744147249192 | 154744850443274 |
| 20x40 | `0xc35dafead47ed711` | `0x0e86e01402571f05` | 154745576869212 | 154746289127703 |

Stage0 SHA-256: `c47d67024fe0a4be3a6a71ba5d3d39f980bd326117b7a01c53907117b9520137`.
Candidate SHA-256: `b4555adfc3c682f0c9343f2c971100a793fe9623783313b2cbd48f3a6f7392c6`.

At each draw the slots, uniforms and 3200-byte storage length matched across
grids. The upload, Metal output and installed pixels matched the independent
oracle for their own grid and differed across grids. This proves the static
sampling and indexing agreement, not runtime resizing or provider detection
of a transposed upload. The provider sees a flat array; the strict bridge's
1024-element limit still applies.

### Held draw binding identity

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

This gate also applies a session-owned 30x71 crop at (17,34) from a
63x141 original, with no replacement file. After Command-Return, moving
left must not change the captured source. The barrier waits for the
apply redraw, not for the preceding edit or staging acknowledgements.
The pending save and the sole installed image must match the full view;
only the drain may contain the selected pixels. Both slot-3 uploads,
device readbacks and advancing Metal completion ticks are checked against
the original coordinates. A second Space queued while waiting is discarded;
two close gestures must yield just one close ack and `Finish(2)`.

The same gate reopens each unchanged bundle for **both** file replacement
and in-memory apply, with the successful provider results moved out of
its output directory. Each compiler and input path has its own successful
control. After close intent the held draw runs on Metal. Before touching
the reply, the test adapter checks both full device readbacks against that
control and requires the second physical clock to advance. Three fresh
sessions per path distinguish transport failure from completion failure:

| Replacement reply delivered after close intent | Required exit |
| --- | --- |
| Genuine header and fence, socket closed one payload byte early | 87 (interrupted transport) |
| Complete pixels, damaged completion tag | 88 (invalid completion) |
| Complete pixels, first frame's fence replayed | 88 (invalid completion) |

In all three cases the window must retain the first image and saved PPM
with no retry, drain, Finish, successful close receipt or partial replay.
For a staged input, compare the two decoded slot-3 buffers with independent
source samples, including the snapshot at (17,34) rather than the new
selection at (16,34). Require the exact request list through dispatch 1
and the window transcript through ack 8 followed by a missing-ack failure,
not ack 9 or 10. Compare both compilers' uploads, installed bytes, pending
save and acknowledgement transcript. Correct pixels alone are not proof
that the consumer received a valid completion.

After the stale **in-memory** reply, the gate immediately opens a new
window on the same bundle with a 197x119 P6. Both previous rectangles
still fit at their original coordinates. The first source export must
report `no-selection` without creating a file; Save must capture the
new full view. Neither command may draw. Check the decoded 32x24 upload,
Metal readback, installed bitmap and saved P6 against the new source.
Session numbering must restart at dispatch 0, but the physical completion
clock must exceed the actual tick captured **before** replacing the
previous draw's fence with its predecessor. Require a single installation,
one close ack and `Finish(1)`. This is recovery in a new process, not
resumption of the failed callback.

`--showcase-reload-reject-live` repeats that ordering with a temporary Nuis
source variant. The first draw still requests one instance. After that frame
commits, the replacement requests 258 (the provider admits at most 256).
The barrier delays the request without editing it or manufacturing an error.
Each file must still render when opened by itself. In the held session the
required outcome is a provider budget diagnostic and exit 83, not a lost
connection or successful close. The original bitmap and the pending save
must survive unchanged; there must be no retry, drained pixels, Finish,
close acknowledgement or published partial replay.

The same rejection gate covers the **in-memory** crop without changing
the adapter budget or inventing a failure reply. The test launcher captures
the original dispatch 1 and slot-3 payload before signaling the close
barrier, then forwards the unchanged request after close intent. Compare both 3072-byte
uploads to independent samples of the 63x141 source: first the full image,
then the 30x71 snapshot at (17,34), not the live selection at (16,34).
The expected sequence ends at `connect → dispatch:0 → dispatch:1`.
The two close gestures must yield a missing event ack with the child's
`Rejected(Execution)` status (83), not a drain or successful close.
No GPU completion is claimed for a request rejected before execution.

The [apply gate](../../scripts/check-native-window-apply-close.py) compares
both requests with the provider's Hello target and checks the full canonical
arguments, including the slot-2 color uniform. The
[reply tap](../../tools/nuis/tests/support/completion_tap.rs) records each
provider reply before injection in a private, per-launch trace. A late
frame must match its own sequence, arguments and payload hash. On normal
close the same request ID and physical fence must appear in the persisted
result. On execution refusal the trace ends with a dispatch-1 rejection:
there is no frame echo, second physical fence or Closed receipt.

Fault injection records are written separately from the shared diagnostic
stream, only after the modified reply is sent or the short write is shut
down. A best-effort exchange error while writing dispatch 1 or waiting for
request 2 is not an execution refusal. The original frame's physical fence
is evidence of work even when the client cannot validate the delivered
reply. Neither this fence nor closing the window proves descriptor release.

**Binding rerun, 2026-12-12.** M2, base `6263f57f` plus working-tree changes.
Both gates used independent cold outputs. Stage0 verified both manifests per
gate; the handoffs and LLVM matched within each pair. Frozen binary SHA-256:

| Compiler | SHA-256 |
| --- | --- |
| Stage0 | `b7d40486028b3346dbe458c807c33221fee5d1f6709b3f438c64794b9a3f1ef0` |
| Component-seeded candidate | `490cd3fd26756df0a133b216fbd5bf5b77583d3d936f297c54c06c604b8a9506` |

| In-memory input | Slot 3 FNV-1a | Metal RGBA FNV-1a | Window effect |
| --- | --- | --- | --- |
| 63x141 original | `0x16442e365f3dcc03` | `0xcad421c9dad50d41` | Installed once and saved while pending |
| 30x71 at (17,34), one instance | `0x91a2c6423de20e49` | `0x41343781bd95dabf` | Drained only, then `Finish(2)` |
| Same selection, 258 instances | `0x91a2c6423de20e49` | No frame | Dispatch 1 rejected (Execution), exit 83 |

The slot-2 uniform stayed at `0xfcef8eef66b1afa9`. The over-budget source
variant has its own YIR target. The comparison uses each session's Hello,
not an assumed node number shared between variants. Neither path retried
the draw or replaced the original image.

Both lanes also passed the post-device faults for replacement and in-memory
apply: interrupted delivery exited 87, malformed and stale receipts exited
88. The second physical frame was observed before injection, but none of
these windows installed or drained it. After stale apply, a new session on
the same artifact opened the 197x119 input with no selection and finished
once at `Finish(1)`. Actual dispatch-1 to fresh dispatch-0 clocks were
`153809434818176 → 153810208412841` (stage0) and
`153818755236572 → 153819557913877` (candidate). Compare only within a lane.

#### Unix upload carriers

The Unix worker image cache uses `std.provider-worker.unix.aot-v31`. The
worker builds the receipt using the original descriptor count, closes its
input and control descriptors, then sends the receipt with the still-live
outputs. An input close error suppresses the success reply. The host borrows
the prepared upload for the send rather than duplicating it. This does not
change the wire format or require a callback to release its input at close.

The test-only [carrier observer](../../tools/nsdb/src/provider_carrier_watch.rs)
opens an independent handle before unlinking the backing file. A nonblocking
lock must conflict while the original open file description is held, including
while an SCM_RIGHTS message is queued. At the provider frame boundary, before
fault injection or forwarding, the independent handle must acquire the lock.
The probe reads the actual carrier payload and compares its length and FNV-1a
with the sampled upload. The observation is scoped to this synchronous probe
thread; it does not count individual close calls, independent opens, GPU buffers
or memory mappings.

Run the [transport tests](../../tools/nsdb/src/provider_worker_upload_tests.rs)
with `cargo test --locked -j1 -p nsdb --lib provider_worker_transport_unix::tests::upload`.
The paired close and refusal commands below enable the additional checks
for in-memory apply. They require one released carrier per returned frame
and none for an over-budget second dispatch. The worker failure case in the
transport tests is an invalid invocation after handoff, **not** a failure
inside a running Metal adapter.

**Carrier witness, 2026-12-12.** M2, base `6263f57f` with working-tree changes.
The focused [apply check](../../scripts/check-native-window-apply-close.py)
used four cold `reload` builds (normal and over-budget for each compiler).
Stage0 verified all four manifests, 41 artifacts and seven metadata entries
each. Both pairs matched on the handoff manifest, five stage files and LLVM.

| Compiler | SHA-256 | Pre-replay clock → new session clock |
| --- | --- | --- |
| Stage0 | `c4c0ba2b336d740ffc0800e57bfea618ff66e0582f9fa20bf244eb119800642f` | `153848180034732 → 153849041598118` |
| Component-seeded candidate | `19d8f4f7e6cc30198eca98612d8322b7fe77b937dd7e9e76b585a75082b069ea` | `153849017350682 → 153849805275955` |

Across the ten held sessions, 18 carrier releases matched the 3072-byte
original or selection samples above. Both dispatch-1 refusals had no second
carrier. The complete, refusal, short, damaged and stale cases exited
0, 83, 87, 88 and 88 respectively. Two additional fresh windows after
stale replies each installed once and ended at `Finish(1)`; those launches
checked recovery, not carrier locks. All 41 corresponding request captures,
uploads, acknowledgements, saves and bitmaps matched between compiler lanes.

#### Adapter failure after upload

The `--showcase-reload-close-live` gate includes a held in-memory apply
with a valid one-instance request. After the window requests close, the
[test-only probe](../../tools/nuis/examples/window_wire_probe.rs) substitutes
a missing vertex entry for **one adapter invocation**. Neither the YIR
target, admitted arguments, MSL asset nor the descriptor is changed.
The [real runner](../../tools/nsdb/provider-runners/metal_rgba8_render.m)
reads and hashes storage and builds the Metal library before stage lookup.
Its missing-entry diagnostic comes from that worker's private stderr pipe,
not from the window log. The failure occurs **before** command submission.

The worker's `process-adapter -5` receipt is not its exit status. The
[Unix transport](../../tools/nsdb/src/provider_worker_transport_unix.rs)
stops issuing requests and waits up to two seconds for actual exit. Forced
cleanup is not a natural exit. The [logical lease](../../tools/nsdb/src/provider_session_registry.rs)
retires the failed request without advancing its completed sequence and
permits cleanup only. This fixes a spurious second error about closing an
active request. Neither cleanup nor exit creates a frame or a close receipt.

**Focused M2 run, 2026-12-12.** Base `6263f57f` plus working-tree changes,
same compiler hashes as the carrier witness above. Stage0 verified both
independent cold builds (41 artifacts and seven metadata entries each).
The handoff manifest, five stage files and LLVM matched. In each lane:

- Frame 0 was installed and saved once. Dispatch 1 used the selected
  3072 bytes (`0x91a2c6423de20e49`), not the full image.
- The probe saw the missing-entry failure, worker error `-5`, natural
  worker exit `5` and release of the selected carrier before
  `Rejected(Dispatch, 1, Execution)`. The window exited `83` without a retry,
  second fence, drain, second installation, close acknowledgement, Finish
  or persisted result stream.
- The same bundle then loaded a fresh 197x119 image with no selection.
  One upload (`0x5e2a9d03d73b65dd`), installation and save preceded
  `Finish(1)`. From frame 0 to the new frame the clocks advanced
  `153872323161748 → 153873235364351` (stage0) and
  `153874267034323 → 153875115493763` (candidate). Seven failure-window
  captures and five reopen captures matched byte for byte across lanes.

#### Completed Draw Without Publication

The same close barrier also covers a failure **after** Metal completion.
To run the failed write, [worker rejection](#changed-pixels-after-sealing),
[host rejection](#changed-pixels-after-transfer) and [lost close reply](#lost-worker-close-reply)
checks on Apple Silicon with two independently built
`native-session-aot-bundle:reload` directories and no old result streams:

```sh
bash scripts/check-native-window-presentation.sh --reload-output-pair "$STAGE0_OUT" "$CANDIDATE_OUT"
```

Use the original build directories, not copies. The strict native launcher
checks that the requested directory resolves to the verified manifest's
output directory before starting a session. A raw copy could otherwise
run the original binary and write its results back into the original tree.
For relocation, materialize the standalone artifact in the new directory.

Only the test probe arms dispatch 1. A separately cached build of the
[Metal runner](../../tools/nsdb/provider-runners/metal_rgba8_render.m)
waits for the command buffer, reads the texture and writes all RGBA bytes.
It checks those bytes against the actual carrier and confirms the hash slot
is still zero. It closes its descriptor and the final hash write fails with
`EBADF`. The runner reports ready only after a successful write.
The worker checks the count of successful output closes before reporting
the adapter error. The [reply observer](../../tools/nuis/tests/support/completion_tap.rs)
reads the physical clock from the reaped worker's private diagnostics.
It is not a client completion or a committed frame.

**Focused M2 run, 2026-12-13.** Base `e62d911b` plus working-tree changes.
Both builds missed the compile cache. Stage0 verified 41 artifacts and
seven metadata entries per build. The handoff manifest, five stage files
and LLVM matched byte for byte. Compare clocks only within a row.

| Compiler | SHA-256 | Frame 0 → unpublished draw → reopened frame |
| --- | --- | --- |
| Stage0 | `60901dfe7cc61d5bfd0be9e567e31170cb10fcdf19955f323cc0689f40b88c0c` | `154598004154712 → 154598026196716 → 154598503424493` |
| Component-seeded candidate | `9efc6d463766c999adbbabc4dcbd47af28af2fd5426420bb6c42647d1f137835` | `154598093616794 → 154598114578351 → 154598625911821` |

Both lanes released the 3072-byte selection upload (`0x91a2c6423de20e49`)
and discarded one unpublished 76800-byte result (`0x41343781bd95dabf`).
The worker reported `process-adapter -5` and exited naturally with code 5.
Dispatch 1 was rejected with `Execution`; the window exited 83. Frame 0
remained installed once. No retry, drain, close acknowledgement, Finish
or provider result stream occurred. The same bundle then opened a fresh
197x119 document with no selection, installed and saved once, and completed
`Finish(1)`. Seven failure and five recovery captures matched across lanes.

The [Unix multi-output test](../../tools/nsdb/src/provider_worker_lease_tests.rs)
also seals the primary result and fails the audit write on a reused worker.
With `carrier-probes` enabled, it requires both output handles to be
discarded together. This is not evidence of GPU memory reclamation.

#### Changed Pixels After Sealing

On dispatch 1 the test runner now has a second, mutually exclusive fault.
It writes the pixels and their hash, flushes `status=ready`, confirms the
stored seal, then flips the low bit of the last pixel's red channel and
exits successfully. It never changes the input or either hash. The
[worker](../../tools/nuisc/src/aot_c_shim_provider_worker_process_adapter.rs)
recomputes the hash before transferring any output rights. A mismatch is
`process-adapter -7`, not the adapter write error `-5`. Both paths check
the output close count; a discrepancy would instead report `-8`.

Only bounded receipt fields and the mismatch details go to the worker's
private diagnostic. The [checker](../../scripts/check-native-window-apply-close.py)
derives the expected original and modified RGBA hashes from the source
selection, not from the adapter. The physical clock must advance even
though the client receives no frame or completion for this dispatch.

**Focused M2 run, 2026-12-13.** Base `e62d911b` plus working-tree changes.
Stage0 verified both cold builds (41 artifacts and seven metadata entries
each). The handoff manifest, five stage files and LLVM matched.

| Compiler | SHA-256 | Frame 0 → rejected draw → reopened frame |
| --- | --- | --- |
| Stage0 | `287c9ca35f20f09d284c1a99e2d40077bd3054ae96ecf99dd8897fc394a216e2` | `154612060106150 → 154612081025669 → 154612427098102` |
| Component-seeded candidate | `76e2d91a815da5d3590dc99516c48890ee08b1e77654da5d1a01ade599de1f7b` | `154612843379482 → 154612864745283 → 154613206626252` |

Both lanes read `0x41343781bd95dabf` from the receipt and the header, but
computed `0xf1f3617bd7f5342e` over the 76800 bytes. The worker discarded
one output and exited 5. The selected 3072-byte upload was released before
the dispatch rejection. Both windows retained frame 0, exited 83 and did
not retry, drain, acknowledge close, send Finish or publish a result stream.
Each original bundle reopened with no selection, installed and saved the
new document once, and ended at `Finish(1)`. The seven failure and five
reopen captures matched across lanes.

The Unix two-output regression changes only the sealed audit payload and
requires both handles to be discarded, including the valid primary.

#### Changed Pixels After Transfer

The worker now succeeds in this case. It transfers a valid `NUISPFD1`
packet and a ready Metal receipt. Only the opt-in [receiving probe](../../tools/nsdb/src/provider_carrier_host_probe.rs)
checks the original packet, payload and seal, then flips the low bit of the
last payload byte without updating the seal. The ordinary host packet check
must reject it before mapping the result. The [pixel checker](../../scripts/check-native-window-apply-close.py)
reconstructs the header, page padding and both payloads from the selected
source pixels. A worker error, a stale fence or an incorrect byte change
cannot substitute for this observation.

The [lease manager](../../tools/nsdb/src/provider_worker_lease.rs) drops
the outputs as a set. The worker has advanced its wire sequence, so the
host sends one internal `__close__` at the next sequence and reaps it.
This does **not** acknowledge a window close or commit the failed draw.
The probe checks that the received descriptors no longer refer to the
original files. A separate Unix test changes only the second output after
the first has been admitted locally. Neither escapes, the worker cannot be
reused and the previous successful pair remains readable.

**M2 run, 2026-12-13.** Two fresh cold builds with the compiler hashes
above matched on the handoff manifest, five stage files and LLVM IR.
Stage0 verified 41 artifacts and seven metadata entries in each bundle.
Both lanes observed the same change in the 76800-byte payload
(`0x41343781bd95dabf` to `0x41343681bd95d90c`) and the full packet
(`0x5d2824d6459a8a1e` to `0x77fb08e79ede7bd1` on this page size).

| Compiler | Frame 0 | Unpublished draw | Reopened frame |
| --- | --- | --- | --- |
| Stage0 | `154628787488682` | `154628792321138` | `154629189276977` |
| Component-seeded candidate | `154629641846785` | `154629646104448` | `154629979885837` |

Each window kept the first image installed once. Dispatch 1 returned
`Rejected(Execution)` (exit 83) without retry, drain, window close ack,
Finish or result stream. The unchanged bundle then opened a 197x119
document without a selection, installed and saved once, and completed
`Finish(1)`. Seven failure captures and five reopen captures matched
between lanes. This tests a cooperating worker at retirement, not loss of
the internal close reply or device memory reclamation.

#### Lost Worker Close Reply

In the `lost-close` case the host has already rejected draw 1 for a packet
hash mismatch. The [test tap](../../tools/nsdb/src/provider_carrier_host_probe.rs)
observes one internal `__close__` send at sequence 2. It verifies the real
reply's lease, sequence, child PID, status and empty payload, then consumes
it before the normal receiver can read it. No second request is sent.
The host observes the child exiting successfully but never credits a close
receipt. The local diagnostic appends the retirement failure to the hash
mismatch; the client still sees `Rejected(Dispatch, 1, Execution)`.

[Unix retirement](../../tools/nsdb/src/provider_worker_retirement.rs)
uses a single two-second deadline for the terminal exchange and process
exit, separate from the ordinary draw timeout. If the child stalls, the
host requests termination and polls for at most another 250 ms. A child
still unconfirmed then is handed to a background waiter, not marked reaped.
[Transport tests](../../tools/nsdb/src/provider_worker_transport_unix_tests.rs)
use a sleeping child with a shorter test deadline, both with and without
a valid socket receipt. They verify forced exit, one close and no reuse.
These tests do not simulate a process stuck beyond the kill grace period.

**M2 focused rerun, 2026-12-13.** Fresh reload bundles from the compiler
pair above, with the same selected pixels and packet hashes. Time to observe
exit is measured from the worker close send, not from GPU submission.

| Compiler | Frame 0 | Unpublished draw | Close to reap | Reopened frame |
| --- | --- | --- | --- | --- |
| Stage0 | `154649442395043` | `154649447054194` | 2 ms | `154649812479024` |
| Component-seeded candidate | `154650302108491` | `154650306784229` | 2 ms | `154650722458428` |

Both windows retained frame 0 once and exited 83 without a retry, drain,
window close acknowledgement, Finish or result stream. Each unchanged
bundle reopened in a **fresh session** with a 197x119 document, no old
selection, one installation, one save and `Finish(1)`. The seven failure
captures and five reopen captures matched byte for byte across lanes.

#### Earlier close witnesses

**Staged refusal witness, 2026-12-12.** Apple M2, macOS arm64, base
`6263f57` (beta-0.19.9) plus the working-tree probe and test changes.
Independent frozen debug binaries, identified by SHA-256:

| Compiler | SHA-256 |
| --- | --- |
| Default stage0 | `0945ca2591988cbc4e90797fe2c5fb82cf0b2365a7102b82ad30c20f1040b280` |
| Candidate seeded by that stage0 | `960e865d1b502c4c9d502c7b7bcaed27f4ebefb5422c3d322c591ab6f0672db2` |

```sh
bash scripts/check-token-hex-bootstrap.sh "$STAGE0" "$CANDIDATE" --showcase-reload-reject-live
cargo test --locked -j1 -p yir-runtime-host --lib event_stream::commit_tests
cargo test --locked -j1 -p yir-core --lib session_input_bytes
```

Both strict builds produced identical handoffs and LLVM, with native
frontend traces only on the candidate. Stage0 verified both manifests.
In both staged runs, ack 1 installed the full view, acks 2–8 carried no
frame, and the queued Space was dropped. After two close gestures the
probe released dispatch 1 with `instance_count=258`. The provider reported
`Metal unbound draw count exceeds admitted vertex/instance budget`.
Both request traces stopped at dispatch 1; the window reported
`native-window-failed missing-ack child-status=83 assignments=1`, without
ack 9 or a close ack. The second upload matched the selected 30x71 region
(slot 3 FNV-1a `0x91a2c6423de20e49`). All 76,800 installed RGBA bytes and
the saved P6 matched the full-view control; no drain file or provider
results appeared.

**Staged completion witness, 2026-12-12.** Same M2, base revision and
compiler SHA-256s as above, with the combined upload and reply probe.
The unchanged showcase (one instance per draw) was cold-built separately:

```sh
bash scripts/check-token-hex-bootstrap.sh "$STAGE0" "$CANDIDATE" --showcase-reload-close-live
```

Stage0 verified both manifests; the handoffs and LLVM matched. Each lane
first drained the staged crop once, retaining the original view, then
acknowledged close once and finished with `Finish(2)`. The same artifact
was reopened separately for each fault after removing the control results
from the bundle. Observed window and child exit codes matched:

| Staged dispatch 1 after close intent | Stage0 | Candidate |
| --- | ---: | ---: |
| Last payload byte withheld | 87 | 87 |
| Complete payload, damaged completion tag | 88 | 88 |
| Complete payload, dispatch 0 completion replayed | 88 | 88 |

All six fault runs matched the original and staged uploads (second slot-3
FNV-1a `0x91a2c6423de20e49`). Both readbacks and the advancing physical
clock were verified **before** the injected fault. Each trace was exactly
`connect → dispatch:0 → dispatch:1`; ack 1 was the only frame, acks 2–8
carried none, and the window reported `missing-ack` with one installation.
The first image, its 76,800 RGBA bytes and pending P6 were retained. No
retry, drain, close ack, Finish or provider result appeared. This tests
reply delivery after device work, not cancellation of that work.

**Fresh window after replay, 2026-12-12.** The extended
`--showcase-reload-close-live` run used the same M2 and compiler hashes
above. After each staged replay failed with exit 88, the unchanged bundle
opened the 197x119 document without a rebuild or result cleanup. Observed
physical ticks in the same clock domain (not portable timing targets):

| Compiler | Actual dispatch 1 before replay | Reopened dispatch 0 |
| --- | ---: | ---: |
| Stage0 | 153252082309827 | 153253103257071 |
| Seeded candidate | 153264629675514 | 153265467564545 |

Both traces were exactly `connect → dispatch:0 → finish:1`. The 3072-byte
slot-3 upload (FNV-1a `0x5e2a9d03d73b65dd`), 160x120 Metal output,
installed pixels and saved P6 matched independent full-document samples.
Ack 1 installed the only frame. The source query consumed sequence 2,
reported `no-selection` and wrote nothing; Save captured that single
installation. Ack 3 closed without a frame, and both windows exited 0.
The two lanes' transcripts, uploads, installed RGBA and saves were identical.

For the separate `window` registration (no staged document), run:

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

With no flag, `bash scripts/check-frontend-generations.sh` runs the CPU checks
without a window. The check freezes the default Rust stage0 and uses it to
build candidate 1. **Candidate 1** then compiles the component sources linked
into candidate 2. Cargo still builds the surrounding Rust executable. A test-only
wrapper records the seed's actual invocations inside those builds. For each
component the check requires a cache miss in both generations, native frontend
traces only in the second seed pass, and byte-identical source, tokens, AST,
NIR, YIR, handoff manifest and LLVM IR. When manufacturing the comparison
component, the second seed pass must itself use both single- and paired-token
comparisons and all six arithmetic and XOR operators. The candidate must
recognize both `==` and `!=` while manufacturing the equality component and
while cold-building the selected strict showcase registration. Manufacturing
the equality component also requires all six statement assignment traces.
Likewise both logical operators must be consumed during manufacture of their
own component and while compiling the showcase.
A fresh Cargo artifact alone is not
evidence that the seed ran.

Both candidates must separately pass the application smoke against the same
frozen Rust stage0. The check uses one Cargo target tree, deletes its temporary
receipts and rebuilds the ordinary compiler on exit. This demonstrates
two-generation manufacture of the linked frontend components, **not** full
compiler self-hosting, identical platform executable bytes, or GPU execution.

For a subsequent local build, `NUISC_TOKEN_HEX_STAGE0` can point directly
to a frozen, trusted component-seeded `nuisc` from a previous build. The
original Rust stage0 executable is not needed for that manufacture. Cargo
still builds the Rust host and independent verifier, and LLVM tools are still
required. Keep the original stage0 for the differential checks and rollback.
