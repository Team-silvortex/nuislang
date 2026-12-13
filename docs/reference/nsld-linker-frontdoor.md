# Nsld Linker Frontdoor

`Nsld` is the Nuis linker toolchain member introduced on the `alpha-0.6.0`
line.

`Nsld` remains a frontdoor over reusable linker contracts, including the
provider-neutral plan boundary shared with `nuisc::linker`. It now owns
substantial native finalization behavior, but does not claim a finished
self-hosted linker core or stable public linker API.

Within the current application-led mainline, the linker foundation remains
tensor-guided native finalization hardening: preserve the structured frontdoor while moving backend
registration out of built-in tables and keeping admission, publication, and
selection evidence independently replayable.

This is a subsystem boundary, not a claim that native finalization is the
currently selected task. See the [mainline map](../current-mainline-map.md).

Longer-term, `Nsld` should be read as a CLI adapter over a future reusable
linker core / galaxy capability boundary, not as a CLI-only tool. See
[toolchain-galaxy-core-boundary.md](toolchain-galaxy-core-boundary.md).
For the current gap between the deterministic Nsld container and a runnable
Nuis-owned heterogeneous executable, see [nsld-binary-assembly-gap-map.md](nsld-binary-assembly-gap-map.md).
For the automation frontdoor, see [nsld-driver-frontdoor.md](nsld-driver-frontdoor.md).

## Current Role

`Nsld` currently owns:

* link-plan inspection from `nuis.build.manifest.toml`
* heterogeneous calculate plan visibility
* clock protocol visibility
* lowering sidecar capability validation for domains that declare IR sidecars
* deterministic link-unit reporting across registered domain units
* object-plan target identity metadata for optional Mach-O/ELF/COFF-family
  compatibility writers
* final-stage reporting
* verified relocatable host object handoff identity and Mach-O object parsing
* deterministic Mach-O section placement and section-backed symbol binding
* coalesced Mach-O common symbols in provider-owned VM-only zero-fill storage
* absolute and cycle-safe multi-hop indirect Mach-O symbol definitions
* checked Mach-O arm64 relocation, working-image, stub/GOT, and shell-layout planning
* deterministic private Mach-O arm64 shell-byte and linkedit serialization with
  final-address instruction, stub, GOT, and pointer rewriting
* SHA-256 ad-hoc Mach-O signing and independent structural/signed-range validation
* explicit non-publishing Mach-O arm64 OS-loader probing with bounded execution
  and cleanup evidence
* provider-neutral final-output selection with a compatibility default and an
  explicit replay-admitted private-image policy
* registered Mach-O arm64 compatibility-image materialization
* x86_64 ELF `ET_REL` parsing, placement, direct/platform relocation,
  PLT/GOT/dynamic/version structures, and deterministic private-shell bytes
* generated `official.cffi` Linux GNU dependency resolution for the first
  versioned `libc` and `libm` routes, real loader admission, publication, and
  selection
* relocatable owner-private final-output selection evidence
* the first independent CLI boundary for future linker work

`Nsld` does not yet own:

* broader ELF architecture and dependency-provider coverage
* final host-native executable wrapping for PE/COFF
* binary section assembly independent from `nuisc`
* stable linker script or relocation formats
* finished `nsld-core` galaxy-style API for direct compiler/runtime consumers

The long-term Nsld design is not `.o`-first. Nuis-native linking should be able
to consume structured Nsld/YIR/Nustar link units, lifecycle/clock metadata,
GLM-compatible ownership metadata, deterministic sections, and heterogeneous
payloads directly. Mach-O, ELF, PE/COFF, and traditional object files are
compatibility/finalization backends: useful for host operating systems and C ABI
bridges, but not the required internal representation of the linker core.

This also means the C ABI, libc, and classic von-Neumann host stack should be
treated as a CFFI / host-compat execution domain inside Nuis. They are not the
semantic root of the linker. See
[cffi-von-neumann-domain-contract.md](cffi-von-neumann-domain-contract.md).

## Commands

```sh
cargo run -p nsld -- status
cargo run -p nsld -- plan <nuis.build.manifest.toml>
cargo run -p nsld -- plan <artifact-output-dir> --json
cargo run -p nsld -- check <artifact-output-dir>
cargo run -p nsld -- check <artifact-output-dir> --json
cargo run -p nsld -- artifact-chain <artifact-output-dir>
cargo run -p nsld -- artifact-chain <artifact-output-dir> --json
cargo run -p nsld -- closure <artifact-output-dir>
cargo run -p nsld -- closure <artifact-output-dir> --json
cargo run -p nsld -- emit-closure <artifact-output-dir>
cargo run -p nsld -- verify-closure <artifact-output-dir> --json
cargo run -p nsld -- final-stage-plan <artifact-output-dir>
cargo run -p nsld -- emit-final-stage-plan <artifact-output-dir>
cargo run -p nsld -- verify-final-stage-plan <artifact-output-dir> --json
cargo run -p nsld -- final-executable-readiness <artifact-output-dir>
cargo run -p nsld -- final-executable-writer-plan <artifact-output-dir>
cargo run -p nsld -- emit-final-executable-writer-input <artifact-output-dir>
cargo run -p nsld -- verify-final-executable-writer-input <artifact-output-dir> --json
cargo run -p nsld -- final-executable-host-dry-run <artifact-output-dir>
cargo run -p nsld -- final-executable-host-invoke-plan <artifact-output-dir>
cargo run -p nsld -- emit-final-executable-host-invoke-plan <artifact-output-dir>
cargo run -p nsld -- verify-final-executable-host-invoke-plan <artifact-output-dir> --json
cargo run -p nsld -- final-executable-layout <artifact-output-dir>
cargo run -p nsld -- emit-final-executable-layout <artifact-output-dir>
cargo run -p nsld -- verify-final-executable-layout <artifact-output-dir> --json
cargo run -p nsld -- final-executable-image-dry-run <artifact-output-dir>
cargo run -p nsld -- emit-final-executable-image-dry-run <artifact-output-dir>
cargo run -p nsld -- verify-final-executable-image-dry-run <artifact-output-dir> --json
cargo run -p nsld -- emit-final-executable <artifact-output-dir>
cargo run -p nsld -- verify-final-executable-emit <artifact-output-dir> --json
cargo run -p nsld -- final-executable-output <artifact-output-dir>
cargo run -p nsld -- final-executable-output <artifact-output-dir> --json
cargo run -p nsld -- final-executable-output <artifact-output-dir> --output-policy admitted-private-image --json
cargo run -p nsld -- final-executable-output <artifact-output-dir> --output-policy admitted-private-image --apply --json
cargo run -p nsld -- prepare <artifact-output-dir>
cargo run -p nsld -- prepare <artifact-output-dir> --json
cargo run -p nsld -- assemble-plan <artifact-output-dir>
cargo run -p nsld -- assemble-plan <artifact-output-dir> --json
cargo run -p nsld -- emit-assemble-plan <artifact-output-dir>
cargo run -p nsld -- emit-assemble-plan <artifact-output-dir> --json
cargo run -p nsld -- verify-assemble-plan <artifact-output-dir>
cargo run -p nsld -- verify-assemble-plan <artifact-output-dir> --json
cargo run -p nsld -- section-manifest <artifact-output-dir>
cargo run -p nsld -- section-manifest <artifact-output-dir> --json
cargo run -p nsld -- emit-section-manifest <artifact-output-dir>
cargo run -p nsld -- emit-section-manifest <artifact-output-dir> --json
cargo run -p nsld -- verify-section-manifest <artifact-output-dir>
cargo run -p nsld -- verify-section-manifest <artifact-output-dir> --json
cargo run -p nsld -- object-plan <artifact-output-dir>
cargo run -p nsld -- object-plan <artifact-output-dir> --json
cargo run -p nsld -- emit-object-plan <artifact-output-dir>
cargo run -p nsld -- emit-object-plan <artifact-output-dir> --json
cargo run -p nsld -- verify-object-plan <artifact-output-dir>
cargo run -p nsld -- verify-object-plan <artifact-output-dir> --json
cargo run -p nsld -- object-writer-readiness <artifact-output-dir>
cargo run -p nsld -- object-writer-readiness <artifact-output-dir> --json
cargo run -p nsld -- emit-object <artifact-output-dir>
cargo run -p nsld -- emit-object <artifact-output-dir> --json
cargo run -p nsld -- verify-object-emit <artifact-output-dir>
cargo run -p nsld -- verify-object-emit <artifact-output-dir> --json
cargo run -p nsld -- verify-object-output <artifact-output-dir>
cargo run -p nsld -- verify-object-output <artifact-output-dir> --json
cargo run -p nsld -- verify-object-writer-input <artifact-output-dir>
cargo run -p nsld -- verify-object-writer-input <artifact-output-dir> --json
cargo run -p nsld -- object-writer-dry-run <artifact-output-dir>
cargo run -p nsld -- object-writer-dry-run <artifact-output-dir> --json
cargo run -p nsld -- emit-object-writer-dry-run <artifact-output-dir>
cargo run -p nsld -- emit-object-writer-dry-run <artifact-output-dir> --json
cargo run -p nsld -- verify-object-writer-dry-run <artifact-output-dir>
cargo run -p nsld -- verify-object-writer-dry-run <artifact-output-dir> --json
cargo run -p nsld -- object-byte-layout <artifact-output-dir>
cargo run -p nsld -- object-byte-layout <artifact-output-dir> --json
cargo run -p nsld -- emit-object-byte-layout <artifact-output-dir>
cargo run -p nsld -- emit-object-byte-layout <artifact-output-dir> --json
cargo run -p nsld -- verify-object-byte-layout <artifact-output-dir>
cargo run -p nsld -- verify-object-byte-layout <artifact-output-dir> --json
cargo run -p nsld -- object-file-layout <artifact-output-dir>
cargo run -p nsld -- object-file-layout <artifact-output-dir> --json
cargo run -p nsld -- emit-object-file-layout <artifact-output-dir>
cargo run -p nsld -- emit-object-file-layout <artifact-output-dir> --json
cargo run -p nsld -- verify-object-file-layout <artifact-output-dir>
cargo run -p nsld -- verify-object-file-layout <artifact-output-dir> --json
cargo run -p nsld -- object-image-dry-run <artifact-output-dir>
cargo run -p nsld -- object-image-dry-run <artifact-output-dir> --json
cargo run -p nsld -- emit-object-image-dry-run <artifact-output-dir>
cargo run -p nsld -- emit-object-image-dry-run <artifact-output-dir> --json
cargo run -p nsld -- verify-object-image-dry-run <artifact-output-dir>
cargo run -p nsld -- verify-object-image-dry-run <artifact-output-dir> --json
cargo run -p nsld -- container-plan <artifact-output-dir>
cargo run -p nsld -- container-plan <artifact-output-dir> --json
cargo run -p nsld -- emit-container-plan <artifact-output-dir>
cargo run -p nsld -- emit-container-plan <artifact-output-dir> --json
cargo run -p nsld -- verify-container-plan <artifact-output-dir>
cargo run -p nsld -- verify-container-plan <artifact-output-dir> --json
cargo run -p nsld -- container <artifact-output-dir>
cargo run -p nsld -- container <artifact-output-dir> --json
cargo run -p nsld -- emit-container <artifact-output-dir>
cargo run -p nsld -- emit-container <artifact-output-dir> --json
cargo run -p nsld -- verify-container <artifact-output-dir>
cargo run -p nsld -- verify-container <artifact-output-dir> --json
cargo run -p nsld -- bundle <artifact-output-dir>
cargo run -p nsld -- bundle <artifact-output-dir> --json
cargo run -p nsld -- emit-bundle <artifact-output-dir>
cargo run -p nsld -- emit-bundle <artifact-output-dir> --json
cargo run -p nsld -- verify-bundle <artifact-output-dir>
cargo run -p nsld -- verify-bundle <artifact-output-dir> --json
cargo run -p nsld -- units <artifact-output-dir>
cargo run -p nsld -- units <artifact-output-dir> --json
cargo run -p nsld -- emit-units <artifact-output-dir>
cargo run -p nsld -- emit-units <artifact-output-dir> --json
cargo run -p nsld -- verify-units <artifact-output-dir>
cargo run -p nsld -- verify-units <artifact-output-dir> --json
cargo run -p nsld -- inputs <artifact-output-dir>
cargo run -p nsld -- inputs <artifact-output-dir> --json
cargo run -p nsld -- emit-inputs <artifact-output-dir>
cargo run -p nsld -- emit-inputs <artifact-output-dir> --json
cargo run -p nsld -- verify-inputs <artifact-output-dir>
cargo run -p nsld -- verify-inputs <artifact-output-dir> --json
```

