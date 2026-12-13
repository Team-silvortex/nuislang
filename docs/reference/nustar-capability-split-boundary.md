# Nustar Capability Split Boundary

This file records the current practical boundary for splitting capabilities out
of the compiler core and making them explicit through `nustar`.

It was written for the historical `0.20.* -> alpha-0.0.1` handoff question and
remains a boundary reference during beta:

`what should already belong to stable nustar capability contracts, what is still staged or hard-coded, and how should the next split pass be judged?`

## Short Rule

The current line should be read this way:

* frontend spelling can stay compiler-managed and replaceable
* stable capability truth should increasingly live in registered `nustar`
  contracts
* the compiler core should keep moving from “knows every family directly” to
  “binds through explicit package capability surfaces”

That does **not** mean every domain must already be fully externalized today.

It means new capability work should increasingly justify why it belongs in:

* compiler core
* `nustar` manifest contract
* std-facing annotation/registration surface
* project/runtime validation layer

## What `nustar` Already Owns Today

The current checked-in registry/manifests already make `nustar` responsible
for stable package-facing facts such as:

* package identity and domain family
* frontend family label
* `AST` / `NIR surface` / `YIR lowering` / `part verify` entry names
* loader entry / loader ABI
* ABI profiles and ABI targets
* ABI capability declarations
* support surfaces and profile slots
* clock-domain contract metadata

Current practical entrypoints:

* [yir-tools-reference.md](yir-tools-reference.md)
* [annotation-intrinsic-stdlib-sketch.md](annotation-intrinsic-stdlib-sketch.md)
* [nustar-abi-grain-sketch.md](nustar-abi-grain-sketch.md)
* [nustar-packages](../../nustar-packages)

Short rule:

* package registration is already the stronger stable truth
* compiler-owned surface syntax is increasingly the replaceable convenience
  layer on top

## Test-only scalar device

Run `cargo test -p nuisc --lib tests_mock_device`. The [isolated registry](../../tools/nuisc/tests/fixtures/mock-device/index.toml)
reuses the official CPU and Data manifests and binds `mod mock` to
`lab.scalar-device`, not an inferred `official.mock`. The default registry
does not admit the [source](../../tools/nuisc/tests/fixtures/mock-device/scale.ns).

The [static test provider](../../tools/nuisc/src/lowering/tests_mock_device.rs)
lowers one scalar expression, `sample * factor + bias`. The ordinary AST,
NIR, scheduler and verified-YIR pipeline use the same registry root. CPU
sends the factor through Data output/input pipes. The device multiplies
the invocation argument on its declared `scalar` lane. A second pair of
pipes returns the product for CPU addition. One session checks three calls
and the exact five effects per call. A different source expression runs
after a `.nustar` manifest round trip.

Changing any of the four transfer edges to an ordinary dependency, using
the CPU resource for multiplication, omitting the implementation or
substituting the CPU lowering entry must fail.

Run `bash scripts/check-mock-device.sh` for the cross-process link test:

1. The [device backend](../../crates/nuis-device-lab/src/scalar.rs)
   follows the verified function's operands. Its versioned `SCLR` program loads
   argument zero, receives and checks a little-endian i64 coefficient, multiplies
   with overflow checking and sends the product. The `.nustar` implementation
   blob contains these instructions. Only the host YIR owns the bias.
2. The [Nsld test](../../tools/nsld/src/main_device_roundtrip_tests.rs) uses the
   [production device planner](../../tools/nuisc/src/linker_device.rs) to derive
   the clock and data segments and emit a self-contained NSB image.
   It checks each patched address and uses its layout
   as an independent oracle for the [shared image reader](../../crates/nuis-artifact/src/nsb.rs).
   The backend payload and the heterogeneous data segment must agree byte for byte.
