# Nuis beta-0.20 Git Snapshot

Audit date: 2026-12-21. The filename tracks the minor entry.

| Identity | Git commit | Commit date |
| --- | --- | --- |
| Previous minor tip, beta-0.19.9 | `6263f57f` | 2026-12-07 |
| Minor entry, beta-0.20.0 | `0364202d` | 2026-12-12 |
| Patch, beta-0.20.1 | `3008bbde` | 2026-12-13 |
| Patch, beta-0.20.2 | `d14f8545` | 2026-12-13 |
| Patch, beta-0.20.3 | `9aa3c1bf` | 2026-12-13 |
| Patch, beta-0.20.4 | `40b865b0` | 2026-12-13 |
| Patch, beta-0.20.5 | `ec2cc493` | 2026-12-16 |
| Patch, beta-0.20.6 | `44c4d934` | 2026-12-16 |
| Patch, beta-0.20.7 | `f06da94d` | 2026-12-20 |
| Patch, beta-0.20.8 | `745856d4` | 2026-12-21 |
| Latest committed patch at this audit, beta-0.20.9 | `04169ec6` | 2026-12-21 |

Resolve release commits from Git, not the branch tip or Cargo package versions:

```sh
git log main --first-parent --format='%h %as %s' --grep='^beta-0\.20\.[0-9][0-9]*$'
```

## beta-0.20.9

