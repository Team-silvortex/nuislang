# Current Mainline Map

This router connects current tasks, execution routes and their evidence.
Use code/tests and the live development tensor to resolve implementation claims.

## Current Direction

The current `beta-0.20.*` priority is ns-nova application-led development.
Git history is authoritative; the [dated snapshot](versioning/nuis-beta-0.20.0-snapshot.md)
separates this minor's committed identity from its worktree follow-ups.
The [validation checklist](versioning/nuis-beta-0.20.0-release-checklist.md) gives
operating gates; the [proof index](reference/nuis-native-session-proof-index.md)
catalogues detailed native-session receipts without duplicating them here.

The [application-led agreement](versioning/nuis-beta-0.11-application-led-mainline.md)
keeps rendering, control, ML and audio as engine goals. Foundation hardening,
measured optimization and module-by-module compiler migration serve that goal.
The [beta-0.10 migration entry](versioning/nuis-beta-0.10.0-self-hosting-entry.md)
is a phase anchor, not completed self-hosting.

The [direct effectful record-return follow-up](reference/nuis-native-direct-effectful-records-v1.md)
removes the loop-wrapper requirement from the verified conditional helper path.
It keeps pure discovery and backend effect grants separate.

## Selected Prerequisite

Use the live tensor rather than copying a task list or a completion percentage.
The first entry in `mainline_actionable_frontier` is the selected coordinate.
Print its current acceptance step alongside the application goal:

```sh
nuis dev-tensor --json | jq -r '
  .mainline_actionable_frontier[0] as $selected |
  .cells[] | ([.architecture, .module, .function] | join("/")) as $id |
  select($id == $selected or $id == "standard-library/ns-nova/interactive-image-workflow") |
  [$id, .next_step] | @tsv'
```

The [dependency plan](reference/nuis-development-tensor.mainline.toml) selects
`shader-resource-bindings` for this workflow. The other actionable prerequisites,
`native-cpu-frame-dispatch` and `native-resource-session-callbacks`, still gate
`standard-library/ns-nova/persistent-application-session`. The working
fixed-extent example does not close either contract.

### Application And Compiler Checkpoint

