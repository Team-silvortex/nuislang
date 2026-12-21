# Nuis Compiler Candidate Production

`nuis-compiler-candidate-production-v11` is the attested path from an executed
Nuis compiler-shaped program to a separately identified `stage1-candidate`
leaf. V11 retains the canonical token and structural page proofs, binds every
128-byte window in the complete token stream through a Nuis-produced hash
chain, then turns the Nuis-produced AST and NIR checkpoints into two compact
ordered structural payloads, attests their non-byte-identical semantic differential,
and binds the producer-neutral v2 selection proof. The machine-readable
contract is
[nuis-compiler-candidate-production-v11.toml](nuis-compiler-candidate-production-v11.toml).

This closes one real compiler-data production loop. It does not mean that
`nuisc` is self-hosted, and it never authorizes replacing stage0.

## Frontdoor

Build the checked-in materializing candidate through both producers with:

```bash
nuis bootstrap-candidate-build path/to/project path/to/output
```

The output root contains:

* `stage0/`, including the ordinary component, execution, handoff, diagnostic,
  and native-image evidence
* `stage1-candidate/`, including the candidate component, handoff, diagnostics,
  scalar adapter, stage-transformation manifest, derived binary payload,
  stage-semantic differential, v2 selection handoff, production proof,
  canonical three-page result, and structural-pagination successor proof
* `nuis.compiler-component-diff.toml`, which must report all thirteen
  comparisons equivalent while retaining `replacement_authorized = false`

## Producer Boundary

The Nuis source exports twenty-one exact scalar functions. All sixteen v7
exports remain unchanged: they cover stage and bundle folds, the
complete-token-stream DFA, the legacy canonical first token page, the first
AST/NIR pages, and the projection-generic resume operation. The five v8
additions expose the token page size, page-hash seed and step, and page-chain
seed and fold. The projection-generic function
accepts a selector, projection kind, eight opaque cursor lanes, a byte length,
and nineteen packed `i64` words. It returns the page identity, one resulting
cursor lane, or cursor identity. Bootstrap subset v8 accepts only these exact
function names, symbols, parameter counts, and all-`i64` signatures. Arbitrary
exports continue to fail as `NBS004`.

The generated host adapter opens the five verified payload files and passes
every byte, in order, through the Nuis fold functions. For the token payload it
also maintains scalar DFA state, feeds each byte into the Nuis page-hash step,
and closes a page after every 128 raw bytes. Page boundaries may cross token
records, including arbitrarily long documentation records. The adapter sends
the ordinal, byte range, cumulative record count, and Nuis-produced page hash
through the Nuis page-chain fold. It still blindly packs the first 128 bytes
into nineteen seven-byte little-endian words for the preserved legacy proof.
It packs the first two AST and NIR pages through the same generic byte
transport, without recognizing
documentation, imports, module headers, indentation, or record kinds. For each
call it only supplies raw words and transports eight returned cursor lanes into
the next call. Adapter protocol v9 prints the complete token page count,
terminal page hash, page-chain identity, and both AST and NIR cursor lane
arrays in exact order so the Nuis output can become production evidence. It does not
classify token records, canonicalize values, compute a page hash outside the
Nuis exports, interpret a cursor, or make authority decisions.

Inside the Nuis image, `StdCompilerTokens` validates the stream grammar and
`CompilerTokenMaterializer` reconstructs four records into
`CompilerTokenStore`. `StdCompilerTokenEmit` then emits canonical
`nuis-token-stream-v1` bytes and computes the page hash. The reference page is
the real candidate prefix `use` / `cpu` / `StdLanguageCore` / semicolon:

```text
records = 4
payload bytes = 21
canonical bytes = 91
canonical hash = 1277127995
identity = 1277127995 * 129 + 91 = 164749511446
```

The artifact layer independently parses the complete token stream,
canonicalizes the same first page, splits all raw bytes into contiguous
128-byte windows plus one optional partial tail, and recomputes every page hash
and chain link. It rejects record, byte-count, page-count, terminal-hash, chain,
or legacy-page disagreement before candidate production.

