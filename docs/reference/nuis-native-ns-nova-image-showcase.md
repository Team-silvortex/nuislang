# Native ns-nova Image Showcase Proofs

Evidence for the selected ns-nova prerequisite in the [mainline map](../current-mainline-map.md). The embedded, hybrid and strict paths have separate acceptance boundaries.

The first direct probe uses the real `ns_nova_image_showcase` project. Its
embedded headless bundle renders and replays two 160x120 frames; the test
compares every RGBA byte. Its `parent` registration now runs as a native scalar
binary: open, six outcome deliveries and close match the embedded reference
state by state, including unknown failure codes. Only the discriminant of a
validated private payload-free enum crosses the helper call; public State is
unchanged. This exercises application control, not rendering.

The full native `window` probe now passes the Shader profile reads in
`render_showcase_frame`. The scalar bridge copies a profile i64 literal into
the reading function only for an explicit, same-resource numeric operand.
Mutable values, function locals and dependencies carrying order or lifetime
constraints remain outside that rule. A packaged scalar probe runs the same
color, speed and radius seed operations and matches embedded YIR at open, three
events and close. It does not render or dispatch GPU work.

A second native session captures a flat i64 packet in `data.immutable_window`
and reads it back with `data.read_window`. The inline window is one **packet**,
not one field: offset 0, length 1, index 0. It lives only within the callback
and cannot carry a pointer or owner. Static Data profile bounds and incoming
scheduler metadata keep their original edges. The packaged test checks all
three packet fields against embedded YIR over successive events.

The frame's single-receiver `data.output_pipe` / `data.input_pipe` pair is
now admitted with its explicit effect edge. One packaged probe runs the actual
showcase packet/uplink prefix and another reads the received packet into State.
Both compare the two ordered resource events, including all field values, to
embedded YIR on four deliveries, including a repeated frame. The host records executed sites per callback;
it does not replay the graph. The native capture is bounded to 4096 events and
4 MiB of event text per invocation. Pipe handles cannot leave their function.

In the packaged headless `window`, the same received packet window is both the
draw operand and the fragment uniform at slot 2. The separate read-only pixel
snapshot remains at slot 3. One real Metal draw consumes both: the first texel
encodes all three packet fields into alpha, while the remaining pixels retain
the image result. Two rendered events have different packet bytes and full
RGBA8 readbacks; an ignored key submits nothing. The live session checks one
physical fence per frame and uplink output/input, draw, downlink output/input
in that order.

The live headless bundle now also compiles the CPU-side packet projection at
this draw site to LLVM. It checks the ordinal in the verified module, fragment
slot, record width and exact integer range before writing four f32 lanes.
The generated `nuis_packet_submit_v2` keeps the four lanes on its stack and
calls a synchronous, one-use provider continuation while that binding is live.
Only the host continuation owns the transport. Projection failure makes no
request; provider rejection propagates without retry or reference fallback.
The open/draw/ignored/draw/close script observes cumulative *completed
submissions* `0,1,1,2,2`, not merely conversions. Replay independently
computes the reference uniform and verifies dispatch arguments and pixel bytes.

That headless packaging mode is a native CPU fragment plus native GPU execution, not a fully
LLVM-lowered frame callback or zero-copy device memory. In the strict scalar
session a function-local `shader.uniform_binding` can now capture the received
window as a by-value descriptor (slot, width, up to four original i64 words).
Creating this descriptor neither projects to f32 nor submits a draw.
The separate [strict packet frame](../../examples/projects/domains/ns_nova_packet_draw)
consumes that descriptor at the executed `shader.draw_instanced` site. Its
fixed RGBA8 pass and single uniform refer to the same pipeline and the same
received window. The CPU callback projects the words and synchronously issues
one request to the registered live provider, without executing YIR. A skipped
event issues none. The Metal test checks both dispatch payloads, Data event
order and the red/blue channels of every returned pixel. No provider or replay
in place of a live provider is an error, even before open.

