# Nuis Development Tensor

This lightweight model describes current system progress without flattening
everything into one vague roadmap list.

## Model

The development tensor is a 3-axis progress model:

* `architecture`
  the broad system layer or design lane
* `module`
  the concrete repository/tool/package area carrying the work
* `function`
  the user-visible or toolchain-visible capability being matured

Each tensor cell carries:

* `status`
  protocol-owned maturity label. In `dev-tensor-status-v1`, valid values are
  `stable`, `usable`, `active`, and `early`
* `progress`
  scope-specific triage score from `0` to `100`, not a project completion percentage
* `bootstrap_critical`
  whether Nuis should treat this cell as important before self-hosting
* `closure_role`
  the role this cell plays in the compiler/toolchain/runtime closure
* `evidence`
  the current proof anchor, usually tests, frontdoor fields, docs, or examples
* `next_step`
  the most useful next action for that cell
* `blocker`
  the current concrete blocker that makes this cell weaker than done
* `next_action`
  the action-oriented task-card step; this can mirror `next_step` while tools
  migrate from narrative guidance to machine-consumable planning
* `validation_command`
  baseline regression command; new acceptance evidence is also required to close new scope
* `expected_artifact`
  the concrete artifact or surfaced contract expected after the next action

Short rule: `architecture tells where the work lives; module tells who owns it;
function tells what capability is being matured`.

For scope boundaries and evidence limits, see the [scope audit](nuis-development-tensor-recalibration-2026-11-13.md);
for current selection and its ranked alternatives, see the [mainline plan](nuis-development-tensor-mainline.md).
Evidence drift blocks task-card readiness; clean anchors do not rerun tests.

## Source Structure

The repository applies an 800-line default to Rust and Nuis sources, 1000
lines to test sources, and 2000 lines to Markdown. Runtime drift checks,
trust-anchor regressions, workflow tests, packet annotation tests, ABI and
registry tests, and Nuisc integration tests are split into ordered focused
modules. Their former line-budget exceptions are removed rather than raised.
Workspace-only cleanup and source-only checkout guards are tracked with developer-system evidence;
the [cleanup policy](../repo-cleanup-candidates.md) preserves live regressions and historical snapshots.

## CLI

Use:

```bash
cargo run -p nuis -- dev-tensor
cargo run -p nuis -- dev-tensor --json
```

The JSON surface is intentionally simple:

* `kind = "nuis_dev_tensor"`
* `model = "architecture-module-function-progress-tensor"`
* `axis_0 = "architecture"`
* `axis_1 = "module"`
* `axis_2 = "function"`
* `status_protocol_version`
* `status_protocol = [...]`
* `hierarchy_protocol_version`
* `hierarchy_validation_status`
* `hierarchy_validation_node_count`
* `hierarchy_validation_max_depth`
* `hierarchy_validation_error_count`
* `hierarchy_validation_first_error`
* `hierarchy_validation_errors`
* `hierarchy_root_status`
* `hierarchy_root_progress`
* `hierarchy_root_weakest_child_path`
* `bootstrap_critical_count`
* `bootstrap_critical_average_progress`
* `weakest_bootstrap_architecture`
* `weakest_bootstrap_module`
* `weakest_bootstrap_function`
* `weakest_bootstrap_status`
* `weakest_bootstrap_progress`
* `weakest_bootstrap_closure_role`
* `weakest_bootstrap_evidence`
* `weakest_bootstrap_next_step`
* `weakest_bootstrap_blocker`
* `weakest_bootstrap_next_action`
* `weakest_bootstrap_validation_command`
* `weakest_bootstrap_expected_artifact`
* `weakest_bootstrap_task_card_protocol`
* `weakest_bootstrap_task_card_source`
* `weakest_bootstrap_task_card_status`
* `weakest_bootstrap_task_card_ready`
* `weakest_bootstrap_task_card_coordinate`
* `weakest_bootstrap_task_card_priority_reason`
* `weakest_bootstrap_task_card_action`
* `weakest_bootstrap_task_card_command`
* `weakest_bootstrap_task_card_expected_artifact`
* `weakest_bootstrap_task_card_handoff_mode`
* `weakest_bootstrap_task_card_handoff_coordinate`
* `weakest_bootstrap_task_card_handoff_reason`
* `weakest_bootstrap_task_card_handoff_action`
* `weakest_bootstrap_task_card_handoff_command`
* `weakest_bootstrap_task_card_handoff_expected_artifact`
* `weakest_bootstrap_task_card_lineage_protocol`
* `weakest_bootstrap_task_card_lineage_status`
* `weakest_bootstrap_task_card_lineage_error_count`
* `weakest_bootstrap_task_card_lineage_first_error`
* `weakest_bootstrap_task_card_lineage_errors`
* `weakest_bootstrap_task_card_task_ancestry`
* `weakest_bootstrap_task_card_handoff_ancestry`
* `weakest_bootstrap_task_card_common_ancestor_path`
* `weakest_bootstrap_task_card_transition_depth`
* `coverage_status`
* `coverage_expected_source`
* `coverage_expected_fallback_used`
* `coverage_expected_source_error`
* `coverage_expected_count`
* `coverage_covered_count`
* `coverage_missing_count`
* `coverage_orphaned_count`
* `coverage_stale_count`
* `coverage_first_gap`
* `coverage_missing_coordinates`
* `coverage_orphaned_coordinates`
* `coverage_stale_coordinates`
* `manifest_coverage_status`
* `manifest_coverage_source`
* `manifest_backed_coordinates`
* `manifest_missing_modules`
* `manifest_untracked_modules`
* `milestone_coverage_status`
* `milestone_coverage_source`
* `milestone_schema`
* `milestone_coordinates`
* `milestone_missing_coordinates`
* `milestone_untracked_coordinates`
* `milestone_constant_drift_count`
* `milestone_constant_drift_coordinates`
* `drift_status`
* `drift_check_count`
* `drift_check_passed_count`
* `drift_check_failed_count`
* `drift_first_failed_check`
* `drift_checks = [...]`
* `hierarchy = {...}`
* `cells = [...]`

Each cell includes both named coordinates and a `coordinates` array so scripts
can read it either as records or as tensor coordinates.

## Status Protocol

The tensor status field is now protocolized rather than free-form text. The
current protocol is `dev-tensor-status-v1`:

* `stable`
  rank `4`, phase `validated`, terminal for the current milestone slice
* `usable`
  rank `3`, phase `usable`, strong enough to consume but still evolving
* `active`
  rank `2`, phase `in-progress`, actively maturing and allowed to move fast
* `early`
  rank `1`, phase `exploratory`, not mature enough to anchor bootstrap-critical
  closure by itself

Coverage treats an unknown status as stale metadata. This keeps the tensor from
quietly drifting into ad-hoc labels.

## Recursive Hierarchy

The flat `architecture/module/function` cells are also projected into a
recursive hierarchy:

`root -> architecture -> module -> function`

The recursive representation is governed by
`nuis-dev-tensor-hierarchy-v1`. Its validator walks the full tree and checks
legal level transitions, parent-derived paths, unique nodes, progress bounds,
branch status/progress/count aggregates, weakest-child selection, and the
two-way mapping between function leaves and registered tensor cells. A clean
tree reports `hierarchy_validation_status = "clean"`; malformed trees report
the first error and the complete deterministic error list.

Each hierarchy node carries:

* `level`
* `path`
* `status`
* `status_rank`
* `progress`
* `cell_count`
* `bootstrap_critical_count`
* `weakest_child_path`
* `children`

Branch status is derived from the weakest child status, and branch progress is
the weighted average of descendant function cells. This means the tensor can be
read both as a table and as a recursively inspectable project tree. The
recursive form is intended to support future bootstrap planning where a weak
architecture lane can be expanded into its weakest module and then into the
exact function cell that needs work.

The summary retains weakest-bootstrap statistics as preparation diagnostics.
Current task selection instead follows the declared application goals and their
dependency graph in [mainline v1](nuis-development-tensor-mainline.md).
The selected task still exposes protocol, source, readiness, coordinate, reason,
action, validation command and expected artifact through the existing task-card
fields; their historical `weakest_bootstrap_*` names are not a priority policy.

At alpha closeout the transition reason was explicit:
`all bootstrap-critical cells are stable at 100/100`. Beta may then register
new foundation coordinates instead of pretending that an alpha-complete tensor
means the runtime is finished. The runtime loader and lifecycle dispatch slices
have now closed, so the `beta-0.1-foundation-hardening` milestone reopens
bootstrap selection with finer coordinates rather than downgrading those
historical closures.

The following historical `beta-0.1` baseline includes later proof annotations.
For the current inventory and its actionable frontier, run `nuis dev-tensor --json`.

* `standard-library/std/concurrency-task-thread-lock`: `stable/100`, required;
  recursive selected-prefix lowering and the native cancel/unlock project close
  both dynamic branches; `Mutex<i64>` now has opaque scheduler handles,
  generation-bound guards, worker ownership, acquire/release epochs, strict YIR
  metadata, deterministic contention, replay rejection, and native LLVM ABI
  evidence; `SharedMutex<i64>` now declares a literal permit cardinality in
  `1..=64` at share time, with the one-argument form defaulting to `2`; lane
  admission derives from that single YIR fact across the interpreter and native
  runtime, and a three-permit project closes as a native binary with exit `33`
  without exposing the handle; `mutex_shared_close` now consumes shared
  authority, rejects active leases, release-publishes closure, revokes pending
  same-generation permits, invalidates the runtime slot, and returns the revoked
  count through interpreted and native paths; `mutex_lease_replace` now keeps
  linear lease authority while returning the old scalar, publishes a release
  epoch, and makes the replacement visible to a permit issued before mutation
  in interpreter, C-runtime, LLVM, and native task-project evidence; matching
  branch-local share/permit/lease prefixes now select inputs before emitting one
  capability chain, reject cardinality/lane drift, and execute both native paths
  with exits `25` and `43`; the scalar-v1 follow-up now preserves
  `MutexPermit<i32>` across task packing/helper reconstruction, carries signed
  i32 bits through kind-checked native slots, replaces `17` with `23`, observes
  the replacement, and exits `63` without deferred mutex lowering; a
  scheduler-private C11 atomic admission gate now protects all mutex, guard,
  and permit table operations, while a 32-pthread harness proves simultaneous
  unique slot allocation, 32 live leases, concurrent release/close, exact
  counters, and zero residue; runtime-dynamic cardinality, bool/float native
  payloads, per-mutex parking/fairness, and a mature parallel Nuis executor
  remain open
* `host-compatibility/cffi/registered-pointer-string-object-boundary`:
  `stable/100`, required; five real borrowed UTF-8 calls, one owned
  `ref Buffer` return, one owned read-only `ref String` return, and one opaque
  owned `ref FfiObject` return carry exact signature plus memory-capability hashes
  through compile, project metadata, and Nsld validation; the owned path now
  has self-verifying YIR metadata, runtime-header length recovery, exact
  destructor dispatch, and native execution; one GLM-typed conditional transfer
  accepts only direct owners with identical ABI/destructor/hash identity, drops
  the unselected owner, and merges pointer plus runtime length; one synchronous
  helper may now call one direct owner-producing helper before returning that
  owner to its entry caller through a `{ptr,i64}` runtime ABI; YIR retains
  static ABI/destructor/hash identity across both boundaries and enforces one
  caller release; owned UTF-8 has a separate Res-producing operation, runtime
  validity/length checks, bounded byte reads, one direct exact destructor, and
  a native zero-live-owner proof; FfiObject independently binds
  `size=static:16`, `read=i64_slots`, and its exact destructor, exposes only
  bounded size/slot reads, rejects generic Buffer fallback, and has its own
  native zero-live-object proof; writes and every helper/branch/task/async/loop
  escape for String and FfiObject remain closed, as do raw pointers and
  arbitrary external object layouts; project metadata now queries
  `official.cffi` rather than inferring permissions from AST types, includes
  the registered destructor as a static authority dependency, and carries the
  exact object descriptor through build-manifest verification and the same
  link-plan entry used by Nsld; hash-consistent size/read drift and missing
  destructor authority fail closed, while a full Nsld drive leaves the native
  project artifact runnable with exit `0`