For AST, `StdCompilerProjection` scans the first 128 raw bytes in deterministic
fixed chunks. It commits complete documentation, import, and module-header
records, then retains the unfinished next line as continuation state. The real
candidate page is pinned independently by both implementations:

```text
complete records = 3
page bytes = 128
projection hash = 65460735
continuation indentation = 0
continuation body bytes = 2
continuation body hash = 28497819
state hash = 1349056749
identity = 1349056749 * 129 + 128 = 174028320749
```

Before the native page path was admitted, it exposed a general LLVM bug where
aggregate-valued `cpu.guard_return` nodes discarded their early return. The
backend now emits a real branch and returns the packed structure through the
owned aggregate ABI; the production integration test exercises that path.

The same `StdCompilerProjection` state machine scans the first NIR page. The
real payload starts with four complete imports and an unfinished fifth record:

```text
complete records = 4
page bytes = 128
projection hash = 568515310
continuation indentation = 0
continuation body bytes = 25
continuation body hash = 671013644
state hash = 1026894471
identity = 1026894471 * 129 + 128 = 132469386887
```

After the first page, Nuis serializes eight state lanes under
`nuis-compiler-structural-cursor-v1`. The lanes retain only the generic scanner
state needed to resume: consumed-byte metadata and flags, previous depth,
cumulative record count and hash, indentation, unfinished body length/hash,
and bounded line-prefix state. The adapter cannot interpret them. It sends the
same lanes back with the next 128 raw bytes, and Nuis validates the cursor
before scanning the continuation.

The real candidate pins both page chains:

```text
AST first cursor identity = 1136712771
AST second page identity = 149528711957
AST second cursor identity = 1472919348
NIR first cursor identity = 754343074
NIR second page identity = 146705724977
NIR second cursor identity = 38998897
```

The artifact layer independently reconstructs both pages and both cursors from
the complete ordinal-two and ordinal-three payload bytes before the producer
can attest them. AST and NIR therefore share one Nuis implementation, one
producer-neutral page contract, and one resumable cursor contract while
remaining separate projection domains.

## Derived Stage Transformation

The Nuis-produced AST and NIR identities and their eight-lane cursors are
encoded as two 22-word checkpoints. V11 places each checkpoint and its ordered
producer-neutral records into a canonical `nuis-derived-structural-records-v2`
binary under
`nuis-compiler-structured-record-codec-v1`. The versioned
[stage-transformation protocol](nuis-compiler-stage-transformation.md) binds
the source payload, all output words, and the actual binary file.

The artifact layer independently reconstructs the same AST/NIR pages and cursor
lanes. It decodes canonical unsigned LEB128 fields, reconstructs indentation
and LF boundaries, reparses the shared structural projection, compares every
record ordinal, depth, kind, and body, and requires recovery of the complete
original stage bytes. Each binary contains the textual record bodies required for
lossless replay, but no contiguous complete source blob. A separate
`nuis-compiler-stage-semantic-differential-v1` record proves that source and
derived bytes differ while their recovered source semantics match. Candidate
production binds the exact transformation, binary, and semantic proof
identities. Integer, record, word, order, payload, hash, producer, handoff,
semantic comparison, or proof drift fails closed.

`nuis-compiler-stage-handoff-v2` consumes the complete transformation registry
and same-ordinal semantic comparisons. It emits one ordered selection per
registered transform, binding the canonical source record, derived payload,
checkpoint, recovery hash, and reversible semantic verdict. The current
candidate registers AST then NIR through one generic path; the real production
regression proves that neither protocol nor driver depends on a fixed stage index.
Selection remains explicitly non-authoritative.

```text
host adapter = opaque token/AST/NIR byte and cursor transport
Nuis image = folds, token materialization/emission, resumable AST/NIR scanning
artifact layer = independent page-chain replay, verification, and authority
```

The adapter is rebuilt without the ordinary process `main`; the normal Nuis
runtime shim remains otherwise unchanged. Its exact binary length and SHA-256
are part of the production proof.

## Rebuilding the entry handoff