3. After unlinking the build tree, a fresh compiler test process reads
   `base.nsb` and `changed.nsb` without a sidecar or source registry. For inputs
   `6, -2, 0`, the two programs produce `45, -11, 3` and `38, -2, 8`. Each call
   has exactly two pipe pairs around one bytecode dispatch. Swapping the device
   packages must fail before dispatch.

### Two independent instruction sets in one NSB

Build [device_chain.ns](../../examples/device_chain.ns) with the ordinary binaries:

```sh
cargo build --locked -p nuisc -p nsld -p nuis-host-runner
target/debug/nuisc build-device examples/device_chain.ns app.nsb
target/debug/nuis-host-runner --invoke-yir --nsb app.nsb --input 6 --input -2 --input 0 --json
```

The [compiler](../../tools/nuisc/src/pipeline_device.rs) resolves the CPU module's
`use` declarations against public device functions in the same file. The
[registered providers](../../crates/nuis-device-lab/src/source.rs) lower the
device expressions. The [entry lowering](../../tools/nuisc/src/pipeline_device_graph.rs)
derives the graph from typed calls and named Data pipes, not from a
test-authored YIR splice. Passing a device result straight to another domain
without the pipe pair is a build error.

The [delta provider](../../crates/nuis-device-lab/src/delta.rs), registered as
`lab.delta-device`, encodes a `DLTA` accumulator program: load a big-endian
i64, subtract the received operand and publish. Its instruction encoding
is independent of `SCLR`.

```text
CPU 7 -> Data -> mock(sample * 7) -> Data -> delta(11 - product) -> Data -> CPU (+3)
```

The consumer is registered first. The [link planner](../../tools/nuisc/src/linker_registered.rs)
uses explicit pipe exchanges to order devices, independently of registration
order. Both logical clocks bridge to the same global clock. Each invocation
must satisfy `t0001.mock.data_commit -> t0002.delta.submit`. The synchronous
[runtime clock](../../crates/nuis-runtime/src/device_image_clock.rs)
checks the embedded schedule against both manifests, scheduler metadata and
host lifecycle. Completion alone does not advance a device: a successful
Data output commits it. No consumer may submit after a failed multiply.

The [host runner](../../tools/nuis-host-runner/src/device_image.rs) uses its
ordinary container checks and the [runtime image loader](../../crates/nuis-runtime/src/device_image.rs).
Only the explicitly requested device path invokes the embedded YIR. Package
identity selects one [static registration](../../crates/nuis-device-lab/src/lib.rs);
domain, target, backend, canonical manifest, ABI, program, clock and host
graph must agree before dispatch. The runner neither knows the instruction
sets nor accepts a provider or scheduler override from the command line.

The script builds a second source with a renamed function and different
constants (`17 - sample * 5 + 8`, yielding `-5` for `6`). It also tries an
invalid direct cross-domain call against the original output path, checks a
single-device control and rejects a sealed image missing the producer-to-consumer
commit edge. It removes sources, intermediates and other images before running
the original `app.nsb` alone in the working directory.

The results are `-28, 28, 14`. Each call has six clock events and eight
execution effects (three pipe pairs and two device instructions). An error
stops the batch with no fallback, retry or successful batch report. Earlier
completed operations are not rolled back. Missing or ambiguous registrations,
wrong bytecode and incomplete clocks are rejected.

### Independent branches and a CPU join

In [device_fork_join.ns](../../examples/device_fork_join.ns) the CPU sends the
argument through Data once. Both operations consume that immutable input.
The multiply also receives a coefficient of 7. The CPU adds two distinct
results received through Data, rather than adding a literal to a single result.

```sh
target/debug/nuisc build-device examples/device_fork_join.ns fork.nsb
target/debug/nuis-host-runner --invoke-yir --nsb fork.nsb --input 6 --input 6 --json
```

The [flow contract](../../crates/nuis-runtime/src/device_image_flow.rs) derives
dependencies from operands and checks the output, pipe and input edges.
Nsld assigns stable layout labels, not a global execution sequence. Both
roots wait on bootstrap. Neither device waits on the other's commit.
Two `yir.cpu-join` edges guard the result addition:

