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
worker runs its registered bytecode against private copies of the declared
scalar inputs. Only the coordinator accepts receipts, updates the call frame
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