The strict callback can observe that same draw as `frame_ready` and read
`completion_clock`, `completion_token` and `completion_root` without another
submission. A validated physical fence authorizes the logical YIR completion:
the clock is not a GPU timestamp. On red/skip/blue the event clocks are 2/2/4;
all state fields match an independent embedded-YIR run through close. A stale
fence, a changed fence source or a mismatched clock domain cannot issue a
receipt. The callback cannot supply its own observation clock or dereference
the frame payload.

The [strict mixed-binding example](../../examples/projects/domains/ns_nova_packet_storage/README.md)
adds one read-only fragment storage upload. Only a non-escaping function-local
Buffer and its distinct Bytes snapshot are admitted: 1 to 1024 i64 elements,
at most 32 callback access sites (literal loads before the copy, literal
stores or checked helper calls), one copy and free before draw. Conflicting
accesses must be ordered in the graph. A synchronous helper can borrow one
Buffer, query its length, index it with bounds checks, and reborrow it inside
the selected acyclic helper graph. The registered callback ABI has no buffer
parameter. After PixelMagic's nested checkerboard loops, Nuis reads
`pixels[0]` and calls the same `recolor_run` as the showcase. Once the source
is freed, an invalid fill or a run whose end, write count or checksum differs
from `(4, 4, 17113021440)` returns the original state and releases the stack
snapshot without a dispatch. The draw path retains it through physical completion.
The value is checked and packed as little-endian u32, not reinterpreted as
bytes of the host pointer. The Metal test compares storage upload identities,
uniform bytes, every RGBA8 pixel and callback state through close.
For that same draw, `shader.value` feeds one immutable frame window, one
Data output/input pair and a callback-local boolean decision. One arm may
present the received window; the empty arm releases it without a presentation
event. Only the completion token and scalar decision are passed, not a pixel
pointer. On inputs 0/2/3/4/5/6/-1/1 only 0, 2 and 1 draw, and only 0 and 1
present. The rejected runs cover a wrong end, a short run and a wrong checksum
with the correct end and count. The headless consumer's digests match physical
readbacks one and three; the released readback has a distinct pixel marker.
The independent reference checks per-event presentation counts and state.

The full showcase also builds in `native-session-aot-bundle:window` mode.
`window_event` calls `render_showcase_frame`: the helper owns both stack
allocations and returns only scalar application state. It verifies the fill and
all three recolor statistics before the uplink or pass begins. After a draw,
the received frame stays in that helper through the presentation decision;
the intervening transaction call must be ordered by local effect edges.
The macOS test drives the strict binary with a live Metal provider and compares
each state with a separate reference run. A temporary test copy changes only
the replacement color on frame 2: four pixels still change, but the checksum
fails. That event releases its resources, sends no Data and submits no draw;
the following good event presents normally. Neither a general resource ABI,
an OS window event pump, nor a second hardware backend is established here.

Provider rejection is a different boundary from bad pixel statistics. In a test
copy the first frame requests one instance and presents normally. The second
requests 257 instances, passes Nuis validation, and is rejected by the live Metal
adapter (limit: 256) before a second GPU draw. An observer on the provider socket
checks for exactly two requests, sequences 0 and 1, no bytes sent after rejection,
and no reconnect. The strict process publishes just the first frame and its
state; it fails rather than running a subsequent good event or reporting a
successful close. An independent live YIR run checks the first frame's pixels
and the last accepted state at the failed event. This tests adapter refusal, not
device loss, and does not imply that a native session can resume after failure.

For strict native sessions, the binary and `nuis run-artifact
--native-session` both expose a process exit contract. Callers can use
`status.code().and_then(NativeSessionTerminal::from_exit_code)` from
`yir_core::native_scalar_session`. The narrower `NativeProviderTerminal`
decoder still recognizes only provider outcomes. Neither stderr text nor a
persisted success stream is a terminal receipt.

