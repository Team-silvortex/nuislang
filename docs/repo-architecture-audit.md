# Repository Architecture And Storage Audit

## 2026-12-21 Gamma Entry

The [Gamma development snapshot](versioning/nuis-gamma-0.0.0-snapshot.md)
starts from the final Beta commit, not a fabricated Gamma commit. This
pass separates active state from history; it does not transfer compiler
ownership. The [workspace check](../scripts/check-workspace-architecture.py)
reports 30 packages, six registered domain crates and 83 normal/build edges.
The existing `sha2` dependency now also checks repository evidence in
`nuis`; no new package or domain edge is required.

### Tensor storage and readers

| Responsibility | Source of truth |
| --- | --- |
| Current progress, selected task and runnable command | [Live cells](../tools/nuis/src/dev_tensor_data.rs) and [application dependencies](reference/nuis-development-tensor.mainline.toml) |
| Required coordinates | [Milestone manifest](reference/nuis-development-tensor.milestones.toml) and [fallback mirror](../tools/nuis/src/dev_tensor_data_inventory.rs) |
| Earlier session fields | [Inert v1 file](reference/nuis-development-tensor.session-history-v1.txt) and [integrity check](../tools/nuis/src/dev_tensor_history.rs) |
| Per-inspection evidence | [Ordered drift checks](../tools/nuis/src/dev_tensor_drift.rs), one read per path |
| Status output | [Shared report](../tools/nuis/src/dev_tensor_render.rs), [JSON](../tools/nuis/src/dev_tensor_render/json.rs) and [text](../tools/nuis/src/dev_tensor_render/text.rs) |