After verifying the stage0 probe, the host resolves the project again, including
local helpers and Galaxy dependencies. The loader retains the entry text it
parsed rather than rereading the file after loading other modules. This
pins the entry for one resolution, not an atomic filesystem snapshot.
The host emits a fresh token stream from the resolved entry source, checks
it against the Rust reference lexer and parses the decoded records to
produce the entry AST. The [seeded frontend](nuis-bootstrap-frontend-components.md)
uses the linked Nuis scanners, record writer and expression components. The
default build uses the Rust frontend. Both paths still use Rust to construct
and render the AST.

The host lowers the resolved project through the verified YIR checkpoint,
without requesting a second LLVM emission. The decoded entry AST must equal
the AST used for lowering, and the entry domain and unit must match stage0.
The builder renders fresh project NIR and YIR. All five payloads must match
the verified stage0 bytes, including whitespace in the source, and the
producer-neutral bundle identity must agree. Stage0 payloads are reference
inputs only. A helper edit can change NIR even when all three entry payloads
are unchanged. Any disagreement stops the build before it retires previous
publication records or writes candidate payloads.
When reusing an output directory, the host removes the previous candidate
handoff, component and production records after checking the new inputs and
before writing the first payload. If it cannot remove one of these records,
it stops. Both the scalar adapter and the structural pagination request
consume files in `stage1-candidate/`. The host publishes the handoff manifest
after both checks succeed. A failed adapter attempt may leave working files
in that directory. Readers must verify the records before using those files.
The same checks run on a compile cache hit and during both clean builds for
`bootstrap-reproducibility`.

This is a fresh execution of shared Rust lowering and verification, not a
Nuis implementation of those stages. Stage0 remains necessary for the
reference, native image, build manifest and compiled artifact. The existing
v11 proof attests the verified bytes. It makes no independent claim about which implementation
produced those bytes. The [direct compile command](nuis-compiler-candidate-direct-compile-capability.md)
continues to require all five verified inputs.