| Exit | Meaning |
| --- | --- |
| 0 | The session completed successfully. |
| 81 through 86 | Validated peer rejection: Request, Budget, Execution, Result, Finalization or Exchange, respectively. |
| 87 | Local transport failure (e.g. connection loss while awaiting a reply); no valid rejection was received. |
| 88 | `InvalidCompletion`: a matching dispatch returned a complete frame, but its physical fence could not be decoded or admitted to the session clock. |
| 89 | `HostInputInterrupted`: the host command reader hit EOF before an explicit close (including an unterminated line), or stdin could not be read. Not a provider rejection or provider transport loss. |

Other errors or signals do not decode as any of these outcomes. In particular,
a stale rejection, or a complete but invalid message, is not proof that the
provider rejected this request. The paired disconnect test half-closes the reply
direction after observing the second dispatch. Both this case and a real Metal
refusal leave the first frame as the last delivered frame and accepted state.
An interrupted exchange makes **no claim** about whether device work completed;
it is not permission to retry.

For the completion test, nsdb executes both real Metal draws. The test checks
both RGBA8 payloads, then damages only the second fence's contract tag or
replaces it with the first draw's fence. Neither case is a provider refusal:
the native process returns 88. Only the first frame reaches the Data downlink,
presentation and event State. A queued third event does not dispatch; the
last successful result stream is unchanged. Exit 88 concerns publication
authority, not rollback of work the device has already done.

The same test explicitly reopens the unchanged artifact after the stale-fence
exit, in the same output directory with the previous success stream still there.
An ignored event leaves the fresh open State untouched and delivers no frame.
Two Space-key events then draw phases 0 and 1, publish one frame each and
advance the session's logical completion tick from 0 to 2 to 4. Each observed
physical fence matches the corresponding record persisted by the new provider
session on Finish. Physical time must advance within that session; it need not
restart at zero across processes. This establishes a fresh launch, not resuming
a failed callback or reusing its device work.

### Reflected fragment bindings

The strict draw path uses three independent inputs: compiler reflection in
the content-identified code asset, the provider request's declared slots and
count, and the runtime draw's immutable arguments. Agreement between the
last two cannot override the first.

The [Nuis sampler](../../stdlib/pixelmagic/lib/pixels.ns) takes the source
rectangle and destination grid separately. The showcase uses the grid for
allocation, checkerboard and tile generation, and saved-image sampling.
The strict callback requires a fixed allocation of 1 to 1024 elements:
two i64 arrays (Buffer and snapshot) occupy at most 16 KiB before packing
as u32 for upload. A constant product such as `40 * 20` is folded before
admission. An oversized product reports the requested count and limit.
The inline shader must still declare the matching array and UV indexing.

The strict native compiler checks the uniform and storage slots while
matching a draw to its received window. If the slots coincide, the build
reports the shared slot. An out-of-range binding reports its kind, value
and the allowed range `0..=30`. In the showcase, check `UNIFORM_SLOT` and
`STORAGE_SLOT` in [the image surface](../../stdlib/pixelmagic/lib/image_surface.ns).
These checks run before packaging and require no live draw.

1. [ShaderFragmentLayout](../../crates/yir-domain-shader/src/fragment_resources.rs)
   reads the emitted reflection markers. The bounded layout admits at most one
   f32x4 uniform and one contiguous read-only u32 array, in distinct slots.
   Slots and counts use canonical decimal spelling. A descriptor without an
   upload body can identify a replay, but cannot authorize a live upload.
2. The [render projection](../../tools/nuis/src/artifact_device_sample_shader_render.rs)
   derives the request scalars from that layout. During [graph preflight](../../tools/nsdb/src/provider_runtime_dispatch_session.rs),
   Nsdb hands the registered adapter the same bytes whose length and hash it
   checked. The [Metal adapter](../../tools/nsdb/src/provider_execution_metal_draw.rs)
   validates the declaration and live inputs before binding runtime data or
   launching dependencies. The worker preparation path rechecks the asset;
   Metal's pipeline reflection still checks the device-side ABI. The common
   dispatch layer neither parses Shader metadata nor assigns binding slots.
