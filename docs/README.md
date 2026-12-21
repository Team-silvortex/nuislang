<a href="../README.md"><img align="right" src="../nuis-logo/Nuis_Logo.svg" width="64" height="64" alt="Nuis home"></a>

# Documentation Index

This directory separates implementation truth, scoped acceptance receipts,
release history and future design. Prefer code/tests, the live development
tensor and focused reference contracts when they disagree.

## Read This First

The current development series is `gamma-0.0.*`. The dated snapshot distinguishes
the development entry from its committed base. Git history is authoritative.

1. [Current mainline map](current-mainline-map.md)
2. [Current snapshot](versioning/nuis-gamma-0.0.0-snapshot.md)
3. [Focused validation checklist](versioning/nuis-gamma-0.0.0-release-checklist.md)
4. [Mainline dependency selection](reference/nuis-development-tensor-mainline.md)
5. [Native session proof index](reference/nuis-native-session-proof-index.md)
6. [Runnable image application](../examples/projects/domains/ns_nova_image_showcase/README.md)
7. [Reference contracts](reference/README.md)
8. [Versioning history](versioning/README.md)

These entrypoints are routers, not proof-by-proof changelogs. New detailed
evidence belongs in its focused receipt and proof index; do not append the same
narrative to README, this index and the mainline map.

## Truth Layers

| Layer | Purpose |
| --- | --- |
| [`reference/`](reference) | Current implementation-facing contracts, workflows, and boundaries |
| [`versioning/`](versioning) | Minor-line phase anchors, transition records, and roadmap policy |
| [`grammar/`](grammar) | Parser and source grammar notes |
| [`yir-spec/`](yir-spec) | YIR design and protocol direction |
| [`glm-spec/`](glm-spec) | GLM and heterogeneous flow-graph design direction |
| [`fabric-spec/`](fabric-spec) | Data-fabric design material, including historical drafts |
| [`historical/`](historical) | Explicitly archived whitepapers and predecessor material |

Reference contracts and scoped validation receipts share a directory, not one
timeless status: a later receipt may advance an earlier profile's boundary.
Current implementation contracts outrank broader design sketches when they differ.
In particular, `fabric-spec/DFIR.md` is historical draft material rather than a
current verifier contract.

## By Goal

For the compiler and project frontdoor:

* [Self-hosting readiness](reference/nuis-self-hosting-readiness.md)
* [Nuis frontend components](reference/nuis-bootstrap-frontend-components.md) and [two-generation comparison](reference/nuis-bootstrap-token-hex.md#seed-the-next-generation)
* [Bootstrap language subset](reference/nuis-bootstrap-language-subset.md)
* [Compiler data model](reference/nuis-compiler-data-model.md)
* [Compiler stage handoff](reference/nuis-compiler-stage-handoff.md)
* [Compiler stage transformation](reference/nuis-compiler-stage-transformation.md)
* [Compiler component build](reference/nuis-compiler-component-build.md)
* [Compiler candidate execution](reference/nuis-compiler-candidate-execution.md)
* [Compiler candidate production](reference/nuis-compiler-candidate-production.md)
* [Compiler component differential gate](reference/nuis-compiler-component-differential.md)
* [Compiler component reproducibility](reference/nuis-compiler-component-reproducibility.md)
* [Nuis frontdoor surface](reference/nuis-frontdoor-surface-reference.md)
* [Native artifact workflow](reference/nuis-native-artifact-workflow.md)
* [YIR tools](reference/yir-tools-reference.md)
* [Control-flow lowering](reference/control-flow-lowering-contract.md)
* [Generic diagnostic ownership](reference/generic-diagnostic-ownership-contract.md)

For native binaries, runtime, and debugging:

* [Registered application session](reference/nuis-yir-application-session-v1.md)
* [Stateful window](reference/nuis-yir-window-session-v3.md)
* [Application cancellation](reference/nuis-yir-application-cancellation-v1.md)
* [Terminal outcomes](reference/nuis-yir-application-outcome-v1.md)
* [Independent CPU parent](reference/nuis-yir-application-outcome-pump-v1.md)
* [Native artifact workflow](reference/nuis-native-artifact-workflow.md)
* [Nuis binary format protocol](reference/nuis-binary-format-protocol.md)
* [Nsld linker frontdoor](reference/nsld-linker-frontdoor.md)
* [Nsld binary assembly gap map](reference/nsld-binary-assembly-gap-map.md)
* [Executable finalizer registry](reference/nsld-executable-finalizer-registry.md)
* [Nsdb YIR debugger frontdoor](reference/nsdb-yir-debugger-frontdoor.md)
* [Toolchain capability boundary](reference/toolchain-galaxy-core-boundary.md)

For heterogeneous domains and host compatibility:

* [Nustar capability split](reference/nustar-capability-split-boundary.md)
* [Multi-backend artifact contract](reference/nustar-multi-backend-artifact-contract.md)
* [CFFI/von-Neumann domain contract](reference/cffi-von-neumann-domain-contract.md)
* [FFI pointer safety boundary](reference/ffi-pointer-safety-boundary.md)
* [Linux CUDA provider bring-up](reference/linux-cuda-provider-bringup.md)
* [Provider completion trust registry](reference/provider-completion-trust-registry.md)

For std and official Galaxies:

* [Standard library index](../stdlib/README.md)
* [ns-nova engine](../stdlib/ns-nova/README.md)
* [Std mainline layering](reference/std-mainline-layering-contract.md)
* [PixelMagic mainline](reference/pixelmagic-mainline-contract.md)
* [Shader/kernel project contract](reference/std-shader-kernel-project-contract.md)
* [Project examples](../examples/projects/README.md)
* [Source examples](../examples/ns/README.md)
* [Observable CLI regression](../tools/nuis/tests/std_filesystem_smoke.rs)

CLI evidence covers real bounded host input/output programs. Device declarations,
recipe names and report text are not substitutes for dispatched device results.

For long-range architecture:

* [Heterogeneous OS roadmap](versioning/nuis-long-range-heterogeneous-os-roadmap.md)
* [GLM heterogeneous flow graph](glm-spec/glm-heterogeneous-flow-graph-positioning.md)
* [Vulpoya/YIR secondary review](glm-spec/vulpoya-yir-secondary-review-positioning.md)

## Maintenance Rule

New present-tense behavior belongs in `reference/` and should be reachable from
this index or a focused local README. A minor-line transition gets one concise
versioning anchor; older entries are demoted in the routers rather than
rewritten. Historical drafts stay available but should never be inserted back
into the shortest current reading path.