* `package-system/galaxy/source-import-and-lock-resolution`: `stable/100`,
  required; root and generated build
  locks now share one portable SHA-256-bound
  compiler resolution protocol covering direct/transitive edges, package
  identity, manifest/source/library content, import policy, and actual module
  selection; sync transactionally materializes the verified closure as a
  `sha256/<resolution>` compiler provider with a canonical index, cache
  manifest, and lock copy; locked compiles consume only that provider and
  re-render the closure against the root lock; project release admission now
  requires both lock and synchronized cache before writing outputs;
  `nuis-galaxy-resolution-provider-v1` now statically registers workspace,
  locked-cache, and offline-layout providers, exposes content-bound request and
  result hashes, and preserves exact or opaque-workspace compatibility;
  `nuis-galaxy-candidate-set-v1` binds provider identity, generation, index,
  candidates, and Ed25519 signatures before external registry authorization;
  `nuis-galaxy-provider-trust-state-v1` persists active/revoked signers,
  registry generation/hash, and highest candidate generation/response outside
  the provider root; unknown/revoked signers, rollback, same-generation forks,
  state drift, or provider-contained controls fail closed; owner-token locking,
  stale recovery, temporary/file/parent sync, atomic rename, and reread
  serialize updates; unanchored signatures remain exact-only; trusted and
  unsigned exact closures preserve lock/cache bytes; remote transport, registry distribution, protected anchors, and cache collection remain later
* `linker-toolchain/nsld/os-native-executable-finalization`: `stable/100`,
  required; a provider-neutral,
  hash-bound static registry now consumes an
  `NHOB`-bound pair of actual
  `program-llvm` and `runtime-shim` Mach-O objects, validates their LinkPlan
  identity, hashes, roles, sections, symbol/string tables, and ARM64 relocation
  references; `nuis-nsld-macho-placement-binding-v3` now deterministically
  merges compatible sections, assigns aligned contribution offsets, binds
  section-backed cross-object definitions, coalesces common declarations by
  maximum size/alignment into a reserved provider-owned
  `__DATA,__nuis_common` zero-fill section, lets strong definitions override
  tentative ones, preserves unresolved C/system symbols as a compatibility
  boundary, preserves `N_ABS` values as absolute coordinates, resolves
  multi-hop `N_INDR` definitions through one cycle-safe alias graph, and rejects
  duplicate strong definitions, incompatible flags, reserved-section claims,
  missing alias targets, and alias cycles before mutation;
  `nuis-nsld-macho-arm64-relocation-application-v1` now maps every verified
  relocation to deterministic source plus image-offset-or-absolute targets,
  carries alias-chain evidence, registers all eight kinds
  emitted by the real fixtures, preserves paired ADDEND/SUBTRACTOR metadata,
  separates direct and platform-structure work, fails closed on unknown kinds,
  and projects one placement-bound plan through JSON, text, and persisted invoke
  plans; `nuis-nsld-macho-arm64-materialization-preview-v1` now copies verified
  section payloads into deterministic merged buffers, audits section/image
  hashes, and generates non-mutating checked byte previews for
  `UNSIGNED`/`SUBTRACTOR`, `BRANCH26`, and paired
  `PAGE21`/`PAGEOFF12`/`ADDEND`;
  `nuis-nsld-macho-arm64-patch-application-v1` independently reconstructs the
  source image, accepts only hash- and audit-verified preview bytes, rejects
  duplicate/overlapping spans and source drift, commits each direct patch once,
  and emits deterministic post-write image, patch-audit, and ledger hashes
  through JSON, text, and persisted invoke plans;
  `nuis-nsld-macho-arm64-platform-structure-plan-v1` uses a provider rule
  registry to deduplicate semantic targets, assign checked 12-byte stub and
  8-byte GOT slots, bind every deferred relocation to one target offset, and
  hash the registry, applied-image ledger, layout, targets, and bindings; the
  real `_puts` fixture receives stub offset 16 and aligned GOT offset 32;
  `nuis-nsld-macho-arm64-platform-patch-application-v1` now extends the applied
  image to the planned span, emits checked ARM64 stubs and internal/external GOT
  entries, rewrites every deferred relocation once, keeps external values as
  explicit unresolved bind records, and publishes identical image/write/patch/
  bind ledger evidence through JSON, text, and persisted invoke plans;
  `nuis-nsld-macho-arm64-shell-layout-plan-v1` maps that hash-bound working image
  into deterministic 16 KiB-page `__PAGEZERO`, content, and `__LINKEDIT`
  segments, merged plus provider-owned common/stub/GOT sections, a role-aware entry,
  symbol/indirect records, rebase/bind requirements, linkedit offsets, and
  ordered load commands, always includes the libSystem executable baseline,
  and derives a deterministic `LC_UUID` from the shell-plan identity;
  `nuis-nsld-macho-arm64-shell-image-serialization-v2` now consumes the exact
  plan and platform ledger, emits private Mach-O header, command, content, dyld,
  symbol, indirect-symbol, and UTF-8 string-table bytes, and re-encodes direct/
  platform relocations, stubs, and internal GOT pointers against final VM
  addresses with deterministic rewrite and image ledgers;
  `nuis-nsld-macho-arm64-ad-hoc-signature-v1` appends a SHA-256 SuperBlob and
  CodeDirectory, while `nuis-nsld-macho-arm64-signed-image-validation-v1`
  independently reparses all command boundaries, UUID, signature fields,
  padding, and signed slots. `nuis-nsld-macho-arm64-os-loader-probe-v1` is
  plan-only by default and explicitly admits only signed zero-unresolved/zero-
  bind inputs into a bounded, exact-byte, owner-only temporary execution with
  complete cleanup evidence. A fully internal ARM64 fixture is accepted by the
  real macOS kernel and dyld, exits zero, and cleans up; an external CLI fixture
  remains blocked before materialization. Internal-rebase, external-bind,
  tamper, probe, and JSON/text/TOML CLI evidence pass. Successful apply persists
  a canonical, strict, owner-only, SHA-256-bound
  `nuis-nsld-macho-arm64-publication-admission-v1` receipt at one stable relative
  filename. Independent replay rebuilds the current product and checks registry,
  target, private-image, signature, probe, cleanup, and zero-bind identities. A
  real compiled-artifact fixture passes, while receipt tamper and regenerated-
  artifact drift fail closed. The selected finalizer now exposes one hash-bound
  optional private-image publication capability through the provider-neutral
  registry. Planning is non-mutating; invalid apply preserves compatibility
  bytes; valid explicit apply writes, syncs, rereads, atomically installs, and
  verifies the exact owner-executable image. The real installed private Mach-O
  exits 0 through macOS with empty output. The common fixture executes
  `ADRP`/`ADD`/`STR` against VM-only provider storage before that same admission
  and publication chain. `nuis-nsld-final-output-selection-registry-v1` now
  keeps `compatibility-default` as the non-mutating default while an explicit
  `admitted-private-image` request delegates through the registered finalizer.
  Plan-only calls preserve bytes; apply requires valid receipt replay and binds
  receipt, publication, candidate, and installed SHA-256 identities under
  `nuis-nsld-final-output-selection-evidence-v1`. The real ordinary final-output
  command selects and executes that private image. The first Linux route,
  `nsld.finalizer.elf.amd64.artifact-image-v1`, now selects through the same
  registry for `x86_64-linux-elf + native-cpu-llvm`. It binds one ELF64
  `program-llvm` and one `runtime-shim` `ET_REL` object to their LinkPlan ids,
  roles, formats, sizes, and FNV hashes; parses bounded section/name/string and
  symbol tables plus a registered explicit-addend `R_X86_64` subset; rejects
  malformed symbol partitions, duplicate strong definitions, unsupported
  relocations, and out-of-range patch sites; and derives internal versus external
  symbol closure across the pair.
  `nuis-nsld-elf-amd64-placement-binding-v1` groups `SHF_ALLOC` contributions
  into deterministic text, read-only data, data, zero-fill, and common classes;
  page-separates their permission boundaries; orders program before runtime;
  assigns checked aligned file/image offsets and x86_64 virtual addresses;
  coalesces common declarations by maximum size and alignment with
  strong-definition precedence; preserves absolute values; maps unmatched weak
  references to zero; binds section/common/absolute definitions and
  cross-object references; and retains unresolved system symbols as a
  compatibility boundary. Reversed object order
  preserves the canonical plan hash, while TLS, compressed,
  writable-executable, malformed zero-fill, excessive-alignment, and overflow
  cases fail before mutation.
  `nuis-nsld-elf-amd64-relocation-application-v1` maps every registered
  `R_X86_64_NONE/64/PC32/PLT32/32/32S` record to one placed source and bound
  target, computes checked `S+A` or `S+A-P`, and emits deterministic
  little-endian previews. Placement drift, shape mismatch, and signed/unsigned
  overflow fail before mutation; unresolved system symbols stay explicit
  platform-structure work. Reversed object order preserves the relocation plan
  hash. `nuis-nsld-elf-amd64-materialization-preview-v1` reparses the hash- and
  size-bound objects, copies verified file-backed placements into a
  deterministic merged memory image, audits zero-fill ranges separately, and
  binds source-object, file-image, memory-image, placement, and relocation
  hashes. Direct relocations become non-overlapping write-once patch spans with
  source and encoded byte evidence without mutating the source image; unresolved
  compatibility targets remain deferred.
  `nuis-nsld-elf-amd64-patch-application-v1` independently rebuilds the source
  image and preview, rejects identity/order/width/hash drift, applies each
  direct span once in an isolated buffer, and binds source/applied file and
  memory hashes plus every write audit into a deterministic ledger. Deferred
  targets remain untouched.
  `nuis-nsld-elf-amd64-platform-structure-plan-v1` validates that exact ledger,
  groups external PLT32 targets through a static provider rule registry,
  deduplicates dynamic symbols, and assigns shared nonlazy PLT/GOT slots plus
  dynamic string and `R_X86_64_JUMP_SLOT` records across page-separated
  RX/RW/RO regions. Every deferred source receives one checked i32 patch
  preview without changing the applied image; unsupported shapes, overlap,
  registry ambiguity, and ledger drift fail closed.
  `nuis-nsld-elf-amd64-platform-patch-application-v1` rebuilds the exact plan
  and direct-applied image, reserves inherited patches, emits checked nonlazy
  PLT/GOT, `Elf64_Sym`, dynamic-string, and `Elf64_Rela` records in an isolated
  extended image, and applies each deferred source once. Its deterministic
  ledger hashes every structure/source write plus final file/memory images;
  repeated calls share platform records while retaining distinct patch audits.
  `nuis-nsld-elf-amd64-shell-layout-plan-v1` now rebuilds the deterministic
  placement/relocation envelope, validates the exact platform image and ledger,
  maps base and platform RX/RW/RO regions into non-overlapping `PT_LOAD`
  records, assigns `PT_PHDR` and optional `PT_DYNAMIC`, section-name/header and
  dynamic-tag coordinates, and selects a registered source entry inside a
  file-backed executable segment. Every coordinate audit binds the platform
  application ledger; static/external plans remain object-order deterministic,
  while ledger drift and missing entry definitions fail closed.
  `nuis-nsld-elf-amd64-shell-image-serialization-v1` rebuilds that exact
  envelope, copies the platform-applied file bytes into a private planned image,
  and emits checked ELF64, program, dynamic, section-name, and section-header
  bytes at their registered coordinates. Non-overlapping zero-reserved writes
  carry source/encoded/post-write hashes; every file-backed source span remains
  byte-identical, zero-fill remains `SHT_NOBITS`, and the final image plus all
  audits are bound by one deterministic ledger.
  `nuis-nsld-elf-amd64-shell-image-validation-v1` reparses the bytes without the
  encoder, checking header/table/dynamic/name coordinates, source spans, write
  audits, unexplained prefix/tail bytes, and the final ledger.
  `nuis-nsld-elf-amd64-os-loader-probe-v1` revalidates that report and accepts
  static closure or hash-bound dynamic provenance through the Mach-O-shared
  bounded runtime. Real x86_64 Linux runs now pass static `_start`, versioned
  `sched_yield@libc`, and combined `getrandom@libc`/`cos@libm`/`sched_yield@libc`.
  The dynamic plan assigns global version indexes, emits and reparses two
  `DT_NEEDED`, two Verneed, three Vernaux, GNU versym, and bind-now PLT/GOT; the
  GNU loader executes exact Nsld-owned bytes with exit `0`. Generic admission
  replays registry, target, capability, image, validation, and dependency
  evidence before publication. Ordinary `final-executable-output` preserves
  implicit compatibility, keeps explicit plan-only non-mutating, and installs
  only admitted bytes on apply. Explicit requests atomically persist path-free
  owner-private selection JSON; valid `cos` signature drift keeps ELF bytes but
  blocks stale admission before mutation. `official.cffi` now owns two generated GNU resolver providers and four version rows; Nuisc validates and preserves them, Nsld consumes a static build-time table, and runtime registry identity remains `0xc6631e590d61aca8`. Architecture and PE/COFF parity remain open