```text
t0001.delta.data_commit  ->  cpu.join.answer
t0002.mock.data_commit   ->  cpu.join.answer
```

The same image and input produce `5 + 42 = 47` in both calls. The
[scalar worker scheduler](../../crates/yir-exec/src/execution_engine/scalar_workers.rs)
submits both ready operations before receiving either result. Each scoped
worker runs its registered bytecode against private scalar inputs, resolving
any shared views on that worker. Only the coordinator accepts receipts, updates the call frame
and runs Data and CPU nodes. The first receipt can release its Data output
while the other operation is still in flight. Consecutive invocations may
have the same completion order. There is no tie-break rotation.

Run `bash scripts/check-mock-device.sh` for the
[controlled completion test](../../tools/nuisc/src/lowering/tests_mock_device_chain.rs).
Using the emitted NSB, the test holds both workers after computation and
checks that they are distinct from each other and the coordinator. It releases
one receipt, waits for that branch's actual `data_commit`, then releases
the other. It exercises both orders in one session. A timeout fails the test;
elapsed time never determines which result is expected. For example:

```text
delta.submit -> mock.submit -> mock.complete -> mock.data_commit
             -> delta.complete -> delta.data_commit -> cpu.join.answer
```

Each call records four Data pipe pairs, two device operations, six device
clock events and one CPU join. The clock tracks each device separately:
completion alone does not publish a result. The loader rejects missing join
edges and a spurious dependency between independent roots, even on otherwise
correctly sealed images. An error stops the batch, drops the invocation's
receipt channel and joins outstanding workers. Already committed effects are
not rolled back. The original chain still has a mandatory transfer.

This explicit single-file profile accepts one `i64 -> i64` entry, straight-line
bindings, one operation and one exported result per device, and one final
CPU addition. The default compiler registry is unchanged. This demonstrates
concurrent simulated devices on host threads, not physical device fences,
parallel hardware throughput or a speedup. The host call waits for the result.

### Failed fork and late receipts

Before submission the [worker scheduler](../../crates/yir-exec/src/execution_engine/scalar_workers.rs)
checks the GLM profile. Only declared scalar value reads may be dispatched.
Their backing can be a checked, immutable word view. A worker cannot receive
a raw pointer, an owned byte vector, a move or a lifetime-ending operation.

The [controlled replay](../../tools/nuisc/src/lowering/tests_mock_device_chain.rs)
starts with a successful call on input `6`. On the next call, `i64::MAX`
overflows the multiply but not the reverse subtraction. The test holds both
receipts before delivery and releases them in either order:

| First receipt | Coordinator observations for the failed call |
| --- | --- |
| Successful subtraction | `DataCommitted(delta)`, `Failed(mock)`, `FrameReleased` |
| Failed multiplication | `Failed(mock)`, `Drained(delta)`, `FrameReleased` |

`ComputeFailed` is a worker observation before the error reaches the coordinator.
`Failed` closes the invocation to new commits. A late receipt cannot bind a
value, publish a Data output or trigger a CPU join. `Drained` is reported only
after the outstanding worker exits. Previously committed effects remain
committed. The invocation restores the caller's frame before `FrameReleased`.
This is a cooperative drain, not cancellation of a permanently blocked worker.

The failed batch stops without executing its third input or emitting partial
success JSON. A fresh host session with the same NSB and input `9` returns
`65` with one CPU join. Run `bash scripts/check-mock-device.sh` for both
the controlled receipts and the ordinary command-line restart.

### Shared Buffer and Bytes inputs

Use the same fork NSB without the source or a launcher sidecar:

```sh
target/debug/nuis-host-runner --invoke-yir --nsb fork.nsb \
  --input-buffer 1:77,6,99 --input-bytes 2:33,55,-2 --input 0 --json
```