Run the project drift checks and the full candidate production/reproducibility
gate from the repository root. To exercise the Nuis parser in the host too,
set `NUISC_TOKEN_HEX_STAGE0` to a [frozen seed](nuis-bootstrap-token-hex.md#reproduce-or-roll-back)
before building the tests.

```sh
cargo test --locked -j1 -p nuis --bin nuis candidate_entry_
cargo test --locked -j1 -p nuis --test compiler_structural_projection_candidate -- --test-threads=1
```

The [integration driver](../../tools/nuis/tests/compiler_structural_projection_candidate/driver.rs)
copies the built `nuis` executable once per test, outside the empty output
directory. The build, attestation, provider check and dispatch use that
same copy. For a manual run, keep the original driver image unchanged
throughout the chain: a concurrent Cargo build can replace a target path
with a different binary of the same length. A different image must still
fail identity verification.

## Promotion

The candidate handoff preserves the producer-neutral semantic bundle while
changing the auditable producer identity to
`nuis-stage1-compact-structured-nir-producer-v10`. The promoted
component keeps the same component identity, native output, dependency closure,
and five stage payloads, but declares the explicit `stage1-candidate` role and
uses the executed Nuis image as its compiler image.

The production proof binds both components, the earlier execution proof, the
candidate image, all five byte lengths/SHA-256/folds, the bundle fold, token
count and semantic fold, legacy canonical token-page fields, complete token
pagination identity, every AST and NIR page and first-page field, both cursor
identities, both second-page identities, and the adapter, plus the independently
replayed stage-transformation manifest, semantic differential, and handoff v2
selection manifest. `bootstrap-diff` verifies this proof
before writing its report. Changing the adapter, any token byte or page,
AST/NIR page or cursor, stage payload, role, producer, component record, derived
payload, semantic differential, v2 selection, or proof therefore fails closed.

The same production-bound adapter now has a second, disjoint command shape for
candidate compile capability v1. Its original five-payload scalar output stays
at v9. The compile route folds every command and runtime path byte through the
same Nuis exports, then delegates only to an exact verified stage0 provider
with no shell. The separate capability receipt binds that execution and grants
no replacement or selection authority; production v11 itself remains
unchanged. See
[Nuis Compiler Candidate Compile Capability](nuis-compiler-candidate-compile-capability.md).

The original five-payload mode is also now promoted to a canonical front-end
result and consumed without a runtime provider by capability v2. Production
v11 remains byte-compatible; the successor proof binds it transitively rather
than changing this producer contract. See
[Nuis Compiler Candidate Direct Compile Capability](nuis-compiler-candidate-direct-compile-capability.md)
and [Nuis Compiler Candidate Successor](nuis-compiler-candidate-successor.md).

The same production-bound adapter now also exposes an explicit
`structural-pagination-v1` mode. It emits a separate canonical 62-line result
for three contiguous AST pages and three contiguous NIR pages, including every
page identity, cursor identity, and all eight opaque cursor lanes. The additive
`nuis-compiler-candidate-structural-pagination-v1` successor binds that result,
the complete source payloads, the exact adapter, and production-v11. It
independently replays all six pages and requires pages one and two to remain
identical to the predecessor, so neither production-v11 nor its default 53-line
output changes. See
[Nuis Compiler Candidate Structural Pagination](nuis-compiler-candidate-structural-pagination-v1.toml).

The adapter also exposes a disjoint `fresh-source-v1` mode. It passes one
canonical source snapshot through reserved v8 export ordinals and emits five
front-end stage identities without loading a stage0 handoff or compiler
provider. This does not change production v11 or its original payload ABI; the
separate capability binds the exact adapter bytes and predecessor identity. See
[Nuis Compiler Candidate Fresh-Source Capability](nuis-compiler-candidate-fresh-source-capability.md).

## Current Limit

V11 itself still binds exactly two fixed-size structural pages for both AST and
NIR. Its additive structural-pagination successor now proves the next bounded
step: the same generic Nuis resume function reaches page three for both
projections and agrees with an independent host replay. Production now
attests compact, byte-different, losslessly recoverable AST- and NIR-derived
payloads and a `2/2` semantic comparison, while handoff v2 selects both beside
the unchanged canonical v1 records. Fourth-and-later or complete-stream
structural pagination remains open. Typed owned arena payloads and unbounded
compiler collections remain data-model work. The scalar boundary remains
intentional until arbitrary aggregate loop-carried backedges have native
lowering; this contract does not claim that general loop capability.

Local reproducibility remains proven across two empty,
compile-cache-bypassed roots by `nuis bootstrap-reproducibility`. The separate
component-attestation v1 protocol can now bind both v11 proof hashes and the
exact aggregate to an environment-scoped Ed25519 key under an externally
pinned trust registry. Repository coverage uses a same-machine test key, so a
real independently provisioned attester run is now checked in. The separate
replacement-authorization v1 frontdoor composes that evidence with a distinct
component-owner key and rollback target. Active-state v1 now consumes that
verified permission into a canonical candidate-active/stage0-rollback selector
without changing either signed source. Transition v2 then binds that exact
authorization proof and active-state identity under the same component-owner
role and key, signs generation two, restores stage0 as `current`, and retains
stage1-candidate as `forward`. Dispatch v1 resolves both exact images from that
signed identity pair and executes only the restored current frontdoor. A
`13/13` report, dispatch receipt, or verified witness remains evidence, not
permission by itself.

## Validation

```bash
CARGO_INCREMENTAL=0 cargo test -q -p nuis-artifact compiler_token_decoder -j 1 -- --test-threads=1
CARGO_INCREMENTAL=0 cargo test -q -p nuis-artifact compiler_structural_projection_page -j 1 -- --test-threads=1
CARGO_INCREMENTAL=0 cargo test -q -p nuis-artifact compiler_stage_transformation -j 1 -- --test-threads=1
CARGO_INCREMENTAL=0 cargo test -q -p nuis-artifact compiler_candidate_production -j 1 -- --test-threads=1
CARGO_INCREMENTAL=0 cargo test -q -p nuis-artifact compiler_candidate_structural_pagination -j 1 -- --test-threads=1
CARGO_INCREMENTAL=0 cargo test -q -p nuisc command_bootstrap -j 1 -- --test-threads=1
CARGO_INCREMENTAL=0 cargo test -q -p nuis --test compiler_structural_projection_candidate -j 1 -- --test-threads=1
```
