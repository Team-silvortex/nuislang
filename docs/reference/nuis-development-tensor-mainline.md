# Application-Led Mainline Selection

`nuis-dev-tensor-mainline-v1` adds a dependency selection overlay to the existing
architecture/module/function tensor. The canonical plan is
[nuis-development-tensor.mainline.toml](nuis-development-tensor.mainline.toml).
It does not change language semantics, Nustar registration, compiler replacement
authority, or the recursive tensor hierarchy.

## Selection Contract

The plan declares an ID, ordered `goals`, ordered `interrupts`, and `nodes` with
explicit `depends_on` edges. Goal order is deliberate work ordering; node and
dependency registration order do not decide priority.

1. Validate the complete plan against registered tensor coordinates. Reject
   unknown fields, missing assignments, duplicate fields/nodes/array entries,
   unknown coordinates or dependencies, cycles, and unreachable nodes.
2. A node is closed only when its own cell is `stable/100` and every dependency
   is closed. Reopening a prerequisite reopens its dependent closure even if
   the dependent's historical evidence remains stable.
3. Select the first incomplete interrupt, otherwise the first incomplete goal.
   Interrupts are explicitly reviewed correctness regressions such as corruption,
   leaked resources, invalid synchronization, or broken execution. Their tensor
   cells must carry the reproduction and fix acceptance; a low score alone is
   not an interrupt.
4. Walk that root's dependency closure. Only incomplete nodes whose prerequisites
   are closed are actionable. Choose the weakest actionable node by
   `status_rank -> progress -> coordinate`.
5. Publish the goal, the entire ranked actionable frontier for that root,
   the selected coordinate (its first entry), pending goals and a deterministic
   shortest dependency path. Task/handoff ancestry still resolves through the
   existing hierarchy; dependency edges do not become hierarchy parent edges.

JSON and text expose `mainline_protocol`, `mainline_plan_source`,
`mainline_status`, `mainline_id`, `mainline_target`, `mainline_selected`,
`mainline_reason`, `mainline_dependency_path`, and `mainline_pending_goals`.
`mainline_actionable_frontier` is an ordered array in JSON and a comma-separated
list in text. It is empty for invalid or complete plans. It does not include
unrelated goals or turn all candidates into simultaneous assignments.
The existing `weakest_bootstrap_task_card_*` fields retain their transport names
but now carry the selected mainline task. Separate `weakest_bootstrap_*`
statistics remain preparation-gate diagnostics, not current task selection.
No hardware or application name is hardcoded in the algorithm.

Task-card source values are:

* `mainline-goal-dependency-frontier`: selected prerequisite or goal work;
* `mainline-blocking-regression`: an explicit interrupt or its prerequisite;
* `mainline-plan-invalid`: blocked, with no global fallback or actionable card;
* `mainline-plan-complete`: all declared goals and interrupts are closed, not
  every project capability and not the self-hosting programme.

A ready card still requires clean coverage, hierarchy, lineage and evidence-drift validation.
Plan selection can be structurally ready while its task card is blocked by drift;
neither state claims that runtime acceptance tests have just executed.
A missing or invalid plan never silently falls back to another project area.
An invalid hierarchy or coordinate inventory also prevents a complete card.
The manifest uses a strict TOML subset: quoted ASCII protocol identifiers, string
arrays (inline or multiline), full-line comments, and `[[nodes]]` tables. Escapes,
inline comments and unknown syntax are rejected. It is bounded to 64 KiB and
256 nodes, and is read repository-relatively without writing caches.

## Recalibrated Coordinates