* `heterogeneous-runtime/data/provider-neutral-data-fabric`: `usable/74`, optional;
  reference replay is bound while physical certification and adapters remain open
* `standard-library/ns-nova/application-rendering-framework`: recalibrated `active/20`, optional;
  compiled PixelMagic WGSL is projected from verified YIR into content-addressed MSL and registered requests. IPC v3 keeps a 256-byte argument field while immutable-upload-le descriptors bind separate binary bodies capped at 16MiB per dispatch. One f32x4 fragment uniform still produces red/clear/blue frames; the image companion generates a 32x24 checkerboard in Nuis, snapshots and frees its original Buffer, uploads 3072 checked little-endian u32 bytes through a registered inherited-FD carrier, and performs RGB inversion in inline WGSL. Compiler-emitted bounds checks and native Metal reflection constrain the fixed read-only array slot, size and stride. The M2 compiled-binary regression checks every image pixel, full/clear/full coverage, live/replay equality, one worker with compiled/hit/hit cache reuse, physical completion and independent GLM release. Result-stream v2 stores content-bound upload descriptors, not duplicate image bodies; layout/content/code drift and missing offline payloads fail closed. The image workload also exposed missing guard/call ordering and ignored function-local early returns; regressions now cover recursive termination and invalid generator inputs without writes or caller return. Generation now uses bounded unit-step Buffer-writing while loops with checked scalar division/remainder and guarded if/else pixel writes. Branch-local reads, writes and nested conditions execute behind one-time condition snapshots; unused trapping scalars remain ordered, and YIR lane edge inference respects transitive dependencies. Native/reference pixel tests and ordinary headless build/run-artifact on M2 cover this conditional subset. Acyclic i64/bool source helpers now compose as ordered YIR calls after transitive signature/body checks; PixelMagic uses two such coordinate/color helpers, with shared fuel and branch-local argument evaluation. Nested statement if/else and early scalar returns now use typed guarded functions with shared suffixes, all-path typing, branch-scope isolation and shared callback fuel. PixelMagic exercises phase-zero early return and phase-one inversion; multiple explicit i64 accumulators now survive Buffer writes through shared scoped-call layout contracts and LoopState projections, with source-ordered updates, strict seed/result types and zero-trip preservation. PixelMagic exposes fill-and-statistics with compatible red-count/boolean wrappers and exact native/reference count and pixel-sum checks. Branch-local i64 rebindings now use scalar or aggregate guard returns with pass-through seeds, snapshotted conditions and ordered repeated/nested updates. PixelMagic increments red count in its selected pixel-write arm. Native aggregates still allocate/release storage per iteration and multi-state branch return. A 32-branch regression exposed expression growth in pure-helper collection; body preflight and bounded expression expansion now protect that analysis. Nested bounded Buffer-writing loops now compose through scoped-call functions, with independent current/carry state, protected ancestor headers, guarded child bounds and shared fuel. PixelMagic uses clamped row/pixel loops. Eight recursive native/reference regressions cover reset/persistent counters, branch-visible locals and eight-level/four-sibling helper growth. NIR branch joins now invalidate stale literals and defer arm pruning until enclosing-block liveness is known. Guarded continue now preserves prefix effects/carries and skips the full suffix through existing functions, provided the source path explicitly performs the matching unit step. Nine reference/native and session regressions check nested scope, signed boundaries, trap order, fuel and linear helper growth. PixelMagic uses it after red writes/statistics. Guarded break now exits before the induction step through a shared flat-i64 control slot in the CPU registered driver and LLVM. Eleven native/reference and session regression families cover prefix state, nested/mixed exits, skipped traps, malformed controls, GLM dependencies, reordering and linear helper growth; a trillion-bound loop exits after three calls within 1000 shared fuel. PixelMagic recolor_run now provides the break-based packaged application proof: 22 native/reference boundary cases preserve exact stop state, writes and untouched suffixes; ordinary M2 headless build/run-artifact marks four first-row pixels before Metal inversion and matches two 76800-byte frames against an independent oracle and direct replay. Replay confirms five helper invocations, final index 4 and four marker writes per callback; identity admission and exhausted-replay evidence preservation still pass. The default-AOT image regression now passes its LLVM checkpoint and real Metal export without changing packaging mode. Owned-Bytes cleanup returns validate and pack declared aggregate layouts; four-path pure Nuis native/reference tests include reordered declarations and zero live native Bytes. Two terminal source branches provide a canonical result with ordered deduplicated effects, and the generic executor observes registered function-exit hooks without resetting fuel. An isolated static scalar bridge now executes registered open/event/close helpers in native binaries without interpreter dispatch or main replay. Seven native runs cover nested typed state, finite floats, signed zero, NaN payload bits, in-place calls, reordering and zero-argument open; invalid inputs preserve output and never enter callbacks. Five regressions also cover the 64/65-slot boundary, metadata drift, external initialization and unsupported effects. Strict native materialization rejects unlowered values, and float parameters keep typed bindings without integer fallback. Explicit yir-pack-aot --native-session selection now statically links the callbacks into the shared session host, with complete YIR identity admission before open, separate output decoding, retained last-valid state and one cleanup attempt after failure. Production-host tests compare normal and reversed declarations with reference states, reject invalid later arguments before open, inject a native event failure without reference fallback and reject mixed-YIR objects. Core-owned scalar transport keeps the runtime independent of LLVM. Native reference-fuel requests reject before entry; Drop does not call cleanup, and successful cleanup cannot erase failure. Ordinary native build/run-artifact profile selection now passes the pure scalar boundary; the default compiled image host still executes embedded YIR. The first bridge excluded helper calls and loops; the current profile admits acyclic scalar helpers and statically bounded counted i64 loops. Resource state and providers remain separate. Other aggregate early-return operations and resource-bearing states need separate coverage. Step-before-break, unstepped continue and richer carry types remain separate lowering boundaries. The production run-artifact --export-frame entry now starts the compiled native host, executes one full embedded-YIR lifecycle without a test executable or GUI bootstrap, and exports the last native-resolution PPM. The same binary replays with its external YIR sidecar temporarily absent. Missing/ambiguous providers, output overwrite and output creation before a successful lifecycle are rejected. This remains embedded-YIR CPU execution, not fully native lowering or a self-contained Nsld image. Persistent Nuis-owned callback state now passes bounded headless replay; standalone injection, unbounded sessions, textures/samplers, mixed resources, dynamic extents, multiple targets and non-Metal parity remain open. Native frontdoor regression now proves explicit native-session-aot-bundle registration selection through nuis build/run-artifact, all five scalar argument kinds, cache registration isolation and independent artifact materialization after deleting the original output directory. Bound source-to-YIR and LLVM checkpoints, documentation/package metadata and binary identity reject drift before open without provider preparation or interpreter fallback. The default image host remains separate; unbounded/effectful loops, resource state, provider dispatch and native preemption are not certified. Acyclic scalar helper closure now retains real typed YIR/LLVM calls through the native frontdoor and independent artifact restoration. Six additional native executable runs match reference states for all five scalar kinds, nested/shared helpers, zero-argument calls, early returns, reversed declarations, signed zero and NaN payload bits. Supported synchronous noinline boundaries now survive NIR-to-YIR lowering. Strict call and scalar-return checks reject implicit bool-to-i64 coercion, unknown/drifted signatures, cross-function values, hidden effects and unmaterialized helper values. Iterative graph admission rejects direct/mutual recursion and enforces 64 reachable functions, 32 call-path functions, 4096 nodes per function and 16384 nodes per closure. These are bounded CPU proofs, not device-provider or native-preemption claims. Counted i64 loops now compose with the native scalar helper closure: constant induction is proven finite without wrapping, with at most 64 carries and 65536 iterations per loop. Six further native executable runs preserve exact scalar slots across ascending, descending, zero-trip, source-ordered add/multiply carries, nested helpers and reversed declarations. The ordinary native build/run-artifact cache and standalone restoration proof first covered that same five-loop Nuis fixture. The CPU registered driver now returns plain-chain state instead of a trace-only unit, shares reference fuel and preserves accepted session state after budget exhaustion. Reused bound/carry inputs no longer generate duplicate effect edges. Runtime i64 induction now receives an O(1) LLVM preflight at the reached loop site, with safe unsigned division and wide final-counter checks; direct constant proofs still need no runtime guard. Six additional dynamic-loop native parity runs retain typed state, helper closure and reversed declarations. A native guard probe checks 1680 runtime induction cases against independent checked-step simulation across six comparisons and add/sub, including signed extremes, exact trip limits and skipped guards; rejected inputs execute zero body iterations. Six unmodified native trap executions fail the process without returning a callback result. The ordinary native build/run-artifact cache and standalone restoration proof now uses the dynamic-loop Nuis fixture. Generic LLVM/reference semantics and reference fuel are unchanged. Scoped loop edges now join the same bounded acyclic helper closure via the existing scoped_call and scoped_call_i64_carry contracts, with exact scalar captures, caller-lane isolation and one i64 return committed before stepping. Six scoped-loop native/reference executions retain nested typed state and reversed declarations. Two further native binaries observe 36 callback cases and 84 actual helper invocations, proving all five scalar kinds, NaN/signed-zero bits, old-counter/old-carry order, wrapping carry arithmetic and zero-trip preservation. Three scoped native traps occur before any helper invocation or output publication. Source single-carry lowering now accepts i32/f32/f64 captures as well as bool/i64; no source interpreter or host loop dispatcher is added. Scoped-only and mixed direct/scoped cycles, depth/function limits, unknown/drifted targets, malformed captures, hidden effects and foreign-lane dependencies reject. Reference scoped-call fuel exhaustion retains the accepted session state and cleanup cannot clear failure. The ordinary native build/run-artifact cache and standalone restoration regression first used the single-carry scoped-loop Nuis fixture. At that single-carry boundary, multi-i64 scoped returns and guarded break remained open. Multi-i64 scoped carry returns now reuse parse_scoped_i64_carries and the ordinary aggregate loop emitter with exact nominal layout, ownership, seed and parameter checks, bounded to 64 i64 slots in the same acyclic closure. Six more native/reference session runs cover shared ascending/descending aggregate helpers, zero-trip seeds and reversed declarations. Six native executables observe 144 callback cases and 288 actual helper invocations with 2/3/7 carries, reversed operand order, sequential updates, wrapping arithmetic, zero/one trips, exact five-scalar captures and NaN/signed-zero bits. Test-only counters delegate to the real allocator/drop functions and prove each aggregate is released before the next helper and allocation/drop balance after every export. Three additional native traps reject invalid induction before any helper or output. Registered host entries and explicit export/noinline roots now retain aggregate helpers beyond main; counter-only fallback rejects unsupported outer-state updates instead of dropping them. At the scoped-only boundary, multi-carry layout/ownership/marker/return drift, zero-trip recursive edges, foreign lanes, hidden effects and general aggregate/discarded-owned calls rejected. Source multi-carry lowering now accepts i32/f32/f64 captures without changing carry kinds. The native build/run-artifact cache and standalone restoration regression first covered the multi-carry scoped-loop Nuis fixture. Scoped guarded break now reuses the shared parse_scoped_i64_carries control contract and ordinary LLVM emitter: zero seed even on zero trips, binary returned control checked before committing any carry, aggregate release before exit and no induction step on break. The full bounded induction preflight is retained even for immediate break. Pure scalar source loops reuse the existing normalizer with one private break bit instead of redundant complementary flags; generated provenance is still required. Six native/reference session runs retain typed state and reordered declarations. Six additional native binaries exercise 180 callback cases with 2/3/7 slots, reversed operands/declarations, early/middle/last/no break, both directions, zero trips, exact five-scalar captures and balanced aggregate allocation/drop. Eleven real trap runs reject nonzero seeds, invalid returned controls and invalid induction; flushed helper-entry probes prevent buffered output from hiding an executed helper. Eight source-driven native binaries match reference and independently expected states in 40 cases, including nested-loop scope, both directions, multi-state guarded break, matching explicit-step continue, pre-step exit counters and skipped suffix updates. Shared layout/kind/closure checks, source provenance, unsupported updates and reference-fuel failure remain covered. Native build/run-artifact now tests multi-carry, guarded-break and multi-state branch fixtures through cache isolation, artifact drift rejection and standalone restoration. Checked flat-i64 branch-helper returns now reuse ordinary call_owned_struct with shared nominal layout, exact scalar input/return kinds and the existing bounded acyclic closure. Six additional typed lifecycle runs execute multi-state guarded updates, break and matching explicit-step continue. Six nested-call native binaries cover 144 callback cases and 576 inner helper invocations with 2/3/7 slots, wrapping updates, reversed argument/declaration order, signed-zero/NaN bits and balanced real allocation/drop; no previous temporary remains live at the next inner call. Guarded-return native/reference cases skip later excessive-loop preflight, while the selected excessive-loop case traps without publishing state. Malformed layouts, ownership/parameter/return-field drift, hidden effects, foreign captures and recursive aggregate calls reject. Unrestricted aggregate calls remain outside the native profile. Checked i64 division/remainder now has exact two-i64 native admission through the existing checked emitter. Eight native binaries compare 1840 callbacks with reference execution and an independent i128 oracle; 20 dynamic and four literal invalid cases trap without publishing state, while four unselected invalid literal cases return safely. Flushed helper probes retain discarded-result, unused-argument and prefix-before-guard evaluation. Purity no longer licenses checked arithmetic speculation: iterative source-call propagation and existing guarded scalar outlining retain selected-path execution; flat-i64 aggregate branches now share guarded value normalization before select shortcuts. Six typed lifecycle runs and the division build/cache/standalone fixture retain loop-exit composition, declaration-order parity and exact artifact binding. Reference arithmetic failure retains the last accepted state through close; native traps are not catchable session failures. Guarded flat-value normalization now admits flat-i64 aggregate early/two-arm/nested returns, existing record captures, shared suffixes and matching-call arguments without eager branch computation. Fourteen native binaries compare 3220 callbacks with reference and i128 oracles; 32 dynamic and four literal invalid cases trap, and four unselected literal cases return safely. Real allocator/drop probes require balance after every accepted callback and before leaf entry. Ordinary return fields now retain declared names while scoped carry/control schemas remain separate. Thirty-two source guards retain linear helper growth; the pure-value catalog excludes effects/cycles and does not widen the Buffer-loop catalog. Six additional typed lifecycle runs and aggregate-division build/cache/standalone restoration retain named fields alongside loop exits. Single-induction counted loops now compose inside guarded flat-value helpers, including inline arms, prefix work and shared suffixes. The iterative catalog propagates loop presence from callees to callers, so even loop-only branches retain selected-path preflight. The initial source admission reused the counted-loop parser, allowing one existing local i64 update with invariant literal/variable limit and stride, without widening the Buffer catalog or duplicating native termination proofs. Sixteen native binaries cover 2064 reference/independent checked-step callback cases; skipped invalid inputs and loop-only boundary cases bring this to 2090 accepted/skipped callbacks. 26 real process traps verify zero-step, wrong-direction, non-wrapping and trip-limit preflight before the first iteration, plus reached arithmetic failures without published state. Iteration counters and real allocator/drop probes retain exact loop results and balanced callback cleanup. The exact 65536-trip case succeeds; an unselected inclusive-overflow loop skips preflight even without division. Six additional typed lifecycle runs and aggregate-counted build/cache/standalone restoration compose the new boundary with prior loop exits. Guarded flat-value helpers now also admit ordered linear i64 carry updates through the existing chained-loop preparation, without changing backend loop opcodes or the Buffer catalog. The original metadata-only carry profile requires distinct initialized local i64 updates and rejects header/stride mutation, forward sibling reads, duplicate writes and fallible/effectful metadata operands; scoped normalization handles newer repeated-write and checked-expression profiles. Sixteen native binaries add 2752 reference/independent wrapping-oracle callbacks across callee, inline, prefix and shared-suffix shapes with both directions and checked division/remainder. Variable 1/7-carry widths, skipped invalid inputs and the exact 65536-trip boundary bring this slice to 2849 accepted/skipped callbacks; 27 real process traps preserve preflight-before-update and selected arithmetic failure without published state. A shared test-only probe observes all result slots, actual iterations and balanced real allocation/drop without replacing process traps. The extreme-value tests exposed Rust debug overflow in the reference CPU scalar path: i64/i32 add/subtract/multiply and i64 negation now explicitly wrap, matching unflagged LLVM and loop arithmetic while retaining checked division/remainder. Six further typed lifecycle runs and aggregate-carried build/cache/standalone restoration retain previous loop exits. Full if/else i64 carry updates now reuse shared chained preparation, conditional metadata and the existing LLVM emitter, with one update of the same local per arm and explicit keep support. Leaf comparisons read the stepped index or an earlier updated carry against an invariant atom; reversed comparisons are normalized in the shared preparation layer. The strict native profile bounds metadata before recursive parsing, rejects hidden payloads/forward state/arbitrary ignored tokens and checks exact i64 seeds and predicate RHS even on zero trips. The reference CPU now executes conditional chains through the existing cooperative scalar driver instead of returning trace-only Unit. Sixteen native binaries add 1152 reference/independent i128-oracle callbacks across four branch positions, both directions and checked division/remainder. Twelve more binaries cover six comparisons, reversed operands and 1/7-carry widths; skipped invalid calls and the exact trip limit bring this slice to 1357 accepted/skipped callbacks and 27 real process traps. Actual iterations, leaf operands, all returned slots and real allocation/drop balance agree; preflight rejects before any update. Fifty-six scalar-kind drift cases, malformed operands/branches and cooperative reference-fuel failure remain covered. Six further typed lifecycle runs and the eighth aggregate-conditional build/cache/standalone fixture retain prior loop exits. Single-arm conditional carry updates now map omitted else and explicit empty then/else arms to shared KeepCurrentValue without new opcodes or ABI. Both-empty arms, missing/const/ill-typed seeds, stale or forward state reads and effectful body updates remain rejected; checked arithmetic stays in scoped helpers instead of predicate/update metadata. Thirty-nine native binaries compare 2502 accepted/skipped callbacks and 9 real process traps against reference execution and an independent i128 oracle, covering own-value retention, source order, all six comparisons, reversed operands, 1/3/7-carry widths, wrapping, zero trips, dynamic stride and the exact 65536-trip bound. Actual iterations, leaf operands, all result slots and real allocation/drop balance agree. Six further typed lifecycle runs and a separate reference-fuel regression retain accepted state and cleanup. The ninth aggregate-one-sided build/cache/standalone fixture now passes real frontdoor restoration and tamper rejection. Pure leaf comparisons now compose through the existing LoopCondExpr and/or tree and short-circuit LLVM blocks, with exact i64 checks on every RHS including unreached leaves. Native metadata is scanned iteratively before its parser and limited to 127 condition nodes and depth 32 per carry; the shared condition parser separately caps depth at 256 because general YIR verification runs first. Generic LLVM regression coverage retains i64/f32/f64 inference without widening native carry kinds. Thirty-one native binaries add 1216 accepted/skipped callbacks and 9 real process traps, matching independent state/iteration/arithmetic oracles and actual volatile comparison counts for short-circuit evaluation, mixed precedence, grouping, one-sided/full arms, 1/3/7-carry widths, wrapping, zero trips and the exact induction bound. Nested RHS kind drift and a 10000-leaf condition reject without reaching native execution. Six further typed lifecycle runs and reference-fuel failure retain accepted state and cleanup. The tenth aggregate-compound build/cache/standalone fixture now passes real frontdoor restoration and tamper rejection. Native callback roots now use allocation-free LLVM value returns for 1..64 typed nested scalar slots, with separate typed scalar helper admission described below. The lowering-private plan reuses owned-payload scalar bit conversion, preserving exact nominal layouts, declaration order, bool/i32 canonical words and f32/f64 NaN and signed-zero bits. Native probes cover all three lifecycle callbacks with 1/6/64 slots, unaligned in-place and bidirectional partial overlap, whole-buffer sentinels and rejected-input entry counters. Typed callbacks used as helpers share the same value signature. Successful native probes now count zero aggregate allocations/drops: the four-trip nested probe previously went from 13 allocations to 1, and now reaches 0. Public callback ABI, ordinary LLVM/resource/task boundaries, graph limits, selected evaluation and both work budgets are unchanged. Reference callback state binding now follows registered field paths instead of constructor order. Optional declared layouts refine nested nominal identity and must agree across open/event/close. Reordered states normalize before publication; duplicate/missing/extra fields, wrong kinds and nominal mismatches fail without replacing the last accepted state. The 1/6/64-slot inverse-constructor matrix now checks reference open/event/close as well as the native oracle, including exact NaN/signed-zero bits. Metadata-free YIR retains signature-only nested matching, reference states are not capped at 64 slots, and path nesting is bounded to 64. Nuis constructor lowering also chains effectful field expressions in source order, independently of declaration layout and serialized YIR node order. Native scalar helpers now admit bounded mixed/nested scalar return layouts through independently checked call/result contracts. Real 1/6/64-slot probes preserve bool/i32/i64/f32/f64 bits, reverse constructors, nested relay calls, callback-as-helper calls and independent result snapshots with zero aggregate allocations/drops. Guarded typed early returns skip unselected division; selected zero-divisor/overflow and shared entry exhaustion retain real process traps and unchanged output sentinels. Ordinary LLVM retains its owned ABI. The mixed/nested helper CLI fixture now passes build/run-artifact, cache reuse, tamper rejection, registration isolation and source-free standalone restoration with byte-identical LLVM. Duplicate sibling names are now rejected at every nested layout level, not only duplicate leaf paths. Guarded mixed/nested local value selections now use the shared typed value profile while scoped loop carries retain their separate flat-i64 schema. Real 1/6/63/64-slot guarded local probes preserve independent snapshots, bool/i32/i64/f32/f64 bits and in-place output with zero aggregate allocations/drops. Exact five-entry checks retain selected division/overflow and unused-result traps, malformed-input preflight and unchanged output sentinels; the previous direct typed-helper three-entry and six-entry paths remain unchanged. Typed neutral defaults are independently checked, literal i32 narrowing emits constants without widening the native opcode whitelist, and nested default expansion is bounded before materialization. The guarded typed-local CLI fixture now also passes build/run-artifact, cache reuse, tamper rejection and byte-identical source-free LLVM restoration, including a zero-reason close that skips the zero-divisor arm. Private boolean captures use nonnegative 63-bit words, with one shared call/definition plan and exact nominal reconstruction. User signatures, callback roots, FFI and scoped iteration parameters remain unchanged. High-bit/multiword native probes and an exact-64-slot CLI build/cache/tamper/source-free workflow cover the new transport. Whole-record use of 64 independent i64 leaves plus a predicate still exceeds the unchanged native bound. Sparse 64-i64 captures now use four private arguments: a predicate and three fields, with unchanged 64-parameter public helpers. Bottom-up projection preserves exact nominal subrecords, guarded failures, old snapshots and one-time predicates; control-flow writes, unsupported callers and scoped targets retain conservative signatures. Real native open/event/close and CLI build/cache/tamper/source-free restoration probes cover the sparse path, including in-place publication, sentinels and zero aggregate allocation/drop counters. The shared expression walk covers conversion, FFI, shader and kernel children explicitly. Immutable private alias chains now expose exact field demand for stable helper parameters, with typed nested origins, independent branch scopes and transactional commit only after caller preflight. Private alias branches use two and three physical arguments while the public helper keeps 64. Native/reference lifecycle results, reversed YIR, in-place state, sentinels and zero allocation/drop counters agree; CLI cache and source-free restoration retain exact LLVM/states and selected division/overflow process failures without fallback or event publication. Forward branch substitution now materializes snapshots when bindings or their inputs are rebound, repairing stale-alias miscompilation across return, guard and binding chains with shared Nuis reference/native evidence. Straight-line record snapshots now have hygienic version identities before alias projection, preserving preceding-version initializer reads, exact canonical record types and all initializer work. Nested control-flow writes veto versioning for that name, while invariant nested reads remain valid. Same-type record Let rebindings now pass pure-helper admission without widening scalar/resource rules; typed-only admission does not suppress existing local selection extraction. The rebound 64-i64 native/reference fixture combines old and new values with two/three private arguments, unchanged public inputs, in-place lifecycle publication and zero allocation/drop counters. Discarded rebound constructors retain selected division traps and skipped-path success in reference and ordinary native execution. Same-name branch-local aliases, control-flow-dependent writes and iteration-local alias reduction remain conservative. Branch-local alias scope separation is next; projection and packing do not establish a speedup. Guarded local value selections now close the ns-nova image-session lowering gap. Matching i64/bool/flat-i64 bindings, including nested choices, are extracted into typed pure helpers even when the parent contains effects. The predicate is evaluated once and only captured ready values cross the helper boundary; selected unused division/remainder still fails. Resource-bearing values and effectful arms remain outside this extraction, and speculative-failure checks stay enabled. Reference image/window regressions cover ignored events, distinct reference-frame input selection, independent deliveries, close-once and reordered YIR; they are not fresh live GPU evidence. Ordinary native regressions cover zero-divisor and overflow selection, nested captures and Buffer-loop composition. Separate M2 packaged-image verification passed again: two exact 76800-byte Metal frames, live/replay parity, binary/YIR tamper rejection and independent frame-write/break counts. This remains an embedded-YIR application-host path, not proof of native LLVM provider callbacks. Zero aggregate allocation is not a measured speedup or whole-program allocation-freedom claim. Scope-aware local hygiene now folds scope-colliding single-use continuations without losing lexical identity. Iterative statement/expression walks rename only colliding local declarations, preserving initializers, sibling scopes, existing loop updates, private bool conversions, function symbols and record field labels. Private names reserve future source bindings. The record/scalar collision probe now consumes five actual entries instead of six and still traps with four. Native probes preserve i64/bool/flat-record loop backedges and exact independent work budgets. The full control-composition fixture now includes a same-name record/scalar prefix while retaining its 51-function bound and source-free restoration coverage. Multi-use continuations remain shared; per-return aggregate allocation was still open at that checkpoint. Single-use multi-statement continuation folding first reduced the full control-composition fixture from 54 to 51 reachable native functions. At that stage a suffix moved only to its sole generated use with disjoint lexical bindings; multiple uses and scope collisions kept separate boundaries. The 32-return chain drops from 63 to 32 private helpers without duplicating its final calculation. Native traces preserve unused calls, argument order, bool/record snapshots, shared inner suffixes and failure sentinels; only removed forwarders stop consuming entries. Loop reservations, graph bounds and public ABI are unchanged. Single-use terminal continuation folding first reduced the full control-composition fixture from 57 to 54 reachable native functions. Generated-use counting is iterative and distinguishes terminal branch fallthroughs from shared nonempty suffixes. Nontrivial expressions move only inside the existing selected guard, never into speculative evaluation or duplicated multi-use bodies. Native probes retain exact bool/record values, field and argument order, unused prefix calls, shared suffixes and failure output sentinels. Actual entry charges fall with eliminated forwarders while loop reservations and native bounds stay unchanged. Ordinary CLI and full-composition artifact regressions retain this boundary. Ready-value branch/continuation elision first restored the full control-composition fixture at 57 reachable native functions without raising the unchanged 64-function bound. Only literals and initialized scalar/flat-i64 values bypass private helpers; predicates still run once and nontrivial work stays guarded with shared suffixes. Native/reference parity and exact entry probes preserve selected calls, argument order, typed snapshots, loop reservations and failure output sentinels. The full fixture is covered by build/cache/tamper rejection/source-free standalone restoration. At that earlier checkpoint, single-use multi-statement continuations and per-return allocations remained separate optimization boundaries. Counted value-loop returns now reuse typed seeded payloads, canonical pending words and scoped break propagation for i64, bool and exact flat-i64 records. Selected return expressions complete before publishing the pending bit; child returns unwind every containing loop without evaluating skipped suffixes or tail steps. Admission and outlining consume the same bounded normalization, preserving mutation authority, nominal layouts, full induction preflight and shared work counters. Independent native/reference tests cover both directions and step placements, typed snapshots, skipped children and successful allocation/drop balance. Budget and fallible-payload probes preserve output sentinels. The counted-returns fixture passes build/cache/tamper rejection/source-free standalone restoration. Its initially over-composed form hit the unchanged 64-function bound; the ready-value elision checkpoint now restores that full source rather than raising admission limits. Trailing-step pure-value counted loops now share induction admission and scoped transport with leading-step loops while preserving pre-step effects, break indices and identical explicit-step continue. Mixed child placements retain their own exit scopes, typed bool/record snapshots and selected arithmetic. Value-admitted functions bypass Buffer rewriting to avoid double normalization; ordinary counted/flow entry fast paths remain intact. Independent native/reference probes cover both directions, nonunit strides, full/late preflight and successful allocation/drop balance. Exact budget probes preserve full reservations across early exits and following loops, independent helper-entry exhaustion and flag-only break transport. The trailing-value-loops fixture exercises build/cache/tamper rejection/source-free standalone restoration. Guarded break/continue now compose in leading-step pure-value counted bodies, including literal child loops, through existing scoped helpers and canonical break transport. Each exit keeps its own loop scope, ordered prefix writes and lazy suffix; private advanced-index recovery preserves source step timing and zero-trip seeds without new opcodes or public ABI. Future source bindings are reserved, generated suffix guards are depth-bounded, and source write authority remains unchanged. Independent native/reference probes cover both directions, typed bool/record snapshots, skipped and overwritten arithmetic failures, full and late preflight, actual operands/iterations and successful-path allocation/drop balance. Exact work/entry probes preserve full reservations despite early exits, charge only entered helpers and reject independently exhausted budgets without output publication. The value-loop-exits fixture crosses build/cache/tamper rejection/source-free standalone restoration. Counted-return propagation is now proven for exact value payloads; resource state and mixed/nested loop-control payloads remain separate. Literal nested counted loops now reuse existing scoped helpers and canonical value transport, with independent per-invocation induction preflight and shared callback loop/entry counters. Descendant writes cannot mutate ancestor induction or header inputs; child scope and parent/child source-order availability remain explicit. Native/reference oracles cover rectangular and triangular loops, two-to-four total levels, both directions, bool/flat-record snapshots, skipped invalid children, late preflight failure, overwritten arithmetic traps and successful-path allocation/drop balance. Exact eight-trip/16-entry probes preserve independent budget exhaustion without reset, refunds or output publication; counter-only children retain metadata execution. The literal-loops fixture crosses build/cache/source-free standalone restoration. That literal-nesting checkpoint left own guarded exits separate; the leading-step exit evidence above now covers them. Mixed/nested loop-control payloads and resource state remain separate. Outer bool carries now preserve initialized zero-trip seeds, pre-loop snapshots and source-ordered updates through explicit canonical 0/1 word transport. Private iteration parameters decode exact i64 words back to bool, including singleton and mixed-value carries, without a new opcode, public ABI or helper-entry boundary. Enclosing branch captures traverse inserted conversions without widening source cast or Buffer authority. Independent native/reference oracles retain lazy checked calls, overwritten failures, complete preflight and successful-path allocation/drop balance; malformed seeds, projections and cast metadata reject. Exact dual-budget probes retain shared counters without resets or refunds. The bool-carries fixture crosses build/cache/source-free standalone restoration. Outer flat-i64 aggregate carries now retain initialized zero-trip seeds, exact nominal layouts and immutable pre-loop snapshots through existing scoped-i64 transport. Slot ranges follow lexical first-write and declared field order independently of helper capture order, including singleton records, multiple records and scalar companions. Native/reference independent oracles and real operand/iteration probes retain source-ordered updates, lazy checked calls, overwritten-result traps, full preflight and successful-path allocation/drop balance. Projection/seed and forged metadata drift reject without widening Buffer authority, native slot limits or the public ABI. Exact dual-budget probes retain both counters without resets or refunds. The aggregate-carries fixture crosses build/cache/source-free standalone restoration. Mixed/nested loop-control payloads and resource state remain separate; literal counted nesting follows the scoped evidence above. Iteration-local flat-i64 aggregate rebinding now preserves exact nominal layouts, initialized old snapshots and lexical joins. A typed private transport plan flattens records in declared field order, retains canonical bool words and reconstructs each nominal binding after a single branch call. Native/reference oracles cover widths 1/3/7, both directions, nested/mixed joins, source-order fields, overwritten-result traps, complete induction preflight, successful-path allocation/drop balance and forged layout/projection rejection. Exact 16-entry/eight-trip probes preserve both shared budgets without resets or refunds. The aggregate-rebinding fixture crosses build/cache/standalone restoration after source deletion. Buffer effects, resource payloads and the public ABI remain unchanged. Iteration-local bool rebinding now preserves lexical initialization, old snapshots, single/mixed scalar joins and nested arm scope through canonical 0/1 private transport. That local-rebinding step left outer carries separate; Buffer effects and the public ABI stay unchanged. Native/reference checks, real operand traces, forged-cast rejection and exact dual-budget probes retain lazy calls, reached unused-result traps and complete induction preflight. The bool-rebinding fixture crosses build/cache/standalone restoration after source deletion. Shared callback helper-entry accounting now adds a second stack-owned counter forwarded through all synchronous and scoped calls. Roots, outlined guards and continuations consume actual YIR entries before body work; neutral guards still cost one, and skipped business calls do not run. The independent default is 1,048,576 entries, with producer-only work-limit overrides. Native probes cover zero/exact/insufficient/u64-max limits, unused results, argument order, independent loop debits, lifecycle reset and dual-counter reentrant isolation. The loop-free fanout fixture crosses build/cache/standalone restoration, while rehashed limit changes reject. Conditional calls in the admitted scalar catalog now retain guards rather than eager selects. Shared callback loop-work reservations now use one stack-owned counter explicitly forwarded through synchronous and scoped helpers. Each selected loop reserves its full induction count after preflight; early exits do not refund, and zero-trip or skipped paths cost nothing. The default is 1,048,576 per callback, with a producer-only u64 override. Native probes cover exact/insufficient budgets, untouched output on trap, argument order, lifecycle resets and reentrant transport isolation; default-limit build/cache/standalone restoration retains the policy. Loop reservations are not a total node/time/memory budget; independent helper-entry accounting now bounds actual YIR call fanout. Dependency-ordered iteration calls now admit bounded loop-bearing helpers and transitive wrappers using only completed callees. Native/reference probes preserve per-invocation induction preflight, argument-before-callee ordering, lazy skipping, flat snapshots and successful-path allocation/drop balance; the aggregate-loop-calls fixture crosses build/cache/standalone restoration. Source-only discovery handles 2048 acyclic loop-helper levels while native closure budgets stay independent. Iteration-local flat-i64 helper results now remain scoped snapshots, with exact nominal layouts, copies, field projections and aggregate arguments. Guarded branches and logical edges use shared explicit effect-type modes without widening Buffer admission. Native/reference checks cover source-order field construction, ignored aggregate arguments, successful-path allocation/drop balance and whole-bound preflight; the aggregate-local-values fixture crosses build/cache/standalone restoration. Iteration-local scalar calls now use the completed pure acyclic helper closure with exact i64/bool signatures. Logical arguments remain lazy even inside i64-returning calls; native operand/iteration traces retain selected argument evaluation, ignored-argument traps and whole-bound preflight. The aggregate-calls fixture crosses build/cache/standalone restoration. Recursive source expression parsing now rejects excessive re-entry before stack exhaustion, independently of NIR and native call-depth budgets. Checked iteration-local i64 division/remainder now execute through shared scoped helpers in direct carry updates, typed/inferred locals and lazy predicates. Independent native/reference oracles cover selected and skipped paths, zero trips, signed extremes, unused results and whole-bound preflight; the aggregate-checked fixture crosses build/cache/standalone restoration. Native failures remain process traps, while reference event failures retain accepted state and close. Iteration-local i64/bool temporaries preserve lexical initialization and stored snapshots; only seeded carries escape the driver. Integration retains the independent original-decision-tree oracle alongside multi-outcome, sequence and temporary regressions. Nested conditional carry-update arms now reuse scoped iteration helpers and guarded boolean predicates with ordered updates and implicit keep; resources, providers and native preemption remain open. Neutral/per-iteration aggregates still allocated at that earlier checkpoint.