[`04169ec6`](https://github.com/Team-silvortex/nuislang/commit/04169ec60648ecb3dbaff4229c6e9960cd46af21)
merged [PR #8](https://github.com/Team-silvortex/nuislang/pull/8) and closes Beta.
The [release notes](../../site/beta-0.20.9.html) retain the tested source
checkpoint [`9797bc26`](https://github.com/Team-silvortex/nuislang/commit/9797bc2668b0287181b9164067c9782c168fe527).
Only documentation and preview files changed between that checkpoint and the merge.

The seeded frontend grew from sixteen to nineteen Nuis components.
[Attribute arguments](../reference/nuis-bootstrap-frontend-components.md#attribute-arguments)
distinguish labels from positional values.
[Match arms](../reference/nuis-bootstrap-frontend-components.md#match-arms)
direct statement and expression bodies, including guards.
[Match patterns](../reference/nuis-bootstrap-frontend-components.md#match-patterns)
distinguish `|` alternatives from `||` in guards and handle wildcards and
nested field bindings. Rust still owns the cursor, recursive descent, AST
storage, type checking and lowering. This is not a standalone compiler.

The shared compiler keeps bindings local to their arm, preserves effects in
single-arm matches and handles guarded empty bodies. A partial payload
pattern no longer counts as covering a whole enum variant. Testing an
inactive variant does not read its payload. Plain single-field structs,
including generic aliases, use a field projection without a variant tag.

On macOS arm64, [two generations](../../scripts/check-frontend-generations.sh)
agreed on all nineteen cold component handoffs and LLVM output. Each
candidate matched stage0 on 121 CLI diagnostics (40, 51 and 30), all six
pattern programs and ten native control-flow tests. The parser comparisons
covered 41,184 inputs per candidate, including the final cursor on errors.
All three compilers read the entry file once and emitted identical NIR
with a folded `return 23`. Both candidates also matched stage0 on the
windowless CPU edit and undo sequence.
The live ns-nova image and window checks matched Metal pixels. Both
candidate runs retained the first image when a later draw was drained on
close. Saving pending edits caused no extra draw or delivery.

The [focused baseline](nuis-beta-0.20.0-release-checklist.md) reproduced
the same failures on the previous source and all three compiler lanes:
15 library tests (13 async lowering, two loop diagnostics) and 14 integration
tests (four state YIR expectations, ten async task tests). The comparison
checked names and failure messages; it was not a full test suite run.

## beta-0.20.8

The [release notes](../../site/beta-0.20.8.html) point to
[`745856d4`](https://github.com/Team-silvortex/nuislang/commit/745856d49c13bade0d331f2070835da6b81d735e).
The seeded [frontend](../reference/nuis-bootstrap-frontend-components.md)
grew from nine to sixteen Nuis components. They now direct expression chains,
field lists, signatures, type references and enum variants. Rust still owns
the cursor, AST storage, type checking and lowering.

The [candidate build](../reference/nuis-compiler-candidate-production.md#rebuilding-the-entry-handoff)
regenerates project NIR and YIR instead of copying them. It checks source,
tokens, AST, NIR and YIR against stage0 before publication. Stage0 still
supplies the reference and native artifacts. A [relocated standalone image](../reference/nuis-binary-format-protocol.md#3-compiled-artifact)
no longer points to build-only indexes or a missing Galaxy lock.

On Apple Silicon, [two generations](../../scripts/check-frontend-generations.sh)
matched stage0 on all sixteen components' handoffs and LLVM output. The
[enum gate](../../scripts/bootstrap/enum-variants.sh) checked 36 diagnostics
and native exit codes 17, 63 and 87. The live ns-nova image and window checks
matched Metal pixels and drained a late second draw without displaying it.
The broader second-generation compiler library run had 3,969 passes,
15 known failures (13 async lowering and two loop diagnostics) and 12
ignored tests. The same failures reproduced on stage0 and generation one.

## beta-0.20.7

The [release notes](../../site/beta-0.20.7.html) point to
[`f06da94d`](https://github.com/Team-silvortex/nuislang/commit/f06da94d2a4667f53350293a9e7ec850ee1acda7),
the first-parent merge of [PR #7](https://github.com/Team-silvortex/nuislang/pull/7).
Its tree matches candidate `94898a15`, including the checkpoint below.
For the full validation checklist use [`b7306820`](https://github.com/Team-silvortex/nuislang/commit/b730682061666f26782cf33049ff16ed17dac686).
This follow-up updates the development tensor's checks for the split XOR
parser, guarded call roots and scalar predicates without changing code generation.

The 2026-12-20 source checkpoint covers [18 commits](https://github.com/Team-silvortex/nuislang/compare/44c4d93487908d911010905d7f3e8a41bb61bdae...5a47279cc482a060143a8e5ab390ebe380a8c7df)
after beta-0.20.6 (`44c4d934`), through `5a47279c`. The seeded
[Nuis frontend](../reference/nuis-bootstrap-frontend-components.md) classifies
ASCII token starts, recognizes operators and decides when to rewind a
tentative type argument list. The compiler also shares identical generic
instances across modules and checks method arguments before lowering calls.

On Linux x86-64, a frozen compiler rebuilt all nine frontend components
using the current checkout's NuStar registry after its original checkout
was removed. The [candidate build](../reference/nuis-compiler-candidate-production.md)
regenerates the entry source, token stream and AST from the project and
checks all three against stage0. Full self-hosting remains open. The host
still uses Rust, and stage0 supplies NIR, YIR and native artifacts.

On Apple Silicon, [both generations](../../scripts/check-frontend-generations.sh)
reproduced the nine components' handoffs and LLVM byte for byte. Each
candidate and the frozen stage0 independently built the strict ns-nova
`window` bundle. The [live Metal check](../reference/nuis-development-tensor-mainline.md#desktop-reproduction)
matched the first bitmap (`93b89f8a81019ec7`) and all four marker frames.
Four draws returned slots A/B twice each. Closing during draw three drained
the late frame, preserved all 76,800 bytes of frame two and returned A/B
2/1. This checks delivery and ownership, not sustained throughput.

## beta-0.20.6

The 2026-12-16 source checkpoint covers [23 commits](https://github.com/Team-silvortex/nuislang/compare/ec2cc4936510ab1b308c9e4b7b8464b7d7796fb3...ef5e8332824ba27edce8b8410cd5d7d763544359)
after beta-0.20.5 (`ec2cc493`), through `ef5e8332`. The compiler preserves
the first `Result` error and evaluates guarded record reads only on the
selected path. Project builds retain the selected CPU target.

On Linux x86-64, [frontend generation](../../scripts/check-frontend-generations.sh)
reproduced all nine components. The [data model](../../examples/projects/tooling/bootstrap_compiler_data_model_demo)
returned 130 in both native and YIR execution. Two clean builds of the
[structural projection candidate](../../examples/projects/tooling/bootstrap_structural_projection_candidate)
produced identical direct frontend results from the five stage0 inputs.
Full component rebuilds still require the matching stage0 compiler.

## beta-0.20.5

The 2026-12-16 source checkpoint covers [nine commits](https://github.com/Team-silvortex/nuislang/compare/40b865b0624090e19964c2e60f0693603cb017ff...66ab125b89cc79612b3dabed61e8b0ff4c209ca9)
after beta-0.20.4 (`40b865b0`), through `66ab125b`. They update ns-nova
replay validation, guarded Canvas readback and native session diagnostics.
Linux replay used synthetic frames. The [live recovery check](../reference/nuis-artifact-file-publication-v1.md#replaying-the-recovered-pair)
still requires Metal and WindowServer on macOS.

## beta-0.20.4

The [three-device pipeline](../../examples/device_window_pipeline.ns) carries
Buffer windows across stages. Frames can finish out of order, but delivery
stays ordered and reuse requires an [explicit return](../reference/nustar-capability-split-boundary.md#explicit-buffer-return).
These devices are simulated. The separate [Metal window check](../reference/nuis-development-tensor-mainline.md#desktop-reproduction)
tracks two real upload and render slots through redraw and close. CPU preparation
can overlap a draw; the next callback still waits for its predecessor's receipt.

## beta-0.20.3

The [release notes](../../site/beta-0.20.3.html) for
[`9aa3c1bf`](https://github.com/Team-silvortex/nuislang/commit/9aa3c1bfb09cf8a8959890cea293169b459f3d94)
cover the explicit `nuisc build-device` profile. Nsld links a multi-domain
source file into a single NSB. The registered host runner needs no source,
launcher manifest or build directory to run that image.

The [chain](../../examples/device_chain.ns) requires the first Data commit
before the next device submits. In the [fork](../../examples/device_fork_join.ns)
both devices can be in flight. With input `6`, delaying either receipt lets
the other branch publish first. The CPU joins exactly once after both
commits, returning `47`. The [clock checks](../reference/nustar-capability-split-boundary.md#independent-branches-and-a-cpu-join)
exercise two simulated instruction sets on host threads, not physical accelerators.

## beta-0.20.2

The [release notes](../../site/beta-0.20.2.html) for
[`d14f8545`](https://github.com/Team-silvortex/nuislang/commit/d14f85458e017028769e1d4b5f159ea0ee4c1f7b)
distinguish a [lost Finish reply](../reference/nuis-artifact-file-publication-v1.md#lost-finish-receipt)
after commit from a [failed stream install](../reference/nuis-artifact-file-publication-v1.md#provider-stream-install-rollback)
before commit. The former preserves the new results; the latter restores the
previous frames, receipt and stream. The M2 checks cover shrinking and growing
the stream and [retrying an image upgrade](../reference/nuis-artifact-file-publication-v1.md#retry-after-retirement-rollback)
after a returned error. They do not demonstrate crash recovery.

An [isolated scalar device](../reference/nustar-capability-split-boundary.md#test-only-scalar-device)
exercises registry-based package selection, lowering, scheduling and YIR
reference execution. It adds no public domain or native hardware backend.

## beta-0.20.1

The [release notes](../../site/beta-0.20.1.html) for
[`3008bbde`](https://github.com/Team-silvortex/nuislang/commit/3008bbde250e551f41e06499e0421dcbc8490e5a)
cover shared shader constants, [detached cache restoration](../reference/nuis-bootstrap-token-hex.md#detached-cache-restoration)
and [standalone image replacement](../reference/nuis-artifact-file-publication-v1.md#standalone-image-replacement).
The strict launcher rejects changed project Metal or a changed render table
before contacting the provider. Restoring from the original artifact repairs
the same directory without the original project or compiler cache.

In the focused M2 check, stage0 and a candidate with selected Nuis frontend
components each switched 11/7 to 2/3 and back. The 11/7 uploads, installed
color and gray frames and saved P6 matched each lane's clean control at
`Finish(2)`. This is not an atomic multi-file update or full self-hosting.
See the [checklist](nuis-beta-0.20.0-release-checklist.md) for the longer gate.

## beta-0.20.0

The [application-led mainline](../current-mainline-map.md) follows an image
from an ns-nova window through Shader submission and into a separate batch
session. This checkpoint covers:

- [Crop, filter and reopen](../reference/nuis-bootstrap-token-hex.md#window-to-batch-handoff):
  distinguish the selected source pixels from the transformed preview.
- [Reflected fragment bindings](../reference/nuis-native-ns-nova-image-showcase.md#reflected-fragment-bindings):
  check the compiled layout, request and live upload together before dispatch.
- [Failure after upload](../reference/nuis-bootstrap-token-hex.md#adapter-failure-after-upload):
  an adapter error retires the request without committing it. Worker exit,
  carrier release and visible delivery are separate observations.

Stage0 and a component-seeded candidate were checked on one M2 Metal backend.
This is not full compiler self-hosting or evidence of GPU memory reclamation.
Output failure after GPU completion was open at the minor entry. See the
[validation checklist](nuis-beta-0.20.0-release-checklist.md) for reproduction.