The active task and its command are separate from [archived session fields](nuis-development-tensor.md#session-history).
Use the [evidence catalog](nuis-development-tensor-evidence.md) for older
provider and language checks. Archiving those records does not change priority.

The previous `application-rendering-framework` score accumulated many bounded
proofs under one broad engine label. Its `active/99` is replaced by an
`active/20` scope marker. This is a conservative triage indicator, not a measured
percentage of engine completion or a regression in the verified three-frame
artifact. Existing Metal, replay, completion and GLM evidence stays intact.

That broad scope includes the planned rendering, control, ML and audio
[engine horizon](../versioning/nuis-beta-0.11-application-led-mainline.md#engine-capability-horizon).
The lifecycle manifest's `[engine_target]` records it without claiming integrated
execution. No progress score is raised for this direction update. ML, audio and
combined-workflow acceptance need separate coordinates before implementation is
scheduled; they are not extra prerequisites of the current image goal or the
finite compiler-module migration plan.

| Coordinate Suffix | Current Triage | Evidence Needed To Close |
| --- | --- | --- |
| `ns-nova/persistent-application-session` | active/60 | Strict fixed-extent native callbacks and one-provider windows run. Session-wide ownership and completion on abandoned work are still open. |
| `nuisc/native-scalar-record-session-profile` | stable/100 | Closed admitted scalar/value-record profile only, including direct-return and source-free delivery; not owned resources or arbitrary control. |
| `nuisc/native-resource-session-callbacks` | active/95 | Checked Result callbacks preserve ownership across paired joins; explicit/inferred/aliased i64 shadows have lexical identities and source-free delivery. Record helper calls, captured writes, arbitrary layouts, windows and provider completion remain open. |
| `application-session/lifecycle-failure-resource-safety` | active/25 | Close during replacement distinguishes drain, rejection (83), interruption (87) and invalid completion (88). Account for all resources across cancellation, resize and backpressure. |
| `shader/shader-resource-bindings` | active/59 | [Layout admission](nuis-native-ns-nova-image-showcase.md#reflected-fragment-bindings) checks asset, declaration and payload. Both compilers rendered [shared slots](nuis-bootstrap-showcase-bindings.md#shared-slot-declarations) and [equal-length grids](nuis-bootstrap-showcase-bindings.md#equal-length-grid-comparison) without editing the host. [In-place switching](nuis-bootstrap-showcase-bindings.md#in-place-slot-switching) excludes user files; [detached restoration](nuis-bootstrap-showcase-bindings.md#detached-cache-restoration) checks cache bytes independently of the first output. [Single-file delivery](nuis-bootstrap-showcase-bindings.md#standalone-slot-delivery) preserved both 11/7 draws and window pixels. Both lanes [rejected drift and repaired in place](nuis-bootstrap-showcase-bindings.md#post-restore-shader-drift). [11/7 to 2/3 and back](nuis-artifact-file-publication-v1.md#standalone-image-replacement) preserved user files and clean window receipts. [Rejected upgrades](nuis-artifact-file-publication-v1.md#rejected-render-upgrade) left the installed 11/7 applications runnable without repair. [Occupied Metal destinations](nuis-artifact-file-publication-v1.md#occupied-upgrade-destination) preserved all 49 files and both window receipts. [Four partial manifest writes](nuis-artifact-file-publication-v1.md#failed-upgrade-rollback) rolled back with both 11/7 windows unchanged. [Rollback after shader retirement](nuis-artifact-file-publication-v1.md#rollback-after-shader-retirement) preserved all 50 files per lane and both live receipts. [In-place retries](nuis-artifact-file-publication-v1.md#retry-after-retirement-rollback) matched clean 2/3 windows. [Return after launch](nuis-artifact-file-publication-v1.md#upgrade-after-a-live-session) kept four nsdb records and two user files outside each 44-file install. Both windows refreshed the registration and matched their clean 11/7 controls. [Withholding the receipt](nuis-artifact-file-publication-v1.md#missing-prior-provider-output) blocked both CLI launches before provider contact. Restoring only the original file recovered both windows. [Substituting a valid 11/7 receipt](nuis-artifact-file-publication-v1.md#mismatched-prior-provider-output) for the 2/3 receipt also blocked both windows without mutation; the originals restored both. [Interrupting the first dispatch after refresh](nuis-artifact-file-publication-v1.md#interruption-after-registration-refresh) left only the sample changed. Both regular CLI restarts drew fresh color and gray views without repair. [Losing the first completed Metal frame](nuis-artifact-file-publication-v1.md#lost-first-metal-completion) gave one worker send and zero deliveries per lane. Both restarts advanced beyond the lost fence. [Losing the grayscale reply](nuis-artifact-file-publication-v1.md#lost-grayscale-completion) preserved the single color assignment and edit acknowledgement, but committed no failed redraw. Both restarts drew fresh views. [Losing Closed(2) after publication](nuis-artifact-file-publication-v1.md#lost-finish-receipt) left both results intact. Both windows exited 87 without retry, then restarted with newer Metal completions. [Interrupting the next session before presentation](nuis-artifact-file-publication-v1.md#interrupted-restart-after-lost-finish) preserved all 53 files and delivered nothing. Both clean restarts redrew the new document. [Losing the restarted gray reply](nuis-artifact-file-publication-v1.md#lost-gray-after-restart) delivered only new color. Both old frames and their stream remained unchanged at both live checkpoints and after exit. [Partial receipt writes](nuis-artifact-file-publication-v1.md#partial-provider-receipt-write) failed at finalization (85), preserving the original pair, stream and receipt. Both restarts committed new results. [Final stream rename failure](nuis-artifact-file-publication-v1.md#provider-stream-install-rollback) restored all 53 file identities after both frames and the receipt moved. Both CLI restarts committed fresh frames. [Shorter replacement](nuis-artifact-file-publication-v1.md#short-provider-stream-rollback) restored the retired gray frame on error and removed only that frame at Finish(1) on both lanes. [Growing the stream](nuis-artifact-file-publication-v1.md#growing-provider-stream-rollback) removed the uncommitted second payload on error and preserved all 52 files. Both restarts committed fresh pairs. [Offline replay](nuis-artifact-file-publication-v1.md#replaying-the-recovered-pair) matched all four recovered pairs. Skipping G failed after exactly one color delivery. Restoring G on reopen reproduced the pair. G then F preserved the gray uniform and changed only the second upload. It replayed the mirrored control but not the original gray draw. [Continuous replay](nuis-artifact-file-publication-v1.md#continuous-three-frame-replay) matched all three frames and their original completion ticks. [Undo replay](nuis-artifact-file-publication-v1.md#undo-replay-with-a-fresh-clock) restored the first gray draw's bindings and pixels with a later completion. [Five-draw replay](nuis-artifact-file-publication-v1.md#same-frame-different-history) distinguished consumed history from a second flip. [Replacement replay](nuis-artifact-file-publication-v1.md#replacing-the-document-before-undo) kept the new image through undo. [Refused input](nuis-artifact-file-publication-v1.md#replaying-a-refused-replacement) kept the fifth assignment and history. [Recovery](nuis-artifact-file-publication-v1.md#third-document-after-refusal) binds the next two draws to a third image, without erasing filter history. |
| `ns-nova/interactive-image-workflow` | active/40 | [Control and recovery windows](nuis-bootstrap-showcase-window.md#window-to-batch-handoff) edit, undo, replace and crop twice. Strict batch consumes each raw export. Keep document, delivery and terminal outcomes correlated across clients. |
| `ns-nova/sustained-runtime-performance` | early/0 | Repeatable cold/warm and sustained measurements with semantic and resource checks. |
| `bootstrap/compiler-component-ownership-transfer` | early/85 | The [two-generation check](nuis-bootstrap-token-hex.md#seed-the-next-generation) covers thirty-four components, including [infix grouping](nuis-bootstrap-frontend-components.md#infix-grouping), [postfix chains and call arguments](nuis-bootstrap-frontend-components.md#postfix-chains), [literal fields](nuis-bootstrap-frontend-components.md#struct-literal-fields), [declaration fields](nuis-bootstrap-frontend-components.md#declaration-fields), [generic and tuple types](nuis-bootstrap-frontend-components.md#generic-and-tuple-lists), [`where` clauses and parameters](nuis-bootstrap-frontend-components.md#signature-lists), [type references](nuis-bootstrap-frontend-components.md#type-references), [enum variants](nuis-bootstrap-frontend-components.md#enum-variants), [attribute argument lists](nuis-bootstrap-frontend-components.md#attribute-arguments), [match arms](nuis-bootstrap-frontend-components.md#match-arms), [pattern decisions](nuis-bootstrap-frontend-components.md#match-patterns), [destructuring `let` fields](nuis-bootstrap-frontend-components.md#destructuring-let-fields), [local declaration heads](nuis-bootstrap-frontend-components.md#local-declaration-heads), [block bodies](nuis-bootstrap-frontend-components.md#block-bodies), [control statements and values](nuis-bootstrap-frontend-components.md#control-flow), [simple statements](nuis-bootstrap-frontend-components.md#simple-statements), [Data links](nuis-bootstrap-frontend-components.md#link-statements), [assignment dispatch](nuis-bootstrap-frontend-components.md#assignments-and-expression-statements), [statement entry](nuis-bootstrap-frontend-components.md#statement-entry), [primary expressions](nuis-bootstrap-frontend-components.md#primary-expressions), [module members](nuis-bootstrap-frontend-components.md#module-member-dispatch), [module headers](nuis-bootstrap-frontend-components.md#module-headers), [function heads](nuis-bootstrap-frontend-components.md#function-heads), [struct and enum heads](nuis-bootstrap-frontend-components.md#nominal-heads), [type alias heads](nuis-bootstrap-frontend-components.md#type-alias-heads) and [trait declarations](nuis-bootstrap-frontend-components.md#trait-declarations). Compare cold handoffs, diagnostics, docs, LLVM and native results, including lifted lambdas, qualified paths, nested optional types, expression `?`, all three enum payload forms, mixed positional and named annotations, guarded statement and expression arms, field and arm alternatives, wildcards, scoped bindings, nested field renames with ignored keys, mutability, initializer boundaries, implicit returns, both kinds of cursor rewind, plain and pattern-bound conditions, optional versus required alternatives, empty returns, loop exits, statement versus expression `await`, explicit versus inferred link bindings and both assignment rewinds. Require [trait declarations](../../scripts/bootstrap/trait-declarations.sh) with 17 successful actions, 9,392 comparisons per candidate, 80 diagnostics and exits 71/66/97. Require [type aliases](../../scripts/bootstrap/type-alias-heads.sh) with nine successful actions, 6,288 comparisons per candidate, 52 diagnostics and exits 25/41/57. Require [both nominal kinds](../../scripts/bootstrap/nominal-heads.sh) with ten actions, 4,992 comparisons per candidate, 40 diagnostics and exits 13/25/39. Require [module headers](../../scripts/bootstrap/module-headers.sh) with ordered imports, attached docs, 3,840 comparisons per candidate, 16 diagnostics and `H` with exits 11/21/31. Require [module dispatch](../../scripts/bootstrap/module-items.sh) with both extern sites, 7,680 cases per candidate, 42 diagnostics, seven documented items and `M` with exits 52/63/74. Check [module arguments and lexical shadowing](../../scripts/bootstrap/fixtures/module_constants.ns) with exits 7/3/5 and three rejection cases. Require [eleven primary heads and five parenthesis actions](../../scripts/bootstrap/primary.sh), 25,600 comparisons per candidate, 30 matching diagnostics and `A`/45, `B`/78, `C`/111. Require [six statement routes](../../scripts/bootstrap/statement-entry.sh) without unrelated keyword probes, 21,504 AST/error and cursor comparisons per candidate, 20 matching diagnostics, `MA` with exits 9/25/40, and a Data round trip of 16 followed by prints 8 and 19. The [assignment fixture](../../scripts/bootstrap/fixtures/assignment_effects.ns) must write `AIVCIV123\nGBZ` and exit 30/38/18. Require [one index before one RHS](../../scripts/bootstrap/fixtures/assignment_writeback.ns) (`IV`, exit 17) and [borrowed receiver and slice updates](../../scripts/bootstrap/fixtures/assignment_places.ns) (`BIVSIVIVIVIVIIV`, exit 0). The [link execution check](../../scripts/bootstrap/check-link-execution.sh) requires ordered Data values 23/50, print 51 and identical NSBs with host results 14/-28/28. Rust still owns the cursor, AST allocation, recursive pattern assembly, alias expansion, trait coherence, default method specialization, impl and extern declarations, individual attribute values, metadata parsing and validation, constraint checking and [project lowering](nuis-compiler-candidate-production.md#rebuilding-the-entry-handoff). Keep [live M2 image delivery](nuis-bootstrap-token-hex.md#live-image-delivery) and [window close during draw](nuis-bootstrap-showcase-window.md#live-window-comparison) as separate checks. |
| `nuisc/native-cpu-frame-dispatch` | active/60 | [Paired native windows](nuis-bootstrap-showcase-window.md#live-window-comparison) and independent batch launches verify physical completion and exact pixels. Correlate dispatch, State and failure without assuming a specific provider. |

Design note for `application-session/lifecycle-failure-resource-safety`:
the [SessionInput candidate ADR](nuis-session-input-async-snapshot-adr.md)
separates reads across suspension from authority to commit. Its acceptance
cases are not runtime evidence and do not change the score or selected task.

### 2026-12-23: Recovered Frames And Declaration Heads

On Apple Silicon, stage0 and each candidate recovered independent Metal
publications. Offline replay matched both frames and each recording's own
clock. A damaged second payload failed before open, while a different upload
from the prior P6 failed at the first dispatch. Omitting G failed at the
second dispatch, leaving only the original color delivery. Reopening with
G restored matched both installed frames and ticks. Keeping G but adding F
changed only the second storage binding. All four consumers replayed their
matching mirror control, rejected the unflipped stream after one color
delivery and recovered the original pair by omitting F.

Each lane also recorded color, gray and mirrored gray in one native session.
Only slot 11 changed at the first redraw, then only slot 7 at the second.
Each recording closed once at `Finish(3)`. Replay delivered every frame
exactly once with its original tick. On a shared equal-luma recording,
the last two frames had identical pixels but distinct ticks.

With U and a third Space, the original gray bindings and pixels returned
before a single `Finish(4)`. Each of the 18 recorded-key replays reproduced
all four original ticks. Removing only U left the fourth redraw in place
but stopped replay after three deliveries, even on the equal-luma input.

With a Space after each edit, G F U U and G F F U matched through the
fourth presentation. The last U kept the first path gray and restored the
mirror on the second. All 12 M2 recordings closed once at `Finish(5)`.
Across the three builds, 36 matching replays delivered five frames each;
36 crossed-key replays stopped after four. Even with identical gray pixels,
slot 7 distinguished the two histories.

After replacing the 197x93 P6 with a 93x197 P6 of the same byte length,
both paths sampled the portrait on frame 5. Frame 6 kept that input,
mirrored only on the second-flip path. All 12 Metal recordings closed
once at `Finish(6)` with 72 distinct ticks. With the replacement file
moved away, all 36 cross-build replays matched the six recorded ticks.
Omitting the attachment stopped after four deliveries; changing just
the keys stopped after five.

Inserting a [refused P6](nuis-artifact-file-publication-v1.md#replaying-a-refused-replacement)
after the portrait preserved assignment 5 in 12 more live windows. The
[Nuis state test](../../tools/nuisc/tests/ns_nova_application_session/reload_history.rs)
confirmed that the failed candidate left the previous bytes, completion,
frame index and undo slot intact. All 36 cross-build replays observed
the refusal between the fifth and sixth frames. A full key log missing
the refusal row now fails before open rather than delivering the sixth
frame early.

The [third document](nuis-artifact-file-publication-v1.md#third-document-after-refusal)
has the same dimensions and length as the portrait. It supplies both
remaining uploads after the refusal. The final U consumes no old edit on
the first path and restores only the mirror on the second. Twelve Metal
recordings and 36 cross-build replays require seven deliveries and one
`Finish(7)`, not an eighth draw for the rejected input.

These checks advance Shader bindings, not the number of physical backends.
The dependency order is unchanged. On the compiler track, [function heads](nuis-bootstrap-frontend-components.md#function-heads)
follow [module headers](nuis-bootstrap-frontend-components.md#module-headers)
as component 31. Each candidate matched 5,760 parser cases and 24 CLI
diagnostics. The native fixture wrote `F`, returned 42 and exposed three
benchmark entries. This step does not move metadata values, semantic
analysis or lowering into Nuis. Component 32 now decides the [shared declaration
head](nuis-bootstrap-frontend-components.md#nominal-heads) before structure
fields and enum variants. The same generation gate checks that each
compiler can unpack and run both programs produced by all three compilers
using only the compiled artifact (18 handoffs).
Component 33 reads [type aliases](nuis-bootstrap-frontend-components.md#type-alias-heads)
from `type` through `;`. The name precedes the doc-only check, which
precedes the two optional bound lists. The target uses the existing type
reader. The artifact check now covers the alias component and fixture
as well (18 additional handoffs). Component 34 reads [trait declarations](nuis-bootstrap-frontend-components.md#trait-declarations)
through the closing brace. It checks the header and method prefixes,
delegates parameters and result types, and distinguishes `;` from a
default body. Its two programs add 18 handoffs, bringing the total to 54.
Next, move `impl` heads and method lists without accepting declarations
that omit an implementation body.

### 2026-12-12: From Fixed Frames To Reflected Bindings

These scores rank unfinished contracts, not fractions of a product. The
application goal is unchanged. The [window-to-batch run](nuis-bootstrap-showcase-window.md#window-to-batch-handoff)
verified two compilers and two clients on **one** physical backend. A separate
[held redraw run](nuis-bootstrap-showcase-bindings.md#unix-upload-carriers) tested
the lifetime of the Unix upload carrier, not GPU memory reclamation.

At that checkpoint the actionable frontier began with Shader bindings (active/50), then
native CPU dispatch (active/60) and resource callbacks (active/95). The
lower-scored lifecycle node cannot start until the persistent session closes.
No dependency or selection rule changed. Preserve a common record of the
source region, binding identities, dispatch, completion, delivery and final
outcome before measuring sustained performance. The 32x24, 40x20 and 20x40
builds each use a fixed storage layout. None demonstrates dynamic texture resizing.

### Desktop Reproduction

To repeat the window check on an Apple Silicon Mac with a desktop session, run
`bash scripts/check-native-window-presentation.sh`. It builds the showcase in a
private temporary directory. Its first scenario sends redraw, ignored key,
then close, waiting for each acknowledgement. The installed bitmap and the sole Metal draw result
must both hash to `93b89f8a81019ec7`; the strict launcher must exit successfully.
No reference renderer or timer supplies the pixels. The check counts image
assignments, not macOS compositor refreshes. This is separate from the paired
offscreen `image` registration used for bootstrap comparison.

The window check also compares the ordered pool trace with each acknowledgement.
The [window reader](../../crates/yir-runtime-host/src/native_event_reply/window_sink.rs)
reserves one host RGBA8 slot before launch and again before sending each event.
A validated GPU completion allows delivery, **not** reuse. The slot returns once
the main thread has copied and accepted the displayed bitmap or finished draining
a late frame without installing it. A no-frame acknowledgement returns only its
own reservation. Close itself neither reserves nor returns a slot. Truncated or
invalid replies and rejected deliveries retire the reservation and end the reader.
Subsequent frames reuse the allocation when they fit its capacity.

The [Metal render adapter](../../tools/nsdb/provider-runners/metal_rgba8_render.m)
alternates **two device slots**, each with its own uniform buffer, storage
upload and RGBA8 target. The [worker](../../tools/nuisc/src/aot_c_shim_provider_worker_session.rs)
keeps the opted-in adapter alive for the lease, passing fresh descriptors per
request. It checks the executable identity and the sealed output on every draw.
An unconfirmed request is never retried. The slot is reusable only after
`MTLCommandBufferStatusCompleted` **and** synchronous texture readback into
independent output bytes. Window presentation, late-frame drain and Close
cannot return that device slot again. Matching lengths and extents reuse the
allocations, not their contents: uploads are rewritten and the target is cleared.

Once Metal schedules A, the CPU can allocate B's resources and encode its
render pass and fragment buffer bindings before waiting for A's completion.
Only the next verified request can claim B, write its pixels and uniform,
select the pipeline and issue a draw. A layout mismatch discards the unused
encoder. Close does the same without inventing a ticket or refund. The
strict callback still depends on the previous receipt: this overlaps GPU work
with CPU preparation, not two application callbacks or two submitted draws.

The desktop check poisons the spare uploads, rejects premature, wrong-slot,
stale and duplicate returns, then compares the pixels, order, slot generations
and return counters with the persisted Metal completions. Four redraws must
use A/B/A/B and return 2/2. Closing on draw one, two or three must return
1/0, 1/1 or 2/1. The third draw changes the marker before reusing A: its
late pixels must match the independent visible run while B stays installed.

Run `NUIS_REQUIRE_METAL_OVERLAP=1 bash scripts/check-native-window-presentation.sh`
to require a measured overlap. The probe intersects the CPU preparation
interval (uptime nanoseconds) with Metal's GPU start/end times on the same
host timebase. Only preparations consumed by the next draw count. This is
separate from the monotonic completion wire. Short draws can miss the CPU
interval; the ordinary lifecycle check reports that without claiming overlap.

With `bash scripts/check-native-window-presentation.sh --interactive`, the same
bundle opens a keyboard-driven window. Click the window to focus it; M or m
edits the marker without drawing, and Space renders the next checkerboard phase
with the selected marker. Command-S exports the displayed frame to a new PPM
through the presenter, without spending a session event. Closing the window discards unsent keys
and hides the view immediately. If a command is outstanding, the host validates
its acknowledgement without installing any late pixels, then sends one close
only if the outstanding callback succeeded.
The input budget is still the native protocol's 64 events (including the initial
redraw); reaching it closes the session. An idle window has no pending-command
deadline. This adapter does not cancel an already submitted GPU command.

The desktop check exercises that close race by relaunching the same binary
after moving the first launch's Metal result and pixels out of the bundle. It
injects AppKit key events through the window responder (not physical keyboard
input): A does nothing, Space starts a draw, another Space queues. Two close
requests arrive after the draw command is written but before its acknowledgement
is read. The M2 result is one Metal draw, one drained 160x120 frame, zero image
assignments and one close acknowledgement followed by successful process exit.
In the visible-first variant both builds retained the same first image object
through close. Each recorded two ordered Metal completions, one image assignment,
one drained second frame and one close acknowledgement. Installed and drained
RGBA8 bytes matched their respective Metal results and matched across builds;
the first and second frame hashes were `93b89f8a81019ec7` and `6596dae1f893a161`.
This orders host input against the **unconsumed reply**, not the physical GPU fence.

These are new scope-specific coordinates, not retroactive changes to the five
self-hosting preparation gates. `required = false` and `bootstrap_critical = false`
mean they are outside that historical prerequisite set; they are nevertheless
mandatory dependencies/goals of the declared mainline plan.

### 2026-11-27: Start One Native Frame (Historical)

At Git baseline `335e49bb` (beta-0.19.2), the working inventory covers 37
function coordinates across 10 architectures: 26 stable, one usable, three
active and seven early. These count declared scopes, not the percentage of the
engine implemented. Sustained performance and compiler ownership transfer
remain later goals; neither is an additional prerequisite for this frame.

The goal was `standard-library/ns-nova/interactive-image-workflow`.
The old graph gated the first native frame on *all* resource callbacks, and
Shader binding work on a complete persistent session. Another callback test
therefore kept winning even after the checked fixed-size canvas had a source-free
receipt. The issue was the dependency graph, not a change in module maturity.

The actionable frontier was native CPU frame dispatch (early/10), Shader
resource bindings (early/15), then native resource callbacks (active/95).
Start with one registered headless ns-nova event at a fixed extent. Record which
CPU route actually ran; compare output bytes, scalar State, event/completion
order and close outcome against embedded YIR on identical input. The two
existing witnesses are inputs to this comparison, not evidence that it passed.
If the frame exposes an unsupported callback, keep the failing application input
as the reproducer. Otherwise leave further callback permutations in its backlog.

Full session closure still requires frame dispatch **and** general callback
ownership; lifecycle failure remains downstream of that session. Shader
reflection can start independently, but remains required for interactive
closure. No score, device claim or bootstrap replacement authority changed.

The [2026-11-13 recalibration](nuis-development-tensor-recalibration-2026-11-13.md)
reviews all coordinates and separates the bounded compiler profile from application
closure. The change from active/99 to active/60 is a scope correction, not a loss of
verified functionality. A scalar-profile regression reopens its dependents.
The [short-circuit proof](nuis-native-resource-short-circuit-v1.md) is the
current resource boundary: checked mixed State, nested early returns and
nonempty then/else joins retain ownership, lexical i64 capture identities, complete State publication and
source-free delivery. Flat and nested i64/bool record helpers compose through checked,
allocation-free value returns while callers retain Bytes ownership. Projections
recursively check unselected siblings as well as the selected subtree. Boolean
validation flags retain exact predicate types, cleanup and nonpublishing errors.
Exact i64/bool value parameters compose through nested helper calls without
implicit integer coercion in native value calls.
Immutable bool declarations also cross guarded/tail resource outlines without
recomputing predicates or leaking branch-only bindings into the root continuation.
Same-kind bool shadows now preserve separate declaration identities and restore
enclosing values, without granting mixed-kind shadows or escaping writes.
Pure i64/bool helper calls now share the same closure and exact argument checks;
short-circuit initializers retain lazy RHS evaluation. Unoutlined resource RHS
reads fail explicitly instead of falling through to eager logical lowering.
The [resource proof ladder](nuis-native-session-proof-index.md#resource-session-ladder)
owns earlier acceptance scopes. Canonical negation in resource branch prefixes
now normalizes directly without separate locals. Nested conditional Buffer/Bytes
reads also use existing owned branch pairs and shared suffixes, with once-only
left snapshots and no identity continuation hops. Pure helper signatures and
owner partitions remain unchanged. Selected reads now feed exact scalar arguments
of pure scalar/record helpers. Logical bool arguments now retain left-to-right
snapshots and existing resource joins. Inlined conditional scalar returns now
admit `select` over two ready same-kind i64/bool values under an exact bool
predicate. Resource/record selection and implicit coercions remain rejected.
Comparison/XOR wrappers now retain ordered eager operands and guarded inner
short-circuit reads, without extending resource signatures or closure limits.
Direct i64 initializers containing these resource short-circuit arguments now
reuse the same guarded regions, exact result typing and ordered snapshots.
Direct inline resource-bearing bool conditions now use one internal snapshot
through that same declaration path, preserving both arms and the shared suffix.
Returned mixed-State i64 fields now share ordered snapshots, including earlier
Bytes copies/moves and terminal cleanup bindings. Direct checked Err code
expressions now use the same guarded i64 path, including borrowed-only callbacks.
Borrowed `buffer_len` now composes through that same path with exact `ref Buffer`
admission. Helper-returned value-record locals now retain their nominal binding
after ordered scalar argument snapshots. Nested record literal locals now stage
their scalar leaves in source order with independent bounded native value admission.
Record-valued helper fields now use once-only value materialization followed by
scalar snapshots. Previously bound record fields before later resource logic now
use a separate block-local type table and exact nominal projection proof. Rebinding
and control-flow boundaries invalidate availability; record captures are unchanged.
Prior record fields after earlier lazy fields now use shared safe scalar
projections without hoisting calls, reads or arithmetic. Local-record scalar
operands now compose inside bounded record constructors with the same snapshot
cache and selected-only reads. Standalone bool/i64 declarations now reuse that
proof while retaining declaration identity and one-time requeueing. Direct resource
conditions now share exact scalar projections without rewriting either arm or the
suffix; registered error returns stay guarded without held Bytes. Directly returned
State fields using local-record operands now retain field-order ownership checks.
Checked Err codes now reuse the block-local proof before terminal cleanup.
Terminal checked errors and checked mixed-State returns now carry only needed scalar
leaves across a preceding resource guard. Index and value may both guard
resource reads and finish in source order before one buffer write. One
[projected i64 readback](nuis-native-resource-short-circuit-v1.md#projected-readback-after-a-guarded-store)
can use an earlier record field after the writes. The read stays at its
declaration. Two successive readback locals remain outside the proof.
Scalar selection alone does not make eager evaluation safe.
Capture/closure bounds and the active/95 score remain unchanged.
The original early/10 frame score is superseded by the December review above.

Repository maintenance records its scope in the [hygiene log](../repo-cleanup-candidates.md)
and [architecture audit](../repo-architecture-audit.md#2026-12-21-maintenance).
Reorganizing entrypoints or reclaiming build outputs does not advance any
coordinate. Compare complete cell values and rerun drift checks; a clean drift
result verifies evidence consistency, not fresh runtime or hardware acceptance.

The [guarded byte comparison follow-up](../repo-architecture-audit.md#guarded-byte-comparisons)
restores four existing compiler checks. A skipped prefix or suffix test now
performs no external comparison; a selected test reads the current window once.
The [execution checks](../../tools/nuisc/tests/memory_compile/byte_guards.rs)
cover YIR and native host code, not a general relaxation of effectful RHS
lowering or a new hardware acceptance point. Scores are unchanged.

## Historical Checkpoints

The following dated development trail retains earlier scores and next actions.
They are not the current task card; consult the live plan and recalibration above.

The new [host cancellation boundary](nuis-yir-application-cancellation-v1.md)
does not raise this coordinate's score or close resource safety. One cancellation
ticket distinguishes admission from release of worker-owned host state; provider
retirement is not inferred from socket Drop. The registered window and C ABI
now forward that independent ticket without manufacturing any terminal outcome
or parent delivery, including after rejected window calls. Tickets can outlive
their window; typed late faults are delivered without mutating old snapshots.
The packaged host now admits `--window-cancel-after-events` with an explicit
event script and no parent. Live Metal/replay regressions verify no implicit close,
Finish, outcome or success; pending/lost receipts have generated-host tests.
Opt-in cancellation now reaches the packaged script through a declared capability
and a typed non-success launcher result. The shared policy rejects Finish under
drain intent before publication and never derives retirement from an exit code.
Without the option, EOF remains an incomplete live provider
lifecycle, not success. Provider sessions depend on the three-operation
`ScopeAdmission` interface (checkpoint, finalization and abandonment admission),
not on the concrete cancellation controller. Static policy-substitution tests
preserve the lifecycle gate. The generic ticket C ABI has no window, concrete
pump/controller or provider dependency; window adapters must not inherit provider
internals or merge parent outcome authority with resource retirement.

The [persistent session boundary](nuis-yir-application-session-v1.md) now calls
explicit compiled Nuis helpers in one execution context. It preserves scalar
aggregate state and provider clock frontiers between separate host calls, drains
per-call frames, and bounds close to one attempt. A second integration path now
uses one real Metal worker through one admitted IPC connection for two independent
events, validates every image pixel, and reproduces both events through replay.
Static `application_sessions` declarations now retain host-call helper roots,
survive canonical YIR/binary embedding and select the scoped session by ID. The
shared YIR contract rejects signature drift before provider connection; changing
the registration also changes source identity and invalidates old replay.
The owned event pump now keeps this registered scope in one worker across host
deliveries. Nonblocking admission/polling allows only one outstanding operation,
including an unconsumed reply; close success waits for the provider acknowledgement.
Protocol tests exercise delayed replies, failures, abandonment and unchanged
dispatch budgets, while the Metal test verifies both image deliveries and replay
through the owned handle. The explicit `--window-session ID` route now consumes
that handle inside the compiled AppKit process, bypassing native main and the
whole-module timer. Its queued logical input regression checks initial redraw,
space/Unicode input, two exact Metal images, one worker and confirmed close; the
production `run-artifact` frontdoor is included. The default legacy preview is
unchanged. Recovery, general interactive/parent cancellation
and resource retirement remain open. Shared YIR budget accounting now rejects replay exhaustion
before device effects, bounds manifest/payload reads before allocation, and
preserves old replay evidence when a replacement fails validation. Tests cover
exact limits and sparse oversized files without allocating full replay payloads.
Supervised Unix IPC now separates idle waiting from a whole-request deadline:
the first byte starts one 120-second budget for prefix/header/uploads, while
quiet intervals do not reconnect, advance clocks or consume dispatches. EOF and
supervisor shutdown wake the wait. A shortened-deadline live Metal test crosses
idle gaps before independent draws and finish with one worker, exact pixels and
monotonic clocks; transport tests reject partial-message stalls. IPC v4 retains
these deadlines and budgets while changing rejection framing.

[Window profile v3](nuis-yir-window-session-v3.md) now carries a shared requested,
event-failed or host-failed close intent into Nuis. Std cleanup preserves failed
status and accepted frame identity. The pump separately reports cleanup completion
and lifecycle success; host failure is latched before cleanup, and late Finish
failure never repeats it. A compiled-window injected provider failure completes
one Nuis cleanup while retaining failure and previous replay files. Protocol tests
also reject the 257th dispatch without losing the last state. The supervisor
allows a latched five-second cleanup grace; a stricter total child deadline still
wins. This is not recovery, resource retirement or a live full-budget soak test.
Producer-observed failure categories now cross the executor's String diagnostic
boundary through a scope-owned first-failure latch, not text matching or global
state. Nuis retains the category in its application state. The compiled window
also consumes two saved frames then rejects a third draw with `ReplayExhausted`;
there is no substitute frame, successful exit or replacement replay evidence.
Tests distinguish local dispatch limits, peer rejection, disconnect and result
drift; simultaneous event/cleanup errors keep both diagnostics and the first kind.
Late Finish is visible to the host without repeating Nuis close.
[IPC v4](nuis-yir-provider-runtime-ipc-v4.md) now admits producer-owned rejection
phase, sequence and code before delivery. Remote budget, execution and
finalization are distinct; incorrect phase/sequence is a contract failure, and
unknown/legacy framing is rejected. Provider-close failure cannot overwrite an
earlier execution fault or produce a successful acknowledgement. The compiled
window's injected request-reader failure now reaches Nuis as `ProviderExchange`,
not a text-only rejection. Exchange errors still group I/O and framing, and
execution errors do not identify hardware-specific causes.
The independent [outcome v1](nuis-yir-application-outcome-v1.md) now exposes a
stable status/cleanup/failure snapshot without changing the old Nuis state.
A protocol-injected late Finish from the compiled image reaches a compiled Nuis
parent that was already open and had accepted an earlier event. Explicit
outcome-delivery-v1 consumes one owned attempt under scoped function/node fuel;
no new context, child capability transfer or automatic retry occurs. Native
execution checks the Nuis reducer too. The runtime/FFI getters remain readonly.
The explicit [packaged parent profile](nuis-yir-application-outcome-pump-v1.md)
now runs that handoff on an independent worker, initialized from callback roots
before the child. Real Metal and compiled failure/replay cases retain one device
worker, one parent delivery/cleanup, and failed child exit despite parent success.
`active/86` is not an engine-completion percentage: multi-child routing,
general cancellation/provider retirement, long-duration soak and transactional publication
remain open. Fuel does not preempt provider-private work, blocking FFI or devices;
do not replace explicit delivery with an unchecked post-close child callback.

## Validation And Scope

The [provider-session drain boundary](nuis-yir-provider-session-drain-v1.md) now
has target/count-bound terminal messages and a provider-owned close-before-receipt
path. Drained and Finished are separate outcomes; cancelled work cannot replace
successful replay. The selected session coordinate remains `active/86`: opt-in
host-library pump/window/C ABI tickets now request drain only at a validated
frontier, retain first faults and expose independent provider status/count.
Compiled Nuis callbacks plus registered Metal verify zero/two-frame cancellation,
worker-image removal and old replay preservation. Replay is only an observation,
not device retirement. Capability-gated packaged-host drain and a typed non-success
launcher result now have one/two-frame compiled Metal evidence, including
unchanged success evidence, pre-publication Finish rejection and replay-only exit 1.
Terminal types and launch policy are platform-neutral; AppKit only forwards the
ticket and common receipt-to-exit classification. The
[headless scalar-script entry](nuis-yir-application-scalar-script-v1.md) now reuses
the common pump without WindowSession or AppKit. Compiled protocol tests and M2
Metal verify stateful events, exact frame hashes, Finish/drain separation and
unchanged old evidence. Ordinary build/run-artifact now select the headless profile,
bind capabilities and YIR to the verified image, isolate explicit build selections
in cache and reuse the same provider lifecycle. Headless builds now stop at an
explicit verified-YIR checkpoint without CPU LLVM generation or dummy intermediates.
The v2 bounded inputs preserve the complete compiler-stage handoff through artifact
relocation. Manifest-selected check/dump, benchmark/binding inspection and workflow
JSON now select verified YIR before codegen, report LLVM as `not_requested` with
no fabricated byte count, and retain default native errors. Command regressions
cover directory/manifest inputs, dump roundtrips and rejected invalid inputs;
semantic inspection is not executable or provider evidence. The score remains
`active/86`: bounded Buffer-writing application callbacks now reuse private
helpers and the existing scoped-call loop contract. The registered CPU executor
performs actual helper calls under shared fuel. Memory-operation effect edges
prevent reads from preceding writes, including nested expressions, and helper
returns retain their effects. Native `load_at`/`store_at` require length metadata
and trap on invalid accesses. Reference/native tests and repeated application events
cover strict unit-step loops, ordered reads/writes, zero/one/descending iteration,
declaration-order independence and fail-closed unsupported bodies. PixelMagic's
checkerboard generator now uses this loop with checked scalar division/remainder.
Both constant evaluators retain invalid arithmetic rather than panicking; native
scalar integer operations trap on zero divisors and signed division overflow.
The [CLI integration](../../tools/nuis/tests/headless_image_loop.rs) now builds
the ordinary image project, runs two actual M2 Metal frames, compares every output
byte with direct-session replay and rejects executable/YIR or callback-argument
drift before application effects. Packaged replay exhaustion cannot close or publish
success. Separate native/reference tests compare all generated pixels, including
partial and empty regions. PixelMagic now writes colors through explicit `if`/`else`.
Branch-local reads, writes and nested conditions use private guarded functions,
one-time condition snapshots and the same shared callback fuel. Untaken invalid
accesses or arithmetic are not evaluated; selected invalid operations still fail.
Unused checked arithmetic survives dead-binding elimination and reordered YIR
declarations cannot skip it. Source-level scalar helper composition now admits
synchronous `i64`/`bool` bodies after transitive type/effect checks
and iterative acyclic dependency admission. Only reachable helpers become real
ordered YIR calls; Buffer-read arguments remain inside the current iteration and
selected branch. PixelMagic composes private coordinate and color helpers on this
path; imported helpers retain owner-local signatures without exposing their
private declarations to consumers or sibling modules. Source helpers now admit
nested statement `if`/`else` and early returns through typed guarded blocks and
shared fallthrough continuations. Unselected branch computation stays behind its
guard, source-call arguments still evaluate at entry, and function-local returns
do not escape into the caller. Scope, trap, shared-fuel and linear-growth regressions
accompany the same native/reference pixel and M2 packaged image checks.
Multiple explicit i64 accumulators now survive Buffer-writing iterations, including
zero trips, source-order rebinding, ordered reads and scalar helper control flow.
CPU and LLVM share layout validation and return LoopState fields without an
image-specific executor path. Native returns currently allocate/release an aggregate
per iteration and multi-state branch return. PixelMagic's fill-and-statistics API checks real scalar result
composition with its existing red-count/boolean wrappers; native/reference tests
compare pixels, red counts and packed-pixel sums.
The carried image passes ordinary M2 build/run-artifact again, retaining both exact
Metal frames, direct-session byte parity and failure-preserved replay evidence.
Branch-local scalar carry updates now preserve untaken seeds, snapshot conditions
once and compose nested/repeated updates in source order. PixelMagic counts red
pixels inside the matching write arm. The 32-branch growth regression also exposed
unbounded reverse substitution in pure-helper collection; body preflight and a
bounded expression-inlining analysis prevent that expansion without a source branch limit.
The branch-carry generator also passes the real M2 packaged workflow: both Metal
frames retain exact bytes, the counting call stays inside its guarded branch, and
pre-effect drift rejection plus failure-preserved replay remain intact. A warm-cache
development run of the 32-branch compilation/reference/native regression took 2.71
seconds with about 65 MiB peak RSS; this is a local measurement, not a general memory bound.
Nested bounded Buffer-writing loops now compose recursively with independent
counters and scalar carries, guarded child bounds, protected ancestor headers and
shared callback fuel. Eight native/reference regressions cover zero/descending
trips, reset/persistent counters, branch-visible locals, ordered traps and an
eight-level/four-sibling helper-growth case. This exposed stale NIR literals after
branch joins; join invalidation and enclosing-block liveness preserve outgoing state.
PixelMagic now uses clamped row/pixel loops instead of a flat pixel loop.
The nested generator passes ordinary M2 build/run-artifact: packaged row functions
retain their inner pixel loops and real source helper calls. Both 76,800-byte Metal
frames match direct-session bytes; argument/binary/YIR rejection happens before
effects, and exhausted replay preserves the previous stream. Packaged CPU callbacks
still execute embedded YIR, not a fully native callback ABI.
Guarded `continue` now skips each iteration's remaining suffix through existing
guarded functions, preserving earlier writes and scalar carry changes. The source
path must explicitly perform the matching unit step; the loop driver executes it
once. Loop-local control flags reset per iteration and never enter application state.
Nine reference/native and session regressions cover nested scope, signed boundary
steps, skipped traps and bounds, shared fuel, rejected updates and 32-guard linear
helper growth. PixelMagic exercises this path after red writes and statistics.
The continue-based generator passes ordinary M2 headless build/run-artifact. Its
guarded red branch returns both statistics plus private control state; both
76,800-byte Metal frames match the independent pixel oracle and direct-session
replay. Pre-effect identity rejection and exhausted-replay preservation still pass.
Guarded `break` now returns a private i64 control slot through the shared scoped-call
contract. CPU registered execution and LLVM exit before stepping, preserving all
prefix writes/carries. Eleven reference/native and session regression families cover
nested scope, mixed explicit-step continue, skipped traps and child bounds, zero trips,
malformed seed/return controls, GLM dependencies, reordered declarations and private
names with linear helper growth. A trillion-iteration bound exits on its third
invocation within 1000 shared fuel; exhaustion still preserves prior application state.
Partial helper lowering also honors its declared result and traps if that result
is unavailable, rather than returning an unrelated scalar as an aggregate pointer.
The malformed-return regression covers this native function-lane drift separately.
PixelMagic `recolor_run` now replaces only the matching prefix of a bounded range.
Twenty-two native/reference cases check stop index, write count, checksum, untouched
suffixes, empty ranges and invalid inputs. The image app marks four first-row pixels
green and checks all three statistics before GPU submission. Ordinary M2 headless
build/run-artifact now retains and executes the break action: two real Metal frames
include the expected magenta marker and match every direct-session replay byte.
Replay confirms five helper invocations, stop index 4 and exactly four marker writes
per callback. Pre-effect argument/binary/YIR rejection and exhausted-replay evidence
preservation still pass. The score remains `active/86`; next is explicit native
application-session host integration, while retaining this packaged break proof.
This is not fully native CPU callbacks, arbitrary loop support or a
complete memory-safety proof.
The default-AOT image regression now passes its LLVM checkpoint and real Metal
export without changing packaging mode. Guarded and two-arm owned-Bytes cleanup
returns validate and pack the declared aggregate layout. Native/reference tests
cover nested fields, both paths, reordered declarations and zero live native Bytes;
layout drift and directly known dropped-Bytes aliases reject before cleanup.
The compiler records two terminal branches as a returned result, while registered
function-exit hooks replace CPU operation-name dispatch in the generic executor.
Other aggregate early-return operations remain incomplete. The compiled host still
executes embedded YIR callbacks, so native dispatch of that full callback graph is not yet proven.
An isolated [static scalar bridge](nuis-native-scalar-session-bridge-v1.md) now has
native registered open/event/close execution evidence. It validates signatures and
slot encodings, preserves nested state and floating bits, supports in-place state,
and rejects incomplete native value materialization. Native/reference tests include
early return, reordering, invalid-input nonentry and the 64-slot boundary. Floating
parameter lowering now recognizes typed bindings without integer fallback conversion.
The real packer now explicitly selects a static native scalar host. It shares the
existing session phase/failure policy, preserves last accepted state after failure,
closes at most once, rejects reference fuel before native entry, and admits the
complete bound YIR graph before open. Production-host native/reference parity,
fault injection without fallback and stale-object rejection now have regressions.
Shared scalar transport lives in YIR core, not LLVM-dependent runtime code.
This is not the compiled image host's dispatch path. Ordinary `nuis build/run-artifact`
profile selection remains next; helper calls, loops, resources and providers remain
outside the native scalar profile.
Compound-condition `while` lowering now selects recursive descriptors,
normalizes linear carries consistently and deduplicates shared effect inputs.
CPU-owned cooperative execution replaces trace-only loop results; generic YIR
function calls and resumes share invocation fuel. Thirty-six synchronous/asynchronous
scalar-loop cases agree between reference execution and native M2 binaries, with
registered callback coverage for both `&&` and `||`. This covers bounded integer
induction and add/keep carries, not arbitrary loop bodies or every carry descriptor.
Linux hardware execution is unverified and Windows transport remains missing;
no cross-session reuse permission or general device
cancellation follows from this bounded boundary.

Each cell separates existing `evidence`, the next action, baseline validation
commands, and the new `expected_artifact`. Passing an existing three-frame test
does not establish persistent state, sustained performance, or compiler ownership.
New acceptance tests must exist and execute before a cell can be closed.

Use `nuis dev-tensor --json` to inspect the plan and task card, and
`cargo test -p nuis --bin nuis dev_tensor -j 1 -- --test-threads=1` to check
selection, malformed plans, dependency regressions, hierarchy, coverage and drift.
Pattern drift checks bind declarations; they are not substitutes for runtime
or device execution tests.

Development policy and module-migration boundaries are described in
[the application-led roadmap](../versioning/nuis-beta-0.11-application-led-mainline.md).