Six session fields had grown to include their own predecessor records.
All six archived values reproduce their original digests. Twenty earlier
checkpoints retain their six-field checks. All 234 checks referencing
only the old session text now point to the archive. The digest fails on
a one-byte change even if every literal anchor remains intact. The
[protocol](reference/nuis-development-tensor.md#session-history) describes
the new reference. Old command strings are not current instructions.

In the same checkout, `nuis dev-tensor --json` fell from 2,845,840 to
1,096,257 bytes (61.5% smaller). This is an output-size comparison, not
a speed benchmark. The 37 cells retain their scores, order and active
instructions except for the phase note. The previous 4,900 drift IDs
retain their order; one integrity and three contract checks bring the
total to 4,904. Selection, task readiness, hierarchy and `bootstrap-status`
were unchanged. After separating the two renderers, both output formats
were byte-identical to their pre-split versions.

### Navigation and verification

The [mainline map](current-mainline-map.md) routes by failure boundary.
The [compiler guide](reference/nuis-bootstrap-token-hex.md) retains the
old section bookmarks, with full [window](reference/nuis-bootstrap-showcase-window.md)
and [binding](reference/nuis-bootstrap-showcase-bindings.md) receipts in
their own files. The [drift catalog](reference/nuis-development-tensor-evidence.md)
is separate from the [live model](reference/nuis-development-tensor.md).

The [checklist](versioning/nuis-gamma-0.0.0-release-checklist.md) separates
workspace checks, compiler generations and live application checks. On
macOS arm64, both candidates matched stage0 across 22 components. The
memory suite passed 71/71. The entry run of native control flow passed
75/76: the counted return produced 12 instead of 14. The subsequent
[lowering fix](versioning/nuis-gamma-0.0.0-snapshot.md#evidence-and-remaining-work)
preserves the original expected value and checks it in each compiler.

### Test input ownership

The first full CLI run created compile caches under 19 example projects
(168,372 KiB). A temporary output directory did not isolate them because
the [cache key](../tools/nuisc/src/cache_key.rs) selects the input project
as the cache owner. The CLI and compiler tests now share an
[input staging helper](../tests/support/example_inputs.rs) for flat
projects. It copies regular top-level `.ns` and `.toml` files, not symlinks,
prior output, nested projects or `.nuis`. Each test retains its own directory
until its last build. The [headless check](../tools/nuis/src/artifact_device_sample_shader_headless_tests.rs)
requires a cold miss followed by a hit for the same private input.
After the serial CLI rerun, `examples` stayed at 6,820 KiB with zero
`.nuis/cache` directories under `examples/projects`. The separate
provider worker cache belongs to the tool, not the example project.
The production cache key and application build path do not change.

The macOS arm64 rerun passed 382/385 CLI tests. The [three failures](versioning/nuis-gamma-0.0.0-snapshot.md#evidence-and-remaining-work)
also failed in isolation at `04169ec6` with the same diagnostics after
normalizing temporary paths.

### Storage

In this checkout `target/debug/deps` accounted for 2,507,200 KiB of
libraries, 1,335,124 KiB of objects and 299,416 KiB of metadata before
cleanup. The [read-only audit](../scripts/disk-audit.sh) reports these
categories separately from removable outputs. The
[scoped cleanup](repo-cleanup-candidates.md#cleanup-commands) removed
25 regenerated entries, taking the tree from 5,811,364 to 5,527,592 KiB.
That includes caches from the validation run, not just preexisting files.
All pending edits, 34 top-level debug tools and libraries, and the named
window probe retained their hashes. Filesystem free space is a separate
measurement and can change for reasons outside this checkout.

## 2026-12-21 Maintenance

Baseline: `beta-0.20.8` at `9a87a9b5`. The
[workspace graph](../scripts/check-workspace-architecture.py) has 30 packages,
six domain crates, 83 normal/build edges and seven dev edges. No declared
boundary violations were found. This is not full isolation: both `nsdb` and
`nsld` still depend on `nuisc`, and `nsld` also depends on `nsdb`. Keep
compiler internals out of new consumer interfaces. Maintenance does not
raise [development tensor](reference/nuis-development-tensor-mainline.md) scores.

### Compiler Test Ownership

Five over-budget suites now route to 24 private test modules split by responsibility.
Cargo targets and module filters remain; exact test paths may include a subgroup.
No Rust file needs a [line exception](repo-file-line-policy.md).

| Suite | Cases | Boundary |
| --- | ---: | --- |
| [Memory](../tools/nuisc/tests/memory_compile.rs) | 71 | Addressing, byte slices and guards, host I/O, scalars, tasks, text, threads |
| [Network](../tools/nuisc/tests/network_compile.rs) | 46 | HTTP, lanes, loop control, sessions, transport |
| [GLM](../tools/nuisc/tests/glm_verify.rs) | 50 | Ownership, profiles, tasks, threads |
| [Try expressions](../tools/nuisc/src/frontend/tests_try.rs) | 28 | Operands, async, branches, consumers |
| [Post-flow lowering](../tools/nuisc/src/lowering/tests_loop_post_flow.rs) | 26 | Control, nesting and branched carries |

The mechanical split preserved all 218 results, including seven failures.
Three [network checks](../tools/nuisc/tests/network_compile/loops.rs) now
verify NIR control transfers, the scoped effect loop and bounded execution
of both folds in each recipe instead of obsolete opcode names. Four existing
[byte-slice cases](../tools/nuisc/tests/memory_compile/bytes.rs) still failed
after the split. They pass unchanged after the compiler fix below.

### Guarded Byte Comparisons

The [prefix and suffix builtins](../tools/nuisc/src/frontend/call_routing_bytes.rs)
test the window length before comparing bytes. The
[predicate outliner](../tools/nuisc/src/lowering/buffer_loop_outline/logical_conditions.rs)
passes scalar projections and borrowed Buffer handles to a guarded helper.
The suffix subtraction, offset addition and `host_compare_bytes` all depend
on the guard. Other effectful calls still face the normal
[short-circuit rejection](../tools/nuisc/src/lowering/core_exprs.rs).

The [LLVM word signatures](../crates/yir-lower-llvm/src/extern_abi.rs) also tell
the [AOT adapter](../tools/nuisc/src/aot_c_shim_source.rs) which byte wrappers
are needed when no source extern exists. The three new
[regressions](../tools/nuisc/tests/memory_compile/byte_guards.rs) check actual
YIR reads, effect edges and native binaries. Changing one of two independent
buffers changed the next comparison.

On macOS arm64, stage0 and two successive frontend candidates each cold-built
and ran the [byte-buffer example](../examples/ns/memory/hello_byte_buffer.ns)
(stdout `186`, exit 0) and the unchanged `compiles_standardized_byte_slice_helper_api`
source (exit 9). For each input, source, tokens, AST, NIR, YIR, LLVM, host shim
and stage handoff were byte-identical across all three builds. This checks
frontend parity with shared lowering, not independent backend implementations.

### Build And Fixture Storage

* The [test directory guard](../tools/nuisc/tests/support/fixture.rs) owns a unique
  fixture until the test exits, including unwinding. The same 91 compiler
  tests left 57 fixture directories before the change and none after it;
  two additional tests cover isolation and unwind. Library and
  [CLI tests](../tools/nuisc/tests/artifact_cli.rs) use the same
  [fixture setup](../tools/nuisc/tests/support/mod.rs) to stage top-level
  Nuis sources and manifests separately from outputs. This also covers
  the [showcase bundle](../tools/nuisc/tests/ns_nova_showcase_compile.rs)
  and [owned FFI object](../tools/nuisc/tests/ffi_owned_object_compile.rs).
* The [candidate driver](../tools/nuis/tests/compiler_structural_projection_candidate/driver.rs)
  stages the manifest and source inputs in its private directory, not the
  example's cache. All four candidate tests passed after cache removal,
  including the two independent clean builds.
* The first [scoped cleanup](repo-cleanup-candidates.md#cleanup-commands)
  reduced one checkout from 12,080,404 to 5,522,540 KiB (6.25 GiB reclaimed).
  Checksums of edited files, top-level debug tools and libraries, and the
  named window probe were unchanged. These are local measurements, not
  guaranteed savings. Build outputs can grow again on the next test run.

## 2026-12-12 Maintenance

Baseline: `beta-0.19.9` at `6263f57f` plus local changes. The offline
[dependency check](../scripts/check-workspace-architecture.py) still finds
29 packages, six registered domain crates and 76 normal/build edges. No
declared boundary violations were found. This excludes dev-only dependencies
and does not certify runtime isolation.

### Responsibilities And Direction

| Owner | Responsibility | Gate |
| --- | --- | --- |
| ns-nova and PixelMagic | Nuis edit state, selection coordinates and raw source bytes | Apply the recovered selection after panning away, not the live rectangle. |
| Nuisc and the native host | Compile the registered callback; publish a frame and state only after acceptance | Compare stage0 and candidate builds of the same strict registration. |
| Window adapter and provider | Deliver events, submit work and return physical completion | Check one install per accepted draw and no reuse on a no-frame reply. |
| Test harness | Script inputs separately from the byte oracle | Portable [event tests](../scripts/tests/test_native_crop_scenario.py) supplement, not replace, the [paired Metal check](reference/nuis-bootstrap-token-hex.md#live-window-comparison). |

Use the [mainline selector](current-mainline-map.md#selected-prerequisite)
for the current task. Keep the README and map as routers; the tensor's drift
checks now require both to link to the live window evidence and distinguish
the strict registration. Housekeeping does not increase functional scores.
The tensor data file is now 1,949,425 bytes in 798 lines. Treat historical
payload extraction as a separate, versioned reader migration with hash
equivalence checks, not an opportunity to discard earlier checkpoints.

### Storage Ownership

The initial workspace measured 6,981,652 KiB. Root `target/` accounted for
5,469,444 KiB and two example caches for 1,385,012 KiB. Incremental state was
empty. These are rebuildable outputs, not a reason to remove tests or sources.

The compiler caches by **input project**, so a private output directory alone
does not isolate a build. The [headless image suite](../tools/nuis/tests/headless_image_loop.rs)
now stages just the showcase sources and manifests under each test's existing
artifact guard. Control and fault variants share this build path; caches and
outputs expire together on normal return or unwind. This trades warm reuse for
isolation in these tests only. It does not change developer cache policy.

The [workspace cleaner](repo-cleanup-candidates.md#cleanup-commands) includes
hashed Cargo examples in `--build-binaries`, but retains named executables and
dependency libraries. It rejects conflicting cleanup scopes.

### Verification

- Stage0 and the component-seeded candidate each built a cold strict
  `reload` bundle. Across four paired Metal window scenarios, acknowledgements,
  bindings, uploads, installed frames, saves and exports matched. The separate
  headless suite passed eight tests serially. Its opt-in `strict_image`
  comparison needs two different bundles and was not run. The example cache
  path, size and modification-time inventory matched before and after the suite.
- The 47 maintenance tests, 51 tensor tests, both line-budget checks, formatting
  and local documentation link verification passed.
- Immediately before and after cleanup, `du -kx -d 1 .` reported 6,985,920
  and 4,300,244 KiB. Removing 27 ignored outputs reduced the workspace by
  2,685,676 KiB (2.56 GiB). The remaining root Cargo tree was 4,183,632 KiB;
  examples were 6,800 KiB. SHA-256 matched across deletion for 29 modified
  or untracked files, 12 root debug tools and the named window probe. A second
  dry-run selected nothing. No global store, sibling project or Git history
  was pruned.

## 2026-12-03 Maintenance

Baseline: `beta-0.19.6` at `06f729b5`, with local development in progress.
The offline dependency audit found 29 packages, six domain crates, 76 distinct
normal/build edges and no violations of the declared layering rules. This does
not imply that the tools are independent: Nsdb still depends on Nuisc and Nsld
on both. No dependency or runtime contract was changed in this pass.

- The NIR verifier's shared fixture now registers ownership, control-flow and
  capability suites. All 61 test bodies were preserved and passed. The 1,787-line
  exception was removed rather than raised; the largest new suite is 853 lines.
- The 827-line aggregate-value drift catalog was split by responsibility,
  preserving all 68 entries in order. Six state checks now verify the import of
  the shared event bound, and a separate check pins its definition to 64 in
  the wire module. Runtime limits were not changed.
- Immediately before and after cleanup the workspace measured 11,148,732 KiB
  and 6,695,560 KiB (`du -sk`). Removing 61 ignored outputs reduced the tree
  by 4.25 GiB; examples ended at 6.6 MiB and the retained root Cargo tree at
  6.3 GiB. All 12 top-level debug executables and 52 modified/untracked files
  were byte-identical across deletion. No shared temp sweep was performed.
- For fixture-heavy local tests, [with-test-tmp.sh](../scripts/with-test-tmp.sh)
  runs one command with a private temporary directory and removes it on normal
  success or failure. It does not prune older directories or Cargo libraries.
  Cleanup was followed by a cold native build and both CLI short-circuit runs.

The detailed baseline below is historical; its counts and free-space samples
are from October, not the current workspace.

## October Baseline

Audit date: 2026-10-28. Git baseline: beta-0.18.3 at `2c5b4796`.
The pending [i64 XOR follow-up](reference/nuis-native-i64-xor-argument-print-v1.md)
is preserved, not committed, removed or revalidated as a new runtime feature.
This audit separates dependency ownership, source organization and generated
storage. It is not whole-workspace semantic or physical-device acceptance.

## Actual Workspace Graph

The offline Cargo metadata graph contains 29 workspace packages, six
`yir-domain-*` implementation crates and 74 distinct normal/build edges.
Dev-only edges are reported separately and do not define production layering.
Optional and target-specific declared normal/build dependencies are included.
The number of Rust domain crates is not the number of registered Nustars,
hardware backends or executable provider capabilities.

Arrows below mean **depends on**, not execution direction:

```text
yir-domain-*      -> yir-core
yir-syntax        -> yir-core
yir-verify        -> yir-core + built-in domain implementations
yir-exec          -> yir-core + yir-verify
yir-lower-llvm    -> yir-core + CPU implementation + yir-verify
nuisc library    -> semantics/artifact/runtime + syntax/verify/LLVM + shader helpers
nsdb library     -> nuisc + shared contracts + shader helpers
nsld library     -> nuisc + nsdb + artifact/runtime contracts
nuis CLI         -> compiler/debugger/runtime libraries
```

The [repository layout](repo-layout.md) maps directories. The
[mainline map](current-mainline-map.md) owns current task selection and separates
embedded-YIR, native CPU callbacks and private Nsld image routes.

| Owner | Current Responsibility | Boundary |
| --- | --- | --- |
| `yir-core`, `nuis-artifact`, `nuis-semantics` | Shared contracts and semantic/artifact data | Must not reach concrete domain implementations or tool frontdoors. |
| `yir-domain-*` | Domain definitions, verification/execution support | All six currently depend only on `yir-core`; no direct or indirect cross-domain dependency is admitted. |
| `yir-verify` | Built-in registry composition and verification | Linking known domains here is a composition-root role, not a reason to let domains depend on each other. |
| `yir-syntax`, `yir-exec`, lowering and host libraries | Representation, execution, lowering and host boundaries | Implementation crates must not reach tool packages. |
| `tools/nuisc` | Compiler library plus compiler frontdoor | Its location under `tools/` does not mean it is only a CLI. |
| `tools/nsld`, `tools/nsdb` | Linker/debugger libraries and frontdoors | Their compiler dependencies remain explicit debt, not full isolation. |
| `nustar-packages`, `stdlib`, `subprojects` | Registration metadata, Nuis library sources, separately owned future projects | Rust crate counts alone do not certify these surfaces or their backend parity. |

## Enforced Boundaries

[check-workspace-architecture.py](../scripts/check-workspace-architecture.py)
reads locked offline metadata without building. It follows transitive
normal/build paths within workspace members, resolves dependency identity by manifest rather than local
alias spelling, and uses the open-ended `yir-domain-` prefix rather than a
finite list of hardware combinations.

It rejects implementation/domain paths reaching tool packages, foundations
reaching domain implementations, and a domain reaching another domain. Shared
helpers cannot hide those paths. Registry composition, tool-to-library edges
and dev-only test dependencies are not falsely forbidden.

```sh
python3 scripts/check-workspace-architecture.py
python3 scripts/check-workspace-architecture.py --json
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s scripts/tests -p test_workspace_architecture.py -v
```

JSON manifest paths are repository-relative. The CI regression tests use a
fake Cargo entrypoint and do not need an installed Rust toolchain. The real
architecture check runs after Rust installation and locked dependency fetch,
before workspace compilation. This preserves the source-only cold-start gate.
The audit does not prove Rust module-level ownership, runtime registry coverage,
ABI compatibility, GLM correctness or complete ecosystem decoupling.
External registry/path-package internals are outside `--no-deps` metadata and
require separate dependency review; this is a workspace boundary check.

## Remaining Organization Debt

1. **Compiler/linker/debugger aggregation.** `nsld` and `nsdb` depend on the
   `nuisc` library in normal and build dependencies; `nsld` also depends on
   `nsdb`. Compiler, debugger and CLI packages directly use shader helpers.
   Extract reusable artifact/debug/lowering contracts by responsibility when
   their owners are clear, rather than moving code or deleting APIs blindly.
2. **Concentrated tensor ancestry.** The [Gamma split](#tensor-storage-and-readers)
   addressed the six oversized session fields. Keep new historical records
   out of live cells, review byte size as well as line count and verify
   reader compatibility before changing the history format.
3. **Legacy line exceptions.** At the initial audit, seven Rust test files and
   six Nuis recipes remained in the exact ratchet table. The subsequent
   [shader/ns-nova split](repo-cleanup-candidates.md#2026-10-28-shadernova-contract-suite-split)
   removes its 2,115-line exception, leaving six Rust tests and six Nuis recipes.
   These are live regression/source surfaces,
   not unused files. Split by responsibility and lower/remove each exception
   only after preserving registrations, bodies and focused acceptance.
4. **Repeated proof harnesses.** Scalar print families repeat transport and
   delivery mechanics. Shared harness extraction should keep mathematical
   oracles independent from the compiler and preserve per-family source
   permissions, raw words, fault prefixes, entry counts and budgets.

No live source, test, historical receipt, subproject or dependency source is
deleted by this maintenance. No legacy exception is silently widened.

## Storage And Build Policy

The initial workspace footprint was 5,399,936 KiB. Root Cargo output accounted
for 5,302,536 KiB; the source/fixture tree excluding Git and target was about
59 MiB, and Git occupied about 37 MiB. Source deletion is not the primary
storage remedy.

The existing safe cleaner selected 28 ignored outputs totaling 1,404,064 KiB:
incremental state and hashed debug build/test executables. After cleanup,
`target/` measured 4,139,800 KiB, an observed reduction of 1,162,736 KiB
(about 1.11 GiB). Hardlinks mean selected bytes and freed bytes are not equal.
All six root CLI hashes and all 21 pre-existing dirty-file hashes matched
immediately after cleanup. Libraries, Cargo downloads, source, project settings,
Git history, shared temporary storage and other projects were not removed.

Filesystem availability rose from about 5.3 GiB to about 42 GiB during this
interval. That change exceeds the removed target footprint and must not all be
attributed to this cleanup; OS reclaim and unrelated activity are not measured
by this workspace audit. Validation can recreate selected build products.

After validation, a second conservative cleanup retired six recreated hashed
executables. The final root target footprint is 4,172,992 KiB (about 3.98 GiB),
net 1,129,544 KiB below the initial target footprint (about 1.08 GiB). The safe
build-binary dry run now selects zero outputs, all six latest root CLIs remain
byte-identical across that cleanup, and incremental entries remain zero.
Filesystem availability at the final sample is about 40 GiB; the same attribution
limit applies to that system-wide figure.

Developer and test profiles now default to `incremental = false`, matching
the preceding focused validation environment. Existing debug information,
optimization levels and release configuration are unchanged. Repeated edits
can rebuild more work; developers may explicitly opt in with
`CARGO_INCREMENTAL=1` when that tradeoff is useful. This is a build-storage
policy, not an implementation of the planned Nuis-rc collector.

Use [disk-audit.sh](../scripts/disk-audit.sh) and inspect
[disk-clean-safe.sh](../scripts/disk-clean-safe.sh) before deletion. Stop builds
and tests first. The default is read-only; `--build-binaries --apply` retains
root CLIs and libraries, while `--workspace --apply` explicitly removes all root
build output. Docker/CUDA-heavy work remains a remote Linux preference.

## Maintenance Acceptance

67 distinct structural/maintenance checks passed: 37 Python maintenance tests
(including 11 new architecture/profile/CI regressions), 27 tensor tests, two
line-budget tests and one exact host-path integration. The real workspace audit
reports 29 packages, six domain crates, 74 normal/build edges, five dev-only edges
and no policy violations. Empty-Cargo-home offline metadata also succeeded; this
is not a rerun of the full Linux cold-build gate.

Formatting, whitespace, UTF-8 across 5,970 text files, 4,639 local documentation
links and locked offline metadata pass. The ordinary CLI was rebuilt with
incremental environment overrides removed; no incremental entries were created.
It reports 4,135/4,135 drift checks passing, clean coverage/manifest/milestone/
hierarchy/task lineage and a ready selected active/99 task. Source/runtime values
and the complete predecessor chain remain identical.

| Functional Field | Unchanged SHA-256 |
| --- | --- |
| `evidence` | `84f97fe616c0ead3324a28bcb31fa7446183e2b93d80fa7d49dc8312964507fa` |
| `next_step` | `df2148170098b26bf5950c763a4843923a75ae98ffc87eb761212612f3a4b7e7` |
| `blocker` | `50ef761c1a24e7775a06543b1e273739d68da83f679c9b8a3b95ecc88a29dbce` |
| `next_action` | `adfcbff1688b38fff828dfe9e8ecdeca4e9f75db1aafb8b815dea79d34c493cc` |
| `validation_command` | `3a0534058a7b8e4a79d823aaa6e96f0f59e973e692c5896b85c63a726f2588e0` |
| `expected_artifact` | `d376881a392b624e3a48ea64cf099e04c84ba454eb892cb54c1b66deb722b602` |

The six functional tensor fields are retained byte-for-byte with their hashes.
The pending XOR receipt keeps its own executed totals; maintenance does not
rerun or claim its full native delivery suite. Functional selection remains
active/99 with the source-local temporary audit as the next task. New architecture
guards update diagnostics, not capability scores. No commit or version bump is
performed.
