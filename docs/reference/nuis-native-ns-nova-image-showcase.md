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

This is a native CPU fragment plus native GPU execution, not a fully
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
adds one read-only fragment storage upload. Only a non-escaping callback-local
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
This does not cover arbitrary frame access, multiple mutable buffer arguments,
moving the whole storage region into the full showcase's non-registered
`render_showcase_frame` helper, or a system window.
Reproduce with:

```sh
cargo test -p nuis --test headless_image_loop --locked -j1  # macOS render provider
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