When given an output directory, `Nsld` resolves
`nuis.build.manifest.toml` inside that directory.

For the normal linker-preparation workflow, prefer:

```sh
cargo run -p nsld -- prepare <artifact-output-dir>
cargo run -p nsld -- check <artifact-output-dir>
```

`nsld prepare` emits and immediately verifies the current required Nsld-owned
preparation artifacts in dependency order, then reports canonical paths for
the optional final-executable boundary artifacts:

* `nuis.nsld.link-inputs.toml`
* `nuis.nsld.link-units.toml`
* `nuis.nsld.link-bundle.toml`
* `nuis.nsld.assemble-plan.toml`
* `nuis.nsld.section-manifest.toml`
* `nuis.nsld.object-plan.toml`
* `nuis.nsld.object-writer-input.toml`
* `nuis.nsld.object-byte-layout.toml`
* `nuis.nsld.object-file-layout.toml`
* `nuis.nsld.object-image-dry-run.toml`
* `nuis.nsld.object-image-dry-run.bin`
* `nuis.nsld.object.blocked.toml`
* optional `nuis.nsld.mach-o` when the Mach-O arm64 writer can emit
* `nuis.nsld.object-writer-dry-run.toml`
* `nuis.nsld.container-plan.toml`
* `nuis.nsld.container`
* `nuis.nsld.container.payload`
* `nuis.nsld.closure.toml`
* `nuis.nsld.final-stage-plan.toml`
* optional `nuis.nsld.final-executable-writer-input.toml`
* optional `nuis.nsld.final-executable-host-invoke-plan.toml`
* optional `nuis.nsld.final-executable-layout.toml`
* optional `nuis.nsld.final-executable.blocked.toml`
* optional `nuis.nsld.final-executable-launcher.toml`
* optional `nuis.nsld.final-executable-launcher-dry-run.toml`

`nsld emit-inputs` is the explicit materialization command for the link-input
table. `nsld inputs` remains accepted as the legacy compatibility alias.

This gives later linker, cache, and debugger stages one reproducible
preparation step without hiding the lower-level `inputs`, `emit-units`, or
`emit-bundle` commands. It also emits `nuis.nsld.object-image-dry-run.bin`
when the registered object-image backend can construct a deterministic dry-run
image. `nsld check` treats the writer input snapshot, blocked emit report, and
writer dry-run report as first-class chain artifacts, so stale object-writer
state is caught before container or future native object emission. When native
object emission succeeds, `prepare` also verifies the emitted object output
against the deterministic image bytes before treating the preparation as valid.
The prepare report also returns the final container `metadata_table_hash`,
`container_layout_hash`, `container_hash`, `payload_size_bytes`, and
`payload_hash`, so later stages can key off the prepared binary-contract
summary without re-opening every artifact.
It also emits and verifies `nuis.nsld.closure.toml`, a closure-level linker
contract snapshot keyed by `linker_contract_hash`. The closure snapshot is a
prepared output and check-time validation target; it is intentionally excluded
from closure's own prepared-prefix contract so the snapshot does not hash or
verify itself recursively.
`prepare` also emits and verifies `nuis.nsld.final-stage-plan.toml`, the
deterministic executable-boundary plan. A final-stage plan can be valid while
`ready = false`; for example, the current host-assisted route intentionally
records `self-owned-final-native-linker` as a blocker until Nsld owns the final
native executable step.
It also surfaces object-image relocation lowering status through
`object_image_relocation_lowering_valid`,
`object_image_relocation_lowering_rule_count`, and
`object_image_relocation_lowering_issues`, matching the top-level check view.
The prepare JSON report also exposes
`object_image_relocation_lowering_rules`,
`object_image_relocation_record_count`, and
`object_image_relocation_record_table_hash`, and
`object_image_relocation_records`, so orchestration tools can inspect the
active relocation registry and actual backend relocation records without
opening the dry-run TOML separately.

The launcher artifacts are still non-executing protocol artifacts. The launcher
manifest carries the `nsld-final-output-handoff-v1` field group copied from the
verified final-output boundary, and the launcher dry-run preserves the same
handoff contract, target, evidence status, first blocker, and decision code.
That means `nuis-host-runner`, future richer entrypoint materializers, nsdb, or
packaging tools can consume the launcher layer without re-deriving whether the
output belongs to `host-runner`, `entrypoint-materializer`, or no execution
owner yet.
The final-executable pipeline summary also copies that same handoff group, so
automation can route from the pipeline report without opening the launcher TOML
unless it needs lower-level diagnostics. The pipeline also exposes a plan-level
entrypoint materialization group:
`entrypoint_materialization_kind`, `entrypoint_materialization_path`,
`entrypoint_materialization_ready`, and
`entrypoint_materialization_first_blocker`. The current ready route is
`host-shell-entrypoint-plan`; it describes the next handoff without making nsld
an OS package builder. On the ready self-contained image route,
`emit-final-executable-pipeline` also writes `nuis.host-entrypoint.sh`, a small
handoff stub that delegates to `${NUIS_HOST_RUNNER:-nuis-host-runner}` with the
manifest, NSB path, scheduler entry, and lifecycle hook. The script is part of
the pipeline required-path closure, but the runner remains a separate runtime
component. The pipeline exposes the stub's presence, content hash, and
script-facing runner command through `entrypoint_materialization_present`,
`entrypoint_materialization_hash`, and
`entrypoint_materialization_runner_command`; the runner command is rendered with
shell-quoted arguments so paths with spaces remain unambiguous in logs and
automation. `verify-final-executable-pipeline`
re-computes those entrypoint facts from disk, so deleting the stub fails the
required-path closure and changing the stub fails the entrypoint hash check
without making nsld responsible for executing the runner.

The pure Nsld route enters through the build/link packaging mode
`nuis-self-contained-image`. `nuisc` maps that mode to
`final_stage_kind = "nuis-self-contained-image"`,
`final_stage_driver = "nsld-internal-image-writer"`, and
`final_stage_link_mode = "self-contained"`, with a `.nsb` final output path.
This is distinct from the compatibility route
`native-cpu-llvm -> host-native-link -> clang -> host-toolchain-finalize`.
The compatibility route remains useful while CPU lowering and C-world wrapping
are maturing, but the self-contained route is the protocol-first Nsld-owned
binary path.

