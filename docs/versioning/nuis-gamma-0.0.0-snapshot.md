# Nuis gamma-0.0 Git Snapshot

Audit date: 2026-12-24. The filename identifies the minor line.

| Identity | Git commit | Commit date |
| --- | --- | --- |
| Previous minor tip, beta-0.20.9 | `04169ec6` | 2026-12-21 |
| First Gamma checkpoint, gamma-0.0.0 | `00e5ec29` | 2026-12-22 |
| First Gamma patch, gamma-0.0.1 | `03090887` | 2026-12-22 |
| Latest committed patch at this audit, gamma-0.0.2 | `6071da5c` | 2026-12-24 |

## gamma-0.0.2

Use the [source commit](https://github.com/Team-silvortex/nuislang/commit/6071da5c42a59716e86eebd919abc010d2415e68)
(`6071da5c`), [developer preview notes](../../site/gamma-0.0.2.html) and
[validation checklist](nuis-gamma-0.0.0-release-checklist.md).

The optional frontend grew from 29 to **34 Nuis components**. On macOS
arm64, two successive candidates matched Rust stage0 on the following
checks. Counts are per candidate. Exit sequences use zero, one and two
extra arguments unless a single exit is shown.

| New parser component | Differential inputs | CLI diagnostics | Native result |
| --- | ---: | ---: | --- |
| [Module headers](../reference/nuis-bootstrap-frontend-components.md#module-headers) | 3,840 | 16 | `H` once, 11/21/31 |
| [Function heads](../reference/nuis-bootstrap-frontend-components.md#function-heads) | 5,760 | 24 | `F` once, 42 |
| [Struct and enum heads](../reference/nuis-bootstrap-frontend-components.md#nominal-heads) | 4,992 | 40 | 13/25/39 |
| [Type aliases](../reference/nuis-bootstrap-frontend-components.md#type-alias-heads) | 6,288 | 52 | 25/41/57 |
| [Trait declarations](../reference/nuis-bootstrap-frontend-components.md#trait-declarations) | 9,392 | 80 | 71/66/97 |
| Total | 30,272 | 212 | |

Both seeds built all 34 components cold with identical handoffs and LLVM.
The [import example](../../scripts/bootstrap/fixtures/trait_import/main.ns)
inherits the same method for `i64` and `Packet`, but overrides a second
method only for `i64`. All three builds returned 123/125/127. The
[artifact checks](../../scripts/bootstrap/declaration-artifacts.sh)
verified 54 isolated handoffs across nine producer/reader pairs. Rust
still hosts the candidates, parses `impl`, specializes defaults, checks
types and lowers programs.

The ns-nova [replay check](../reference/nuis-artifact-file-publication-v1.md#third-document-after-refusal)
records the replacement bytes with the event that consumes them. A
rejected image leaves the fifth presentation intact and uses no draw.
Both edit histories then display a third document. Undo restores the
mirror only on the second-flip path. Each recording ends with one
`Finish(7)`. Offline replay must match the original bindings and
completion ticks without dispatching new GPU work.

The [three-build comparison](../reference/nuis-bootstrap-frontend-components.md#trait-declarations)
passed 1,108 frontend tests on stage0 and 1,171 on each candidate.
All three passed 71 memory and 76 native control-flow tests. The 15
library, three CLI and 14 selected integration failures matched targeted
reruns on the pre-trait working tree. These are separate baselines,
not a full-suite pass. Hardware evidence is limited to Apple Silicon.

## gamma-0.0.1

Use the [source commit](https://github.com/Team-silvortex/nuislang/commit/03090887106ca82950af43392ae6d621928b75f8)
(`03090887`) for this patch, not the earlier mislabelled `239f81b4` described
[below](#gamma-000). See the [developer preview notes](../../site/gamma-0.0.1.html)
and [validation checklist](nuis-gamma-0.0.0-release-checklist.md).

The optional frontend grows from 22 to **29 Nuis components**. Each
candidate was compared with Rust stage0 using the same inputs:

| New decision | Differential inputs per candidate | CLI diagnostics |
| --- | ---: | ---: |
| [Control flow](../reference/nuis-bootstrap-frontend-components.md#control-flow), both statement and value forms | 16,000 | 48 |
| [Return, break, continue and await](../reference/nuis-bootstrap-frontend-components.md#simple-statements) | 23,040 | 36 |
| [Data links](../reference/nuis-bootstrap-frontend-components.md#link-statements) | 34,560 | 46 |
| [Assignment and expression statements](../reference/nuis-bootstrap-frontend-components.md#assignments-and-expression-statements) | 60,480 | 69 |
| [Statement entry](../reference/nuis-bootstrap-frontend-components.md#statement-entry) | 21,504 | 20 |
| [Primary expressions](../reference/nuis-bootstrap-frontend-components.md#primary-expressions) | 25,600 | 30 |
| [Module members](../reference/nuis-bootstrap-frontend-components.md#module-member-dispatch) | 7,680 | 42 |
| Total | 188,864 | 291 |

Two shared compiler fixes have independent execution checks:

- [Indexed compound assignment](../../scripts/bootstrap/fixtures/assignment_writeback.ns)
  evaluates the index and right-hand side once, in order. Even when the
  right-hand side overwrites the cell, the update uses its original value:
  stdout `IV`, exit 17.
- [Named calls](../../scripts/bootstrap/fixtures/module_constants.ns) accept
  module constants. A parameter or local with the same name takes precedence.
  The three native exits are 7/3/5. Three separate diagnostics cover a
  wrong-typed local, a missing name and an excess argument.

On macOS arm64, both cold generations produced matching handoffs and LLVM
for all 29 components. The [Data check](../../scripts/bootstrap/check-link-execution.sh)
observed 23 and 50, then printed 51. All three compilers emitted identical
NSBs and replayed 0, 6 and -2 as 14, -28 and 28. The live Metal image
and window checks matched stage0, including draining a second draw on
close without replacing the first image.

The workspace build passed. The stage0 frontend passed 1,091 tests;
each candidate passed 1,144. The memory and native control-flow suites
passed 71/71 and 76/76. The serial CLI suite passed 382/385. The same
[three CLI failures](#evidence-and-remaining-work) reproduced on the
parent `34fde8a0` with matching diagnostics after normalizing temporary
paths, process IDs and Cargo timings.

The 15 library and 14 integration failures in the
[focused selection](nuis-beta-0.20.0-release-checklist.md) matched the
names and diagnostics on `34fde8a0` in all three lanes. They are not a CLI
failure count. Rust still hosts the candidates and owns type checking
and lowering. No other operating system or GPU is claimed here.

## gamma-0.0.0

Gamma starts at patch zero after the [final Beta checkpoint](nuis-beta-0.20.0-snapshot.md#beta-0209).
The [original source](https://github.com/Team-silvortex/nuislang/commit/239f81b48e8d47a7374c043a8a2115d0ddeeccf9)
was tested on 2026-12-21. Its commit subject and the notes in `cb6e75a6`
were one patch ahead. The [corrected version commit](https://github.com/Team-silvortex/nuislang/commit/00e5ec29c09e44beb702c9dbe33e5a1192fe93b7)
keeps that implementation. The earlier subject does not consume the next patch.

See the [developer preview notes](../../site/gamma-0.0.0.html)
for examples and the [checklist](nuis-gamma-0.0.0-release-checklist.md)
to reproduce the checks. This is a source checkpoint, not a binary release.

### What changes in Gamma

Keep [ns-nova](../current-mainline-map.md#selected-prerequisite) as the
application that exercises compiler, provider and delivery contracts together.
Move compiler decisions to Nuis in small units with an independent stage0
comparison. Changing the phase name grants neither new hardware coverage
nor ownership of a compiler stage.

At Gamma entry the opt-in frontend built **22 Nuis components**, up from 19 at the
Beta checkpoint. The three additions own parser decisions, not AST storage:

| Component | Decision | Differential inputs per candidate | CLI diagnostics |
| --- | --- | ---: | ---: |
| [Destructuring fields](../reference/nuis-bootstrap-frontend-components.md#destructuring-let-fields) | Shorthand, renamed, discarded and nested bindings | 20,480 | 27 |
| [Local heads](../reference/nuis-bootstrap-frontend-components.md#local-declaration-heads) | Select a declaration and consume through its `=` | 12,800 | 40 |
| [Blocks](../reference/nuis-bootstrap-frontend-components.md#block-bodies) | Separate statements, implicit returns and control values; rewind unsuccessful tail probes | 18,432 | 52 |

Rust still owns the cursor, recursive calls, AST allocation, type checking,
NIR, YIR and native lowering. A normal Cargo build still produces stage0.
A candidate error is not permission to retry with the reference parser.
The [migration target](../reference/nuis-self-hosting-readiness.md) is
a planning window, not an ABI freeze or a completed self-host.

The memory suite went from 64/68 in an isolated checkout of `04169ec6`
to 71/71: four [guarded byte-slice cases](../repo-architecture-audit.md#guarded-byte-comparisons)
now pass without changing expected values, and three new tests cover
guard order, single evaluation and native linking. The live development tensor
keeps only the active session instructions; previous instructions are
[archived separately](../reference/nuis-development-tensor.md#session-history).
This moves evidence, not scores.

### Evidence and remaining work

Local macOS arm64 migration checks compared stage0 and two consecutive
candidates. Cold handoffs and LLVM agreed for all 22 components. The new
parsers matched on 51,712 differential inputs per candidate and 119 CLI
diagnostics. The entry snapshot produced identical NIR with `return 23`.
The live image and window checks compared Metal pixels and retained the
first presented frame while draining the later draw on close. This is
local evidence, not a Linux, Windows or other-device result.

The [counted return test](../../tools/nuisc/tests/control_flow_syntax_native/counted_returns.rs)
failed at `04169ec6` and before the Gamma fix (75/76 native control-flow tests).
All three compilers returned 12. The [invariance analysis](../reference/nuis-native-scalar-loop-snapshots-v1.md#typed-literal-origins)
had omitted the induction write, so YIR rebuilt `index` from the initial
record. After the fix, AST and NIR are unchanged and YIR carries both
fields. Stage0 and both candidates now return **14** from the
[same fixture](../../tools/nuisc/tests/control_flow_syntax_native/counted_return_entry.ns).
Separate cold builds returned 12 for `value`, 2 for `index` and 8 for
the zero-trip fallback. The native control-flow suite now passes **76/76**
on macOS arm64. This fixes the shared lowering, not stage ownership.

The serial macOS arm64 CLI run passed 382/385 tests, including Metal
window checks, the isolated headless cache miss and hit, IPC drain and
CoreML plan checks. The three failing [CLI cases](nuis-gamma-0.0.0-release-checklist.md#regressions-and-version-identity)
produced the same diagnostics in isolation at `04169ec6` and here:

| Case | Observed boundary |
| --- | --- |
| [Standard library source check](../../tools/nuis/src/main_tests/stdlib_and_artifact.rs) | `try_increment` in `core/result_patterns.ns` returns an owned record inconsistent with the declared nested `Result` layout. |
| [Shader result bundle](../../tools/nuis/src/main_tests/artifact_runtime_run_artifact.rs) | The AOT packer rejects `classify_error_family`'s active `ErrorFamily.ResultRuntime` result. |
| [Nsld entry without a legacy binary](../../tools/nuis/src/main_tests/artifact_runtime_run_artifact.rs) | The prepared handoff still tries to read the removed legacy artifact. |

Do not add these to the [previous focused baseline](nuis-beta-0.20.0-snapshot.md#beta-0209)
of 15 library and 14 integration failures. Those counts describe different
test selections, not a current total.

Use the [mainline map](../current-mainline-map.md) for the next application
proof and the [component inventory](../reference/nuis-bootstrap-frontend-components.md)
for compiler boundaries. Run the [checklist](nuis-gamma-0.0.0-release-checklist.md)
before publishing new claims. This entry does not establish a full-suite pass.
