# Current Mainline Map

This router connects current tasks, execution routes and their evidence.
Use code/tests and the live development tensor to resolve implementation claims.

## Current Direction

The current `gamma-0.0.*` priority is ns-nova application-led development.
Git history is authoritative; the [dated snapshot](versioning/nuis-gamma-0.0.0-snapshot.md)
records the Gamma source commit and the final Beta baseline.
The [validation checklist](versioning/nuis-gamma-0.0.0-release-checklist.md) gives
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

**Compiler path.** The [frontend inventory](reference/nuis-bootstrap-frontend-components.md)
now includes [destructuring](reference/nuis-bootstrap-frontend-components.md#destructuring-let-fields),
[local heads](reference/nuis-bootstrap-frontend-components.md#local-declaration-heads),
[block bodies](reference/nuis-bootstrap-frontend-components.md#block-bodies),
[control statements and values](reference/nuis-bootstrap-frontend-components.md#control-flow),
[simple statement dispatch](reference/nuis-bootstrap-frontend-components.md#simple-statements),
[Data links](reference/nuis-bootstrap-frontend-components.md#link-statements),
[assignments versus expression statements](reference/nuis-bootstrap-frontend-components.md#assignments-and-expression-statements),
[unified statement entry](reference/nuis-bootstrap-frontend-components.md#statement-entry),
[primary expressions](reference/nuis-bootstrap-frontend-components.md#primary-expressions),
[module member dispatch](reference/nuis-bootstrap-frontend-components.md#module-member-dispatch),
[module headers](reference/nuis-bootstrap-frontend-components.md#module-headers),
[function heads](reference/nuis-bootstrap-frontend-components.md#function-heads),
[struct and enum heads](reference/nuis-bootstrap-frontend-components.md#nominal-heads),
[type alias heads](reference/nuis-bootstrap-frontend-components.md#type-alias-heads)
and [trait declarations](reference/nuis-bootstrap-frontend-components.md#trait-declarations).

Each candidate must match stage0 on these declaration fixtures:

| Source | What to check | Native output and exit codes |
| --- | --- | --- |
| [Traits](../scripts/bootstrap/fixtures/trait_declarations.ns) | Required signatures, inherited body and concrete override | 71/66/97 |
| [Aliases](../scripts/bootstrap/fixtures/type_alias_heads.ns) | Documented generic alias with inline and `where` bounds retained in AST, expanded in NIR | 25/41/57 |
| [Nominal types](../scripts/bootstrap/fixtures/nominal_heads.ns) | Inline and `where` bounds; unit, tuple and record variants | 13/25/39 |
| [Functions](../scripts/bootstrap/fixtures/function_heads.ns) | Await a test and a benchmark | `F` once, 42 |
| [Module headers](../scripts/bootstrap/fixtures/module_headers.ns) | Two ordered imports, three doc groups and a preamble reading the argument count | `H` once, 11/21/31 |
| [Module members](../scripts/bootstrap/fixtures/module_items.ns) | Both extern positions, public declarations, trait implementation and generic bound | `M` once, 52/63/74 |

Rust still resolves aliases, checks constraints and implementations, and specializes defaults.

The [constant lookup probe](../scripts/bootstrap/fixtures/module_constants.ns)
returns 7/3/5 for a direct module argument, a shadowing parameter and a local.
The [expression check](../scripts/bootstrap/primary.sh) combines grouped
lambda calls, nested tuples and value `if`/`match` in one program. With
zero, one and two extra arguments, require `A`/45, `B`/78 and `C`/111.
The [mixed statement check](../scripts/bootstrap/statement-entry.sh) requires
`MA` with exits 9/25/40. Its companion [Data graph](../scripts/bootstrap/fixtures/statement_links.ns)
must send and receive 16, then print 8 and 19 in order.
The [assignment fixture](../scripts/bootstrap/fixtures/assignment_effects.ns)
checks observable call order, indexed stores and the value returned after a rewind.
The [link execution check](../scripts/bootstrap/check-link-execution.sh) verifies
the Data graph and invokes a source-free NSB with three different inputs.
Compare the default stage0 and two seeded generations. Do not confuse parser
agreement with correct lowering: all three once shared the
[carried index regression](versioning/nuis-gamma-0.0.0-snapshot.md#evidence-and-remaining-work).
The executable must return 14, not just the same number in every lane.

**Application path.** On M2, the [paired window check](reference/nuis-bootstrap-showcase-window.md#live-window-comparison)
builds separate `native-session-aot-bundle:reload` outputs. In `--crop-filter-pair`,
a failed replacement keeps the old document. Edits on the new 197x93 source
use the captured selection, not the panned one. Both windows reach `Finish(9)`.
The [batch consumer](reference/nuis-bootstrap-showcase-window.md#window-to-batch-handoff)
samples each actual 24x11 export, delivers one fresh Metal preview and reaches `Finish(1)`.

Use these receipts to isolate failures by boundary:

- **Before publication:** [reflected bindings](reference/nuis-native-ns-nova-image-showcase.md#reflected-fragment-bindings),
  [close during draw](reference/nuis-bootstrap-showcase-bindings.md#held-draw-binding-identity),
  [Unix upload lifetime](reference/nuis-bootstrap-showcase-bindings.md#unix-upload-carriers),
  [adapter failures](reference/nuis-bootstrap-showcase-bindings.md#adapter-failure-after-upload),
  [failed seals or changed output](reference/nuis-bootstrap-showcase-bindings.md#completed-draw-without-publication),
  [changed pixels after transfer](reference/nuis-bootstrap-showcase-bindings.md#changed-pixels-after-transfer)
  and [lost worker close replies](reference/nuis-bootstrap-showcase-bindings.md#lost-worker-close-reply).
  A completed draw alone does not imply delivery.
- **Shader and cache:** [relocated slots](reference/nuis-bootstrap-showcase-bindings.md#relocated-fragment-slots),
  [grid size](reference/nuis-bootstrap-showcase-bindings.md#resized-preview-grid), [grid shape](reference/nuis-bootstrap-showcase-bindings.md#equal-length-grid-comparison),
  [shared declarations](reference/nuis-bootstrap-showcase-bindings.md#shared-slot-declarations), [shader-only edits](reference/nuis-bootstrap-showcase-bindings.md#shader-only-cache-invalidation),
  [in-place slot changes](reference/nuis-bootstrap-showcase-bindings.md#in-place-slot-switching), [detached cache](reference/nuis-bootstrap-showcase-bindings.md#detached-cache-restoration),
  [standalone delivery](reference/nuis-bootstrap-showcase-bindings.md#standalone-slot-delivery) and
  [post-restore mutation](reference/nuis-bootstrap-showcase-bindings.md#post-restore-shader-drift). The 11/7 binding pair is checked before dispatch.
- **Installation:** [standalone replacement](reference/nuis-artifact-file-publication-v1.md#standalone-image-replacement),
  [rejection](reference/nuis-artifact-file-publication-v1.md#rejected-render-upgrade),
  [occupied destinations](reference/nuis-artifact-file-publication-v1.md#occupied-upgrade-destination),
  [write rollback](reference/nuis-artifact-file-publication-v1.md#failed-upgrade-rollback),
  [shader retirement rollback](reference/nuis-artifact-file-publication-v1.md#rollback-after-shader-retirement),
  [retry](reference/nuis-artifact-file-publication-v1.md#retry-after-retirement-rollback) and
  [upgrade after launch](reference/nuis-artifact-file-publication-v1.md#upgrade-after-a-live-session). Installation must not overwrite user data.
- **Restart:** a [missing](reference/nuis-artifact-file-publication-v1.md#missing-prior-provider-output)
  or [mismatched](reference/nuis-artifact-file-publication-v1.md#mismatched-prior-provider-output) prior receipt
  blocks dispatch. Interruptions [before submission](reference/nuis-artifact-file-publication-v1.md#interruption-after-registration-refresh),
  [after color draw](reference/nuis-artifact-file-publication-v1.md#lost-first-metal-completion) or
  [after gray draw](reference/nuis-artifact-file-publication-v1.md#lost-grayscale-completion) must not retry a completed draw.
- **Persistence:** a lost [Finish reply](reference/nuis-artifact-file-publication-v1.md#lost-finish-receipt) does
  not undo the committed pair. Interrupting a restart [before](reference/nuis-artifact-file-publication-v1.md#interrupted-restart-after-lost-finish)
  or [after](reference/nuis-artifact-file-publication-v1.md#lost-gray-after-restart) color delivery must not mix sessions.
  Check [partial writes](reference/nuis-artifact-file-publication-v1.md#partial-provider-receipt-write), [failed stream commit](reference/nuis-artifact-file-publication-v1.md#provider-stream-install-rollback),
  [shrinking](reference/nuis-artifact-file-publication-v1.md#short-provider-stream-rollback) and
  [growing](reference/nuis-artifact-file-publication-v1.md#growing-provider-stream-rollback) the result set.

- **Offline replay:** the [recovered pair](reference/nuis-artifact-file-publication-v1.md#replaying-the-recovered-pair)
  matched both installed frames in each compiler lane. A damaged payload
  failed before open; the previous P6 failed before delivery. Skipping G
  changed only the uniform. Adding F after G changed only the storage
  upload. Both mismatches stopped after one color frame. The mirrored
  recording accepted G then F. Reopening the original with G alone
  reproduced both frames and their completion ticks.
- **[Continuous replay](reference/nuis-artifact-file-publication-v1.md#continuous-three-frame-replay):**
  color, gray and mirrored gray were recorded in one session per window.
  Only the uniform changed on the first redraw, then only storage. All
  four recordings closed once at `Finish(3)`; replay matched each delivery
  and its original Metal clock in order.
- **[Undo replay](reference/nuis-artifact-file-publication-v1.md#undo-replay-with-a-fresh-clock):**
  U then Space restored the second frame's bindings and pixels with a new
  completion after the mirror. The window closed once at `Finish(4)`.
  Replaying the captured keys reproduced all four ticks. Without U, the
  fourth request failed before delivery.
- **[Same frame, different history](reference/nuis-artifact-file-publication-v1.md#same-frame-different-history):**
  U and a second F gave identical fourth draws. One more U and Space kept
  the first path gray but restored the mirror on the second. Both closed at
  `Finish(5)`. Swapping only the key logs stopped replay after four deliveries.
- **[Replace before undo](reference/nuis-artifact-file-publication-v1.md#replacing-the-document-before-undo):**
  after four draws, both windows switched to the portrait P6. U and Space
  redrew that document, mirrored only after the second F. Both closed once
  at `Finish(6)`. Without the attachment, replay stopped after four frames;
  swapping only the keys stopped it after five.
- **[Refused replacement](reference/nuis-artifact-file-publication-v1.md#replaying-a-refused-replacement):**
  a truncated P6 after the portrait consumed an input but no draw or undo
  entry. The fifth image remained installed. U and Space still drew the
  portrait, mirrored only on the second-flip path. A missing refusal row
  cannot borrow the last recorded frame.
- **[Recover in place](reference/nuis-artifact-file-publication-v1.md#third-document-after-refusal):**
  load a third P6 after the refusal. Space and then U + Space both sample
  the third document. Only the second-flip path ends mirrored. Require
  `Finish(7)`, including when the gray readbacks look identical.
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