These scores describe the new beta slices only. Existing `stable/100` cells
remain evidence that their narrower protocol milestone closed; they are not a
claim that the containing architecture is finished forever.

The broad engine score is not a measured completion percentage. Seven new cells
separately track persistent sessions, resource/failure safety, image bindings,
interaction, sustained performance, native CPU dispatch and compiler ownership.
Their baselines and acceptance criteria are in
[the mainline selection contract](nuis-development-tensor-mainline.md).

The task-card protocol remains `nuis-dev-tensor-task-card-v1`. A ready card now
requires a valid `nuis-dev-tensor-mainline-v1` plan, an actionable dependency,
clean coverage, recursive hierarchy and task/handoff lineage. Selection prefers
explicit correctness interrupts, then the first incomplete declared goal, then
the weakest actionable prerequisite by `status_rank -> progress -> coordinate`.
Source is `mainline-blocking-regression` or `mainline-goal-dependency-frontier`.
Unknown references, duplicate declarations and cycles block selection without
global fallback. A closed plan reports `mainline-plan-complete`, not project or
self-hosting completion. Direct handoff preserves the selected coordinate.

The former `weakest-bootstrap-status-progress-path` and
`weakest-global-incomplete-status-progress-path` policies are historical. Raw
bootstrap and global statistics remain inspectable but do not displace an
application goal merely because an unrelated coordinate has a lower score.

