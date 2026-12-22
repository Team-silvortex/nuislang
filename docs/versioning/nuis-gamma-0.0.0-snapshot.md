# Nuis gamma-0.0 Git Snapshot

Audit date: 2026-12-22. The filename identifies the minor line.

| Identity | Git commit | Commit date |
| --- | --- | --- |
| Previous minor tip, beta-0.20.9 | `04169ec6` | 2026-12-21 |
| Latest committed patch at this audit, gamma-0.0.0 | `00e5ec29` | 2026-12-22 |

## gamma-0.0.0

Gamma starts at patch zero after the [final Beta checkpoint](nuis-beta-0.20.0-snapshot.md#beta-0209).
The [original source](https://github.com/Team-silvortex/nuislang/commit/239f81b48e8d47a7374c043a8a2115d0ddeeccf9)
was tested on 2026-12-21. Its commit subject and the notes in `cb6e75a6`
were one patch ahead. The [corrected version commit](https://github.com/Team-silvortex/nuislang/commit/00e5ec29c09e44beb702c9dbe33e5a1192fe93b7)
keeps that implementation. The earlier subject does not consume the next patch.

See the [developer preview notes](../../site/gamma-0.0.0.html)
for examples and the [checklist](nuis-gamma-0.0.0-release-checklist.md)
to reproduce the checks. This is a source checkpoint, not a binary release.

## What changes in Gamma

Keep [ns-nova](../current-mainline-map.md#selected-prerequisite) as the
application that exercises compiler, provider and delivery contracts together.
Move compiler decisions to Nuis in small units with an independent stage0
comparison. Changing the phase name grants neither new hardware coverage
nor ownership of a compiler stage.

The opt-in frontend now builds **22 Nuis components**, up from 19 at the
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

## Evidence and remaining work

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