For the [multi-domain example](../../examples/device_chain.ns), use
`nuisc build-device <source.ns> <output.nsb>`. The compiler prepares a private
staging directory and calls the sibling `nsld link-device` on that directory.
The [device planner](../../tools/nuisc/src/linker_device.rs) checks each
registered manifest, ABI and program against the compiled lowering index and
host YIR. The normal Nsld layout, GLM checks and image writer apply. The
compiler validates the sealed image before publishing it. Neither the staging
directory nor the compiler's source registry is a runtime dependency.
For [fork/join images](nustar-capability-split-boundary.md#independent-branches-and-a-cpu-join),
device slot numbers determine layout, not execution precedence. Each root
waits on bootstrap; the CPU join has one incoming `yir.cpu-join` edge per
terminal device's `data_commit`. The loader checks these waits against host
YIR before dispatch.

The explicit `nuis-host-runner --invoke-yir --nsb <image> --input <i64>`
entry runs a [sealed synchronous device image](nustar-capability-split-boundary.md#two-independent-instruction-sets-in-one-nsb).
No external launcher manifest is read on this path. The runner checks the
container handoff and passes the same bytes to the runtime. The runtime
checks the embedded clock, host YIR and device images against a static
catalog. An image is not a source of new execution authority. Repeated
`--input` arguments use one session; `--json` returns per-call values, clock
events and effects. Failure terminates the batch without a successful report.

The separate `nuis-host-runner --manifest` entry deliberately remains thin: it
consumes the manifest and `.nsb`, verifies the header/hash/scheduler/lifecycle
handoff, parses the `.nsb` payload offset/span and layout/byte-map hashes, maps
the payload region enough to report its byte count/hash, performs a bounded
first-layer payload scan (`nsld-container-toml`, `toml-like`, `opaque-bytes`, or
`empty`), extracts Nsld container contract fields when the payload is container
TOML or a TOML-like candidate, validates schema/version, container kind,
producer, readiness, top-level `blockers`, expected magic/version, and payload
size/hash metadata. It also reports the declared container/table hashes and
`payload_path` as handoff observability for CI, nsdb, and future runtimes, while
leaving hash recomputation to `nsld check` and container verification rather
than duplicating verifier logic in the thin runner. It validates that the
container loader handoff is not blocked, has no declared `loader_blockers`, has
an entry kind/symbol/section plus loader symbols, checks `section_count` against
parsed `[[section]]` rows, requires the loader entry section to exist in that
table, reads the first `[[loader_symbol]]` row, checks that its symbol kind,
symbol name, and section match the loader entry summary, checks
`relocation_count`, verifies that the first `[[relocation]]` binds the entry
section to the first loader symbol, checks compatibility-domain and
external-import counts, and reports lifecycle-entry readiness before a fuller
runtime scans and executes payload code. Required `[[external_import]]` entries
still block a `self-contained` loader handoff; for `host-assisted` loaders they
remain visible compatibility evidence but do not prevent the host runner from
entering the lifecycle handoff.
`nsld check` mirrors the pipeline handoff fields as
`final_executable_pipeline_execution_handoff_*`, so CI can inspect the same
route from the aggregate verifier report. It also mirrors the entrypoint
materialization group as
`final_executable_pipeline_entrypoint_materialization_*`.

`nsld assemble-plan` is the first dry-run view of binary assembly. It consumes
the prepared bundle state and lists the sections that a future Nsld-owned
container writer would need to assemble in deterministic order. It currently
reports:

* compiled artifact section
* Nsld link input table section
* Nsld link unit table section
* Nsld link bundle section
* validated lowering sidecar input sections
* hetero data segment sections when source paths are present

The command is intentionally non-mutating: it does not write a binary and does
not replace the host finalizer. Its purpose is to make the future self-owned
section assembly route visible and testable before relocation/container writing
lands.

`nsld emit-assemble-plan` materializes this dry-run view to:

```text
nuis.nsld.assemble-plan.toml
```

The emitted plan currently uses:

```toml
schema = "nuis-nsld-assemble-plan-v1"
schema_version = 1
plan_kind = "deterministic-section-assembly-plan"
producer = "nsld"
producer_phase = "alpha-0.6.0"
ready = true
bundle_id = "lb..."
bundle_hash = "0x..."
assemble_plan_hash = "0x..."
section_count = 6
blockers = []

[[section]]
order_index = 0
section_id = "sec0000.compiled-artifact"
section_kind = "compiled-artifact"
source_path = "ARTIFACT_ROOT/nuis.compiled.artifact"
source_hash = "0x..."
required = true
```

`nsld verify-assemble-plan` re-computes the section plan from the current
manifest, prepared Nsld metadata, and known sidecar/data segment paths.
Verification fails if the file is missing, if the full content differs, or if
`assemble_plan_hash` or `section_count` no longer match.

`nsld section-manifest` derives the container-writer-facing section table from
the assemble plan. It keeps the same deterministic section order while
emphasizing section identity, source hashes, and `section_table_hash`.

`nsld emit-section-manifest` materializes this table to:

```text
nuis.nsld.section-manifest.toml
```

The emitted manifest currently uses:

```toml
schema = "nuis-nsld-section-manifest-v1"
schema_version = 1
manifest_kind = "deterministic-section-manifest"
producer = "nsld"
producer_phase = "alpha-0.6.0"
ready = true
assemble_plan_hash = "0x..."
section_count = 6
section_table_hash = "0x..."
blockers = []

[[section]]
order_index = 0
section_id = "sec0000.compiled-artifact"
section_kind = "compiled-artifact"
source_path = "ARTIFACT_ROOT/nuis.compiled.artifact"
source_hash = "0x..."
required = true
```

`nsld verify-section-manifest` re-computes the section manifest and fails if
the file is missing, if the full content differs, or if `section_count` or
`section_table_hash` no longer match.

`nsld candidate-input <nuis.compiler-candidate-nsld-input.toml> [--json]`
is the stage1 migration intake before a full `LinkPlan` exists. It consumes the
shared `nuis-compiler-candidate-nsld-input-v1` contract, verifies the canonical
source/YIR/function/time/GLM identities, and returns
`select-registered-object-writer`. It does not derive section-layout hashes,
choose a concrete object family, or claim native object bytes. This keeps the
candidate compiler decoupled from Nsld's internal object-plan implementation.
See [Nuis Compiler Candidate to Nsld Materialization](nuis-compiler-candidate-nsld-materialization.md).

`nsld object-plan` derives the first object-writer-facing plan from the section
manifest. It maps each Nsld section to a stable object section name and role
and now records deterministic writer layout seeds such as source size,
alignment, planned file offset seed, and planned file size seed. The object
plan remains a non-mutating contract even when a registered writer is ready.
The report also includes `writer_target_id`, `writer_backend_kind`,
`object_family`, `writer_status`, and `unsupported_features` so future byte
writers can consume the plan without guessing target support.
`[[object_relocation_seed]]` entries describe Nsld-owned relocation intent
before it is lowered into Mach-O, ELF, PE, shader, or kernel relocation forms.
`nsld verify-object-plan` checks the plan hash, section count,
`[[object_section]]` field presence/types, `[[object_relocation_seed]]` field
presence/types, and mapping/seed drift.
`nsld object-writer-readiness` is a non-mutating readiness view over the same
plan. It reports whether object emission is currently allowed for the selected
writer target.
`nsld emit-object` is the first compatibility object emission frontdoor. For
the registered Mach-O arm64 writer, once the prerequisite Nsld artifacts are
prepared, it writes optional `nuis.nsld.mach-o` from the deterministic image
bytes and reports `emitted = true`. For unprepared input or backends that
remain blocked, it still reports `emitted = false` with blockers. This is not a
claim that Nsld's core must consume `.o` files; it is a host-system
compatibility lane alongside the Nuis-native container/link graph lane.
`nsld emit-native-object` is the protocol-facing alias used by artifact-chain
and drive recommendations for this native-object lane; it currently delegates
to the same deterministic `emit-object` implementation and contracts.
The command also materializes the current diagnostic artifacts:
`nuis.nsld.object-writer-input.toml`, `nuis.nsld.object.blocked.toml`,
`nuis.nsld.object-image-dry-run.toml`, and
`nuis.nsld.object-image-dry-run.bin`. The `object.blocked.toml` path is kept as
the alpha compatibility emit-report path while the report schema evolves.
`nsld verify-object-emit` checks that the emit report and image dry-run
artifacts still agree on the object plan hash and dry-run image hash.
`nsld verify-object-output` separately checks the emitted native object bytes:
today that means `nuis.nsld.mach-o` must have the same size and content hash as
`nuis.nsld.object-image-dry-run.bin`. Keeping this as its own frontdoor lets
later ELF/PE writers, Nsld's future linker core, and nsdb consume the native
object compatibility contract without re-running or parsing `check`.
`nsld verify-object-writer-input` checks that this snapshot still matches the
current object plan hashes, writer identity, section count, relocation seed
count, and required writer table field types.
`nsld object-writer-dry-run` is a non-mutating writer preflight report. It
summarizes the writer input path, planned native object path, section and
relocation seed counts, whether the writer input is valid, and the blockers
that still prevent real byte emission.
`nsld emit-object-writer-dry-run` writes this preflight state to
`nuis.nsld.object-writer-dry-run.toml`; `nsld verify-object-writer-dry-run`
checks that artifact against the current writer input, writer identity, and
object plan state.
`nsld object-byte-layout` then derives the deterministic byte-level section
layout: file offsets, byte sizes, alignment, total byte span, and a
`byte_layout_hash`. `emit-object-byte-layout` writes
`nuis.nsld.object-byte-layout.toml`, and `verify-object-byte-layout` checks it
before any future platform-specific object writer emits bytes.
`nsld object-file-layout` wraps that byte layout in the selected native object
container family and records file-level records, final offsets, and a
`file_layout_hash`. `emit-object-file-layout` writes
`nuis.nsld.object-file-layout.toml`, and `verify-object-file-layout` keeps that
file-level contract locked to the current byte layout.
`nsld object-image-dry-run` is the current native-image boundary. It asks the
registered object-image backend to encode the selected file layout into an
in-memory image without treating it as a final emitted object. Today the
Mach-O arm64 backend can construct dry-run bytes; ELF and COFF slots are
registered but intentionally report `not-implemented`. `emit-object-image-dry-run`
writes both `nuis.nsld.object-image-dry-run.toml` and
`nuis.nsld.object-image-dry-run.bin`, while `verify-object-image-dry-run`
checks the report, image size, and image hash.
The dry-run report also includes the relocation lowering registry and the
actual backend relocation records through `relocation_lowering_rules`,
`relocation_record_count`, `relocation_record_table_hash`, and
`relocation_records`. For Mach-O arm64 this records the native symbol index and
relocation flags derived from each seed, giving later linker/debugger stages a
structured and hashable view before Nsld owns final object linking.
The `emit-object` frontdoor also writes `nuis.nsld.object.blocked.toml` as its
current emit report, so CI and later linker stages can consume emitted or
blocked emission state without scraping stderr. That report preserves
`writer_backend_kind` and `object_family` from the object-plan chain, and
`verify-object-emit` rejects writer identity drift.

`nsld container-plan` derives the first Nuis-owned binary container layout
plan. It consumes the section manifest, records the container magic/version,
the deterministic section table hash, the planned output path, and a
`container_layout_hash` that future writer/linker stages can use as a stable
layout identity.

`nsld emit-container-plan` materializes this layout plan to:

```text
nuis.nsld.container-plan.toml
```

The emitted plan currently uses:

```toml
schema = "nuis-nsld-container-plan-v1"
schema_version = 1
plan_kind = "deterministic-container-layout-plan"
producer = "nsld"
producer_phase = "alpha-0.6.0"
ready = true
container_magic = "NUISNSLD"
container_version = 1
section_count = 6
section_table_hash = "0x..."
container_layout_hash = "0x..."
output_path = "ARTIFACT_ROOT/nuis.nsld.container"
blockers = []

[[section]]
order_index = 0
section_id = "sec0000.compiled-artifact"
section_kind = "compiled-artifact"
source_path = "ARTIFACT_ROOT/nuis.compiled.artifact"
source_hash = "0x..."
required = true
```

`nsld verify-container-plan` re-computes the container plan and fails if the
file is missing, if the full content differs, or if `section_count` or
`container_layout_hash` no longer match.

`nsld container` derives the first deterministic Nuis-owned container file
view. It is intentionally still a metadata container shell: it records the
container magic/version, `container_layout_hash`, `container_hash`, blockers,
aggregate `payload_size_bytes` / `payload_hash`, and section table with
deterministic `offset` / `size_bytes` entries without claiming to replace
relocation finalization, compatibility object finalization, or host executable
wrapping.
When `nuis.nsld.mach-o` has been emitted and passes the same validation exposed
by `verify-object-output`, the container plan appends it as a
`native-object-output` section so the native object participates in the
container section table, payload hash, and loader-facing metadata instead of
remaining a side artifact. If the object output exists but no longer matches
the deterministic dry-run bytes, the container plan reports
`object-output:*` blockers and does not package the invalid native object.
This section is best understood as a CFFI Nustar / host-compatibility lane, not
as the Nuis-native linker core. A future Nuis binary format can reserve a
dedicated lifecycle phase for these native-object payloads: enter through an
explicit compatibility hook, run under the CFFI whitelist and wrapper policy,
then return results through Nuis-owned metadata and memory-safety contracts.
That keeps C ABI execution visible to the scheduler instead of turning it into
an unstructured side call.
The preview report exposes `metadata_table_hash`,
`container_section_table_hash`, `loader_symbol_table_hash`,
`relocation_table_hash`, and `external_import_table_hash` so loader, release,
and debugger tooling can key off the same table summaries before
`emit-container` writes files.

`nsld emit-container` materializes this view and its contiguous payload blob
to:

```text
nuis.nsld.container
nuis.nsld.container.payload
```

The emitted container currently uses TOML-compatible metadata. This excerpt
shows one heterogeneous binding and omits several table rows:

```toml
schema = "nuis-nsld-container-v1"
schema_version = 1
container_kind = "deterministic-hetero-container"
producer = "nsld"
producer_phase = "alpha-0.6.0"
ready = true
container_magic = "NUISNSLD"
container_version = 1
metadata_table_hash = "0x..."
section_count = 7
container_section_table_hash = "0x..."
container_layout_hash = "0x..."
container_hash = "0x..."
loader_readiness = "host-assisted"
loader_blockers = ["external-import:final-stage-driver:cc", "external-import:clang-target:arm64-apple-darwin", "external-import:c-world-policy:wrapped"]
loader_entry_kind = "lifecycle-bootstrap"
loader_entry_symbol = "nustar.bootstrap.v1"
loader_entry_section_id = "sec0005.nuis-native-entry-code"
loader_symbol_count = 2
loader_symbol_table_hash = "0x..."
relocation_count = 2
relocation_table_hash = "0x..."
compatibility_domain_count = 1
compatibility_domain_table_hash = "0x..."
external_import_count = 3
external_import_table_hash = "0x..."
payload_size_bytes = 2100
payload_hash = "0x..."
payload_path = "ARTIFACT_ROOT/nuis.nsld.container.payload"
blockers = []

[[loader_symbol]]
symbol_id = "sym0000.loader-entry"
symbol_kind = "lifecycle-bootstrap"
symbol_name = "nustar.bootstrap.v1"
lifecycle_hook = "on_lifecycle_bootstrap"
section_id = "sec0005.nuis-native-entry-code"
offset = 2056
size_bytes = 36
payload_hash = "0x..."

[[relocation]]
relocation_id = "rel0000.lifecycle-entry"
relocation_kind = "lifecycle-entry-binding"
source_section_id = "sec0005.nuis-native-entry-code"
source_offset = 2048
target_symbol_id = "sym0000.loader-entry"
addend = 0

[[relocation]]
relocation_id = "rel0001.hetero-node"
relocation_kind = "hetero-node-binding"
source_section_id = "sec0006.nsld-binding-slots"
source_offset = 2092
target_symbol_id = "sym0001.hetero-node.shader.official.shader"
addend = 0

[[compatibility_domain]]
domain_id = "compat0000.cffi-von-neumann"
domain_kind = "cffi-host-compat"
paradigm = "classic-von-neumann-host"
lifecycle_hook = "on_cffi_native_object"
abi_family = "mach-o"
wrapper_policy = "wrapped"
required = true

[[external_import]]
import_id = "imp0000.final-stage-driver"
import_kind = "final-stage-driver"
import_name = "cc"
provider = "host-toolchain"
required = true

[[external_import]]
import_id = "imp0001.clang-target"
import_kind = "clang-target"
import_name = "arm64-apple-darwin"
provider = "host-toolchain"
required = true

[[external_import]]
import_id = "imp0002.c-world-policy"
import_kind = "c-world-policy"
import_name = "wrapped"
provider = "c-world-wrapper"
required = true

[[section]]
order_index = 0
section_id = "sec0000.compiled-artifact"
section_kind = "compiled-artifact"
source_path = "ARTIFACT_ROOT/nuis.compiled.artifact"
source_hash = "0x..."
payload_hash = "0x..."
required = true
offset = 0
size_bytes = 1234
```

`nsld verify-container` re-computes the container shell and payload blob. It
fails if either file is missing, if the metadata content differs, or if
`metadata_table_hash`, `section_count`, `container_section_table_hash`,
`container_layout_hash`, `loader_entry_kind`, `loader_entry_symbol`,
`loader_entry_section_id`, `loader_readiness`, `loader_symbol_count`,
`loader_symbol_table_hash`, `relocation_count`, `relocation_table_hash`,
`compatibility_domain_count`, `compatibility_domain_table_hash`,
`external_import_count`, `external_import_table_hash`, `payload_size_bytes`,
`payload_hash`, or `container_hash` no longer match. It also parses and checks
every `[[section]]`, `[[loader_symbol]]`, `[[relocation]]`,
`[[compatibility_domain]]`, and `[[external_import]]` table entry by index.
Field-level table diagnostics are grouped into `container_section_issues`,
`loader_symbol_issues`, `relocation_issues`,
`compatibility_domain_issues`, and `external_import_issues`; malformed entries report
missing or invalid fields such as
`relocation[0].relocation_kind missing` or
`relocation[0].source_offset invalid`. Loader symbols also carry
`lifecycle_hook`, so bootstrap, heterogeneous dispatch, and CFFI native-object
lanes are visible to the scheduler-facing metadata. Section payload ranges are checked
separately in `section_range_issues` against each section's `payload_hash`, so a
corrupted payload segment can be reported without waiting for later relocation
or final native linking.
When a native object is packaged, the verification report also exposes a
native-object summary: whether the `native-object-output` section exists,
whether the `native-object-output` loader symbol exists, and whether the
`native-object-binding` relocation exists, with their ids for debugger/linker
consumers.
JSON reports keep the legacy flat fields for compatibility, but also expose
object-shaped compatibility-domain summaries for tooling:
`compatibility_domain_summary` on container, prepare, and closure reports,
`container_compatibility_domain_summary` on check reports, and
`expected_compatibility_domain_summary` /
`actual_compatibility_domain_summary` on verify-container reports.

The `[[compatibility_domain]]` table is the current Nsld metadata hook for
explicit CFFI / host-compat execution domains. The default entry is
`compat0000.cffi-von-neumann`, with `domain_kind = "cffi-host-compat"`,
`paradigm = "classic-von-neumann-host"`, and
`lifecycle_hook = "on_cffi_native_object"`. This table is intentionally
separate from `[[external_import]]`: external imports describe dependencies
outside the self-owned container, while compatibility domains describe the
execution paradigm admitted into the Nuis container and schedule.

The loader entry fields and `[[loader_symbol]]` table are the first
loader-facing bootstrap records in the Nsld container. They currently bind the
lifecycle bootstrap symbol from the link plan to the code range in
`nuis-native-entry-code` with `on_lifecycle_bootstrap`; heterogeneous nodes use
their declared lifecycle hook; native-object compatibility payloads use
`on_cffi_native_object`. The thin host runner currently verifies the first
loader-symbol row against the summary entry kind, symbol, and section before it
reports the handoff as ready. Future loader/runtime work can extend that into
richer symbol and relocation tables without changing the container's basic
entry contract.

`relocation_count` and `relocation_table_hash` describe the loader-facing
relocation table. The current metadata container emits a deterministic
`lifecycle-entry-binding` record whose source is the 8-byte slot immediately
before the entry code. Heterogeneous and native-object bindings use separate
8-byte slots in a trailing `nsld-binding-slots` section, initialized to zero in
`nuis.nsld.binding-slots.bin`. The final image writer stores the resolved
little-endian image offsets in these slots, never in the target sidecar,
backend blob or native object. Two dispatches can point at the same immutable
payload without sharing a writable slot. Section hashes describe the original
unpatched input; verify the pointers before normalizing just the slots for a
whole-container comparison. These are not final
native object relocations yet; they are Nsld-owned loader relocation seeds that
future Mach-O, ELF, PE, shader, and kernel relocation phases can extend without
inventing a new top-level container concept.

`[[external_import]]` records host or compatibility dependencies still outside
the self-owned Nsld container. Today that normally includes the host final-stage
driver, the selected clang target, and any non-`none` C-world wrapper policy.
These entries make the remaining non-native closure explicit to a future loader
or release gate.

`loader_readiness` summarizes that state for loader and release tooling:
`self-contained` means the container has no required external imports,
`host-assisted` means it is structurally loadable but still depends on host or
compatibility providers, and `blocked` means the container has unresolved
assembly blockers. `loader_blockers` records the exact reason strings used to
derive that readiness.

`nsld check` also exposes `container_payload_present` and
`container_payload_issues`, so missing or orphaned payload state is visible in
the top-level linker health report.

## Artifact Chain

`nsld artifact-chain` is a non-mutating diagnostic view of the registered Nsld
artifact sequence. It lists each stage in deterministic order with its
`stage_id`, file name, full path, `required` flag, and `present` state. The
summary exposes `stage_count`, `present_count`, `required_count`,
`missing_required_count`, `optional_present_count`,
`first_missing_required_stage`, `next_required_stage`, and
`suggested_command_id`, `suggested_command`, plus `suggested_command_resolved`,
`suggested_command_reason`, and the same ordering issues used by `nsld check`.
When all required stages are present, it also reports
`next_optional_stage`, `next_optional_command_id`, `next_optional_command`,
`next_optional_command_resolved`, and `next_optional_command_reason`, so the
final executable boundary can suggest the next explicit optional step without
making that step required.
The command id is stable for scripts and UI actions. The suggested command
template uses `<input>` as the same manifest-or-output-dir argument accepted by
the rest of the Nsld frontdoor; the resolved form replaces that placeholder
with the manifest path known to the current report.

This command is intentionally not a gate: it can describe half-built output
directories without exiting as a failure. Use `nsld check` when the artifact
chain should participate in the broader linker health result.

## Linker Check

`nsld check` is the first dedicated linker gate. It currently verifies:

* artifact lowering alignment is consistent
* clock protocol validation passed
* hetero calculate validation passed
* host FFI validation passed and `host_ffi.link_allowed` remains true
* host FFI ABI groups expose per-ABI entries and local validation summaries
* hetero calculate plan is static-link
* hetero calculate plan is lifecycle-driven
* lowering sidecar capabilities are readable and link-ready for domains that
  declare `artifact_ir_sidecar_path`
* an emitted `nuis.nsld.link-inputs.toml` is still valid when that file is
  present
* an emitted `nuis.nsld.link-units.toml` is still valid when that file is
  present
* an emitted `nuis.nsld.link-bundle.toml` is still valid when that file is
  present
* an emitted `nuis.nsld.assemble-plan.toml` is still valid when that file is
  present
* an emitted `nuis.nsld.section-manifest.toml` is still valid when that file is
  present
* an emitted `nuis.nsld.object-plan.toml` is still valid when that file is
  present
* an emitted `nuis.nsld.object-writer-input.toml` is still valid when that file
  is present
* emitted object byte/file/image dry-run reports are still valid when present
* an emitted `nuis.nsld.object.blocked.toml` still agrees with the object plan
  and image dry-run hash when present
* an emitted `nuis.nsld.mach-o` still matches the deterministic image dry-run
  bytes when present, using the same check exposed by `verify-object-output`;
  the check report includes expected/actual object-output size and hash fields
  when the object output exists
* object-image relocation lowering status is surfaced through
  `object_image_relocation_lowering_valid`,
  `object_image_relocation_lowering_rule_count`, and
  `object_image_relocation_lowering_issues`; check JSON also exposes
  `object_image_relocation_lowering_rules`,
  `object_image_relocation_record_count`, and
  `object_image_relocation_record_table_hash`, and
  `object_image_relocation_records` for rule- and record-level auditability
* an emitted `nuis.nsld.object-writer-dry-run.toml` is still valid when that
  file is present
* an emitted `nuis.nsld.container-plan.toml` is still valid when that file is
  present
* an emitted `nuis.nsld.container` is still valid when that file is present
* an emitted `nuis.nsld.container.payload` is paired with the container metadata
  when either side exists
* the container loader readiness can be surfaced from the top-level check when
  a container is present
* the container native-object summary can be surfaced from the top-level check,
  including native object section, loader symbol, and relocation ids
* the container compatibility-domain summary can be surfaced from the top-level
  check, including the CFFI/host-compat domain id, paradigm, lifecycle hook,
  ABI family, wrapper policy, table hash, and required flag
* the emitted Nsld artifact chain is a contiguous prepared prefix, so a later
  artifact such as `nuis.nsld.container` cannot appear without its prerequisite
  metadata artifacts

The command exits with failure when any linker gate fails. JSON output is
intended for CI and future toolchain orchestration.

Host FFI is treated as static linker input, not as a dynamic fast path. The
current link plan carries parsed host FFI entries, ABI groups, validation
issues/notes, and the derived `link_allowed` decision. Duplicate whitelist
entries or policy/count drift are blocking issues. Multiple signatures for the
same ABI symbol are reported as notes so the linker can surface overload-like
shape without rejecting an otherwise valid registered footprint.

`nsld check` does not require `nuis.nsld.link-inputs.toml`,
`nuis.nsld.link-units.toml`, `nuis.nsld.link-bundle.toml`, or
`nuis.nsld.assemble-plan.toml`, `nuis.nsld.section-manifest.toml`,
`nuis.nsld.object-plan.toml`, `nuis.nsld.container-plan.toml`, or
`nuis.nsld.container` to exist. If any file
is absent, the corresponding gate is reported as absent and the check still
uses the core linker gates. If a file is present, it is verified with the same
rules as `nsld verify-inputs`, `nsld verify-units`, `nsld verify-bundle`,
`nsld verify-assemble-plan`, `nsld verify-section-manifest`,
`nsld verify-container-plan`, or `nsld verify-container`; any mismatch fails
the check.

The check report exposes `artifact_chain_valid` and `artifact_chain_issues`
for this prepare-order state.

When `nuis.nsld.container` exists, the check report also exposes
`container_loader_readiness`, `container_loader_blockers`,
`container_metadata_table_hash`, `container_external_import_count`, and the
`container_compatibility_domain_*` summary fields. Those fields let CI and
future tooling distinguish "this route still has external host dependencies"
from "this Nuis container explicitly admits the CFFI / classic-von-Neumann
compatibility execution domain."
`host-assisted` is reported as an explicit remaining dependency state, not as a
check failure; `blocked` fails the check because it means the container still
has unresolved assembly blockers.

The check report also exposes linker diagnostics for:

* `domains`: package, domain family, lowering target, backend, and alignment
  issues
* `sidecar_capabilities`: owning Nustar, frontend IR, native IR, dispatch
  lowering, validation contracts, and per-sidecar issues
* `clock_edges`: clock bridge edges and happens-before edges
* `data_segments`: deterministic segment order, owner package, access phase,
  and payload source

## Linker Closure

`nsld closure` is a route-feasibility report. It separates:

* `internal_contracts`: contracts Nsld can already consume as linker truth
* `linker_contract_hash`: deterministic hash of the closure-level linker truth
* `link_inputs`: validated lowering sidecars that can be consumed as linker
  inputs
* `external_dependencies`: host or wrapper dependencies still outside Nsld
* `unresolved`: missing pieces before a fully self-owned linker closure

This command is intentionally conservative. A report with `closed = false`
does not mean the build is unusable; it means the current route still depends
on non-Nsld stages such as the host launcher wrapper or final native link.
`linker_contract_hash` is not a native object hash and not the container hash;
it fingerprints the current linker contract surface: internal contracts, link
input table hash, container metadata/layout/hash state, payload hash, loader
readiness, relocation record table hash, external dependencies, unresolved
entries, and final-stage mode.
`nsld emit-closure` materializes that surface to `nuis.nsld.closure.toml`;
`nsld verify-closure` compares the snapshot against the current closure report
and reports focused drift such as `linker_contract_hash mismatch`,
`container_hash mismatch`, `payload_size_bytes mismatch`, or
`payload_hash mismatch`.
`nsld check` performs the same closure snapshot verification when the snapshot
is present and exposes `closure_snapshot_present`, `closure_snapshot_valid`,
`closure_snapshot_issues`, `closure_snapshot_linker_contract_hash`,
`closure_snapshot_container_hash`, `closure_snapshot_payload_size_bytes`, and
`closure_snapshot_payload_hash`.

If `nuis.nsld.link-inputs.toml` exists, closure also verifies it. A valid table
adds `verified-link-input-table` to `internal_contracts`; an invalid table adds
`link-input-table:*` entries to `unresolved`. If the table is absent, closure
reports the table state as absent without treating that absence as unresolved.

Closure also checks the prepared Nsld artifact prefix, including the object
plan, writer input snapshot, object byte/file/image dry-run reports, blocked
object emit report, optional emitted object output, writer dry-run report, and
container artifacts. Missing required artifacts are tolerated when the prefix is
contiguous, because `closure` is a route-feasibility view rather than
`prepare`; optional object output may be absent for targets that cannot yet
emit native bytes. If a later required artifact appears without its
prerequisite, `prepared_artifact_chain:*` is added to `unresolved`. If an
existing object-writer artifact no longer verifies against the current plan, or
the object output exists but no longer matches the image dry-run bytes, the
matching `object-*:*` unresolved entry is reported; verified artifacts are
surfaced as `verified-*` internal contracts.
The closure snapshot, final-stage plan, and final-executable blocked report are
not part of this self-checking prepared-prefix view; they are chain-tail
snapshots or diagnostics validated by their own `verify-*` commands and by
`check` when present. This keeps `linker_contract_hash` from recursively
depending on reports derived from the closure itself.
The closure report and snapshot also expose `container_layout_hash`,
`container_hash`, `payload_size_bytes`, and `payload_hash` as linker assembly
anchors. These are not backend-specific object records; they are stable Nsld
container/payload summaries that later nsld, nsdb, cache, and linker steps can
compare before deciding whether to reuse or inspect heavier artifacts.
When an object-image dry-run exists, closure also surfaces the relocation
lowering registry through `object_image_relocation_lowering_valid`,
`object_image_relocation_lowering_rule_count`,
`object_image_relocation_lowering_rules`, and
`object_image_relocation_lowering_issues`, plus
`object_image_relocation_record_count` and
`object_image_relocation_record_table_hash` and
`object_image_relocation_records`, so the linker feasibility view can audit
seed-kind-to-target relocation policy and actual backend relocation records
without re-opening the dry-run TOML.
When that dry-run verifies and the record table hash is present, closure also
adds `verified-object-image-relocation-record-table` to `internal_contracts`.

When every declared lowering IR sidecar has a valid capability block, closure
adds `lowering-sidecar-capabilities` to `internal_contracts`. Domains without
IR sidecars, such as data/fabric domains, are not treated as sidecar capability
failures.

Closure also builds a `link-input-sidecar-table` from valid sidecar
capabilities. Each entry records a stable input id, input kind, domain family,
package id, sidecar path, native IR, dispatch lowering, validation contract
count, byte length, and a deterministic FNV-1a content hash. Link inputs are
ordered by domain family, package id, and sidecar path before `liNNNN` ids are
assigned.

Closure also reports `link_input_count`, `link_input_total_bytes`, and
`link_input_table_hash`. The table hash is derived from the ordered linker
input identities and their content hashes, so a future linker/cache/debugger
can cheaply detect whether the complete heterogeneous input set is unchanged.

Closure also reports the expected container `container_metadata_table_hash`
and `container_loader_readiness`. It also reports the expected compatibility
domain summary: count, table hash, domain id, domain kind, paradigm, lifecycle
hook, ABI family, wrapper policy, and required flag. These are derived from the
current link plan and do not require `nuis.nsld.container` to have been emitted
yet; they give route-planning tools the same container fingerprint and
CFFI/host-compat domain identity used by `container`, `emit-container`,
`prepare`, and `check`.

## Final-Stage Plan

`nsld final-stage-plan` is the deterministic boundary immediately before a
runnable host or Nuis-native executable exists. It does not invoke clang, lld,
or a future self-owned Nsld linker. Instead, it records the final-stage
contract that such a linker must consume:

* final-stage kind, driver, link mode, and output path
* required inputs: Nsld container, container payload, closure snapshot, and
  optional/required native object output
* container hash, payload hash, and linker contract hash
* compatibility mode, currently `host-assisted-wrapper` when the host toolchain
  remains part of finalization
* blockers such as `self-owned-final-native-linker` or missing final-stage
  inputs

`nsld emit-final-stage-plan` materializes this to
`nuis.nsld.final-stage-plan.toml`; `nsld verify-final-stage-plan` re-computes
the current plan and reports focused drift such as `plan_hash mismatch` or
`input_count mismatch`. It also checks the `[[final_stage_input]]` entry count
and input id list so final-stage inputs cannot be removed or retargeted without
an explicit verification failure. The final-stage `blockers` and `notes`
arrays are compared as arrays as well, so gate reasons and compatibility notes
cannot drift silently. This gives Nsld, cache tooling, and future nsdb a stable
surface for the executable boundary before real linker execution is owned.
Internally, the alpha implementation now mirrors that protocol boundary:
`final_stage.rs` is only the final-stage-plan frontdoor, while readiness,
writer input, host finalizer gates, layout, dry-run image assembly, and blocked
emission live in separate `final_executable_*` stage modules. That split is not
just cleanup; it keeps future Mach-O, ELF, PE/COFF, and Nuis-native writers from
turning the final-stage plan into a backend-specific dispatcher.
`nsld final-executable-readiness` is a non-mutating query for the next boundary:
it reports the would-be output path, blocked-report path, final-stage plan hash,
driver, link mode, writer kind/status, writer blockers, blocker list, and notes
without writing any artifact.
`nsld final-executable-writer-plan` expands that readiness boundary into the
non-mutating writer contract: final-stage inputs, writer steps, writer
kind/status, writer blockers, and notes. It is intentionally a plan rather than
an emitter so alpha-0.8.x can make the final executable writer explicit before
committing Mach-O, ELF, or PE-specific object assembly behavior.
`nsld emit-final-executable-writer-input` materializes that writer contract as
`nuis.nsld.final-executable-writer-input.toml`; `nsld
verify-final-executable-writer-input` re-renders it and checks the writer input
hash, final-stage plan hash, writer identity, writer status, and planned command
argument count and values, plus the `writer_blockers` array. The current host-assisted command input records the
selected driver, target triple, native object, and output path, but still does
not invoke the host linker.

`nuis-nsld-executable-finalizer-registry-v1` now owns the boundary after that
format-independent writer input. It canonicalizes architecture, OS, object
format, and packaging route, rejects absent or ambiguous providers, and hashes
the static provider set. `native-cpu-llvm` on Mach-O arm64 selects
`nsld.finalizer.mach-o.arm64.artifact-image-v1`; a host-command provider remains
the compatibility fallback. `native-cpu-llvm` on Linux AMD64 now selects
`nsld.finalizer.elf.amd64.artifact-image-v1`; Mach-O wildcard, other ELF routes,
and PE/COFF remain explicit `registered-not-implemented` targets. The selected contract,
registry hash, target key, provider id/status, and execution kind are projected
through dry-run JSON and persisted in the verified invoke-plan artifact.

The ELF provider uses the same internal invocation shape without teaching the
frontdoor about ELF. It verifies exact plan/artifact target and ABI identity,
two LinkPlan-hash-bound ELF64 `ET_REL` host objects, their section/name/symbol
tables, registered `SHT_RELA` records and cross-object symbol closure, and an
`ET_EXEC` or PIE compatibility image with bounded program headers and an entry
inside a file-backed executable `PT_LOAD`. It then uses the shared atomic
executable writer and never invokes Clang or LLD. Provider-owned ELF placement,
relocation application, and shell serialization remain deliberately open.

The internal provider parses the compiled artifact and its `NHOB` object
bundle. It requires one LLVM program object and one runtime shim object,
validates their LinkPlan identity, content hashes, arm64 `MH_OBJECT` headers,
and load-command spans. `nuis-nsld-macho-host-object-linkage-v1` preserves the
checked sections, symbols, and relocation records. The nested
`nuis-nsld-macho-placement-binding-v3` then orders the program before the
runtime shim, merges compatible segment/section pairs, applies checked
alignment, assigns deterministic contribution offsets, and binds every
section-backed cross-object definition. Duplicate definitions, incompatible
  section flags, and missing placements fail closed. Tentative common
  definitions coalesce by symbol name under maximum size/alignment, strong
  section definitions override them, and all remaining commons receive audited
  offsets in the reserved VM-only `__DATA,__nuis_common` section. Reserved-
  section claims fail closed. `N_ABS` definitions retain an explicit absolute
  value instead of masquerading as an image offset. `N_INDR` definitions follow
  a deterministic alias graph to a section, common, or absolute terminal;
  missing targets and cycles fail before mutation. Unresolved C/system symbols
  remain explicitly marked `external-compatibility`.
  The canonical plan hash and full merged-section, placement, common-allocation,
  and binding records are identical across JSON, text, and persisted invoke-plan
  surfaces. The provider next derives
`nuis-nsld-macho-arm64-relocation-application-v1`, which maps every checked
relocation to a placed source offset and local, internal, absolute, or
compatibility target. Its static registry covers ARM64 `UNSIGNED`, `SUBTRACTOR`, `BRANCH26`,
`PAGE21`, `PAGEOFF12`, `GOT_LOAD_PAGE21`, `GOT_LOAD_PAGEOFF12`, and `ADDEND`.
It validates width, PC-relative, external, and pair shapes; preserves explicit
addends and reciprocal pair ids; distinguishes direct encoding from linker
platform structures; and fails closed on unregistered kinds. The plan hash is
bound to the placement hash and the same complete records appear in JSON, text,
and the persisted invoke plan.

The provider then derives
`nuis-nsld-macho-arm64-materialization-preview-v1`. It copies checked non-zero
section payloads into the placement plan's deterministic merged buffers and
leaves zero-fill contributions and alignment gaps zero-initialized. The report
binds per-section hashes and the complete source-image hash to both placement
and relocation plan hashes. Every `planned-direct` record produces a
non-mutating patch preview containing source bytes, encoded bytes, target and
effective-addend facts, source/encoded byte hashes, and a canonical audit hash.
The ARM64 encoder fails closed on invalid instruction classes, unaligned or
out-of-range `BRANCH26`, invalid `ADRP` page deltas, unsupported or mis-scaled
`PAGEOFF12`, overflowing absolute writes, malformed `ADDEND`/`SUBTRACTOR`
pairs, overlapping direct patches, and any attempt to drift or mutate the
source image. GOT and unresolved external records remain counted as deferred
platform structures. JSON, text, and persisted writer input expose the same
materialization facts.

The next provider-owned boundary is
`nuis-nsld-macho-arm64-patch-application-v1`. It reconstructs the merged source
image instead of trusting mutable state from the encoder, verifies the preview
contract and every placement, relocation, image, source-byte, encoded-byte, and
patch-audit hash, then commits each direct patch to a private working image once.
Duplicate ids, overlapping spans, source drift, non-canonical byte encodings,
and post-write hash drift fail closed. The report binds the original and applied
image hashes, each preview/write audit pair, and ordered counts into one
application-ledger hash. JSON, text, and persisted writer input expose this same
report. A working image with deferred platform structures is not promoted to an
executable shell.

`nuis-nsld-macho-arm64-platform-structure-plan-v1` then consumes the relocation
plan and applied-image ledger through a provider-owned, symbol-agnostic rule
registry. Explicit GOT-load page/pageoff records share one GOT target; an
external branch receives one branch-stub target backed by one GOT entry.
Structured target identity, rather than canonical-string encoding length,
defines semantic sort order and cross-relocation deduplication. The current
allocation policy reserves 12-byte, 4-aligned stub slots followed by 8-byte,
8-aligned GOT slots in a checked working-image extension. Every deferred
relocation receives one binding to a concrete target offset, and target/binding
audits plus the full rule registry, layout, applied-image hash, and application
ledger enter the plan hash. Unknown deferred forms, ambiguous rules, malformed
internal/external identities, count/hash drift, and arithmetic overflow fail
closed. The real compatibility fixture deterministically assigns `_puts` to
stub offset 16 and GOT offset 32. The JSON, text, and persisted writer-input
surfaces expose the same allocation facts.

`nuis-nsld-macho-arm64-platform-patch-application-v1` consumes only that plan
and the hash-bound direct-patched image. It extends the private working image to
the planned span, emits checked 12-byte `ADRP x16`/`LDR x16`/`BR x16` stubs and
8-byte GOT entries, then rewrites each registered deferred `BRANCH26`,
`GOT_LOAD_PAGE21`, or `GOT_LOAD_PAGEOFF12` source exactly once. Internal GOT
values remain explicitly image-relative at this boundary. External GOT values
remain zero placeholders and receive deterministic symbol-bound
`unresolved-external` bind records rather than fabricated addresses. Inherited
direct patches reserve their spans in the same occupancy map, so overlap,
duplicate relocation ids, source drift, malformed instructions, plan drift,
and incomplete structure/patch coverage fail closed. Per-structure writes,
per-relocation patches, bind records, the final platform-image hash, and one
ordered application-ledger hash appear identically in JSON, text, and persisted
writer input. The real fixture extends 16 bytes to 40, writes `_puts`'s stub at
16 and GOT placeholder at 32, and redirects the external branch to the stub.
This remains a provider working image, not the executable shell itself.

`nuis-nsld-macho-arm64-shell-layout-plan-v1` consumes that exact image hash,
platform application ledger, placement hash, and structure-plan hash. It maps
working-image offsets into deterministic final file and VM addresses using a
16 KiB ARM64 page policy, preserving merged section identity while introducing
only provider-owned `__TEXT,__stubs` and `__DATA_CONST,__got` sections. The
result includes checked `__PAGEZERO`, content, and `__LINKEDIT` segments; a
static role-aware entry registry; section-backed defined and unresolved symbol
records; indirect-symbol slots; internal rebase and external bind requirements;
symbol, string, and dyld-stream offsets; and ordered segment, dyld-info,
symtab, dysymtab, dylinker, registered libSystem, main, build-version, and
UUID plus pending code-signature load commands. The C compatibility library is
selected through one static provider rule rather than branches for particular
symbols and remains a required executable-shell platform baseline even for an
internally closed image. The UUID is deterministically derived from the shell-
plan identity. All records carry canonical audit hashes, and the complete plan
is projected identically through JSON, text, and persisted writer input.

`nuis-nsld-macho-arm64-shell-image-serialization-v2` consumes the shell plan and
the exact platform application ledger into a private byte image. It emits the
`mach_header_64`, every planned load command, file-backed section content, dyld
rebase/bind streams, `nlist_64` records, indirect symbols, and the UTF-8 string
table. It also re-encodes each direct/platform relocation, provider stub, and
internal GOT pointer from audited source bytes against final VM addresses.
Per-write prewrite/source/output hashes and one complete serialization ledger
make this transition independently inspectable. External bind and internal
rebase fixtures both pass, and JSON, text, and persisted writer input expose the
same contract.

The serializer now completes a standard ad-hoc signature envelope before
stopping at publication. `nuis-nsld-macho-arm64-ad-hoc-signature-v1` writes a
big-endian SuperBlob and CodeDirectory, SHA-256 hashes every 4 KiB signed code
slot, extends `__LINKEDIT`, and sets the final non-zero `LC_CODE_SIGNATURE`
size. A separate parser emits
`nuis-nsld-macho-arm64-signed-image-validation-v1` only after re-reading every
load-command boundary, signature field, reserved span, padding byte, and code
slot, including the deterministic `LC_UUID`. The base publication report
remains `private-not-published` with
`independent-os-load-validation-pending`, so the signed image is still not
installed as the runnable artifact. A separate
`nuis-nsld-macho-arm64-os-loader-probe-v1` command is plan-only by default. Its
explicit apply path admits only a signed zero-unresolved/zero-bind image,
materializes owner-only temporary bytes, verifies their identity, runs through
the host kernel with a five-second timeout and bounded captures, and records
cleanup without retaining the temporary path. The fully internal ARM64 fixture
is accepted by the real macOS kernel and dyld and exits zero; external-
compatibility inputs remain blocked before materialization.
Successful apply also persists
`nuis-nsld-macho-arm64-publication-admission-v1` as canonical strict flat TOML
at one fixed relative filename. Its SHA-256 digest binds the selected registry
provider/target, current private image, signature ledger and cdhash, complete
probe result, cleanup, and zero-bind closure. The separate
`verify-final-executable-private-image-admission` command rebuilds the product
and independently replays those identities. Receipt tamper and a regenerated
compiled artifact with changed runtime bytes both fail closed.
`final-executable-private-image-publication` is provider-neutral and dispatches
through the selected finalizer's registry capability. It is plan-only by
default. Explicit apply replays admission against the held image, writes an
owner-executable create-new temporary file, verifies exact bytes, atomically
renames and syncs it, and then checks final SHA-256 identity and permissions.
Invalid admission leaves the compatibility executable unchanged; the positive
fixture replaces it only under explicit apply and the installed private image
runs directly through macOS with exit code 0.

The same capability is now consumable from the ordinary final-output boundary
through `nuis-nsld-final-output-selection-registry-v1`. Its default policy only
records the compatibility identity. Explicit private-image planning is also
non-mutating; explicit apply records provider, target, capability, receipt,
verification, publication, candidate, and installed-image identities under
`nuis-nsld-final-output-selection-evidence-v1`. The policy layer contains no
Mach-O branch and can host equivalent future ELF or PE/COFF selections.

After those checks the provider validates a thin or universal arm64
`MH_EXECUTE` compatibility image and installs it atomically with executable
permissions. It requires neither host policy variables nor a child process,
removing the former second clang invocation from the Nsld path.
Host-command execution remains provider-owned and uses the exact driver path
resolved by the verified dry-run boundary instead of performing a second
`PATH` lookup.

This still does not claim complete pure Nsld platform linking: Nuisc hands Nsld
real relocatable objects, but it also embeds a host-toolchain-linked
compatibility image. On Mach-O, Nsld owns the deterministic merged source image,
checked direct-write encoding previews, write-once direct and platform working
images, deterministic GOT/stub allocation and bytes, explicit unresolved bind
records, an audited final-address shell layout, and deterministic private
header/command/content/linkedit bytes with all address-dependent writes
re-encoded for final VM addresses, including common, absolute, and indirect
definitions. The ordinary internally closed path has durable replay admission
and registered opt-in publication. On ELF AMD64, Nsld now validates and
publishes the compatibility image internally, parses both object linkage graphs,
and resolves their internal symbol boundary, but does not yet place or patch its
own image. Other ELF architectures and PE/COFF remain later provider-owned
closures.

`nsld final-executable-host-dry-run` consumes the verified writer input,
reports `environment_ready`, provider identity, and exact command arguments.
For a host-command provider it resolves the selected driver through an
explicit path or `PATH` and records `driver_available` plus
`driver_resolved_path`. The internal artifact-image provider instead reports
`invocation_policy = "registered-internal"`, requires no driver lookup or
environment gate, and still keeps the dry-run non-mutating.

For the compatibility host provider,
`NUIS_NSLD_HOST_FINALIZER_POLICY=allow-host-invoke` (or `allow`) selects the
audited allow state; an empty, missing, or `dry-run-only` value stays blocked,
and any other value is reported as
`host-finalizer-policy-env:invalid:NUIS_NSLD_HOST_FINALIZER_POLICY`. This switch
does not mutate artifacts or spawn the host driver.

`nsld final-executable-host-invoke-plan` sits between dry-run and the mutating
provider callback. A host-command provider reports
`invocation_kind = "host-finalizer-command"` and also requires an allow-like
`NUIS_NSLD_ALLOW_HOST_FINALIZER` value (`1`, `true`, `yes`, or `allow`). The
internal provider reports `invocation_kind = "registered-internal-finalizer"`,
`requires_explicit_allow = false`, and may report `would_invoke = true` once
its verified inputs are ready. The standalone plan command remains
non-mutating in both cases and leaves execution to the explicit final
executable emit boundary. It records
`host-invoke-plan-is-non-mutating` and
`host-finalizer-process-is-not-spawned`; for host providers it adds
`host-finalizer-explicit-allow:missing` to blockers when that marker is absent,
and never spawns the host driver.
`nsld emit-final-executable-host-invoke-plan` writes the same gate as
`nuis.nsld.final-executable-host-invoke-plan.toml`, and
`nsld verify-final-executable-host-invoke-plan` re-renders it to catch content
drift plus focused gate drift in `invocation_policy`,
`requires_explicit_allow`, `explicit_allow_present`, `would_invoke`,
`command_arg_count`, `command_args`, `blocker_count`, and `blockers`. This artifact is
optional in the chain for now, like the
writer input and blocked executable report, but it gives CI and future nsdb a
stable file-backed record of why the host finalizer was not allowed to run.
`nsld final-executable-layout` describes the Nsld-owned executable assembly
boundary without writing a native executable. It records the platform envelope
as a compatibility shell, the internal `nuis-hetero-unified-binary` format,
the `on_process_start` lifecycle entry hook, deterministic scheduler and
data-segment ordering contracts, the native-object compatibility domain, and
the payload list that will eventually be assembled into the unified binary.
The layout keeps a simple payload-name array for scripting and also emits
structured `[[payload]]` entries with stable payload id, kind, lifecycle hook,
path, content hash, required flag, and present flag for future linker and nsdb
consumers. It also derives a deterministic internal byte map with
`byte_alignment`, `byte_span`, `byte_map_hash`, and `[[byte_map_entry]]`
records containing payload offset, size, alignment, and content hash.
The layout now also carries the first Nsld-owned relocation application
contract: `relocation_application_strategy`,
`relocation_application_table_source`, `relocation_application_count`, and
`relocation_application_table_hash`. These fields deliberately describe the
`.nsb` loader/application table that Nsld will own; they are not a promise to
reuse lld's platform-specific relocation executor. The same plan also emits
`[[relocation_application]]` records with relocation id/kind, source payload,
source section/offset, final image offset, target symbol, addend, and
application status. These records are still a verified apply plan rather than
byte patch execution, but they are now the direct input shape for the future
Nsld `.nsb` relocation applier.
`nsld emit-final-executable-layout` writes this protocol snapshot as
`nuis.nsld.final-executable-layout.toml`; `nsld verify-final-executable-layout`
re-renders it and checks focused drift in `layout_hash`, `payload_count`,
the payload-name array, `[[payload]]` entry count, `[[byte_map_entry]]` entry
count, `byte_span`, `byte_map_hash`, `lifecycle_entry_hook`,
`relocation_application_*`, and `platform_envelope_family`. This keeps Nsld's
internal executable protocol decoupled from Mach-O, ELF, PE/COFF, or any
future Nuis-native shell writer.
`nsld final-executable-image-dry-run` consumes that layout protocol and builds
the current Nsld-owned internal image bytes without pretending to be a platform
executable. Required payloads must be present; optional payloads may stay absent.
The emitted `.bin` starts with a fixed 64-byte `NUIFIMG` dry-run header carrying
version, header size, payload count, byte alignment, payload span, payload
offset, `layout_hash`, `byte_map_hash` and an image checksum. Payload bytes then begin at
`payload_byte_offset` and keep the offsets described by the layout byte map.

After relocation, Nsld writes the first eight bytes of SHA-256 over
`image[0..56] || image[64..]` into the previously reserved header bytes
`56..64`. This detects accidental corruption; it is not a signature or a
provider admission policy. Zero denotes a legacy image without a checksum.
The strict [byte-only reader](../../crates/nuis-artifact/src/nsb.rs) rejects
unsealed images. Existing manifest-based consumers retain their own checks.

`nuis_artifact::nsb::decode_image` reads the embedded capsule through its end
marker, applies the header alignment and validates the contiguous section
directory and patched symbol addresses. It borrows the compiled artifact and
ready backend bytes directly from that payload. Each backend row carries its
`data_section_id` when the linker resolved a heterogeneous segment. The reader
requires an unambiguous backend identity and a bound segment; it never follows
`payload_path` or `source_path`. This API returns data, not execution authority.
New capsules include `clock_protocol_inline`. The reader checks its canonical
hash and count against the verified `runtime.clock-root` metadata binding.
Older capsules may decode without a clock; clocked execution must require one.
The registered-device plan takes explicit device manifests and verified host
YIR, assigns one timestamp per device and adds `yir.data-pipe` happens-before
edges from producer data commit to consumer submission. Cyclic domain graphs
require finer-grained scheduling and are rejected rather than linearized.
Run `bash scripts/check-mock-device.sh` for the scalar controls and
[single-image two-device replay](nustar-capability-split-boundary.md#two-independent-instruction-sets-in-one-nsb)
without build inputs, and `cargo test -p nuis-artifact --lib nsb::` for malformed inputs.

The report records `image_format`, `image_magic`, `image_header_size`,
`payload_byte_offset`, `payload_byte_span`, `layout_hash`, `byte_map_hash`,
`payload_count`, `byte_span`, `relocation_application_strategy`,
`relocation_application_count`, `relocation_application_table_hash`,
`relocation_application_audit_status`,
`relocation_application_audit_count`,
`relocation_application_audit_table_hash`,
`relocation_application_audit_blockers`, `image_size_bytes`, and `image_hash`.
The audit simulates the planned `.nsb` relocation application table without
patching bytes yet: it checks that every planned record maps into the image
payload region and leaves any out-of-bounds or non-planned status as an image
blocker.
The dry-run also emits a patch-preview layer:
`relocation_patch_preview_status`, `relocation_patch_preview_count`,
`relocation_patch_preview_table_hash`, and `[[relocation_patch_preview]]`
records. These preview records intentionally use
`u64-le-resolved-image-offset` patch values when the target loader symbol can
be resolved inside the Nsld-owned payload map, with `resolved_patch_value`,
`target_symbol_image_offset`, and `resolver_status` recorded per entry. This is
the first resolver layer for the Nuis internal binary protocol; platform
Mach-O/ELF/PE object resolution remains a separate compatibility concern.
Resolved patch previews are applied to the emitted dry-run image bytes before
`image_hash` is computed. The report records
`relocation_patch_application_status`,
`relocation_patch_application_count`,
`relocation_patch_application_table_hash`, and
`relocation_patch_application_blockers` so the resolver and byte patch stages
remain separately auditable.
Verification then re-reads the emitted image bytes and performs a
`relocation_patch_byte_audit_*` pass against the actual
`[[relocation_patch_preview]]` records. This catches drift where the TOML report
still claims the patch was applied but the binary bytes at `patch_offset` no
longer match `resolved_patch_value`.
Verification also re-parses the emitted `[[relocation_patch_preview]]` records,
checks the preview entry count, and recomputes the record table hash so a
drifted patch entry cannot hide behind an unchanged top-level preview hash.
`nsld emit-final-executable-image-dry-run` writes both
`nuis.nsld.final-executable-image-dry-run.toml` and
`nuis.nsld.final-executable-image-dry-run.bin`; `verify-final-executable-image-dry-run`
re-renders the report, parses the `.bin` header, and hashes the full image to
catch byte drift. Focused verification fields include header magic, version,
header size, payload offset, payload span, header `layout_hash`, and header
`byte_map_hash`. It also verifies the payload region behind the header against
the layout byte map, reporting payload-region count/hash drift and focused
payload entry hash drift when a payload byte range no longer matches its source
payload hash. The TOML report-side `blockers` array is also compared against
the expected dry-run blockers so report drift cannot hide why an image was not
ready. This is the first file-backed final-image assembly checkpoint:
still not a runnable Mach-O/ELF/PE binary, but no longer only a layout plan.
`nsld emit-final-executable` materializes the same readiness shape. For
host-assisted routes it still does not fabricate a runnable executable and does
not call the host toolchain; instead it writes
`nuis.nsld.final-executable.blocked.toml` with `emitted = false`. For
self-contained routes, once writer input, layout, and image dry-run snapshots
all verify, it copies the Nsld-owned final executable image bytes to the
final-stage output path and records `emitted = true`. This first mutating
writer path produces a Nuis-owned unified binary image, not a Mach-O/ELF/PE
host executable. The emit path now also consumes
`verify-final-executable-writer-input`: if the writer input is missing or has
drifted, the blocked report records `writer_input_valid = false`,
`writer_input_issues`, and a `final-executable-writer-input:invalid` blocker.
It also consumes `final-executable-host-dry-run`, recording
`host_dry_run_environment_ready`, `host_dry_run_driver_available`,
`host_dry_run_driver_resolved_path`, `host_dry_run_can_invoke`, and
`host_dry_run_blockers` in the same blocked report. The exact dry-run command
shape is also copied as `host_dry_run_command_arg_count` and
`host_dry_run_command_args`. The dry-run invocation policy is also copied into
the blocked report as
`host_dry_run_invocation_policy` and
`host_dry_run_invocation_policy_reason`, preserving the alpha execution gate at
the executable boundary. The blocked report also derives
`host_finalizer_gate_status` and `host_finalizer_gate_action` so scripts can
branch on the closed gate directly. Current statuses include `not-required`,
`open`, `environment-blocked`, `invoke-plan-invalid`, `policy-blocked`,
`explicit-allow-missing`, and `blocked`; current actions include `none`,
`emit-final-executable`, `fix-host-finalizer-environment`,
`emit-final-executable-host-invoke-plan`,
`set-env:NUIS_NSLD_HOST_FINALIZER_POLICY=allow-host-invoke`,
`set-env:NUIS_NSLD_ALLOW_HOST_FINALIZER=1`, and
`inspect-host-finalizer-blockers`.
The blocked report now also consumes
`verify-final-executable-host-invoke-plan`: missing or drifted invoke-plan
snapshots add `host-finalizer-invoke-plan:invalid`, and the current missing
explicit allow gate adds `host-finalizer-invoke-plan:not-allowed`. The report
records `host_invoke_plan_valid`, `host_invoke_plan_hash`,
`host_invoke_plan_invocation_policy`,
`host_invoke_plan_requires_explicit_allow`,
`host_invoke_plan_explicit_allow_present`, `host_invoke_plan_would_invoke`,
`host_invoke_plan_blocker_count`, and `host_invoke_plan_issues` so the final
blocked executable boundary proves it did not bypass the invocation gate and
does not require consumers to reopen the invoke-plan artifact just to understand
which gate remained closed.
The blocked report also consumes `verify-final-executable-layout`: missing or
drifted layout snapshots add `final-executable-layout-plan:invalid`, and the
report records `layout_plan_valid`, `layout_plan_hash`, and
`layout_plan_issues` so final executable emission is tied to the Nsld-owned
layout protocol rather than only to host linker arguments.
It also consumes `verify-final-executable-image-dry-run`: missing or drifted
internal image snapshots add `final-executable-image-dry-run:invalid`, and the
report records `image_dry_run_valid`, `image_dry_run_hash`,
`image_dry_run_size_bytes`, `image_dry_run_resolver_status`,
`image_dry_run_patch_application_status`,
`image_dry_run_patch_byte_audit_status`,
`image_dry_run_patch_byte_audit_hash`, and `image_dry_run_issues`. This makes the final
blocked boundary depend on the actual Nsld-owned image checkpoint, not only on
the abstract byte-map layout.
`nsld verify-final-executable-emit` re-computes that blocked report and catches
drift in fields such as `final_stage_plan_hash`, `emitted`, and
`blocker_count` plus the final `blockers` array; it also reports focused drift for writer input fields such as
`writer_input_valid`, `writer_input_hash`, and `writer_input_issues`, host
dry-run readiness fields such as `host_dry_run_environment_ready` and
`host_dry_run_driver_available`, plus invocation fields such as
`host_dry_run_can_invoke`, `host_dry_run_driver_resolved_path`,
`host_dry_run_invocation_policy`, `host_dry_run_invocation_policy_reason`, and
`host_dry_run_command_args`, plus `host_dry_run_blockers`, host invoke-plan
fields such as `host_invoke_plan_valid`, `host_invoke_plan_hash`,
`host_invoke_plan_invocation_policy`,
`host_invoke_plan_requires_explicit_allow`,
`host_invoke_plan_explicit_allow_present`,
`host_invoke_plan_would_invoke`, `host_invoke_plan_blocker_count`, and
`host_invoke_plan_issues`, and layout fields such
as `layout_plan_valid`, `layout_plan_hash`, and `layout_plan_issues`, plus
image dry-run fields such as `image_dry_run_valid`, `image_dry_run_hash`,
`image_dry_run_size_bytes`, `image_dry_run_resolver_status`,
`image_dry_run_patch_application_status`,
`image_dry_run_patch_byte_audit_status`,
`image_dry_run_patch_byte_audit_hash`, and `image_dry_run_issues`. The
blocked report also includes
`host_dry_run_blocker_count` so scripts can check the host-finalizer blocker
summary without parsing the blocker array. The readiness report currently exposes
`writer_kind = "host-assisted-final-executable"`,
`writer_status = "blocked"`, and
`final-executable-writer:host-assisted:not-implemented` as the writer-level
blocker for the default host-toolchain route. This keeps final executable
readiness scriptable without binding Nsld to one platform object format.
Self-contained routes report `writer_status = "ready"` when the final-stage
inputs are ready and the writer has no own blockers.
`nsld final-executable-output` remains read-only under its default
`compatibility-default` selection policy. It inspects the final output path from
the final-stage plan and reports presence, size, SHA-256 selection identity, and
the policy-registry hash when a file exists. Only an explicit
`--output-policy admitted-private-image --apply` request crosses into mutation;
that path delegates to the registered finalizer and requires replayed admission.
The command keeps explicit blockers
when the final-stage plan or final-executable emit report is invalid, when the
blocked emit report still says `emitted = false`, or when the output file is
missing. That separates "protocol snapshots are internally consistent" from "a
controlled executable file actually exists".
`nsld artifact-chain` also mirrors this as a read-only final-output boundary
hint with `final_output_boundary_ready`,
`final_output_boundary_command_id`,
`final_output_boundary_command_resolved`, `final_output_boundary_reason`, and
`final_output_boundary_blockers`. This hint intentionally does not replace the
mutating `next_action_*` fields consumed by `nsld drive --apply`; it points
operators and scripts to `nsld final-executable-output <manifest>` when the
artifact chain has no more safe apply step but the final output boundary is
still blocked.
`nsld check` mirrors the same hint with the
`artifact_chain_final_output_boundary_*` fields so check-oriented scripts can
see the read-only output boundary without treating it as the drive next action.
When the ordinary artifact-chain `next_action_*` fields are empty but that
boundary is still blocked, top-level `nsld check-next-action` reports
`next_action_source = "final-output-boundary"` and resolves the read-only
`nsld final-executable-output <manifest>` command. This keeps the final-output
blocker visible after `drive --apply --until-clean` reaches `clean`, while still
preserving the rule that host-finalizer execution needs its explicit policy and
allow gates.
The final-stage plan file is also checked by `nsld check`, which exposes
`final_stage_plan_present`, `final_stage_plan_valid`,
`final_stage_plan_ready`, `final_stage_plan_hash`,
`final_stage_plan_blocker_count`, and `final_stage_plan_issues`. As with the
standalone plan report, `ready = false` is informational; only verification
drift fails the top-level check.
If `nuis.nsld.final-executable-writer-input.toml` is present, `nsld check`
verifies it independently and exposes
`final_executable_writer_input_present`,
`final_executable_writer_input_valid`,
`final_executable_writer_input_hash`,
`final_executable_writer_input_command_arg_count`, and
`final_executable_writer_input_issues`. This keeps the final host-assisted
command input auditable before the invoke-plan gate consumes it.
If `nuis.nsld.final-executable-host-invoke-plan.toml` is present, `nsld check`
verifies it independently and exposes
`final_executable_host_invoke_plan_present`,
`final_executable_host_invoke_plan_valid`,
`final_executable_host_invoke_plan_hash`,
`final_executable_host_invoke_plan_invocation_policy`,
`final_executable_host_invoke_plan_requires_explicit_allow`,
`final_executable_host_invoke_plan_explicit_allow_present`,
`final_executable_host_invoke_plan_would_invoke`,
`final_executable_host_invoke_plan_blocker_count`, and
`final_executable_host_invoke_plan_issues`. This keeps the execution gate
observable even before `emit-final-executable` folds the gate into the blocked
final executable report.
If `nuis.nsld.final-executable-layout.toml` is present, `nsld check` verifies
it independently and exposes `final_executable_layout_plan_present`,
`final_executable_layout_plan_valid`, `final_executable_layout_plan_hash`,
`final_executable_layout_plan_payload_count`, and
`final_executable_layout_plan_issues`. This gives CI a stable check for the
Nsld-owned binary layout protocol before real platform executable emission
exists.
If `nuis.nsld.final-executable-image-dry-run.toml` is present, `nsld check`
verifies it independently and exposes
`final_executable_image_dry_run_present`,
`final_executable_image_dry_run_valid`,
`final_executable_image_dry_run_hash`,
`final_executable_image_dry_run_size_bytes`, and
`final_executable_image_dry_run_issues`. Verification also checks the paired
`nuis.nsld.final-executable-image-dry-run.bin` when the report contains an
expected image hash.
If `nuis.nsld.final-executable.blocked.toml` is present, `nsld check` also
verifies it and exposes `final_executable_blocked_present`,
`final_executable_blocked_valid`, `final_executable_blocked_emitted`,
`final_executable_blocked_plan_hash`,
`final_executable_blocked_blocker_count`,
`final_executable_host_finalizer_gate_status`,
`final_executable_host_finalizer_gate_action`, and
`final_executable_blocked_issues`. The file remains optional so `prepare` can
stay a deterministic artifact preparation step while final executable emission
remains an explicit boundary command.
If the Nsld-owned final-stage output is present, `nsld check` runs the same
read-only output boundary exposed by `final-executable-output` and reports
`final_executable_output_path_present`,
`final_executable_output_boundary_status`,
`final_executable_output_materialization_status`,
`final_executable_output_execution_handoff_contract`,
`final_executable_output_execution_handoff_ready`,
`final_executable_output_execution_handoff_status`,
`final_executable_output_execution_handoff_target`,
`final_executable_output_execution_handoff_evidence_status`,
`final_executable_output_execution_handoff_first_blocker`,
`final_executable_output_execution_handoff_decision_code`,
`final_executable_output_entrypoint_materialization_evidence_status`,
`final_executable_output_launcher_manifest_present`,
`final_executable_output_launcher_manifest_ready`,
`final_executable_output_launcher_manifest_blocker_count`,
`final_executable_output_launcher_dry_run_present`,
`final_executable_output_launcher_dry_run_ready`,
`final_executable_output_launcher_dry_run_would_enter_lifecycle_hook`,
`final_executable_output_launcher_dry_run_blocker_count`,
`final_executable_output_recommended_next_action`,
`final_executable_output_nsld_owned`,
`final_executable_output_present`,
`final_executable_output_size_bytes`,
`final_executable_output_hash`,
`final_executable_output_image_header_required`,
`final_executable_output_image_header_valid`,
`final_executable_output_image_magic`,
`final_executable_output_image_version`,
`final_executable_output_image_layout_hash`,
`final_executable_output_image_byte_map_hash`,
`final_executable_output_expected_image_resolver_status`,
`final_executable_output_expected_image_patch_application_status`,
`final_executable_output_expected_image_patch_byte_audit_status`,
`final_executable_output_expected_image_patch_byte_audit_hash`,
`final_executable_output_matches_verified_patched_image`,
`final_executable_output_runnable_candidate`,
`final_executable_output_blocker_count`,
`final_executable_output_blockers`, and
`final_executable_output_issues`. The standalone `final-executable-output`
report distinguishes `path_present` from `nsld_owned_output`: a host-native
binary can exist at the final-stage path without being treated as a Nuis image
emitted by Nsld. Output blockers distinguish `final-executable-output:missing`
from `final-executable-output:not-nsld-owned` and
`final-executable-output:unreadable`, because those are different linker
states. A missing Nsld-owned final output remains non-fatal so ordinary
preparation workflows can stop before the explicit final emit step, but a
present Nsld-owned output must be consistent with the emitted final-executable
boundary.
For self-contained Nuis images, output readiness now depends on the verified
patched image evidence propagated from `emit-final-executable`: the output
report records `expected_image_resolver_status`,
`expected_image_patch_application_status`,
`expected_image_patch_byte_audit_status`,
`expected_image_patch_byte_audit_hash`, and
`matches_verified_patched_image`; `nsld check` mirrors these as the
`final_executable_output_expected_image_*` fields plus
`final_executable_output_matches_verified_patched_image`. A matching hash
without resolved/applied/verified patch evidence is not enough to become a
runnable candidate.
For self-contained Nuis images, the standalone `final-executable-output` report
also inspects the final output payload as an Nsld container prefix and records a
container-loader evidence group: `container_loader_status`,
`container_loader_payload_scan_kind`, `container_loader_parsed`,
`container_loader_readiness`, `container_loader_ready`,
`container_loader_handoff_status`, `container_loader_handoff_ready`,
`container_loader_handoff_first_blocker`, `container_loader_entry_symbol`,
`container_loader_entry_kind`, `container_loader_entry_section_id`, and
`container_loader_symbol_count`. The same evidence now feeds the first payload
execution group: `first_payload_execution_status`,
`first_payload_execution_ready`, `first_payload_execution_target`,
`first_payload_execution_entry_symbol`,
`first_payload_execution_entry_kind`,
`first_payload_execution_entry_section_id`, and
`first_payload_execution_first_blocker`. A self-contained image whose
container-loader handoff is ready reports `execution_handoff_target =
"container-loader"`, `execution_handoff_decision_code =
"handoff-container-loader-first-payload"`, and `recommended_next_action =
"handoff-to-container-loader"`. These fields are still read-only final-output
evidence: they do not run the image, but they make the inner loader handoff the
first explicit execution boundary before a future runtime/debugger consumes it.
The standalone `final-executable-output` report also records the post-output
entrypoint materialization evidence. For self-contained images, a ready output
with no launcher artifacts reports
`entrypoint_materialization_evidence_status =
"launcher-evidence-missing"` and recommends
`emit-final-executable-launcher-manifest`; once the launcher manifest is ready it
recommends `emit-final-executable-launcher-dry-run`; once the dry-run is ready
and would enter the lifecycle hook it reports
`entrypoint_materialization_evidence_status = "launcher-dry-run-ready"` and
recommends `run-artifact-or-handoff-to-runtime`. This keeps the final output
boundary read-only while still making the next execution handoff evidence
script-visible.
Scripts should prefer the normalized `boundary_status` /
`final_executable_output_boundary_status` field for high-level branching, use
`materialization_status` /
`final_executable_output_materialization_status` to distinguish host-native from
self-contained image readiness, use `execution_handoff_contract` /
`final_executable_output_execution_handoff_contract` to identify the handoff
field-group protocol, use `execution_handoff_ready` /
`final_executable_output_execution_handoff_ready` for the script-friendly
handoff gate, use `execution_handoff_status` /
`final_executable_output_execution_handoff_status` to distinguish runner-ready
outputs from outputs that still need an entrypoint materializer, use
`execution_handoff_target` /
`final_executable_output_execution_handoff_target` to name the abstract owner of
that handoff, use `execution_handoff_evidence_status` /
`final_executable_output_execution_handoff_evidence_status` to identify the
proof class backing the handoff, use `execution_handoff_first_blocker` /
`final_executable_output_execution_handoff_first_blocker` for the first
machine-readable blocker preventing that handoff, use
`execution_handoff_decision_code` /
`final_executable_output_execution_handoff_decision_code` as a compact branch
code for CI, nsdb, and future runner/materializer routing, and use
`recommended_next_action` /
`final_executable_output_recommended_next_action` for the next scripted boundary
step. Blockers and issues remain diagnostic detail.

When `nuis.nsld.final-executable-pipeline.toml` is present, `nsld check` also
mirrors the pipeline's self-owned image summary through
`final_executable_pipeline_self_owned_image_status` and the next entrypoint
layer through
`final_executable_pipeline_entrypoint_materialization_status`. The pipeline
emit/verify JSON uses the shorter `self_owned_image_status` /
`actual_self_owned_image_status` and `entrypoint_materialization_status` /
`actual_entrypoint_materialization_status` fields. Image status is intentionally
narrower than entrypoint readiness: it only answers whether the internal `.nsb`
image layer is present, hashed, and header-valid.
For host-shell entrypoint planning, the pipeline additionally records
`entrypoint_materialization_kind`, `entrypoint_materialization_path`,
`entrypoint_materialization_ready`, and
`entrypoint_materialization_first_blocker`; `nsld check` mirrors those as
`final_executable_pipeline_entrypoint_materialization_kind`,
`final_executable_pipeline_entrypoint_materialization_path`,
`final_executable_pipeline_entrypoint_materialization_ready`, and
`final_executable_pipeline_entrypoint_materialization_first_blocker`. The
presence/hash/runner-command fields are also mirrored, so scripts can
distinguish "entrypoint plan exists", "entrypoint artifact is still present",
and "entrypoint artifact content still matches the emitted pipeline snapshot".

`nsld prepare` also returns the same compatibility-domain summary after it has
emitted and verified the full artifact chain. This makes the prepare result a
single frontdoor for both "which files were written?" and "which host-compat
execution paradigm did the prepared container admit?" It also reports canonical
paths for `final_executable_writer_input_path`,
`final_executable_host_invoke_plan_path`, and
`final_executable_layout_plan_path`, and
`final_executable_image_dry_run_path`,
`final_executable_image_dry_run_bytes_path`, and
`final_executable_blocked_path`, but it does not emit those final-executable
boundary files. Those remain explicit boundary commands so `prepare` cannot
accidentally advance the host finalizer gate.

This is not final object linking yet; it is the linker-owned input table that
future binary assembly, cache reuse, debug-symbol correlation, and closure
verification can consume.

## Link Units

`nsld units` builds the first deterministic link-unit view over the current
link plan. It groups registered domain units by stable domain/package/role
order and attaches any validated lowering sidecar inputs owned by that unit.

Each reported unit includes:

* `unit_id`: stable `luNNNN.<domain>.<package>` identity
* `unit_kind`: currently `native-domain` or `hetero-domain`
* domain family, package id, backend family, lowering target, and packaging
  role
* attached `link_input_ids` from the Nsld sidecar input table
* clock-edge and data-segment counts visible to the unit
* whether the unit still requires the host wrapper path
* a deterministic order key

The report also exposes `unit_table_hash`, derived from the ordered unit
material. This is deliberately a link-contract hash, not a final object hash:
it lets future Nsld, Nsdb, cache reuse, and hetero binary assembly detect when
the domain-unit skeleton has changed without peeking into a Nustar's private
lowering logic.

`nsld emit-units` materializes this report to:

```text
nuis.nsld.link-units.toml
```

The emitted table currently uses:

```toml
schema = "nuis-nsld-link-unit-table-v1"
schema_version = 1
table_kind = "deterministic-link-units"
producer = "nsld"
producer_phase = "alpha-0.6.0"
unit_count = 2
hetero_unit_count = 1
link_input_count = 1
clock_edge_count = 3
data_segment_count = 1
unit_table_hash = "0x..."

[[link_unit]]
order_index = 1
unit_id = "lu0001.shader.official.shader"
unit_kind = "hetero-domain"
domain_family = "shader"
package_id = "official.shader"
backend_family = "metal"
lowering_target = "metal.apple-silicon-gpu"
packaging_role = "hetero-contract"
link_input_ids = ["li0000.shader.official.shader"]
clock_edge_count = 2
data_segment_count = 1
requires_host_wrapper = false
deterministic_order_key = "0001.shader.official.shader"
```

`nsld verify-units` re-computes the expected unit table from the current
manifest and link plan. Verification fails if the file is missing, if the full
table content differs, or if `unit_count`, `hetero_unit_count`,
`link_input_count`, or `unit_table_hash` no longer match.

## Link Bundle

`nsld bundle` folds the input table, link-unit table, clock/data counts,
final-stage mode, and artifact paths into one linker-owned bundle view. This
is still not final object linking; it is the single manifest a future Nsld
assembler, cache, or YIR-level debugger can consume before section assembly.

`nsld emit-bundle` materializes this view to:

```text
nuis.nsld.link-bundle.toml
```

The emitted bundle currently uses:

```toml
schema = "nuis-nsld-link-bundle-v1"
schema_version = 1
bundle_kind = "hetero-static-link-bundle"
producer = "nsld"
producer_phase = "alpha-0.6.0"
bundle_id = "lb..."
bundle_hash = "0x..."
bundle_ready = true
unit_count = 2
hetero_unit_count = 1
link_input_count = 1
link_input_total_bytes = 1987
link_input_table_hash = "0x..."
unit_table_hash = "0x..."
clock_edge_count = 3
data_segment_count = 1
final_stage_link_mode = "host-toolchain-finalize"
host_wrapper_required = true
compiled_artifact_path = "ARTIFACT_ROOT/nuis.compiled.artifact"
native_output_path = "ARTIFACT_ROOT/shader_profile_demo"
issues = []
```

`nsld verify-bundle` re-computes the bundle from the current manifest and link
plan. Verification fails if the file is missing, if the full content differs,
or if `bundle_id` or `bundle_hash` no longer match. `bundle_ready = false`
does not by itself mean the file is invalid; it means the bundle faithfully
records unresolved linker inputs that future stages must not ignore.

## Link Input Table Artifact

`nsld emit-inputs` materializes the closure link input table to:

```text
nuis.nsld.link-inputs.toml
```

The emitted table currently uses:

```toml
schema = "nuis-nsld-link-input-table-v1"
schema_version = 1
table_kind = "lowering-sidecar-link-inputs"
producer = "nsld"
producer_phase = "alpha-0.6.0"
link_input_count = 1
link_input_total_bytes = 1987
link_input_table_hash = "0x..."

[[link_input]]
order_index = 0
input_id = "li0000.shader.official.shader"
input_kind = "lowering-ir-sidecar"
domain_family = "shader"
package_id = "official.shader"
path = "ARTIFACT_ROOT/nuis.domain.shader.lowering.ir.txt"
native_ir = "msl2.4"
dispatch_lowering = "command-encoder-draw-dispatch"
contract_count = 3
content_bytes = 1987
content_hash = "0x..."
```

This file is still alpha-stage metadata, but it is deliberately shaped as a
future linker/cache/debugger contract rather than a human-only report.
`nsld inputs` remains accepted as a compatibility alias for the same operation.

`nsld verify-inputs` re-computes the expected table from the current manifest
and declared lowering sidecars, then checks the emitted
`nuis.nsld.link-inputs.toml`. Verification fails if the file is missing, if the
full table content differs, or if `link_input_count`,
`link_input_total_bytes`, or `link_input_table_hash` no longer match. This is
the first self-checking form of the Nsld-owned linker input contract.

## Boundary Rule

The compiler may know the shared structure of `nustar` registration,
artifact manifests, lifecycle metadata, and YIR contracts. It should not grow
hard-coded knowledge of each domain's private linker behavior.

`Nsld` should therefore evolve toward this shape:

```text
nuisc produces verified artifacts and manifests
  -> nsld consumes the link contract
  -> nsld freezes hetero clock/data order
  -> nsld assembles the Nuis-owned binary container
  -> host toolchain is used only as a wrapper when required
```

## Alpha-0.6.0 Meaning

For `alpha-0.6.0`, success means:

* linker truth has a named tool boundary
* existing `nuisc::linker` behavior remains reusable
* `Nsld` can inspect real build outputs
* clock protocol and hetero calculate metadata are visible from the linker
  frontdoor
* Nsld can derive a deterministic link-unit skeleton from registered domain
  units and validated lowering sidecars

This is the beginning of linker independence, not the end of linker work.

## Alpha-0.8.* Meaning

For `alpha-0.10.*`, success means:

* Nsld artifact-chain diagnostics can explain missing stages and suggested
  commands
* object/container/closure/final-stage artifacts remain deterministic and
  checkable
* final executable readiness describes the exact blocker before real execution
* the next implementation work is pointed at a minimal runnable host-assisted
  route or explicit blocked executable artifact

This is the convergence line for binary linking. It should still avoid claiming
that the self-owned production linker is finished.