Task and handoff coordinates are independently bound back to the recursive
hierarchy by `nuis-dev-tensor-task-card-lineage-v1`. The validator recursively
resolves each coordinate from the root and requires it to terminate at a
function leaf. It publishes the complete root-to-leaf task ancestry and
handoff ancestry, their deepest common ancestor, and the edge count needed to
move from one leaf to the other. A `direct` handoff must retain the same
coordinate and ancestry with transition depth zero. A
`self-maintenance-handoff` must advance to a different reachable leaf. Missing
leaves, invalid modes, inconsistent ancestry, or a non-clean hierarchy make
the lineage `invalid` and keep the task card blocked.

`nuis status` also prints the short tensor summary plus hierarchy protocol and
validation state. That makes the model part of the toolchain self-orientation
surface, not just a separate report command, and prevents task handoff from
trusting an invalid recursive projection.

## Coverage Manifest

The tensor now has a milestone-owned expected-coordinate source. The primary
source is:

`docs/reference/nuis-development-tensor.milestones.toml`

That manifest lists the coordinates that the current mainline expects to see in the
tensor:

`expected architecture/module/function coordinates`

The coverage layer derives expected coordinates from that manifest, falls back
to the Rust `DEV_TENSOR_EXPECTED_COORDINATES` emergency snapshot only if the
manifest cannot be read, compares the expected coordinate set with the actual
`DEV_TENSOR_CELLS` entries, and reports:

* `coverage_status`
  `clean` when required expected coordinates are covered and no stale/orphaned
  cells are present; otherwise `gap`
* `coverage_expected_source`
  the active source for expected coordinates, normally
  `docs/reference/nuis-development-tensor.milestones.toml`
* `coverage_expected_fallback_used`
  true only when the Rust fallback snapshot was used because the manifest could
  not be loaded
* `coverage_expected_source_error`
  the manifest load error when fallback was needed, otherwise `<none>`
* `coverage_missing_coordinates`
  expected coordinates that do not currently have a tensor cell
* `coverage_orphaned_coordinates`
  tensor cells that exist but are not declared by the coverage manifest
* `coverage_stale_coordinates`
  cells with invalid metadata, such as empty evidence or out-of-range progress
* `coverage_first_gap`
  the first missing, orphaned, or stale coordinate for quick CLI triage

Short rule:

`drift checks ask whether evidence anchors still exist; coverage asks whether
the tensor itself still spans the expected project map`

This is not yet automatic repository discovery. It is the first guardrail that
prevents the tensor from becoming only a hand-written status list. Future
versions can derive additional coordinates from galaxy manifests, Nustar
registries, and std module manifests, while the milestone file remains the
human-owned phase planning map. Existing `alpha-*` milestone IDs retain the
line that first established each coordinate; they are provenance, not a claim
that alpha is still current.

## Manifest-Backed Coordinate Coverage

The tensor now has a first manifest-backed coordinate view. It reads the stdlib
galaxy layout from `stdlib/index.toml`, compares those module names with the
current `standard-library/*/*` tensor cells, and reports:

* `manifest_coverage_status`
* `manifest_coverage_source`
* `manifest_backed_coordinates`
* `manifest_missing_modules`
* `manifest_untracked_modules`

Manifest coverage is advisory. A manifest module such as `core`
can remain untracked because not every official galaxy needs a tensor cell at once.

The useful invariant is narrower:

`if a standard-library tensor cell claims progress for std, PixelMagic,
WitSage, or ns-nova, the dev tensor can verify that the matching official
stdlib module manifest still exists`

## Milestone-Owned Coordinate Coverage

The tensor now also has a milestone-owned expected-coordinate manifest:

`docs/reference/nuis-development-tensor.milestones.toml`

This file groups expected tensor coordinates by their establishing milestone, marks whether
the milestone is bootstrap-required or optional, and gives the tensor a
project-owned source of truth outside the Rust constant table.

The current Rust `DEV_TENSOR_EXPECTED_COORDINATES` table still exists as a
checked snapshot and emergency fallback. The important change is that the
tensor now derives the primary expected-coordinate set from the milestone
manifest and compares all three sides:

* milestone manifest coordinates
* current `DEV_TENSOR_CELLS`
* Rust expected-coordinate snapshot

The milestone coverage reports:

* `milestone_coverage_status`
  `clean` when the milestone manifest covers all cells, all manifest
  coordinates have cells, and the Rust snapshot has no drift
* `milestone_coordinates`
  derived records in `milestone:requiredness:architecture/module/function`
  form
* `milestone_missing_coordinates`
  milestone coordinates that do not have tensor cells
* `milestone_untracked_coordinates`
  tensor cells that are not owned by any milestone manifest entry
* `milestone_constant_drift_count`
  parity failures between the manifest-derived coordinates and the Rust
  expected-coordinate snapshot
* `milestone_derived_cache_protocol`
  the protocol name for the generated coordinate snapshot metadata
* `milestone_derived_cache_status`
  `cacheable` when the manifest-derived coordinate set has a reproducible
  cache key; this does not imply that a cache file was written
* `milestone_derived_cache_key`
  a stable hash over normalized `milestone:requiredness:coordinate` records
* `milestone_derived_cache_coordinate_count`
  the number of coordinates covered by that generated snapshot key

Short rule:

`milestone coverage makes the tensor less hand-written: milestones own the map,
Rust constants must prove they still mirror it`

The milestone-derived cache metadata is intentionally zero-write for now. It
gives future tooling a deterministic key for generated coordinate snapshots
without creating hidden disk usage. The Rust `DEV_TENSOR_EXPECTED_COORDINATES`
table remains an emergency fallback mirror, not the preferred editing surface.

## Drift Checks

The tensor now includes a first lightweight drift-check layer.

These checks do not replace the real test suite. They only verify that selected
progress evidence anchors still exist in the repository, such as:

* frontdoor JSON fields
* workflow/artifact runtime regression assertions
* reference-document field anchors
* standard-library smoke-test and example-lane anchors
* registered Nustar domain contract anchors, including dispatch readiness and
  bridge materialization fields

The current status values are:

* `clean`
  every configured evidence anchor is still visible
* `drift`
  at least one configured evidence anchor is missing

Short rule:

`drift checks make the tensor less imaginary: if a progress cell claims a
frontdoor or document exists, the tensor can at least notice when that anchor
disappears`

The [evidence catalog](nuis-development-tensor-evidence.md) describes
individual std, provider, language and native artifact checks. Read
`nuis dev-tensor --json` for current results, not the catalog's historical
status text. During one inspection the [checker](../../tools/nuis/src/dev_tensor_drift.rs)
reads a path once for all of its checks. Results still follow registry
order. Missing and unreadable files fail their checks.

## Session history

The [live cells](../../tools/nuis/src/dev_tensor_data.rs) contain current
instructions. The [fallback inventory](../../tools/nuis/src/dev_tensor_data_inventory.rs)
preserves coordinate membership. The
[session history](nuis-development-tensor.session-history-v1.txt) is a
separate, inert record of predecessor instructions for
`standard-library/ns-nova/persistent-application-session`. Do not execute
historical commands or append them to the active `validation_command`.

`nuis dev-tensor --json` returns a top-level `session_history` with
`protocol`, `coordinate`, repository-relative `path` and `expected_digest`.
Text output prefixes these names with `session_history_`. The CLI reports
a reference, not the history body. The status protocol is unchanged.

The file starts with `nuis-dev-tensor-session-history-v1` and the coordinate,
each on its own line. A blank line precedes each bracketed field in order:
`evidence`, `next_step`, `blocker`, `next_action`, `validation_command`,
`expected_artifact`. Preserve UTF-8, LF and the final newline. The
[history contract](../../tools/nuis/src/dev_tensor_history.rs) checks
`file-sha256:` against the entire file, including labels and whitespace.
A missing or altered file causes drift and blocks task readiness. The
predecessor markers and per-field digests remain independently checked.
An archival move must not change scores, scheduling or compiler authority.

## Self-Hosting Phase Roadmap

The roadmap governance coordinate is `developer-system/dev-tensor/self-hosting-phase-roadmap`.

`stable/100` records schedule agreement, not self-hosting completion. Git
checkpoint `beta-0.10.0` activates the second of its three boundaries:

* foundation readiness through `beta-0.9.*`
* formal `stage0 -> stage1` migration from `beta-0.10.*`
* stage2-equivalent completion window from `gamma-0.5.*` through `gamma-0.10.*`

Executable readiness is tracked independently by `nuis-self-hosting-readiness-v2`
and `nuis bootstrap-status --json`; migration is active with all bounded preparation gates closed at `5/5`, while replacement authority remains false.

The five required coordinates are:

* `language-core/nuisc/bootstrap-language-subset`
* `standard-library/std/compiler-data-model`
* `language-core/nuisc/stage-neutral-ir-boundary`
* `compiler-toolchain/bootstrap/stage0-stage1-driver`
* `developer-system/bootstrap/differential-reproducibility-gate`

Subset v8 is `stable/100` through `nuisc bootstrap-check`; its twenty-one exact scalar exports add complete token pagination without widening the language surface.
All five gates have reached `stable/100`. This permits migration, not replacement.