Each argument starts one call. The syntax is `index:word,word,...`, with
zero-based **i64 word** offsets for both kinds, not byte offsets. The results
are `47`, `-1` and `11`. The numeric input echo is for reporting only. The
first two Data traces carry `shared[Buffer:1]` and `shared[Bytes:2]`.
The loader requires at least two readers of the CPU parameter through verified
Data edges. A chain with only one such reader or an out-of-bounds index is rejected.

The [host call](../../crates/nuis-runtime/src/device_image.rs) takes ownership
of the Buffer allocation or read-only Bytes storage. Data and worker snapshots
clone only a [checked view](../../crates/yir-core/src/shared_word.rs), not the
payload. Each worker reads its own operand before running the bytecode. Its
provider receives only the selected scalar. The general function-session
interface still refuses resource arguments and results.

The controlled replay checks two distinct worker-thread `SharedRead` events
and both completion orders for each kind. After a join or failed-call drain,
the coordinator must recover exclusive ownership before dropping the allocation.
Exactly one `ResourceReleased` precedes `FrameReleased`. A late result cannot
publish or join. Reopening the same NSB after overflow produces `65` for `9`.

### Per-reader Buffer windows

The same NSB also accepts one [read-only interval](../../crates/yir-core/src/shared_windows.rs)
per consuming domain. Each call owns one Buffer, not one copy per reader:

```sh
target/debug/nuis-host-runner --invoke-yir --nsb fork.nsb \
  --input-buffer-windows mock=1..3,delta=3..6:71,2,5,-1,8,4,99 \
  --input-buffer-windows delta=2..6,mock=1..4:71,2,5,-1,8,4,99 --json
```

Ranges are half-open i64 word offsets. Binding order is irrelevant. Empty,
reversed, out-of-bounds or duplicate windows are rejected. Before dispatch,
the loader requires an exact match to the Data readers derived from the graph
and a registered window reader for each. A worker receives only its slice.
The [two simulated providers](../../crates/nuis-device-lab/src/lib.rs) use
checked addition in index order to obtain their scalar operands. Neither Data
nor the host scheduler selects the reduction.

| Call | Multiply window | Subtract window | CPU join |
| --- | --- | --- | --- |
| Disjoint | `[2, 5]` | `[-1, 8, 4]` | `7 * 7 + (11 - 11) = 49` |
| Overlapping | `[2, 5, -1]` | `[5, -1, 8, 4]` | `6 * 7 + (11 - 16) = 37` |

Batches with windows use `nuis-host-device-image-v2` JSON: a window call
echoes `input.windows` as an array of binding strings, not the Buffer contents.
Scalar and single-word calls retain numeric inputs; without windows the report
remains v1.

The [controlled replay](../../tools/nuisc/src/lowering/tests_mock_device_windows.rs)
pins both windows before either provider reads, checks the original allocation
and offsets, then resumes either reader first. A sum or bytecode overflow
prevents the CPU join. A peer still holding a window may finish reading, but
its late receipt is drained rather than published. The one Buffer is released
once after both workers exit. These are host bindings to the scalar entry,
not arbitrary resource parameters in `.ns` or physical DMA.

### Exclusive Buffer writes

```sh
target/debug/nuis-host-runner --invoke-yir --nsb fork.nsb \
  --input-buffer-writes mock=1..3,delta=3..6:71,2,5,-1,8,4,99 \
  --input-buffer-writes delta=1..3,mock=4..6:71,2,5,-1,8,4,99 --json
```

Each call moves in one Buffer. The same reader checks apply, and every
participant must also register a writer. Unlike read-only windows, two
write ranges can touch but cannot overlap. The [partitioner](../../crates/yir-core/src/shared_windows.rs)
checks all ranges before submission and splits the original storage by
offset. Only a marker travels in cloneable Data values; the worker receives
its exclusive slice separately. GLM still rejects arbitrary mutable operands.

Both lab providers read the sum of their own interval and fill that interval
with the bytecode result. The two calls above return:

| CPU result | Returned Buffer |
| --- | --- |
| `49` | `[71,49,49,0,0,0,99]` |
| `88` | `[71,4,4,-1,84,84,99]` |

The v2 report records `input.writes` and `buffer`. Unassigned words are
untouched. Completion alone does not publish writes. Each `DataCommitted`
allows one `WindowPublished` callback borrowing that interval. The caller
receives the original Buffer only after a successful join. If a peer fails,
an earlier publication is not undone, but unaccepted writes are never
published, even when already computed. The scheduler drains outstanding
workers and drops the failed Buffer without returning a partial result.
`ResourceReleased` marks the end of all worker leases once per call, before
`FrameReleased`; on success ownership transfers instead of being destroyed.

### Mixed Buffer handoff

Use `family/read` and `family/write` to give different access rights to the
same allocation. Every consumer needs a reader; only writers need a writer.
The disjoint fork below returns `49` and `[71,49,49,-1,8,4,99]`. Both devices
can be in flight, and only the first interval publishes a write.

```sh
target/debug/nuis-host-runner --invoke-yir --nsb fork.nsb \
  --input-buffer-mixed mock/write=1..3,delta/read=3..6:71,2,5,-1,8,4,99 --json
```

Overlapping read/write windows require a verified path from one device's
`data_commit` to the other's `submit`. Neither timestamp numbering nor the
order in which a host happens to run the workers proves that dependency.
The independent fork rejects both overlaps below **before submission**.
The [handoff program](../../examples/device_window_handoff.ns) instead passes
the result of `reflect` through Data as the coefficient of `scale`. The scalar
provider encodes a device-supplied operand separately from an immediate
coefficient and checks the bytecode against the graph when loading the NSB.

```sh
target/debug/nuisc build-device examples/device_window_handoff.ns handoff.nsb
target/debug/nuis-host-runner --invoke-yir --nsb handoff.nsb \
  --input-buffer-mixed delta/write=1..4,mock/read=2..6:71,2,5,-1,8,4,99 \
  --input-buffer-mixed mock/write=2..6,delta/read=1..4:71,2,5,-1,8,4,99 --json
```

Both calls compute `11 - (2 + 5 - 1) = 5` first. The second device sees:

| Access order | Multiply input | CPU result | Returned Buffer |
| --- | --- | --- | --- |
| Write then read | `[5,5,8,4]` | `22 * 5 + 3 = 113` | `[71,5,5,5,8,4,99]` |
| Read then write | `[5,-1,8,4]` | `16 * 5 + 3 = 83` | `[71,2,80,80,80,80,99]` |

The [lease pool](../../crates/yir-core/src/shared_windows/leases.rs) holds a
region through Data commit, not just computation. Connected windows may wait
for that region while a writer remains. After its last writer commits, the
region can serve overlapping readers concurrently. Two writers may never
overlap. The [NSB replay](../../tools/nuisc/src/lowering/tests_mock_device_handoff.rs)
checks actual addresses, event order and failures on both sides of the handoff.
An upstream failure prevents the downstream borrow. A downstream failure
does not republish a committed write or return a partial Buffer. Both paths
release the resource once before the frame.

### One writer and two readers

The [pipeline](../../examples/device_window_pipeline.ns) adds a third
[registered device](../../crates/nuis-device-lab/registrations/bias.toml).
Its [checked adder](../../crates/nuis-device-lab/src/bias.rs) binds two Data
input registers from the embedded program. It does not register a window
writer. The host derives the fork and join from the graph, not the names of
the three devices.

```sh
target/debug/nuisc build-device examples/device_window_pipeline.ns pipeline.nsb
target/debug/nuis-host-runner --invoke-yir --nsb pipeline.nsb \
  --input-buffer-mixed delta/write=1..4,mock/read=2..6,bias/read=0..3:71,2,5,-1,8,4,99 --json
```

