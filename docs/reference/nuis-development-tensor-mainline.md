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
| `ns-nova/persistent-application-session` | active/60 | Bounded native scalar and embedded-YIR application evidence exists; complete native resource callbacks, frames and lifecycle acceptance remain open. |
| `nuisc/native-scalar-record-session-profile` | stable/100 | Closed admitted scalar/value-record profile only, including direct-return and source-free delivery; not owned resources or arbitrary control. |
| `nuisc/native-resource-session-callbacks` | active/95 | Checked Result callbacks preserve ownership across paired joins; explicit/inferred/aliased i64 shadows have lexical identities and source-free delivery. Record helper calls, captured writes, arbitrary layouts, windows and provider completion remain open. |
| `application-session/lifecycle-failure-resource-safety` | early/0 | Scalar-state failed cleanup is tested, but cancellation, resize and in-flight close must still account for owned resource capabilities. |
| `shader/shader-resource-bindings` | early/15 | Image and parameter bindings execute through registered, reflected resource contracts. |
| `ns-nova/interactive-image-workflow` | early/0 | Both M2 builds pan and zoom with explicit redraw. Command-S saves the installed 160x120 frame; Command-E exports a selected 80x60 source crop before redraw. Two interior/edge P6 files matched every original RGB byte, with no overwrite or extra draw. Opening each actual crop in a fresh window reproduced the selected pixels in a single draw (four windows across both compilers). One edited window per lane switched full/compact/full: seven displayed images and saves matched, and two malformed inputs preserved the committed document and selection. F now mirrors the sampled preview on explicit redraw. Six frame/save comparisons per lane matched; source exports were unchanged. Both lanes now apply selectable grayscale in the inline shader, preserving color source exports and exact save timing. The numeric threshold also passes: 127/128/129 source controls prove the inclusive cutoff, and raw exports stay in color. Each lane then matched thirteen frames, sixteen saves and six source exports across one-step undo. Saving before Space kept the installed image; Space restored cutoff 129 and a second undo was a no-op. A headless native CPU client now imports the same PixelMagic edits as the window. Both compilers passed its threshold and no-redo checks. Both strict scripted runs now export the same restored-threshold P6 as the window save in one draw; RGBA matches the source-coordinate oracle. Truncated P6 draws nothing and leaves no export. The separate Nuis batch entry now accepts named threshold, undo and render commands. Both cold builds produced the same single-draw RGBA and P6 as the restored window. Both independently built M2 batches delivered two distinct P6s on one connection; truncated middle and final replacements produced no file, and both accepted outputs still matched their controls. Both cold-built M2 batches now rendered a selected full-size source, a different compact source and the original at full view. All three P6s matched independent pixels; the reference state check kept filter and undo across the compact reset and preserved the old crop on truncation. Both cold M2 batches now accept zoom=1 (full) and zoom=2 (centered). Six explicit renders matched their own source-derived pixels; compact zoom, repeated selection and the final edit before close never drew. A staged edit with no presentation left the original off-center view intact. Both cold-built M2 batches panned to (53,23), (80,0) and (0,60). Nine explicit renders matched source-derived pixels, with no frame on pan. Signed i64 extremes clamped; full and compact views ignored pan. On both M2 compilers, scripted source exports matched the original 80x60 RGB crops at (53,23) and the clamped edge (80,0) before redraw. In a one-draw session, a later pan changed the crop but not the last presented P6; a 1x query created no file. Both cold M2 batches lost Closed(1) after a verified draw: neither P6 appeared (exit 87). Reopening the same bundle and paths published the raw crop and the sole preview on fresh Metal completion. After a one-draw session, both M2 bundles reopened without clearing provider results. Two pan edits exported only the original 80x60 RGB at (67,17), with no draw or delivered frame and a successful Finish(0). The separate Nuis crop registration reuses batch_open, pan_view and reload_close. On M2 both cold-built binaries exported the original 80x60 RGB at (67,17) via the normal launcher and as standalone executables with no provider or replay. On M2 each compiler's standalone crop exported the 80x60 P6 without a provider. Its paired batch opened that exact file and produced one color preview matching the original source at (67,17), with no intermediate re-encoding. Each M2 lane exported two original regions at (67,17) and (13,41) without a provider, then rendered their P6s in order in one batch. Both saved previews matched their own original source pixels. A 197x93 P6 was validated from its header; each lane exported the exact bottom-right 80x60 at (117,33) without a draw, and refused mismatched width or height without writing a file. Both M2 batch bundles directly opened the same 197x93 RGB8 original at 1x. Each delivered its predicted full-view preview once and closed successfully without a crop or reference replay. The same batch session then accepted landscape and portrait P6s with byte-identical RGB rasters: both M2 lanes delivered and saved the correct previews in order, with no crop or reconnect. Both M2 batch lanes kept the session open after committing the portrait. The 2x center (6,68) and clamped edge (13,137) exported exact 80x60 RGB rows before redraw; viewport edits did not present or alter the displayed frame. An output-only render event saved the current input's frame after Finish, while capturing a non-drawing edit reported no frame and produced no stale file. Both cold M2 builds resized the portrait selection to 37x109, exported exact source rows at (6,68) and (56,88), and preserved it through two invalid size edits. Seven edits drew nothing; one explicit render delivered one pixel-checked Metal frame and Finish(1). The two M2 crop executables opened a 37x109 selection on a 63x141 source without a provider, exported the exact RGB rows at (26,32), and refused an out-of-bounds reopen without publishing stale output. Their batch executables each rendered the exported P6 once. Both cold M2 reload windows exported the pending 64x76 selection at (38,26) while saving the installed full view. Four edit keys drew nothing; Space installed the selected pixels, followed by Finish(2). In the extended paired run the 64x76 crop kept its size, moving only X on a 90x139 replacement and only Y on a 143x89 replacement. Staging still exported the old region; a truncated input changed neither the installed image nor the committed RGB rows. On a 63x141 full view, both cold M2 reload windows kept Z inactive and used C to export exact 31x70 source rows at (16,35) before redraw. Saving still returned the full image until Space. Both M2 windows fine-edited (16,35;31x70) to (17,34;30x71). Four keys triggered no draw. The raw export used the new rows before Space, while saving still returned the previous preview. Both M2 lanes reopened the actual 30x71 fine export in the same window. The staged save and source rows still matched the one-pixel neighbor, then Space installed the exported file as a full document without a selection. A new 15x35 export matched (24,52) in the original. Both M2 windows staged a 30x71 crop in memory, then panned without changing the captured rows. One Space reproduced the file-reopen pixels and cleared the selection. Reselecting exported the original (24,52) region, without an intermediate document file. Both M2 windows closed with a staged 30x71 crop redraw outstanding. The pending save and sole installed image stayed full-size; only the drain contained the captured (17,34) pixels, not the panned neighbor. Next: verify provider rejection of an in-memory crop redraw during close. |
| `ns-nova/sustained-runtime-performance` | early/0 | Repeatable cold/warm and sustained measurements with semantic and resource checks. |
| `bootstrap/compiler-component-ownership-transfer` | early/70 | Nine [native frontend components](nuis-bootstrap-token-hex.md#seed-the-next-generation); both generations exercise cold handoffs and a CLI with exactly one selected RHS write. For strict image, both generations match stage0 at build time. On [live M2 Metal](nuis-bootstrap-token-hex.md#live-image-delivery), stage0 and one seeded candidate each delivered two pixel-checked frames with matching Nuis state. The same compiler pair passed the separate window check; neither result transfers AST ownership. |
| `nuisc/native-cpu-frame-dispatch` | early/10 | [Independent stage0 and candidate reload windows](nuis-bootstrap-token-hex.md#live-window-comparison) agree on M2. Closing during a replacement retains the first image and its saved PPM. A valid reply drains only the replacement and closes once; a real provider refusal exits 83, a one-byte-short payload exits 87, and a complete frame with a damaged tag or replayed first fence exits 88. None of the failures retries, drains, publishes partial output or acknowledges close. Both lanes agree on explicit pan/zoom redraws and saves. Both cold builds also answered a bounded source export query from committed State and input, without invoking the renderer. Both lanes now reopen their actual 80x60 exports with one dispatch, one installed frame and Finish. Each lane also stayed on one provider connection across mixed-size replacement: seven draws and Finish 7, neither bad file drew, and ordinary redraws reused the prior source. Both native reload builds also carry a Nuis-owned flip through the sampling loop: no F/f dispatch and mirrored RGB with unchanged screen-space alpha. The editable grayscale bit now travels through Data to fragment uniform 2. Both lanes matched all six native frames and retained the same storage upload across each color toggle. Both compilers now send the editable cutoff through uniform y: eleven native frames per lane, fixed storage identity on threshold redraw and a byte-exact equality boundary. Undo now restores the prior four uniform words on explicit redraw without changing the storage upload; both windows issued thirteen dispatches and Finish 13. Both compilers also cold-built the callback against the imported edit model with identical LLVM and handoffs. The scripted export of the same edited input has one dispatch and Finish 1 per lane, with byte-identical draw arguments and output to the corresponding window frame. Both semantic batch registrations match the window's draw arguments and payload without calling its key handler, and reject an unknown command before connecting. Both M2 batch lanes kept connect/dispatch 0/dispatch 1/Finish 2 for both an all-valid and an interleaved malformed-input sequence. Per-event exports matched the window color control and solid-image oracle. The mixed-size native batch gate now verifies three distinct slot-3 upload hashes, unchanged threshold uniform bytes and every Metal RGBA byte per compiler, with one connect, dispatches 0/1/2 and Finish 3. Both M2 compiler lanes matched six Metal payloads, upload hashes and threshold uniforms across explicit viewport edits, with dispatches 0..5 and Finish 6. In a second launch a refused staged zoom produced no file; the next draw alone exported the original off-center pixels and finished at 1. Each M2 lane issued dispatches 0..8 and Finish 9. All nine Metal payloads, slot-3 upload hashes and threshold uniforms matched the coordinate oracle. In the separate refused-edit run only the original off-center frame was exported (one dispatch and Finish 1). Ordered raw source queries added no event callback or dispatch. Both one-draw sessions exported different source rows across a pan while preserving the sole Metal presentation (dispatch 0, Finish 1). An unselected export was reported separately from a refused document. A test-only adapter dropped the genuine Closed(1) after provider finalization. Both lanes reported transport interruption (87) without publishing either path; the ordinary launcher repeated the same script, with one new physical completion and byte-exact outputs. Both cold-built strict batches reopened over an existing Metal frame, made exactly connect and Finish(0), delivered no frame, and left the previous result stream and RGBA bytes unchanged. The same showcase lowered crop without draw authority and batch with it. Both stage0 and candidate exported identical selected source rows without provider IPC, while their direct batch entries rejected missing provider before open. For stage0 and candidate, the forwarded slot-3 upload matched all 3072 expected bytes from the original image. One Metal dispatch returned the predicted 160x120 RGBA and presented P6, followed by Finish(1). Two consecutive dispatches on one connection had distinct byte-exact slot-3 uploads, fresh ordered Metal receipts and matching per-event delivered and saved frames in both cold-built lanes; Finish(2) succeeded. Both cold builds uploaded all 3072 predicted slot-3 bytes from a 197x93 original's bottom-right selection, matched every Metal RGBA and presented P6 byte, and closed after one dispatch with Finish(1). A direct full-view render of the 197x93 original in each cold-built batch matched independently sampled 32x24 slot-3 bytes, the entire physical Metal RGBA and delivered P6, with one draw, one delivery and Finish(1). Each M2 lane dispatched twice on one connection for equal-length 197x93 and 93x197 full views. The 591- and 279-byte row strides produced distinct, byte-exact 32x24 uploads, ordered physical completions and matching Metal and delivered pixels; Finish(2) succeeded. Both lanes matched all three ordered Metal uploads, device RGBA and delivered P6s while editing the committed portrait. Zoom and two pans had no draw or presentation, the explicit redraw sampled (13,137) at portrait stride, and the sole connection ended with Finish(3). On the 37x109 selection at (56,88), both cold builds matched the 3072-byte slot-3 upload (0xa51bc85df00f24d9), Metal readback and presented P6, with one dispatch and Finish(1). In both cold M2 lanes, a source-only crop produced a 37x109 P6 from a 63x141 original. Each strict batch matched the original-coordinate slot-3 upload (0x0b4a998549550429), Metal RGBA and delivered P6 with one dispatch and Finish(1). Both strict reload windows matched the full and 64x76 slot-3 digests, device RGBA and installed pixels. Pending size edits neither dispatched nor delivered a frame; the explicit redraw ended the two-draw session with Finish(2). In the extended gate each strict window moved (38,26) to (26,26) and then (26,13) on valid replacements. A malformed replacement delivered nothing. Four installed RGBA images and ordered physical completions matched, ending at Finish(4). Both bundles reopened on a 63x141 document, matched the installed full view and the 31x70 crop sampled at (16,35) (slot 3 0x6c8ccb0a94f89535), and closed at Finish(2). C issued no dispatch; the physical completions were newer than the previous session. In the expanded session, one-pixel pan and resize changed both origin coordinates and both dimensions without a dispatch. The third installed frame and its slot-3 upload matched the edited source after Space; Finish(3) closed both lanes. On each M2 build, a redraw of the neighboring selection preceded staging the exported 30x71 file. Committing it delivered the fifth physically completed frame on the same connection, cleared the old selection and matched all original-region pixels. Selecting again dispatched nothing; Finish(5). Both strict M2 runs consumed the selected source snapshot once. A one-draw replacement reproduced the file-reopen control (Finish(2) including the initial draw). A no-frame apply discarded both proposed state and input and never retried (Finish(0)). Both cold M2 builds held the decoded in-memory apply dispatch until close intent, discarded a queued redraw and drained one fresh Metal completion. The saved and installed original stayed unchanged; one close ack and Finish(2) followed two close gestures. Next: distinguish a refused staged-source redraw from a successful drain on close. |

To repeat the window check on an Apple Silicon Mac with a desktop session, run
`bash scripts/check-native-window-presentation.sh`. It builds the showcase in a
private temporary directory. Its first scenario sends redraw, ignored key,
then close, waiting for each acknowledgement. The installed bitmap and the sole Metal draw result
must both hash to `93b89f8a81019ec7`; the strict launcher must exit successfully.
No reference renderer or timer supplies the pixels. The check counts image
assignments, not macOS compositor refreshes. This is separate from the paired
offscreen `image` registration used for bootstrap comparison.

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

### 2026-11-27: Start One Native Frame

At Git baseline `335e49bb` (beta-0.19.2), the working inventory covers 37
function coordinates across 10 architectures: 26 stable, one usable, three
active and seven early. These count declared scopes, not the percentage of the
engine implemented. Sustained performance and compiler ownership transfer
remain later goals; neither is an additional prerequisite for this frame.

The current goal is `standard-library/ns-nova/interactive-image-workflow`.
The old graph gated the first native frame on *all* resource callbacks, and
Shader binding work on a complete persistent session. Another callback test
therefore kept winning even after the checked fixed-size canvas had a source-free
receipt. The issue was the dependency graph, not a change in module maturity.

The actionable frontier is native CPU frame dispatch (early/10), Shader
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
resource reads; they finish in source order before one buffer write. A separate
readback declaration using the prior record is not covered. Scalar
selection alone does not make eager evaluation safe.
Capture/closure bounds and the active/95 score remain unchanged.
Interactive frame dispatch retains early/10.

Repository maintenance records its scope in the [hygiene log](../repo-cleanup-candidates.md).
Reorganizing entrypoints or reclaiming build outputs does not advance any
coordinate. Compare complete cell values and rerun drift checks; a clean drift
result verifies evidence consistency, not fresh runtime or hardware acceptance.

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