The following milestones record the priority at the time of each check.
For the live prerequisite, use the [mainline map](../current-mainline-map.md#selected-prerequisite).

Production-bound token data, two predecessor pages per AST/NIR projection, adapter-v9 cursor export, two canonical ULEB128 structural payloads without a complete source blob, `2/2` semantic replay, and generic registration-order handoff v2 selection are now followed by a disjoint candidate-owned three-page mode. Its canonical 62-line result and `nuis-compiler-candidate-structural-pagination-v1` successor bind both third pages, all cursor lanes, complete payload hashes, independent host replay, and unchanged production-v11 predecessor pages, closing the bounded stage-neutral boundary at `stable/100` without replacement or selection authority.
Canonical recursive owned-struct layouts now have one bounded parser in `yir-core`; CPU execution and LLVM lowering consume the same grammar, variant-union returns preserve their shape, and `nuis-runtime` owns the C blob/aggregate implementation shared by normal and AppKit AOT hosts. The real `shader_result_enum_demo` build-report path now crosses host YIR execution and native AppKit linking without stale layout rejection, undefined aggregate symbols, or fixed-array string truncation warnings.
The v11 candidate trust chain binds handoff v2 and moves the stage0/stage1 driver to `usable/99`; a checked-in Linux amd64 generation binds two remote cache-bypassed clean builds to a pinned attester channel whose claim keeps replacement authority false, while replacement authorization v1 re-verifies it under a separate component-scoped registry pin, challenge, identity, and Ed25519 key, rejects attester identity or key reuse, and signs one stage0-to-candidate transition with stage0 retained as rollback. Active-state v1 repeats both trust checks, binds immutable authorization and attestation proofs, selects the stage1 candidate as active, and retains the exact stage0 build under a provider-neutral rollback selector without overwriting signed evidence. Transition v2 now binds that authorization proof and active-state identity under the same component-owner role and key, signs generation two, restores stage0 as `current`, and retains stage1-candidate as `forward`; challenge replay and predecessor, owner-key, proof, or signature drift fail closed. Dispatch v1 then replays the trust chain, resolves an unordered exact-two build/image inventory by those signed identities, byte-verifies both images, executes a private copy of `current` through the fixed `help` request, removes the staging slot, and emits a path-free `current-executed-forward-retained` receipt. Compile dispatch v1 derives a canonical rebuild request from the exact current record, executes real `bootstrap-build` through those verified bytes, rereads the result, preserves both raw path-bearing container hashes, requires equal decoded artifact semantics plus dependency, handoff, native, and reproducible identities, and emits a path-free `current-compiled-forward-retained` receipt while forward remains unexecuted. Candidate compile capability v1 reuses the production-bound adapter, folds all request bytes through Nuis exports, exact-execs a byte-verified stage0 provider without a shell, requires the same rebuild semantics, and grants neither replacement nor selection authority. Candidate preselection v1 replays the complete generation-two signature and deep production lineage, binds the transition, production, capability, result, and explicit stage0 provider dependency under the continuing component-owner Ed25519 key, and authorizes generation-three review while final selection and replacement remain false. Candidate compile capability v2 now deep-verifies that production lineage, executes the exact adapter over all five candidate handoff payloads with closed stdin and a cleared environment, and binds a canonical 53-line front-end result reconstructed from stage folds, token pagination, bundle identity, and both AST/NIR checkpoints; runtime provider dependency is false, direct stage1 front-end compile is true, and native materialization plus both authority flags remain false. Component representation differential v1 walks every registered handoff-v2 selection without stage-specific branches and binds selected and recovered payloads beside the byte-stable thirteen comparisons. Reproducibility v2 preserves the exact canonical v1 bytes and aggregate, rebuilds v1 from both clean roots, and binds each root's distinct sidecar plus internal report hash; per-root replay reaches `4/4` semantic equivalence, closes the differential/reproducibility gate at `stable/100`, and leaves replacement authority false.
Data model v11 reaches `stable/100`: it preserves every v9/v10 identity, the 24-byte `CompilerChunkedPayload`, and the frozen twenty-one-export subset, then forwards the complete three-object, 44-byte arena and registry through two owned Nuis helper boundaries before typed projection. Registry identity `1593840720`, typed identity `94500080`, envelope identity `1520342505`, page identities `934788601`, `1001962162`, and `1407376619`, stable index two, complete identity `551151124`, and native exit `130` remain unchanged. A valid but mismatched v9 registry fails with code three without changing the arena under its correct registry; forged-identity and full-capacity failures remain atomic, and no host collection, pointer identity, FFI, new import, type, or scalar export is introduced.
The same stage0 driver now records a measured implementation optimization: helper-lane indexing, dense integer lowering/GLM graph verification, integer edge identities with borrowed node/resource lookup tables, hash-backed lowering node/resource and edge membership indexes, targeted proof-hash optimization, one normal AOT invocation after subset admission, and direct comparison of disk-verified handoff payloads against already rendered pipeline text reduce controlled compiler-data samples from 268.59 seconds to 19.94 seconds on a cold cache miss; the established cache-hit baseline is 1.57 seconds and the latest sample is 1.62 seconds. Successive graph-index samples reduce retired instructions from 175.44 billion through 166.73 billion to 159.15 billion and peak footprint from 266.7 MB through 259.6 MB to 244.1 MB while preserving byte-identical AST/NIR/YIR/LLVM/shim outputs, native exit `130`, and all semantic, canonical, hash, disk-read, and YIR verification. Recursive async helpers also enter their precompiled direct-call path before unsupported inline recursion is rejected; those optimizations do not freeze the ABI or grant replacement authority.
The stage0/stage1 driver is now `stable/100`: fresh-source capability v1 binds the immutable signed successor to one exact candidate-owned 56-byte source-to-token/AST/NIR/YIR execution, and reserved subset-v8 ordinals materialize canonical `nuis-compiler-candidate-nsld-input-v1` identities `12832741133` and `9279238763` with fold `1403051547`. The byte-verified adapter runs both modes with closed stdin and a cleared environment before publishing any output; its materialization capability binds all input, adapter, lineage, and process evidence while keeping stage0 handoff, provider dependency, native object, replacement, and selection false. `nsld candidate-input` consumes the shared strict parser and advances to a registered object-writer decision without selecting Mach-O, ELF, or PE. Reproducibility sidecar binding, bounded three-page stage neutrality, persistent Galaxy trust, and v11 complete-arena forwarding now close all five migration-entry gates. Global ordering resumes at `heterogeneous-runtime/data/provider-neutral-data-fabric`; candidate-owned native object emission, wider source coverage, complete-stream structural pagination, and arbitrary multi-action aggregate backedges remain open, while scoped-call recursive-scalar aggregate state now crosses native loop backedges without changing subset v8 or granting replacement authority.

## Runtime Lifecycle Loader Bootstrap

The first beta runtime coordinate is:

`native-binary-system/nuis-runtime/lifecycle-loader-bootstrap`

Its protocol is `nuis-runtime-lifecycle-bootstrap-plan-v1`. The
platform-neutral planner consumes verified image admission, container handoff,
loader entry identity, relocation agreement, lifecycle hooks, provider
dispatch status, clock/GLM runtime-service bindings, complete mapped-section
and applied-relocation sets, and scheduler identity. It emits a strictly
ordered variable-length chain and emits no stages when any required identity drifts. `nuis-host-runner` now acts
as an adapter into this shared runtime contract rather than owning a parallel
post-validation launch sequence. Nsld derives `runtime.clock-root` from its
validated clock protocol and `runtime.glm-root` from the compiled artifact plus
heterogeneous `glm.*` sidecar contracts. Both are immutable metadata bindings,
and Nsdb now preserves the verified binding-table hash even when no provider
selection is present.

The coordinate is `stable/100`. The
`nuis-runtime-lifecycle-bootstrap-plan-identity-v1` deterministically covers
entry, section and relocation tables, every normalized mapping/application,
runtime services, lifecycle, provider dispatch, and scheduler state. Nsld
derives it from real patch application plus byte audit, persists it in the
container-loader handoff, and Nsdb independently validates it before replay.
`nuis-runtime-lifecycle-bootstrap-execution-v1` now binds one owned image
mapping plus non-cloneable section, relocation, and runtime-service
capabilities to that exact identity. Its private context is created only when
the resource sets and mapped ranges match, is consumed exactly once, activates
clock/GLM services after relocation consumption, and produces a fail-closed
`nuis-runtime-compiled-entry-transfer-v1` result. `nuis-host-runner` now gates
lifecycle entry on that transfer result rather than plan readiness alone.
`nuis-executable-memory-adapter-v1` adds the first native-host boundary. Its
Unix adapter validates section identity/hash, the fixed lifecycle-context ABI,
entry bounds, canonical target architecture, host-architecture equality, and
instruction alignment before allocating. It writes through RW pages only,
flushes the instruction cache where required, then seals the mapping RX. The
runtime test thunk returns the ABI version read through the immutable context
pointer. The call remains an explicit unsafe boundary because hashes and
architecture identity cannot prove arbitrary machine-code ABI behavior.

Nsld now emits a deterministic `nuis-native-entry-code` asset for AArch64 and
x86_64. Eight reserved bytes precede the instructions as the lifecycle
relocation slot; the loader symbol starts after that slot and hashes only the
callable bytes. The entry is appended only to the unified container, so native
object writers remain independent. The container persists
`nuis-runtime-lifecycle-entry-context-i64-v1` plus canonical `aarch64` or
`x86_64` machine identity. Nsld includes that identity in the container hash and
structured verifier, while runtime plan identity, execution context, compiled
entry transfer, and executable-memory request preserve it. Both runtime
planning and `nuis-host-runner` reject ABI, symbol-range, symbol-hash, or
machine-identity drift. Host-runner
now locates the real container payload after the capsule marker and zero
alignment padding, uses its actual hash and size as the runtime mapping
identity, restores only the declared relocation slot before checking the
enclosing section hash, and independently verifies the exact loader-symbol
code slice. Those bytes reach `NativeHostExecutableMemoryAdapter::prepare` and
become a sealed RX mapping. A tamper test
changes the inner code while recomputing the outer NSB hash and proves that no
executable mapping is prepared. Invocation authority is now type-enforced:
`ExecutableEntryPreparation` has no direct call operation. The opaque,
non-cloneable `nuis-native-entry-invocation-permit-v1` must be issued from the
same ready transfer and consumed to create an `AuthorizedNativeEntry`; permit
identity drift invokes nothing. Ordinary host-runner validation intentionally
does not issue a permit. The explicit `--invoke-native-entry` path constructs a
fixed 64-byte `nuis-runtime-lifecycle-entry-context-v1`, verifies its transfer
claim, consumes one permit, and records invocation/return evidence. The actual
Nsld AArch64 thunk reads context version `1` before returning `0`; x86_64 SysV
and Win64 use their registered first-argument registers. The loader-bootstrap
coordinate is therefore stable. The next runtime coordinate is capability-safe
lifecycle-context dispatch: opaque clock/GLM/scheduler handles are present, but
the native entry cannot yet invoke a versioned runtime service table through
them.

## Linux CUDA Provider Bring-Up

The next heterogeneous coordinate is:

`heterogeneous-runtime/linux-cuda/cuda-provider-bringup`

Its first protocol is `nuis-linux-cuda-host-probe-v1`. The repository-owned
probe separates PTX compiler readiness from driver/device launch readiness.
The first x86_64 Linux host emits PTX 8.0 for an `sm_89` vector-add kernel. A
maintenance reboot repaired the discovered driver mismatch, and the independent
`nuis-cuda-runtime-smoke-v1` fixture now proves real allocation, transfer,
launch, synchronization, readback, and `[11,22,33,44]` comparison.

The coordinate is `stable/100`. Kernel Nustar now
registers `kernel.cuda.ptx8_0.v1`, YIR emits a CUDA backend variant, and AOT
produces deterministic PTX 8.0 with both an internal source hash and the
existing payload/artifact hash envelope. The exact sidecar PTX assembles and
executes through the CUDA Driver API on the real device with
`[11,22,33,44]` output.

Kernel Nustar also owns `cuda.nvidia-gpu.bundle.v1`. The generated provider
manifest now contains four sorted bundles and cross-binds the CUDA family,
runner profile, execution adapter, and Rust static registration without adding
CUDA branches to either generic selector. The execution registration now
materializes a content-addressed 64-bit Linux Driver ABI adapter only on a
probe-ready CUDA host.

The provider-neutral `nuis-provider-code-asset-descriptor-v1` now carries
format, target, visible entry, package-relative path, byte length, digest
contract, and content hash through both single and collection requests.
Partial descriptors, absolute or traversing paths, and malformed FNV bindings
fail closed. Additive `nuis-provider-code-asset-descriptor-v2` preserves the scalar primary entry and adds a bounded unique entry set; raster assets bind vertex/fragment symbols to one byte identity and reject entry drift before provider handoff.
`nuis-kernel-code-asset-registry-v1` is now the single authority for the CUDA PTX bytes, target, entry, package-relative file name, and digest
contract. The asset also owns its minimum compute capability. The bytes are
now produced by `nuis-kernel-ptx-emitter-registry-v1`, which consumes a
`nuis-kernel-yir-codegen-table-v1`. Normal AOT reparses and verifies its
emitted project YIR, requires its CUDA target contract, and records source
version/hash, total and function-owned Kernel node counts, target, extracted
source functions, entries, typed parameters/results, and
`nuis-kernel-yir-codegen-function-v1` bodies represented by YIR
`Node`/`Operation` values. The table is emitted as
`nuis.domain.kernel.codegen-table.toml`, participates in artifact hashing, and
is passed explicitly to the PTX emitter. Registered `kernel.add_f32` and
`kernel.mul_f32` nodes lower into parameter ABI, thread indexing, bounds
guards, global loads/stores, and PTX arithmetic; unsupported instructions fail
closed. A real x86_64 project binds five Kernel source nodes, and both optional
`ptxas -arch=sm_89` differential assembly and the real CUDA Driver route accept
the table-produced bytes.

`nuis-yir-function-table-v1` now provides that missing backend-neutral
boundary. Functions carry entry/helper/provider roles, typed parameter nodes,
typed value/borrowed/owned results, and ordered body membership. Syntax
round-trips all records, verification rejects unknown or multiply owned nodes,
and lowering preserves `main`, direct-call helpers, structured returns, and
profile-ref rewrites. Empty returns infer canonical `Unit`, and a `Unit` entry
receives a deterministic `i64 0` executable ABI boundary. The real CUDA
project reports one `main` entry, five total Kernel nodes, four function-owned
Kernel nodes, and an i64 value result.

The coordinate remains active because the extracted project body uses tensor,
add-scalar-axis, reduce, and element operations while the first PTX ABI
accepts vector add/mul provider entries. The two emitted workload bodies are
still selected from the provider-neutral Kernel registration. The next step is
to select verified reachable source nodes and adapt the first supported
project arithmetic shape into an exact provider codegen entry, rejecting
unsupported shapes explicitly.
The `official.kernel` input registration verifies those emitted bytes and
produces an Nsdb-validated two-request graph. Vector-add consumes two ordered
f32 artifact inputs; scale consumes its transferable output through a
GLM/time-bound dependency edge. The Linux runner executes both entries beneath
the normal persistent Nuis worker,
dynamically resolves `libcuda.so.1` without CUDA headers or SDK linkage, loads
the hash-bound PTX, launches vector-add on a real RTX 4050, writes the result
into the worker-owned `NUISPFD1` descriptor, passes exact output comparison,
and closes the graph-owned result. The graph close now validates equal session
and persistent-worker sequence clocks, a positive Nuis dispatch receipt, the
request's complete output-role set, and its GLM ownership tokens before it
emits hash-bound `nuis-provider-completion-evidence-v1` and
`nuis-provider-glm-release-evidence-v1` records. Nsdb now rereads the actual
post-execution payload, verifies its evidence and collection hashes, recomputes
every completion and release token, and persists those structured fields in
the completion handoff. Nsld final-output replay carries them beneath the
existing final-image binding proof and immutable dispatch authority. The
official post-seal heterogeneous smoke seals the image first, executes only
after dispatch authorization, verifies the newly written payload hash, and
then observes the same completion/GLM evidence through Nsld.

`nuis-cuda-device-selection-registry-v1` now keeps selection policy inside the
CUDA provider registration. Both requests carry the
`capability-ranked-lowest-ordinal` policy plus the asset-owned `sm_80` floor,
not a concrete ordinal. The adapter enumerates a
`nuis-cuda-device-inventory-v1` inventory, chooses the highest capable device
with the lowest ordinal as a deterministic tie-breaker, and emits
`nuis-cuda-device-selection-v1`; Nsdb independently verifies the inventory
count and request-bound policy/capability values. Synthetic multi-device tests
prove ordering while the real host continues to record
`cuda:nvidia-gpu:ordinal-0:sm_89` in both native outputs. The compiler
frontdoor, request parser, Nsld object writer, and replay logic gained no CUDA
branch.

Runtime completion is deliberately not represented as immutable compile-time
image data. It is append-bound to the sealed image lineage after execution.
Nsld now writes a real ELF64-amd64 relocatable object that Linux `file` and
`readelf` accept, including 16 sections, `__nuis_entry`, and six
`R_X86_64_64` relocations. The generic seal path produces a self-contained
CUDA NSB, verifies its immutable dispatch table, authorizes post-seal execution
on a real RTX 4050, receives exact hashes `0xdc51cb8047a381e1` and
`0x40372e9bd3b02048`, proves one direct-transfer receipt and two completion
records, refreshes repeated materialization evidence, and replays verified
completion and GLM release tokens through Nsdb and Nsld. Remaining work is
breadth: inventory-backed multi-device policy, additional kernel shapes, CUDA
graphs, and native device-code evolution. NVIDIA `nvcc`/`ptxas` remain optional
differential-validation tools and must not become build, packaging, deployment,
or runtime requirements.

See
[linux-cuda-provider-bringup.md](linux-cuda-provider-bringup.md)
for the host-neutral probe command and bring-up order.

## Current Role

The first implementation is static and intentionally conservative. It is not a
replacement for tests, release checklists, or Nsld/Nuis frontdoor reports.

It is a development-system index over those surfaces, with a small drift-check
layer over the most bootstrap-critical anchors.

The first useful jobs are:

* keep CLI closure, Nsld, std, language-core, Nustar, and native-binary work in one comparable view
* make weak cells explicit instead of hiding them in broad status prose
* separate `host runnable`, `Nsld-owned ready`, and `self-owned binary assembly` as different functions instead of one overloaded "binary works" claim
* let `nuis` name the current application's weakest actionable dependency without losing separate bootstrap diagnostics
* preserve the provenance of Alpha and Beta milestones as more work moves into Nuis
* split broad goals into smaller coordinates without erasing evidence or reporting a false project-wide 100%
* preserve the completed foundation-through-`beta-0.9.*`, active migration-from-`beta-0.10.*`,
  and `gamma-0.5.*` through `gamma-0.10.*` completion window without confusing phase activation with implementation completion

## Current Honesty Boundary

The tensor is a progress model, not a contract freeze.

Cell names can change through explicit protocol updates when the
architecture changes. The stable part is the coordinate idea:

`architecture x module x function -> status/progress/evidence/next_step/task-card`

The task-card layer is intentionally small: protocol/source/status/ready,
handoff metadata, `blocker`, `next_action`, `validation_command`, and
`expected_artifact`. It lets the selected goal dependency become a concrete
work item without turning the tensor into a full issue tracker. Its recursive
lineage adds reachability evidence rather than scheduling policy: downstream
tools can prove where a handoff came from without coupling the tensor to a
specific Nustar or finite backend combination.

Future work should move cells from static entries toward generated readings
from:
* checked tests
* frontdoor JSON fields
* Nsld reports
* docs/reference anchors
* package manifests
* roadmap milestones

The first drift checks are intentionally narrow. Future checks should become
milestone-owned instead of merely field-owned, so they can verify examples,
packages, and command workflows as well as names in source files.