1. The producer computes `11 - (2 + 5 - 1) = 5`. Its Data commit publishes
   `[5,5,5]` at `1..4` and allows both consumers to use the coefficient `5`.
2. The multiply worker reads `[5,5,8,4]` and returns `22 * 5 = 110`. The
   adder reads `[71,5,5]` and returns `81 + 5 = 86`. Both borrow word 2
   from the original allocation. Neither depends on the other's completion.
3. Both terminal Data commits must precede `cpu.join.answer`. The call returns
   `196` and the original Buffer `[71,5,5,5,8,4,99]`.

The [cross-process replay](../../tools/nuisc/src/lowering/tests_mock_device_pipeline.rs)
uses only the NSB. It pauses both readers on distinct worker threads while
their windows are live, checks addresses and contents, and releases them in
both orders. A failed producer prevents both reads. A failed reader suppresses
the join; any outstanding peer drains without publishing a late result.
There is exactly one `ResourceReleased(Buffer)` before `FrameReleased`:
on success all worker leases end and ownership returns to the caller; on
failure the frame discards the Buffer. These checks cover simulated devices
sharing host memory, not accelerator DMA.

### Continuous frames

Build `pipeline.nsb` as above. Each input starts a new frame; the optional
`--frames-in-flight` flag sets a rolling limit from 1 to 32. It does not
change the Data dependencies within a frame.

```sh
routes=delta/write=1..4,mock/read=2..6,bias/read=0..3
target/debug/nuis-host-runner --invoke-yir --nsb pipeline.nsb --frames-in-flight 2 \
  --input-buffer-mixed "$routes:71,2,5,-1,8,4,99" \
  --input-buffer-mixed "$routes:71,2,5,0,8,4,99" \
  --input-buffer-mixed "$routes:71,2,5,1,8,4,99" --json
```

The `nuis-host-device-image-v3` report keeps calls in input order: frames
`0,1,2` return `196,163,134`. Their written intervals contain three copies
of `5,4,3` respectively. Without the flag the runner keeps the serial entry
and its v1/v2 reports.

The [frame coordinator](../../crates/nuis-runtime/src/device_image_frames.rs)
shares one verified graph and the admitted provider programs. Each frame
gets its own invocation clock, execution state, Data pipes and Buffer owner.
An index is local to one run. A `FrameEvent::Ready` means that execution has
finished, not that the result has been delivered. Completed frames waiting
behind a gap still occupy slots. A successful delivery transfers its Buffer
to the caller and opens one slot without waiting for the rest of the window.

The [controlled NSB replay](../../tools/nuisc/src/lowering/tests_mock_device_frames.rs)
holds a reader of frame 0 while frame 1 holds its producer window. It checks
distinct live allocations, the original addresses and contents after each
pause, and exactly one resource release and frame release per invocation.
The forced readiness order is `1,0,2,4,3`; delivery must be `0,1,2,3,4`.

On observing a failed frame, admission stops. The runtime drains admitted
work and delivers only the successful prefix before the first error in input
order. A delivery callback error also stops delivery without retrying the
callback. Neither case rolls back prior Data commits. The CLI buffers its
report and prints no partial batch on failure.

### Explicit Buffer return

The [stream pool](../../crates/nuis-runtime/src/device_image_pool.rs) separates
worker release from consumer return. `ResourceReleased(Buffer)` ends device
borrows. It does **not** authorize the next frame to overwrite a delivered
image. The consumer owns a non-cloneable `PooledFrame` with read-only access
to the result. Only `frame.return_buffer()` moves that allocation back to its
originating stream. It consumes the handle, takes no slot ID and cannot be
used to supply a different allocation.