3. In the [paired desktop check](nuis-bootstrap-token-hex.md#window-to-batch-handoff),
   the test-only wire probe captures the inbound target and canonical argument
   descriptor before the reply. For each sequence, the result stream must
   agree on source YIR, module, instruction, node, resource and arguments.
   The payload hash, all RGBA bytes, physical completion order and delivered
   pixels are checked independently. The default showcase still requires
   uniform 2 and storage 3. A [separate paired build](nuis-bootstrap-token-hex.md#relocated-fragment-slots)
   requires uniform 11 and storage 7, with the same 32x24 sample grid.
   The host draw and inline WGSL read the same public `UNIFORM_SLOT` and
   `STORAGE_SLOT` declarations. Relocation edits only those two literals.
   The compiler resolves them before YIR, not from the incoming request.
   Returning either argument to its old slot on the live wire is rejected
   before any worker send. Neither test infers expected slots from the reply.
   The [equal-length builds](nuis-bootstrap-token-hex.md#resized-preview-grid)
   keep slots 11 and 7. Only the two public grid literals in
   [PixelMagicImageSurface](../../stdlib/pixelmagic/lib/image_surface.ns)
   select 40x20 or 20x40. CPU sampling, allocation, WGSL extent and indexing
   share those values. A valid 768-element upload is rejected before worker
   dispatch. Both new layouts contain 800 elements, so they are distinguished
   by checking the uploaded and displayed pixels, not by provider reflection.
4. For [close during an in-memory crop](nuis-bootstrap-token-hex.md#held-draw-binding-identity),
   the probe saves the original request **before** signaling that the host
   can close. A session-local trace records the provider's actual replies
   before fault injection. A frame must echo the dispatch arguments; an
   execution refusal identifies the pending sequence without echoing a
   payload or supplying a completion. Only the first frame is installed.
5. The [Unix upload witness](nuis-bootstrap-token-hex.md#unix-upload-carriers)
   checks for the last reference to the uploaded file description independently
   of the GPU fence. The sender borrows a descriptor from its prepared channel;
   the receiving worker owns the reference it gets via SCM_RIGHTS. Ordinary
   path inputs still open a file, and explicitly transferable outputs can
   still be cloned. The [adapter failure check](nuis-bootstrap-token-hex.md#adapter-failure-after-upload)
   also requires an actual worker exit and a released upload before the
   rejection. The failed logical request can only be closed, never retried
   or counted as a delivered frame.
6. The [failed seal check](nuis-bootstrap-token-hex.md#completed-draw-without-publication)
   observes an advancing physical clock even though the worker discards the
   output. The clock is private test evidence, not a completion sent to the
   window. A fresh session must advance beyond it.
   The [sealed pixel check](nuis-bootstrap-token-hex.md#changed-pixels-after-sealing)
   also requires the worker to reject a changed payload when the adapter
   exited successfully and its declared hash matches the carrier header.
7. [After transfer](nuis-bootstrap-token-hex.md#changed-pixels-after-transfer),
   the host checks the received packet against the worker receipt before
   admitting a frame. If a member fails validation, the entire output set
   is dropped. The worker is retired at its next wire sequence; the failed
   session request is not committed or retried.
   A [lost internal close reply](nuis-bootstrap-token-hex.md#lost-worker-close-reply)
   does not turn process exit into a successful window close. The primary
   dispatch error remains visible and the worker cannot be reused.

This does not parse arbitrary MSL or change the IPC or result stream format.
The probe's request captures are temporary test evidence, not an application
API. No delivered frame is expected for rejected work. Draining an in-flight
frame, abandoning a callback and retiring device resources are distinct.

### Host-driven native events

Launch the same bundle with `nuis run-artifact OUT --native-session window
--open-args 160,120 --event-input stdin`. Pipe stdout to the host reader,
not a terminal: it carries binary pixels. No event or close arguments are
predeclared. Wait for the open reply, send one UTF-8 line such as
`event 1,32\n`, read the reply, then choose the next input. End explicitly
with e.g. `close 1,0\n`. For a zero-argument callback send just the verb
and newline. CRLF is also accepted. The registered callback determines the
scalar types; the script bounds still apply (64 events, 4096 argument bytes).
EOF, a partial line or invalid command fails the session without synthesizing
a close. Mixing this mode with scripted event or close arguments is an error.
After a frame acknowledgement, closing stdin with no more bytes or with
`event 1,32` missing its newline yields 89. No further frame or callback
acknowledgement is emitted; nsdb sees EOF, not another dispatch, Drain or
Finish. The preceding successful result manifest and its RGBA payloads remain
unchanged. A complete invalid or over-limit command is an input error, not 89.

On stdout each callback has a sequence number (open = 0). For each presented
frame the host reads a line of tab-separated fields
`nuis-event-v1, frame, sequence, width, height, byte_length`, then exactly
`byte_length` raw row-major RGBA8 bytes, **without** a trailing separator.
After the last frame comes the tab-separated line
`nuis-event-v1, open|event|close, sequence, frame_count, State`, flushed
before the next command is read. Treat frames as belonging to that callback
only after its matching state line. Non-protocol CLI lines are not replies.
For close, also wait for successful process exit: a callback acknowledgement
is not the provider's Finish receipt. This is synchronous host input, not a
native OS window, asynchronous cancellation, or an idle timeout.

The reusable host API is
`yir_runtime_host::native_event_reply::NativeEventReplyReader`. Wrap child
stdout in a `BufReader` and call `read_reply(ApplicationPumpOperation::Open)`;
after sending one command call `read_reply(Event)` or `read_reply(Close)` for
that command. Each reply owns its ordered RGBA8 surfaces and scalar State text.
The reader checks the operation, sequence, positive dimensions, exact byte
length and acknowledged frame count. A full pixel payload alone is never
deliverable. A truncated or mismatched reply discards its staged frames and
makes the reader terminal; it does not scan later bytes for a replacement.

Bounds apply before allocating pixels: 16 MiB per frame, 64 MiB and at most
256 frames per callback, 128 KiB per header/State line including LF. Launcher
diagnostics are bounded to 1 MiB before a reply or in the trailer. After close
(or deliberate input loss), `read_end` drains trailing diagnostics and rejects
unsolicited protocol records. The host still supplies timeouts and checks the
process exit status separately; EOF is not a provider receipt.

Reproduce with:

```sh
cargo test -p nuis --test headless_image_loop --locked -j1  # macOS render provider
cargo test -p nuis --test headless_image_loop --locked -j1 second_provider_failure -- --test-threads=1
cargo test -p nuis --test headless_image_loop --locked -j1 invalid_second_completion -- --test-threads=1
cargo test -p nuis --test headless_image_loop --locked -j1 host_selects_each_native_event -- --test-threads=1
cargo test -p nuis --test headless_image_loop --locked -j1 losing_host_input_after_first_frame -- --test-threads=1
cargo test -p yir-runtime-host --lib --locked -j1 native_event_reply  # no GPU required
cargo test -p nuis --test strict_packet_draw --locked -j1  # native callback + Metal
cargo test -p yir-domain-shader --lib packet_projection --locked -j1  # no GPU required
cargo test -p yir-runtime-host --lib native_packet_submit --locked -j1
cargo test -p yir-runtime-host --lib frame_downlink --locked -j1
cargo test -p nuisc --test ns_nova_application_session native_received_packet_binding --locked -j1
cargo test -p nuisc --test ns_nova_application_session --locked -j1 native_outcome
cargo test -p nuisc --test ns_nova_application_session --locked -j1 native_profile_reads
cargo test -p nuisc --test ns_nova_application_session --locked -j1 native_packet_storage
cargo run -p nuisc --bin nuisc --locked -j1 -- compile examples/projects/domains/ns_nova_image_showcase target/ns-nova-native-window-probe --packaging-mode native-session-aot-bundle:window
```
