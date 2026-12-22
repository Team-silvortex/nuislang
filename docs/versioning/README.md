# Versioning Notes

This directory is the lightweight anchor set for minor-line snapshots,
workflow/history checkpoints, and policy notes.

Historical command blocks are records of their original checkout, not current
entrypoints. The pre-alpha `check-0.17-*`, `check-0.18-*` and `check-0.19-*`
scripts were retired in the 2026-09-24 cleanup. Use the current-line checklist
below and the [repository cleanup policy](../repo-cleanup-candidates.md) instead.

## Read This First

### Current Line

Development is on `gamma-0.0.*`. Use the [dated snapshot](nuis-gamma-0.0.0-snapshot.md)
for the source commit and its baseline, the [developer preview notes](../../site/gamma-0.0.1.html)
for worked examples, and the [validation checklist](nuis-gamma-0.0.0-release-checklist.md)
to reproduce the checks. The [mainline map](../current-mainline-map.md) gives
current priorities. The `.0` filename identifies a series, not a release.

Detailed source/native/source-free boundaries live in the
[native session proof index](../reference/nuis-native-session-proof-index.md).
Each receipt retains its own counts and scope; use the live tensor for the next
task. Cargo/protocol versions remain independent from project releases.

### Beta to Gamma

The [final Beta checkpoint](nuis-beta-0.20.0-snapshot.md#beta-0209) closes
`beta-0.20.*`. The [first Gamma checkpoint](nuis-gamma-0.0.0-snapshot.md#gamma-000)
records the corrected version number. Its [developer preview notes](../../site/gamma-0.0.0.html)
link to that exact tree. Follow the [snapshot rule](nuis-minor-snapshot-rule.md)
when recording the next patch.

Gamma continues [application-led development](nuis-beta-0.11-application-led-mainline.md)
with ns-nova and incremental compiler ownership transfer. The version change
does not replace stage0 or move the [self-hosting target](../reference/nuis-self-hosting-readiness.md).

### Previous Minor Checkpoints

| Minor entry | Commit | Date | Validation |
| --- | --- | --- | --- |
| [beta-0.20.0](nuis-beta-0.20.0-snapshot.md) | `0364202d` | 2026-12-12 | [Checklist](nuis-beta-0.20.0-release-checklist.md) |
| [beta-0.19.0](nuis-beta-0.19.0-snapshot.md) | `2b392a16` | 2026-11-13 | [Checklist](nuis-beta-0.19.0-release-checklist.md) |
| [beta-0.18.0](nuis-beta-0.18.0-snapshot.md) | `7f61e841` | 2026-10-26 | [Checklist](nuis-beta-0.18.0-release-checklist.md) |
| [beta-0.17.0](nuis-beta-0.17.0-snapshot.md) | `ccc16af9` | 2026-10-15 | [Checklist](nuis-beta-0.17.0-release-checklist.md) |
| [beta-0.16.0](nuis-beta-0.16.0-snapshot.md) | `dff1bdbc` | 2026-10-07 | [Checklist](nuis-beta-0.16.0-release-checklist.md) |
| [beta-0.15.0](nuis-beta-0.15.0-snapshot.md) | `05951bef` | 2026-09-24 | [Checklist](nuis-beta-0.15.0-release-checklist.md) |

* [Beta-0.15.9 patch](nuis-beta-0.15.9-patch.md), `585eb409`

Their original acceptance and follow-up dates remain historical. No totals are
renamed or summed into current acceptance.

The [beta-0.15.7 patch](nuis-beta-0.15.7-patch.md) retains the typed-literal,
fresh-publication and `active/86` checkpoint; subsequent worktree proofs have
their own receipts and must not be attributed to that historical record.

The [beta-0.15.6 patch](nuis-beta-0.15.6-patch.md) retains the typed read-only
scoped input, preheader join and parent-entry snapshot checkpoint.
The [beta-0.15.5 patch](nuis-beta-0.15.5-patch.md) retains the nested typed carry
and return-invariant checkpoint.
The [beta-0.15.4 patch](nuis-beta-0.15.4-patch.md) retains the guarded branch-input
and flat typed scoped-carry checkpoint.
The [beta-0.15.3 patch](nuis-beta-0.15.3-patch.md) retains the unread-input,
shared-codec and scoped flat-i64 record-input checkpoint.
The [beta-0.15.2 patch](nuis-beta-0.15.2-patch.md) retains the record-join,
independent-seed and partial-input checkpoint. The
[beta-0.15.1 patch](nuis-beta-0.15.1-patch.md) retains the earlier capture,
snapshot and invariant-input checkpoint. Their evidence remains historical.

The previous native-session checkpoint remains historical:

* [nuis-beta-0.14.0-snapshot.md](nuis-beta-0.14.0-snapshot.md)
* [nuis-beta-0.14.0-release-checklist.md](nuis-beta-0.14.0-release-checklist.md)

Those files still record `1fcfd65` (`beta-0.14.1`, 2026-09-13); their `.0`
filenames identify the minor series, not the exact source patch.
The earlier application-session checkpoint also remains historical:

* [nuis-beta-0.12.0-snapshot.md](nuis-beta-0.12.0-snapshot.md)
* [nuis-beta-0.12.0-release-checklist.md](nuis-beta-0.12.0-release-checklist.md)

Those files still record `505c820c` (`beta-0.12.2`). The governing
application-led agreement and migration-entry history remain:

* [nuis-beta-0.11-application-led-mainline.md](nuis-beta-0.11-application-led-mainline.md)
* [nuis-beta-0.10.0-self-hosting-entry.md](nuis-beta-0.10.0-self-hosting-entry.md)

The previous curated foundation entry is:

* [nuis-beta-0.6.0-mainline-entry.md](nuis-beta-0.6.0-mainline-entry.md)

The previous curated beta anchors are:

* [nuis-beta-0.3.0-mainline-entry.md](nuis-beta-0.3.0-mainline-entry.md)
* [nuis-beta-0.1.0-mainline-entry.md](nuis-beta-0.1.0-mainline-entry.md)
* [nuis-beta-0.1.0-doc-sync-inventory.md](nuis-beta-0.1.0-doc-sync-inventory.md)
* [nuis-beta-0.0.1-mainline-entry.md](nuis-beta-0.0.1-mainline-entry.md)
* [nuis-beta-0.0.1-doc-sync-inventory.md](nuis-beta-0.0.1-doc-sync-inventory.md)

The `beta-0.2.*`, `beta-0.4.*`, `beta-0.5.*`, and `beta-0.13.*` patch sequences
remain available in Git history. No retrospective phase documents are invented
for them after the fact.

Earlier alpha anchors are:

* [nuis-alpha-0.20-mainline-entry.md](nuis-alpha-0.20-mainline-entry.md)
* [nuis-alpha-0.17-mainline-entry.md](nuis-alpha-0.17-mainline-entry.md)
* [nuis-alpha-0.16-mainline-entry.md](nuis-alpha-0.16-mainline-entry.md)
* [nuis-alpha-0.13-mainline-entry.md](nuis-alpha-0.13-mainline-entry.md)
* [nuis-alpha-0.10-mainline-entry.md](nuis-alpha-0.10-mainline-entry.md)
* [nuis-alpha-0.8-mainline-entry.md](nuis-alpha-0.8-mainline-entry.md)
* [nuis-alpha-0.8-doc-sync-inventory.md](nuis-alpha-0.8-doc-sync-inventory.md)
* [nuis-alpha-0.7-mainline-entry.md](nuis-alpha-0.7-mainline-entry.md)
* [nuis-alpha-0.6-mainline-entry.md](nuis-alpha-0.6-mainline-entry.md)
* [nuis-alpha-0.4-system-inventory.md](nuis-alpha-0.4-system-inventory.md)
* [nuis-alpha-0.4-mainline-hardening-plan.md](nuis-alpha-0.4-mainline-hardening-plan.md)
* [nuis-alpha-0.4-doc-sync-inventory.md](nuis-alpha-0.4-doc-sync-inventory.md)
* [nuis-alpha-0.1-mainline-status.md](nuis-alpha-0.1-mainline-status.md)

Use this section when the question is:

* what beta-0.15 records for native value returns, private capture aliases and
  snapshots, source-free artifact restoration, and bounded repository cleanup
* what beta-0.14 records for bounded native scalar sessions, conditional loop
  carries, artifact restoration, and the distinction between build and execution evidence
* what beta-0.12 established for persistent windows, independent cancellation
  tickets and the remaining AppKit/provider-retirement boundary
* why ns-nova application work drives general foundation fixes and measured
  compiler-module migration without coupling independent Galaxies/Nustars
* why `beta-0.10.*` activates formal stage0-to-stage1 migration without
  claiming completed self-hosting or final replacement readiness
* what `beta-0.0.1` established at the alpha-to-beta transition
* what `alpha-0.20.*` added by closing alpha around a beta-prep
  compiler/std/Nustar/Nsld/Nsdb/tensor foundation
* what the predecessor `alpha-0.17.*` line added by making registered
  heterogeneous worker execution the active integration gate
* what the predecessor `alpha-0.16.*` line added by making development tensor
  evidence the main steering surface
* what the predecessor `alpha-0.13.*` line added by widening tensor-guided
  hardening
* what the predecessor `alpha-0.10.*` line added on top of binary-linking
  convergence
* why executable-artifact closure is now the first-read Nsld/toolchain pressure
* which native executable back-half gaps are currently the weakest self-hosting
  prerequisites
* what the predecessor `alpha-0.8.*` line established for binary-linking
  convergence
* what the predecessor `alpha-0.7.*` line established for std-backed tooling smoke
* what the predecessor `alpha-0.6.*` line established for Nsld
* what exists and what is still soft in the `alpha-0.4.*` hardening baseline
* what the `beta-0.10.*` migration-entry phase established
* which documentation routes and wording are current after the beta entry
  refresh
* which broad README surfaces were refreshed for the current beta line
* what the `alpha-0.1.*` mainline established before this hardening pass
* what should count as present-tense repo truth
* which older files should now be treated as predecessor anchors

### Earlier Alpha Transition

If you want the first transition into alpha, read:

* [nuis-alpha-0.0.1-preflight-report.md](nuis-alpha-0.0.1-preflight-report.md)
* [nuis-alpha-0.0.1-closeout-board.md](nuis-alpha-0.0.1-closeout-board.md)
* [nuis-alpha-0.0.1-closeout-checklist.md](nuis-alpha-0.0.1-closeout-checklist.md)

Use this set when the question is:

* how the closeout-era `0.20.* -> alpha-0.0.1` transition led into the first
  `alpha-0.1.*` line
* which closeout-era lanes were still active versus already boundary-shaped

### Pre-Alpha Mainline Anchors

If you want the strongest pre-alpha mainline anchors that still explain the
current repository shape, read:

* [nuis-0.20.0-abi-compile-vocabulary.md](nuis-0.20.0-abi-compile-vocabulary.md)
* [nuis-0.20.0-frontend-cli-boundaries.md](nuis-0.20.0-frontend-cli-boundaries.md)
* [nuis-0.20.0-branch-runtime-lowering-matrix.md](nuis-0.20.0-branch-runtime-lowering-matrix.md)
* [nuis-0.20.0-generic-validation-regression-matrix.md](nuis-0.20.0-generic-validation-regression-matrix.md)
* [nuis-0.20.0-receiver-generic-regression-matrix.md](nuis-0.20.0-receiver-generic-regression-matrix.md)
* [nuis-0.20.0-std-refactor-frontdoor.md](nuis-0.20.0-std-refactor-frontdoor.md)
* [nuis-0.20.0-compile-gap-checklist.md](nuis-0.20.0-compile-gap-checklist.md)
* [nuis-0.20.x-to-alpha-bootstrap-roadmap.md](nuis-0.20.x-to-alpha-bootstrap-roadmap.md)
* [nuis-0.19.0-snapshot.md](nuis-0.19.0-snapshot.md)
* [nuis-0.19.0-compile-workflow.md](nuis-0.19.0-compile-workflow.md)
* [nuis-0.19.0-mainline-goals.md](nuis-0.19.0-mainline-goals.md)
* [nuis-0.19.0-release-checklist.md](nuis-0.19.0-release-checklist.md)
* [nuis-0.19.0-mainline-regression-matrix.md](nuis-0.19.0-mainline-regression-matrix.md)
* [nuis-0.19.0-workflow-capability-matrix.md](nuis-0.19.0-workflow-capability-matrix.md)
* [nuis-0.19.0-project-capability-matrix.md](nuis-0.19.0-project-capability-matrix.md)
* [nuis-0.19.0-frontend-capability-matrix.md](nuis-0.19.0-frontend-capability-matrix.md)
* [nuis-0.19.0-address-pointer-mainline.md](nuis-0.19.0-address-pointer-mainline.md)

Use this set when the question is:

* what the current compile workflow grew out of
* which ABI terms are now canonical
* where frontend/NIR truth currently outruns the deeper CLI/source-compile route
* which branch-local runtime-lowering rewrites are already regression-backed
* which generic validation surfaces are already regression-backed across
  explicit calls, struct literals, `if` / `match`, and lambda bodies
* which receiver explicit-generic method-call surfaces are already
  regression-backed across helper, async, task, result, and control-flow
  wrappers
* which `std` lanes should be normalized first during the `0.20.*` refactor
* which specific `0.20.*` compile-chain gaps were being actively closed before
  alpha

## Earlier Predecessor Minor Line

When you need the immediate predecessor rather than the current line, use:

* [nuis-0.18.0-snapshot.md](nuis-0.18.0-snapshot.md)
* [nuis-0.18.0-mainline-goals.md](nuis-0.18.0-mainline-goals.md)
* [nuis-0.18.0-compile-workflow.md](nuis-0.18.0-compile-workflow.md)
* [nuis-0.18.0-mainline-regression-matrix.md](nuis-0.18.0-mainline-regression-matrix.md)
* [nuis-0.18.0-release-checklist.md](nuis-0.18.0-release-checklist.md)
* [nuis-0.18.0-address-pointer-mainline.md](nuis-0.18.0-address-pointer-mainline.md)
* [nuis-0.18.0-example-routing-snapshot.md](nuis-0.18.0-example-routing-snapshot.md)

Use this line when the question is historical comparison for:

* control-flow completion
* address/pointer transition
* example-tree reshaping
* the first clearer single-mainline compile route before `0.19.*` cleanup

## Older Historical Anchors

These are still worth keeping, but they should not be treated as the default
entry route anymore:

* `0.17.*`
  [nuis-0.17.0-snapshot.md](nuis-0.17.0-snapshot.md),
  [nuis-0.17.0-mainline-goals.md](nuis-0.17.0-mainline-goals.md),
  [nuis-0.17.0-compile-workflow.md](nuis-0.17.0-compile-workflow.md),
  [nuis-0.17.0-mainline-regression-matrix.md](nuis-0.17.0-mainline-regression-matrix.md),
  [nuis-0.17.0-release-checklist.md](nuis-0.17.0-release-checklist.md)
* `0.16.*`
  [nuis-0.16.0-snapshot.md](nuis-0.16.0-snapshot.md),
  [nuis-0.16.0-compile-workflow.md](nuis-0.16.0-compile-workflow.md),
  [nuis-0.16.0-release-checklist.md](nuis-0.16.0-release-checklist.md),
  [nuis-0.16.0-binary-compile-maturity.md](nuis-0.16.0-binary-compile-maturity.md),
  [nuis-0.16.0-generic-constraint-coverage.md](nuis-0.16.0-generic-constraint-coverage.md),
  [nuis-0.16.0-generic-constraint-gaps.md](nuis-0.16.0-generic-constraint-gaps.md),
  [nuis-0.16.0-generic-surface-audit.md](nuis-0.16.0-generic-surface-audit.md)
* first minor-history anchors:
  [nuis-0.13.0-snapshot.md](nuis-0.13.0-snapshot.md),
  [nuis-0.13.0-release-checklist.md](nuis-0.13.0-release-checklist.md)
## Policy Anchor

Use this when the question is:

* how minor-line history files should be added and routed
* how new current-line anchors should demote older ones without deleting them

Read:

* [nuis-minor-snapshot-rule.md](nuis-minor-snapshot-rule.md)

Practical rule:

* start at the [current line](#current-line) for the snapshot and validation checklist
* use `beta-0.16.*` for the historical effect-region/session checkpoint
* use `beta-0.15.*` for the preceding native-value/session checkpoint
* use `beta-0.14.*` for the previous native-session checkpoint
* use `beta-0.12.*` for the previous application-session snapshot
* use `beta-0.11.*` for the governing application-led direction
* use `beta-0.10.*` for the historical staged-migration entry
* use `beta-0.6.*` for the previous curated foundation snapshot
* use `beta-0.3.*` for the previous curated linker/runtime snapshot
* use `beta-0.1.0` for the earlier curated beta foundation snapshot
* use `beta-0.0.1` for the recorded first-beta predecessor
* use `alpha-0.20.*` for the direct alpha closeout predecessor
* use `alpha-0.17.*` for the direct registered-worker predecessor
* use `alpha-0.16.*` for the tensor-guided closure predecessor
* use `alpha-0.13.*` for the broader tensor-guided hardening predecessor
* use `alpha-0.7.*` for the predecessor std/tooling smoke entry
* use `alpha-0.6.*` for the predecessor Nsld/frontdoor entry
* use `alpha-0.4.*` inventory and hardening as historical baseline context
* use `alpha-0.1.*` for the first post-closeout alpha consolidation line
* then use `0.20.*` and `0.19.*` only when you are intentionally
  reconstructing the line that led here
* drop to `0.18.*` when you need the immediate predecessor line
* only use `0.17.*` and `0.16.*` as historical/debugging context

## Current Reading Rule

Versioning files are anchors, not replacements for implementation truth.

For exact current behavior, still prefer:

* [../reference/README.md](../../docs/reference/README.md)
* [../reference/yir-tools-reference.md](../../docs/reference/yir-tools-reference.md)
* current checked-in parsing, lowering, verification, and CLI code

## Expected Broader Scope Later

This directory is also the natural home for later policy documents around:

* language/toolchain surface versioning
* `YIR` format/version compatibility policy
* `nustar` package format/version compatibility policy
* ABI and loader-contract evolution rules