- **Established on M2:** the [paired window check](reference/nuis-bootstrap-token-hex.md#live-window-comparison)
  uses stage0 and the component-seeded compiler to build separate
  `native-session-aot-bundle:reload` outputs. In `--crop-filter-pair`, a short P6
  leaves the installed frame and undo state intact. A subsequent 197x93 P6
  replaces the document in one draw. Its centered 98x46 selection at (49,23)
  exports from the new source. After panning away, Apply uses the captured
  center, not the live rectangle. One new mirrored draw installs the crop;
  the nested 49x23 export matches the original at (73,34). A second Apply
  after leaving selection mode installs those rows without opening an export.
  Both the control and recovery windows export the unmirrored 24x11 center
  at original (85,40) and end at `Finish(9)`.
- **Independent consumer:** the [paired batch check](reference/nuis-bootstrap-token-hex.md#window-to-batch-handoff)
  reopened all four actual 24x11 exports. Each strict client sampled the
  original RGB rows without the window's flip, submitted one 32x24 upload,
  delivered one new 160x120 Metal preview and ended at `Finish(1)`.
- **Shader admission:** [reflected fragment bindings](reference/nuis-native-ns-nova-image-showcase.md#reflected-fragment-bindings)
  are checked before worker dispatch. The paired witness compares the incoming
  YIR target and immutable arguments with the result for each sequence,
  then checks the physical completion, payload and actual delivery.
- **Close during draw:** the [held dispatch check](reference/nuis-bootstrap-token-hex.md#held-draw-binding-identity)
  distinguishes a late frame drained without installation, a refusal without
  a second fence and a completed frame whose delivery failed.
- **Upload lifetime:** the [Unix carrier check](reference/nuis-bootstrap-token-hex.md#unix-upload-carriers)
  verifies that no reference to the original upload remains at the frame
  boundary. A budget rejection never opens the second carrier. A launched
  [Metal adapter failure](reference/nuis-bootstrap-token-hex.md#adapter-failure-after-upload)
  releases it without committing the failed request. Both compiler lanes
  retained frame 0, exited 83 and reopened the same bundle at `Finish(1)`.
- **Next proof:** fail output publication after GPU completion but before
  the worker returns a frame. Check the fence and both carriers separately.
  Do not infer device retirement from host descriptor release.
- **Where to change things:** edit state and selection semantics in the
  [Nuis showcase](../examples/projects/domains/ns_nova_image_showcase);
  transport and receipt checks belong to the host and provider. The
  [scripted inputs](../scripts/native_crop_scenario.py) drive the
  [window check](../scripts/check-native-window-crop-filter.py); the
  [pixel oracle](../scripts/native_preview_pixels.py) derives independent
  expected bytes. Do not implement the editor in the test driver.
- **Evidence boundaries:** the [image showcase proofs](reference/nuis-native-ns-nova-image-showcase.md)
  cover callback effects, packet flow, failure and delivery. The paired builds
  demonstrate bounded frontend component migration, not a self-hosted compiler,
  general GPU parity or a fully native application on every platform.

### Resource Callback Backlog

The [resource lowering proof](reference/nuis-native-resource-short-circuit-v1.md)
tracks ownership, joins, checked returns and selected-only reads. Store indices
complete before values and each write occurs once. Retaining a prior record
field across a post-write buffer read is backlog, not the selected application
task. Keep moves in the State constructor, preserve lexical identity and do
not publish State on failure.

Use the [resource example ladder](../examples/projects/domains/README.md#native-cpu-resource-sessions)
for runnable entrypoints and the [implementation owner map](repo-layout.md#native-resource-session-ownership)
for changes across compiler, contracts, lowering, host and delivery boundaries.

### Retained Scalar Baseline

The bounded scalar/record session profile remains stable/100, not all CPU
lowering or the whole application. Its
[direct effectful-record checkpoint](reference/nuis-native-direct-effectful-records-v1.md)
and [proof catalog](reference/nuis-native-session-proof-index.md) preserve the
full return, loop, print and field-transport history. Further combinations only
become selected work when a concrete application witness requires them. The
backlog of further changing backedges and wide private captures retains its own gates.

Keep effects once-only and source-ordered, failure before State publication,
and independent storage fallback for unproved reductions. Correctness
regressions may interrupt the selected feature. Documentation and storage
maintenance do not advance functional tensor scores.

## Execution Routes

| Route | Existing Evidence | Remaining Boundary |
| --- | --- | --- |
| Embedded-YIR application | Nuis callbacks, real Metal image work, explicit AppKit/headless sessions and provider observations. | The host embeds the YIR lifecycle runtime; not every callback executes through native CPU lowering. |
| Strict native window | The registered `reload` callback, AppKit window adapter and Metal provider deliver paired, checked uploads and installs. | Bounded strict route only. Neither the embedded host nor a headless digest proves this result. |
| Native CPU session | Bounded registered callbacks, current State, selected effects, loops/exits, cache and source-free restoration. | Not arbitrary resource/I/O/async capture or a complete native engine. |
| Native resource session | Fixed-extent Buffer/Bytes and flat i64-plus-Bytes records, bounded ownership, exact registration/NSB/export checkpoints, source-free launch and State-driven CPU canvas export. | Not yet resource loops/helpers, arbitrary mixed layouts, native ns-nova windows or provider/device completion; not pure Nsld finalization. |
| Nsld private image | Scoped Mach-O/ELF assembly and explicit admission/final-output selection. | Not a self-contained heterogeneous application or full provider/PE parity. |

Do not transfer acceptance between these routes. Cancellation admission,
host-scope retirement and provider/device retirement are distinct; use the
[cancellation contract](reference/nuis-yir-application-cancellation-v1.md) and
[provider drain](reference/nuis-yir-provider-session-drain-v1.md) for their owners.
Neither a host acknowledgement nor a smoke report proves device completion.

## Current Truth By Layer

| Area | Current Reference |
| --- | --- |
| Development model | [Tensor protocol](reference/nuis-development-tensor.md), [mainline selection](reference/nuis-development-tensor-mainline.md) |
| Production architecture | [Software manufacturing direction](reference/nuis-software-manufacturing-architecture.md), [RC policy and current limits](reference/nuis-rc-cache-lifecycle.md) |
| Frontend/lowering | [Control flow](reference/control-flow-lowering-contract.md), [generic diagnostics](reference/generic-diagnostic-ownership-contract.md), [source encoding](reference/source-text-encoding-contract.md) |
| Memory/task safety | [NIR memory](reference/nir-memory-model.md), [task/GLM](reference/cpu-task-glm-contract.md), [thread/lock boundary](reference/cpu-thread-lock-boundary.md), [FFI pointers](reference/ffi-pointer-safety-boundary.md) |
| Runtime sessions | [Application lifecycle](reference/nuis-yir-application-session-v1.md), [window](reference/nuis-yir-window-session-v3.md), [terminal outcomes](reference/nuis-yir-application-outcome-v1.md), [parent pump](reference/nuis-yir-application-outcome-pump-v1.md), [cancellation](reference/nuis-yir-application-cancellation-v1.md) |
| Nustars | [Capability ownership](reference/nustar-capability-split-boundary.md), [multi-backend artifacts](reference/nustar-multi-backend-artifact-contract.md), [CFFI domain](reference/cffi-von-neumann-domain-contract.md), [provider IPC](reference/nuis-yir-provider-runtime-ipc-v4.md) |
| Linking/launch | [Native workflow](reference/nuis-native-artifact-workflow.md), [NSB protocol](reference/nuis-binary-format-protocol.md), [Nsld](reference/nsld-linker-frontdoor.md), [assembly gaps](reference/nsld-binary-assembly-gap-map.md) |
| Debugging/distribution | [Nsdb](reference/nsdb-yir-debugger-frontdoor.md), [Nsbdr](reference/nsbdr-bundler-frontdoor.md), [reusable capability boundary](reference/toolchain-galaxy-core-boundary.md) |
| Official Galaxies | [Std](../stdlib/std/README.md), [PixelMagic](../stdlib/pixelmagic/README.md), [WitSage](../stdlib/witsage/README.md), [ns-nova](../stdlib/ns-nova/README.md) |
| Compiler migration | [Readiness](reference/nuis-self-hosting-readiness.md), [data model](reference/nuis-compiler-data-model.md), [stage handoff](reference/nuis-compiler-stage-handoff.md), [candidate production](reference/nuis-compiler-candidate-production.md), [candidate-to-Nsld boundary](reference/nuis-compiler-candidate-nsld-materialization.md) |

The five bounded migration-preparation gates remain closed; actual compiler
responsibility transfer is separate. Use the readiness/component references for
canonical payloads, trust pins, differential/reproducibility and rollback
commands rather than reproducing their entire history in this router.

## Fast Example Routes

| Task | Start With | Evidence Boundary |
| --- | --- | --- |
| Basic host CLI | [filesystem_io_report_demo](../examples/projects/tooling/filesystem_io_report_demo), [stdin_runtime_demo](../examples/projects/tooling/stdin_runtime_demo), [cli_report_file_demo](../examples/projects/tooling/cli_report_file_demo) | Native executables with observable I/O and output-file checks. |
| Text statistics | [cli_wc_demo](../examples/projects/tooling/cli_wc_demo) | One 4096-byte read and ASCII separators, not complete streaming `wc`. |
| Simple file/image transform | [cli_pgm_invert_demo](../examples/projects/tooling/cli_pgm_invert_demo) | Checked small PGM input/output, not a general image-codec library. |
| Current application goal | [ns_nova_image_showcase](../examples/projects/domains/ns_nova_image_showcase) | Choose embedded-YIR application or strict native `reload` explicitly. Compare the same registration across compilers. |
| Small render/uniform route | [ns_nova_showcase](../examples/projects/domains/ns_nova_showcase) | Bounded frame loop, registered render resources and live/replay evidence. |
| Native CPU canvas | [native_canvas_session_demo](../examples/projects/domains/native_canvas_session_demo) | Nuis pixel callbacks and final accepted RGBA8 State exported as PPM; source-free, CPU-only, no window/provider dispatch. |
| Native mixed-State canvas | [native_mixed_canvas_session_demo](../examples/projects/domains/native_mixed_canvas_session_demo) | Nuis-owned dimensions, event count, cursor and pixels; complete State publication and source-free final image export. |
| Native checked canvas | [native_checked_canvas_session_demo](../examples/projects/domains/native_checked_canvas_session_demo) | Nuis-side dimension checks and Result errors; no state/frame publication on rejection, including source-free execution. |
| Native guarded canvas | [native_guarded_canvas_session_demo](../examples/projects/domains/native_guarded_canvas_session_demo/README.md) | Held Bytes across both arms' early returns and continuations; one shared suffix, no interactive window or GPU dispatch. |
| Linker closure | [native_artifact_closure_demo](../examples/projects/tooling/native_artifact_closure_demo) | Inspect the selected finalizer and admission evidence; a planned image is not automatically runnable. |
| Compiler component | [bootstrap_structural_projection_candidate](../examples/projects/tooling/bootstrap_structural_projection_candidate) | Bounded candidate proof, not general self-compilation or replacement authority. |
| Linux device work | [CUDA bring-up](reference/linux-cuda-provider-bringup.md), [domain examples](../examples/projects/domains/README.md) | Run provider-specific gates on suitable hardware; absent hardware is unverified, not fallback success. |

The [observable CLI regression](../tools/nuis/tests/std_filesystem_smoke.rs)
builds and runs seven project routes, including PixelMagic/WitSage reports.
Those reports alone are not device-execution evidence. The separate Metal tests
check actual dispatched image data.

The packaged AppKit application now exposes standalone scripted cancellation
through `--window-cancel-after-events`. This does not add a Nuis intrinsic,
CFFI signature grant, parent cancellation route or device-retirement authority.

## Deep Routers

- [Documentation index](README.md) and [reference index](reference/README.md)
- [Project examples](../examples/projects/README.md), [source examples](../examples/ns/README.md), [freshness audit](examples-freshness-audit.md)
- [Std tooling](../stdlib/std/tooling/README.md), [filesystem](../stdlib/std/filesystem/README.md), [network](../stdlib/std/network/README.md)
- [Repository layout](repo-layout.md) and [file-line policy](repo-file-line-policy.md)
- [Architecture/storage audit](repo-architecture-audit.md) and [workspace boundary check](../scripts/check-workspace-architecture.py)
- [Application-led design](versioning/nuis-beta-0.11-application-led-mainline.md) and [long-range OS roadmap](versioning/nuis-long-range-heterogeneous-os-roadmap.md)

Rendering, control, ML and audio are an engine horizon, not four completed
workflows. Shared YIR/GLM/time contracts preserve independent Galaxy/Nustar
ownership. Hardware extensibility and scheduling efficiency require separate
measurements; a smoke test is not an advantage over MLIR or a mature language.

## Cleanup Rule

Keep this map short. Current behavior belongs in focused reference documents;
minor checkpoints belong in versioning, and examples state their own input,
backend and execution limits. Keep paths repository-relative. Update tensor
evidence and documentation drift guards after each accepted change, without
raising capability scores for documentation work.