`FrameBufferPool::new(slots, words, windows)` allocates fixed-size buffers for
one run of `DeviceImage::run_pooled_frames`. Use mixed or write-only windows.
The producer receives a cleared slice to fill for each frame. Holding a
delivery keeps its slot occupied. Dropping it without returning the buffer
discards that allocation; the pool never allocates a replacement. When all
slots are held, the coordinator first processes outstanding receipts. With
no more receipts to drain, exhaustion is an error by default. An asynchronous
consumer can opt into a bounded wait with `with_return_timeout`. A timeout
never invalidates a held view. Returns after the stream closes are rejected.

The [return ticket](../../crates/yir-core/src/buffer_pool.rs) is shared with
the [native window receiver](nuis-development-tensor-mainline.md#desktop-reproduction).
The window runs a separate one-slot pool of RGBA8 bytes. Its consumer completes
on accepted presentation or close-time drain, not on the Shader fence.

To exercise the same path with a single input template, run:

```sh
target/debug/nuis-host-runner --invoke-yir --nsb pipeline.nsb \
  --frames-in-flight 4 --repeat-pooled 50000 \
  --input-buffer-mixed delta/write=1..4,mock/read=2..6,bias/read=0..3:71,2,5,-1,8,4,99 --json
```

The runner explicitly returns each delivery. The `nuis-host-buffer-pool-v1`
summary reports 50,000 frames, 4 distinct buffers, 49,996 reuses and last
value 196. Unlike the ordinary batch report it retains no per-frame rows.
These counters track Buffer storage, not total process memory.
The [controlled replay](../../tools/nuisc/src/lowering/tests_mock_device_pool.rs)
also changes inputs, holds one delivery across another, checks the allocation
sequence `A,B,B,A`, and tests dropped, asynchronous and stale returns.

## Current Contract Shape

The current code line now has an explicit registry-owned domain contract shape:

* `nustar-domain-contract-v1`

Current practical meaning:

* this is the stable schema label for the aggregated per-domain registration
  contract surfaced by the toolchain
* it is coarser than frontend syntax and finer than raw manifest text
* it is the right place to attach future per-domain registered facts before
  inventing more ad hoc CLI-only fields
* the contract now carries derived completeness fields:
  `contract_status`, `required_contract_groups`, and `missing_contract_groups`
  so scripts can distinguish a complete registered domain contract from a
  partially declared one without reverse-engineering every manifest field

Current contract groups inside that shape:

* package identity: package id, domain family, frontend
* loader contract: loader ABI, loader entry
* ABI contract: machine ABI policy, ABI profiles
* host bridge contract: host FFI surfaces, host FFI ABIs, host FFI bridge
* runtime capability contract: support surfaces, profile slots, default lanes,
  clock summary
* scheduler contract: result/scheduler/observer summaries
* domain extension groups: today `std_net` is one example

Current code-side group labels are now explicit:

* `package_identity`
* `loader_contract`
* `abi_contract`
* `host_bridge_contract`
* `runtime_capability_contract`
* `scheduler_contract`
* `std_net_extension`

Short rule:

* additive fields can extend `nustar-domain-contract-v1` while preserving old
  meaning
* semantic re-interpretation or structural breakage should mint
  `nustar-domain-contract-v2`
* future domains should plug into this contract shape first, not invent
  one-off frontdoor reporting structures
* completeness status is derived from the checked-in package manifest and common
  domain contract skeleton, not authored as a separate manifest knob

## What “Capability Split” Should Mean Now

At this stage, capability split should **not** mean:

* invent a plugin API for everything
* move arbitrary compiler internals behind dynamic indirection
* pretend the bootstrap shims are already gone

It should mean:

* make capability families explicit enough that the compiler can name, inspect,
  validate, and route them through registration instead of only through
  hard-coded assumptions
* reduce places where a capability exists “only because one compiler file knows
  about it”
* keep domain/package boundaries coarse and readable

The right current question is:

`can this capability be described as a stable registered contract, even if the implementation is still temporarily bootstrapped in-tree?`

## Current Capability Grain

The current repository already points toward coarse package grain, not
hyper-fragmented micro-packages.

Current family examples:

* `cpu`
* `data`
* `shader`
* `kernel`
* `network`

Short rule:

* split by domain/capability family
* not by every individual operation
* not by every per-OS/per-ISA surface spelling

That matches the existing `nustar` grain direction:

* replaceable package implementation
* stable registered capability contract
* explicit ABI and loader compatibility

## What The Compiler Core Should Still Own

Before `alpha-0.0.1`, compiler core should still own:

* core parsing and syntax validation
* core `NIR` ownership / verifier truth
* core `YIR` structure and registry binding machinery
* bootstrap compatibility shims where a registered entry is not yet fully
  late-bound
* project/build/test front-door orchestration

Short rule:

* core language truth stays in the compiler
* replaceable domain capability truth should increasingly be named through
  `nustar`

## What Should Increasingly Move Behind Registered Capability Contracts

The next split pass should favor moving these facts into explicit package
contracts whenever possible:

### 1. Domain surface identity

Examples:

* which frontend family a domain claims
* which `AST` surface names are official
* which `NIR` surface names are official
* which lowering/verify entries are the package contract

### 2. Runtime/support capability identity

Examples:

* support surfaces
* profile slots
* scheduler/result/summary capability stacks
* clock-domain/default bridge facts

### 3. ABI truth

Examples:

* registered ABI targets
* required `op:` / `surface:` capability declarations
* machine ABI compatibility wording

### 4. Loader/package shape

Examples:

* canonical loader ABI
* canonical entry symbol
* implementation format section names
* package validation requirements

## Current Practical Boundary

Read the current line in three buckets.

### Bucket A: already good `nustar` contract material

These are already meaningful and should keep expanding:

* manifest-declared domain identity
* ABI profiles / targets / capabilities
* loader-contract surface
* support/profile-slot declaration
* scheduler/clock contract declaration

### Bucket B: acceptable bootstrap shims

These are okay for now, but should increasingly feel temporary:

* bootstrap lowering dispatch that still maps known entry names in compiler
  code
* in-tree compatibility shims for domain lowering providers
* compiler-known packaging defaults that still exist only to keep the line
  runnable

### Bucket C: capability drift to reduce

These are the real targets for the next split pass:

* capability facts that live only in scattered compiler files
* capability families whose examples/docs/runtime validation do not clearly
  point back to one registered contract
* std-facing feature families whose stable truth is still prose-heavy but not
  surfaced as registry/package facts

## Practical Split Checklist

When deciding whether a capability has been “properly split”, ask:

1. Can the capability be named by one registered domain/package contract?
2. Can the toolchain surface that contract through `registry` /
   `loader-contract` / project validation output?
3. Can examples/docs point to that same contract instead of describing a
   compiler secret?
4. If bootstrap code still exists, is it clearly only a compatibility layer
   rather than the only real source of truth?

If the answer is mostly “yes”, the split is probably good enough for the
current line.

## What The Next Pass Should Prioritize

Before `alpha-0.0.1`, the highest-value `nustar` split work is likely:

* closing obvious gaps between std-facing capability docs and registered
  package facts
* reducing compiler-only knowledge around domain support/profile/summary
  surfaces
* making capability output from `registry`, `loader-contract`,
  `project-status`, and `project-doctor` feel like one coherent contract story

The goal is not maximal abstraction.

The goal is:

* fewer hidden capability assumptions
* fewer ad hoc compiler-only boundary facts
* one clearer package contract story that `alpha` can stand on

## Why This Matters For `alpha-0.0.1`

For `alpha`, `nustar` does not need to be “fully pluginized”.

It does need to be believable as the place where replaceable domain capability
truth is increasingly carried.

That means `alpha` should be able to honestly say:

* capability families are being separated by explicit package contract
* loader/ABI/support surfaces are increasingly registry-first
* compiler core is still the semantic backbone, but less of the package truth
  is hidden inside it

That is the right current maturity target:

* not finished
* but clearly moving from architecture idea to enforceable mainline boundary
