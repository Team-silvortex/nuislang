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
- **Completed draw without publication:** the [output checks](reference/nuis-bootstrap-token-hex.md#completed-draw-without-publication)
  distinguish a failed seal from a successful adapter whose sealed pixels
  changed. Both workers discarded the result before transfer. Neither
  window installed or drained it, and both reopened with a newer frame.
- **After transfer:** the [receiving host](reference/nuis-bootstrap-token-hex.md#changed-pixels-after-transfer)
  rejected a changed packet independently, released the received output
  and retired the worker. Both compiler lanes kept frame 0 and reopened
  the unchanged bundle. An internal worker close is not a window close.
- **Lost worker close reply:** the [retirement check](reference/nuis-bootstrap-token-hex.md#lost-worker-close-reply)
  observes process exit independently of the receipt. Both lanes preserved
  the original dispatch error without repeating the close or the draw.
- **Relocated bindings:** [both strict builds](reference/nuis-bootstrap-token-hex.md#relocated-fragment-slots)
  used uniform 11 and storage 7. Returning just one binding to its old slot
  produced zero worker sends. The same bundles then delivered color and gray
  frames from identical 32x24 uploads and closed at `Finish(2)`.
- **Storage extent:** [both builds](reference/nuis-bootstrap-token-hex.md#resized-preview-grid)
  rejected a valid 768-element upload against an 800-element asset before any
  worker send. Reopening used a 40x20 sample grid for the same 160x120 output.
- **Shared grid:** [40x20 and 20x40](reference/nuis-bootstrap-token-hex.md#equal-length-grid-comparison)
  now differ only in two Nuis shader constants. Both compiler lanes produced
  the expected uploads and frames with identical 3200-byte storage lengths.
- **Shared binding slots:** [both compilers](reference/nuis-bootstrap-token-hex.md#shared-slot-declarations)
  moved the draw from 2/3 to 11/7 by changing just two shader constants.
  Each rejected either stale slot before sending work and reopened successfully.
- **Imported shader edits:** [both project caches](reference/nuis-bootstrap-token-hex.md#shader-only-cache-invalidation)
  missed after a slot-only edit and hit on the next build. Restored YIR,
  LLVM and Metal bindings matched independent clean builds.
- **In-place builds:** [rollback and reapply](reference/nuis-bootstrap-token-hex.md#in-place-slot-switching)
  hit the original 2/3 and 11/7 keys in both lanes. Each bundle kept just
  the selected generated shader. A handwritten Metal file and an edited
  note stayed out of the cache and survived both switches.
- **Detached restoration:** [the CLI control](reference/nuis-bootstrap-token-hex.md#detached-cache-restoration)
  hit after moving the original directory, rebuilt after a one-bit LLVM
  edit even with an intact original, and hit after moving the repair.
  Stage0 verified both lanes' manifests; all eight CLI launches exited 0.
  The 11/7 window bundles also hit after relocation, repaired a one-bit
  Metal edit and hit again with the rebuild directory absent.
- **Standalone delivery:** [both 11/7 artifacts](reference/nuis-bootstrap-token-hex.md#standalone-slot-delivery)
  restored from `nuis.compiled.artifact` alone after removing the projects,
  builds and caches. The Metal asset, uploads, installed color and gray
  frames and saved P6 matched the original sessions at `Finish(2)`.
- **Post-restore drift:** [one-byte changes](reference/nuis-bootstrap-token-hex.md#post-restore-shader-drift)
  to either the Metal or the render table failed before provider connection.
  In-place recovery from the unchanged artifact restored both lanes' frames.
- **Standalone upgrade:** [both compiler lanes](reference/nuis-artifact-file-publication-v1.md#standalone-image-replacement)
  switched 11/7 to 2/3 and back in one directory. Only superseded shaders
  were retired; user files survived and the window matched the clean build.
- **Rejected upgrade:** [both install commands](reference/nuis-artifact-file-publication-v1.md#rejected-render-upgrade)
  rejected the inconsistent 2/3 image. Both 11/7 applications relaunched
  without repair and matched their original Metal uploads and window pixels.
- **[Occupied destination](reference/nuis-artifact-file-publication-v1.md#occupied-upgrade-destination):**
  both commands rejected valid 2/3 images before touching the installation.
  Both 11/7 windows matched their controls with the directory still in place.
- **[Failed upgrade rollback](reference/nuis-artifact-file-publication-v1.md#failed-upgrade-rollback):**
  after four interrupted manifest writes both installers restored the previous
  files. Both 11/7 applications relaunched and repeated their Metal results.
- **[Rollback after shader retirement](reference/nuis-artifact-file-publication-v1.md#rollback-after-shader-retirement):**
  both materializers restored the old shader. All 50 files per lane matched,
  including the two user files. Both 11/7 windows drew again without repair.
- **[In-place retry](reference/nuis-artifact-file-publication-v1.md#retry-after-retirement-rollback):**
  both 2/3 retries preserved user files and matched clean windows. Neither
  stale 11/7 binding reached a worker.
- **[Upgrade after launch](reference/nuis-artifact-file-publication-v1.md#upgrade-after-a-live-session):**
  both 2/3 applications returned to 11/7 without changing the four nsdb
  records or either user file at install time. Direct relaunch refreshed
  the sample and Metal output and matched each clean 11/7 delivery.
- **Prior registration:** [missing](reference/nuis-artifact-file-publication-v1.md#missing-prior-provider-output)
  or [mismatched](reference/nuis-artifact-file-publication-v1.md#mismatched-prior-provider-output)
  receipts blocked both CLI windows before provider contact. Restoring
  just the original receipt recovered the applications.
- **Dispatch loss:** interruption [before submission](reference/nuis-artifact-file-publication-v1.md#interruption-after-registration-refresh)
  or [after the first Metal draw](reference/nuis-artifact-file-publication-v1.md#lost-first-metal-completion)
  delivered nothing. Losing the [grayscale reply](reference/nuis-artifact-file-publication-v1.md#lost-grayscale-completion)
  delivered only color. Both lanes restarted with fresh completions.
- **Lost [Finish receipt](reference/nuis-artifact-file-publication-v1.md#lost-finish-receipt):**
  exit 87 did not undo the published pair. Interrupting the restart
  [before color delivery](reference/nuis-artifact-file-publication-v1.md#interrupted-restart-after-lost-finish)
  or [after it](reference/nuis-artifact-file-publication-v1.md#lost-gray-after-restart)
  preserved all 53 files without replaying the previous frames.
- **Publication errors:** [partial receipt writes](reference/nuis-artifact-file-publication-v1.md#partial-provider-receipt-write)
  left the old files untouched. A [failed stream rename](reference/nuis-artifact-file-publication-v1.md#provider-stream-install-rollback)
  restored them after both new frames and the receipt moved. Both cases
  exited 85 and committed fresh results on an ordinary restart.
- **[Shorter result stream](reference/nuis-artifact-file-publication-v1.md#short-provider-stream-rollback):**
  both lanes restored the retired gray frame on error. Each restart
  committed a new color frame at `Finish(1)` and removed only frame 1.
- **[Growing the result stream](reference/nuis-artifact-file-publication-v1.md#growing-provider-stream-rollback):**
  both lanes removed the uncommitted second payload on error, restored all
  52 files, then published two fresh frames at `Finish(2)`.
- **Next proof:** replay the recovered pair without a live provider. Match
  both frames and reject a mismatched second payload without another draw.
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
complete before values and each write occurs once. One projected i64 readback
can follow the writes immediately before a checked return. Only completed
record fields cross the guard. Keep the read after the writes, moves in the
State constructor and failed State private. Two successive readback locals
remain outside this proof.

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
