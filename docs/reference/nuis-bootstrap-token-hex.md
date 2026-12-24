# Building and comparing the seeded Nuis frontend

The [frontend component guide](nuis-bootstrap-frontend-components.md)
describes the 34 opt-in components, from source scanning and token records
through [destructuring](nuis-bootstrap-frontend-components.md#destructuring-let-fields),
[local declarations](nuis-bootstrap-frontend-components.md#local-declaration-heads),
[block bodies](nuis-bootstrap-frontend-components.md#block-bodies),
[control flow](nuis-bootstrap-frontend-components.md#control-flow),
[simple statements](nuis-bootstrap-frontend-components.md#simple-statements),
[Data links](nuis-bootstrap-frontend-components.md#link-statements),
[assignment dispatch](nuis-bootstrap-frontend-components.md#assignments-and-expression-statements),
[statement entry](nuis-bootstrap-frontend-components.md#statement-entry),
[primary expressions](nuis-bootstrap-frontend-components.md#primary-expressions),
[module member dispatch](nuis-bootstrap-frontend-components.md#module-member-dispatch),
[module headers](nuis-bootstrap-frontend-components.md#module-headers),
[function heads](nuis-bootstrap-frontend-components.md#function-heads),
[struct and enum heads](nuis-bootstrap-frontend-components.md#nominal-heads),
[type alias heads](nuis-bootstrap-frontend-components.md#type-alias-heads)
and [trait declarations](nuis-bootstrap-frontend-components.md#trait-declarations).
Cargo still builds the Rust host. An independent reader checks the stream
against source. Use the CPU checks for quick comparisons or
[build two generations](#seed-the-next-generation) for migration evidence.

For application-level checks, go directly to
[window editing and batch delivery](nuis-bootstrap-showcase-window.md),
[Shader slots, cache and delivery failures](nuis-bootstrap-showcase-bindings.md)
or [strict image registration](#strict-image-registration).

## Reproduce or roll back

On a native macOS or Linux build host, start at the repository root with
compatible LLVM `opt` and `clang` on PATH (or set `NUISC_LLVM_BIN` to their
absolute shared bin directory), and `ar` available. Cross-building the candidate is
not supported. All generations of the **same checkout** can share its
normal Cargo target directory. Give a second checkout or archived baseline
its own `CARGO_TARGET_DIR`. Reusing the baseline's build script can link
an older component archive even when the selected seed is correct.

To check the directory override, leave both tools off PATH for the commands
below. The build and both checks put the selected directory first for the
frozen compiler, which invokes `clang` by name. Standalone `nuisc compile`
outside these steps still needs `clang` on PATH.

```sh
export CARGO_INCREMENTAL=0
unset NUISC_TOKEN_HEX_STAGE0
cargo build --locked -j1 -p nuisc --bin nuisc
work=$(mktemp -d)
cp target/debug/nuisc "$work/stage0"
export NUISC_TOKEN_HEX_STAGE0="$work/stage0"
cargo test --locked -j1 -p nuisc --lib frontend::
cargo test --locked -j1 -p nuisc --lib tests_guard_return_survivor
cargo build --locked -j1 -p nuisc --bin nuisc
bash scripts/check-token-hex-bootstrap.sh "$work/stage0" target/debug/nuisc
python3 -B scripts/check-compile-cache-relocation.py "$work/stage0" target/debug/nuisc
unset NUISC_TOKEN_HEX_STAGE0
cargo build --locked -j1 -p nuisc --bin nuisc
```

Use a **frozen, trusted compiler**, not the binary Cargo is about to replace.
If selected component manufacture fails, the candidate build fails; it does
not silently fall back. The saved stage0 is immediately usable for rollback.
After rebuilding the default, the temporary stage0 copy can be discarded.

The smoke first runs `nuisc check` on the argv CLI, a float task and a text
output program. Traces must show native identifier, symbol, arrow, decimal
and quote scans, integer conversion and escape decoding without record
writing. The comparison source and arithmetic probe together must exercise
all eight ASCII start categories. A nested comment missing its outer
terminator must give the same error on both paths. A plain literal must skip escape decoding. The smoke compares
diagnostics for an invalid identifier, an
overflowing integer followed by a dot, a zero-padded overflow after a minus
sign, and EOF immediately after an escaped quote. A separate trace checks that
the candidate actually reported overflow from the Nuis converter.
It then builds the CLI twice with the candidate and
once with stage0, each with its own empty project cache. It requires native
scans, a verified native header and a completed native record. It verifies
the build manifests, compares
the five canonical stage payloads and their handoff manifest byte-for-byte,
and executes all three applications. It cold-builds the
[canonical fresh snapshot](../../tests/fixtures/bootstrap/accepted/compiler_candidate_fresh_snapshot.ns)
as ordinary source on each path. Both binaries must return 7, with matching
handoffs, a header, sixteen token records and identical LLVM IR. The separate
[candidate proof](nuis-compiler-candidate-fresh-source-capability.md)
checks the bounded stage identities.

The smoke also cold-builds the float-task source
with each compiler, compares the handoffs, and requires both native binaries to
return 29 after their f32/f64 tasks complete. For the text program it compares
cold handoffs and checks both executables' stdout against independently specified
bytes, including a quote, backslash, tab, carriage return, newline and unknown
ASCII/Unicode escapes. Both compilers also build the integer component's own
source from cold caches. Its handoff must encode the maximum i64 canonically,
and each executable appends the last digit at the cutoff and returns 7
(`i64::MAX % 100`). This tests handoff reproducibility, not
bit-identical platform executables or a self-compiling compiler. A second
standalone probe compiles the comparison component itself: both token widths
must appear in candidate traces, both executables must return 6, and malformed
comparisons must fail with the same full diagnostics as stage0.
The [arithmetic probe](../../scripts/bootstrap/fixtures/arithmetic_ops.ns)
requires all six selections during both `check` and cold `compile`. Both
executables must return 23, with identical handoffs and LLVM IR. Each
operator missing its right operand must give the same diagnostic on both paths.
The [infix probe](../../scripts/bootstrap/fixtures/infix_order.ns) fills all
seven [precedence levels](nuis-bootstrap-frontend-components.md#infix-grouping).
Both binaries return 17 and write exactly `P` without an argument, nothing
with `skip`. Compare the full handoff and LLVM IR, a missing final operand
and the rejection of an unsupported nested effect, not just parser traces.
The [postfix probe](../../scripts/bootstrap/fixtures/postfix_chain.ns) requires
all seven [continuations, three member and four argument decisions](nuis-bootstrap-frontend-components.md#postfix-chains)
in both `check` and cold `compile`. Compare the complete handoff, LLVM IR and
ten diagnostics, including invalid indexing, missing or repeated commas, a failed type argument probe,
unsupported callable invocation and `?` on an integer. With no argument,
`fetch`, `refine` and the index each write once (`FRI`) and the program returns
17. One extra argument stops at `fetch` (`F`, exit 29); two stop at `refine`
(`FR`, exit 19). Both failures skip the index, which would read past the end
of the buffer. The CPU lowerer must exit before computing the success arm,
not select a result after both arms have run.

The following checks compare successful handoffs and rejected input.
Each exit sequence starts with no extra arguments and adds one at a time.

| Nuis decision | Check | Diagnostics | Additional oracle |
| --- | --- | ---: | --- |
| [Literal fields](nuis-bootstrap-frontend-components.md#struct-literal-fields) | [Literal](../../scripts/bootstrap/fixtures/literal_fields.ns) | 14 | Seven actions, same AST and LLVM, `BA`/47 or silent skip/13 |
| [Declaration fields](nuis-bootstrap-frontend-components.md#declaration-fields) | [Declarations](../../scripts/bootstrap/declaration-fields.sh) | 20 | Struct and variant fields, prefixes, docs; 55/68/81 |
| [Generics and tuples](nuis-bootstrap-frontend-components.md#generic-and-tuple-lists) | [Type lists](../../scripts/bootstrap/type-lists.sh) | 28 | AST/NIR, specializations; 58/71/84 and 34/47/60 |
| [Signatures](nuis-bootstrap-frontend-components.md#signature-lists) | [Parameters](../../scripts/bootstrap/signature-lists.sh) | 42 | Ordered bounds, typed parameters; 48/61/74 and 48/57/66 |
| [Type references](nuis-bootstrap-frontend-components.md#type-references) | [References](../../scripts/bootstrap/type-reference.sh) | 40 | Nested optional references, live node, error propagation; 49/60/71 and 12/73/26 |
| [Enum variants](nuis-bootstrap-frontend-components.md#enum-variants) | [Variants](../../scripts/bootstrap/enum-variants.sh) | 36 | Three payload forms, ordered docs; 17/63/87 |
| [Attributes](nuis-bootstrap-frontend-components.md#attribute-arguments) | [Arguments](../../scripts/bootstrap/attribute-arguments.sh) | 40 | Export wrapper; 18/31/44 |
| [Match arms](nuis-bootstrap-frontend-components.md#match-arms) | [Arms](../../scripts/bootstrap/match-arms.sh) | 51 | Both block forms; 14/27/50 |
| [Patterns](nuis-bootstrap-frontend-components.md#match-patterns) | [Patterns](../../scripts/bootstrap/match-patterns.sh) | 30 | Five programs with three argument counts each |
| [Destructuring](nuis-bootstrap-frontend-components.md#destructuring-let-fields) | [Fields](../../scripts/bootstrap/destructure-fields.sh) | 27 | 18/25/32 and 21/37/53 |
| [Local declarations](nuis-bootstrap-frontend-components.md#local-declaration-heads) | [Heads](../../scripts/bootstrap/local-heads.sh) | 40 | 14/22/30 and 36/18/21 |
| [Blocks](nuis-bootstrap-frontend-components.md#block-bodies) | [Tails and rewinds](../../scripts/bootstrap/blocks.sh) | 52 | 13/28/41 and 16/34/50; one prefix write (`PT/PF/PT`, 9/17/9) |
| [Control flow](nuis-bootstrap-frontend-components.md#control-flow) | [Statements and values](../../scripts/bootstrap/control-flow.sh) | 36 + 12 | Mixed branches 11/24/43/80/99, loops 11/23/36, values 12/26/46 |
| [Simple statements](nuis-bootstrap-frontend-components.md#simple-statements) | [Exits and await](../../scripts/bootstrap/simple-statements.sh) | 36 | Skip and stop 12/27/32; empty return `BAC`/0; expression awaits `BT`/34 |
| [Data links](nuis-bootstrap-frontend-components.md#link-statements) | [Name, annotation, direction and payload](../../scripts/bootstrap/link-statements.sh) | 46 | Explicit and inferred bindings in AST, NIR and YIR; graph and NSB execution in the generation check |
| [Assignments](nuis-bootstrap-frontend-components.md#assignments-and-expression-statements) | [Postfix probes and expression statements](../../scripts/bootstrap/assignment-statements.sh) | 69 | `AIVCIV123\nGBZ` and exits 30/38/18; stateful index `IV`/17; borrowed receiver, slices and all five updates `BIVSIVIVIVIVIIV`/0 |
| [Statement entry](nuis-bootstrap-frontend-components.md#statement-entry) | [One reader per statement](../../scripts/bootstrap/statement-entry.sh) | 20 | `MA` and exits 9/25/40; Data 16, then print 8 and 19 |
| [Primary expressions](nuis-bootstrap-frontend-components.md#primary-expressions) | [Literals, names, lambdas, tuples and value branches](../../scripts/bootstrap/primary.sh) | 30 | Two lifted lambdas, grouped calls, nested tuples and stdout/exit pairs `A`/45, `B`/78, `C`/111 |
| [Module members](nuis-bootstrap-frontend-components.md#module-member-dispatch) | [Visibility, attributes and extern placement](../../scripts/bootstrap/module-items.sh) | 42 | Seven documented items, both host bindings and `M` with exits 52/63/74 |
| [Module headers](nuis-bootstrap-frontend-components.md#module-headers) | [Ordered imports, extern preamble and docs](../../scripts/bootstrap/module-headers.sh) | 16 | Two imports, three groups of docs and `H` with exits 11/21/31 |
| [Function heads](nuis-bootstrap-frontend-components.md#function-heads) | [Prefix, async, name and generic handoff](../../scripts/bootstrap/function-heads.sh) | 24 | Explicit and default labels, iteration counts and `F` with exit 42 |
| [Nominal heads](nuis-bootstrap-frontend-components.md#nominal-heads) | [Struct and enum names, generic lists, `where` and body boundaries](../../scripts/bootstrap/nominal-heads.sh) | 40 | Bound fields and three variant forms; exits 13/25/39 |
| [Type alias heads](nuis-bootstrap-frontend-components.md#type-alias-heads) | [Doc-only attributes, generic lists, `where`, target and semicolon](../../scripts/bootstrap/type-alias-heads.sh) | 52 | Alias preserved in AST and expanded in NIR; exits 25/41/57 |
| [Trait declarations](nuis-bootstrap-frontend-components.md#trait-declarations) | [Documentation, method visibility, signatures and default blocks](../../scripts/bootstrap/trait-declarations.sh) | 80 | Inherited and overridden calls; exits 71/66/97 |
| [Shared lowering](nuis-bootstrap-frontend-components.md#module-constants-in-named-calls) | [Module constants and lexical shadowing](../../scripts/bootstrap/fixtures/module_constants.ns) | 3 | Module argument, same-name parameter and local; 7/3/5 |

The [name suffix probe](../../scripts/bootstrap/fixtures/name_suffix.ns) covers a generic call, a nested struct literal, a field and two comparisons.
It requires all five parser transitions during `check` and cold `compile`,
identical handoffs and LLVM IR, and exit 13 from both binaries. Malformed
type arguments and disallowed member literals must retain their diagnostics.
The [prefix probe](../../scripts/bootstrap/fixtures/unary_ops.ns) requires all
three unary selections during `check` and cold `compile`. It reads an ordinary
local node, negates its value twice and uses infix multiplication and
subtraction. The two builds must agree on the handoff and LLVM IR, and both
executables must return 19. For each prefix operator, missing operands and
incorrect operand types must produce identical diagnostics.

The equality component's standalone entry mixes all six assignments, negation,
comparisons and both equality operators (including comments between tokens).
Both compilers must produce identical handoffs and executables returning 12.
The check compares diagnostics for assignment with a missing value, lone
infix `=` and `!`, and `!=` without a right operand.

The [short-circuit CLI](../../scripts/bootstrap/fixtures/logical_effects.ns)
uses the actual argument count to choose its left operand. With no extra
argument it writes exactly `O` and exits 0; with one it writes exactly `A`
and exits 3. Both bytes and exit statuses are checked independently of stage0.
This exercises guarded native calls: a leading `if` tests a bool parameter
against an `@noinline` bool-returning helper with scalar arguments. The write
is inside the helper. This does not admit arbitrary inline FFI expressions,
speculative writes or resource captures on a logical RHS.

Append `--showcase-window` to the smoke command to cold-build the full ns-nova
showcase's strictly native `window` registration with both compilers, compare
their handoffs and verify the candidate manifest with stage0. This does not
run a graphics provider.

The section links below preserve earlier bookmarks. Each points at the
full command, evidence and limits in the application guides.

### Live window comparison

See [Live window comparison](nuis-bootstrap-showcase-window.md#live-window-comparison).

### Window-to-batch handoff

See [Window-to-batch handoff](nuis-bootstrap-showcase-window.md#window-to-batch-handoff).

### Headless batch checks

See [Headless batch checks](nuis-bootstrap-showcase-window.md#headless-batch-checks).

### Relocated fragment slots

See [Relocated fragment slots](nuis-bootstrap-showcase-bindings.md#relocated-fragment-slots).

### Shared slot declarations

See [Shared slot declarations](nuis-bootstrap-showcase-bindings.md#shared-slot-declarations).

### Shader-only cache invalidation

See [Shader-only cache invalidation](nuis-bootstrap-showcase-bindings.md#shader-only-cache-invalidation).

### In-place slot switching

See [In-place slot switching](nuis-bootstrap-showcase-bindings.md#in-place-slot-switching).

### Detached cache restoration

See [Detached cache restoration](nuis-bootstrap-showcase-bindings.md#detached-cache-restoration).

### Standalone slot delivery

See [Standalone slot delivery](nuis-bootstrap-showcase-bindings.md#standalone-slot-delivery).

### Post-restore shader drift

See [Post-restore shader drift](nuis-bootstrap-showcase-bindings.md#post-restore-shader-drift).

### Resized preview grid

See [Resized preview grid](nuis-bootstrap-showcase-bindings.md#resized-preview-grid).

### Equal-length grid comparison

See [Equal-length grid comparison](nuis-bootstrap-showcase-bindings.md#equal-length-grid-comparison).

### Held draw binding identity

See [Held draw binding identity](nuis-bootstrap-showcase-bindings.md#held-draw-binding-identity).

#### Unix upload carriers

See [Unix upload carriers](nuis-bootstrap-showcase-bindings.md#unix-upload-carriers).

#### Adapter failure after upload

See [Adapter failure after upload](nuis-bootstrap-showcase-bindings.md#adapter-failure-after-upload).

#### Completed Draw Without Publication

See [Completed Draw Without Publication](nuis-bootstrap-showcase-bindings.md#completed-draw-without-publication).

#### Changed Pixels After Sealing

See [Changed Pixels After Sealing](nuis-bootstrap-showcase-bindings.md#changed-pixels-after-sealing).

#### Changed Pixels After Transfer

See [Changed Pixels After Transfer](nuis-bootstrap-showcase-bindings.md#changed-pixels-after-transfer).

#### Lost Worker Close Reply

See [Lost Worker Close Reply](nuis-bootstrap-showcase-bindings.md#lost-worker-close-reply).

#### Earlier close witnesses

See [Earlier close witnesses](nuis-bootstrap-showcase-bindings.md#earlier-close-witnesses).

### Strict image registration

From the repository root, with two frozen compilers, run:

```sh
bash scripts/check-token-hex-bootstrap.sh "$STAGE0" "$CANDIDATE" --showcase-image
```

The strict [showcase registration](../../examples/projects/domains/ns_nova_image_showcase/nuis.toml)
previously failed in [`NovaAppRuntime.close`](../../stdlib/ns-nova/lib/app_runtime.ns):
inlining `reason_failure` left a literal `NovaCloseReason.Requested` and a
match, but no private call carrying that enum's layout. The compiler now keeps
the complete source declaration as [YIR metadata](yir-langref.md#3-module-structure).
The [predicate check](../../crates/yir-lower-llvm/src/native_session/unit_enums.rs)
requires matching nominal evidence for every possible input, not just the
selected arm. The strict callback's public state and ABI do not change.

On the macOS arm64 host, stage0 and two successive seeded candidates cold-built
`native-session-aot-bundle:image`; the five stage payloads, handoff manifest
and LLVM IR matched byte-for-byte, and stage0 verified each build manifest.
Without a live draw provider all binaries refused to start, without publishing
state or falling back. This is a packaging and admission check, **not** a GPU
frame. Use `bash scripts/check-frontend-generations.sh --showcase-image` to
exercise the same gate across two successive seeds.

### Live image delivery

On an Apple Silicon Mac with Metal and local Unix sockets available, opt in
to a separate execution check. It keeps the missing-provider rejection above
and then runs the **same two freshly built bundles** through the same
`nuis run-artifact --native-session image` front door. It never supplies a
replay stream. The build-only flag remains usable without device access.

```sh
bash scripts/check-token-hex-bootstrap.sh "$STAGE0" "$CANDIDATE" --showcase-image-live
```

On M2, stage0 and both successive seeded candidates each opened with
`640,400,60,0`, received inputs `0` and `2`, and closed at tick `17`.
For **each** input the [execution test](../../tools/nuis/tests/headless_image_loop/strict_image.rs)
requires exactly one packet output/input pair, one provider draw, one frame
output/input pair, one presentation and one state commit, in that order. It
checks the bound uniform and storage upload, reads back all 76,800 RGBA8 bytes
per frame against the expected 160x120 checkerboard, and matches the published
frame to the provider receipt. The two pixel hashes in input order were
`0x93b89f8a81019ec7` and `0x6596dae1f893a161` in every lane.

Metal command-buffer completion clocks must increase **within** each launch;
their absolute values are not compared across launches. The Nuis receipt
identity and complete state are compared: two presentations, no drops, logical
completion ticks 2 and 4, and stopped status preserving the second receipt.
This is headless hardware execution, not an on-screen window, a performance
measurement, other-backend coverage, or evidence of additional self-hosting.

## Seed the next generation

From the repository root, with the same native LLVM tools and `jq` available:

```sh
bash scripts/check-frontend-generations.sh --showcase-window
```

To check both live registrations against **the same frozen compiler images**
on an Apple Silicon Mac with Metal and a desktop session, run:

```sh
bash scripts/check-frontend-generations.sh --showcase-image-live --showcase-window-live
```

The separate [recovery check](nuis-artifact-file-publication-v1.md#replaying-the-recovered-pair)
also uses both generations. It requires a desktop and live Metal for the
original draws; the subsequent runtime consumer has no live provider.

```sh
bash scripts/check-frontend-generations.sh --showcase-reload-replay-live
```

Each pair upgrades an isolated application, rolls back a failed growth
from one frame to two, then restarts the same application. The consumer
checks its own published ticks, resources and both installed pixel buffers.
A damaged **copy** must fail before open. Reusing the original one-frame
document with the valid two-frame stream may open but must fail dispatch
before delivering frame 0. With the correct input, skipping G before
Space must reject the second uniform after just one color delivery.
Keeping G but adding F before Space must reject only the changed storage
after the same first delivery. The flipped sequence must also succeed
against its own isolated Metal recording. Reopening the original stream
with G and Space alone must reproduce both frames and ticks after either
failure. The [gate](../../scripts/bootstrap/recovered-replay.sh) compares
the grid, both upload digests and all three image digests across independent
recoveries, not absolute physical ticks.

The [continuous recording](nuis-artifact-file-publication-v1.md#continuous-three-frame-replay)
requires one live session with three deliveries and one `Finish(3)`.
G, Space changes only the uniform; F, Space changes only the storage.
The offline `--three-frames` reader must match each installed image
and its original completion tick, including the middle one.

The [undo recording](nuis-artifact-file-publication-v1.md#undo-replay-with-a-fresh-clock)
runs that sequence followed by U, Space in one window. It must close at
`Finish(4)`. With `--recorded-keys`, the reader uses the window's captured
character codes. It must restore the gray bindings and pixels but report
the fourth draw's own recorded tick.

The [five-draw histories](nuis-artifact-file-publication-v1.md#same-frame-different-history)
compare G, F, U, U against G, F, F, U, with one Space after each edit.
Through the fourth draw both windows must match byte for byte. The final
U leaves gray in the first window and restores the mirror in the second.
Swapping the recorded keys must fail at the fifth dispatch, not earlier.

The [six-draw histories](nuis-artifact-file-publication-v1.md#replacing-the-document-before-undo)
insert Open and Space before the last U. Capture the bytes attached to
that Space and move the replacement file away. Replay each stream with
`--recorded-inputs`: the final undo must use the new document, never the
old image. A missing attachment and a crossed key log must stop after
four and five deliveries respectively.

The [refusal control](nuis-artifact-file-publication-v1.md#replaying-a-refused-replacement)
adds one Space carrying an incomplete P6 after the portrait. Replay both
captured attachments with their files moved away. Event 9 must acknowledge
no frame after five deliveries. Neither the six draws nor the effect of
the last U may change. Wrong or missing refusal markers must fail.

To include parser unit tests and the cross-generation artifact check in the CPU run, use:

```sh
bash scripts/check-frontend-generations.sh --parser-tests
```

The optional switch goes **before** any showcase flags. The
[artifact check](../../scripts/bootstrap/declaration-artifacts.sh) runs
54 source-free handoffs: 18 each for [structs and enums](nuis-bootstrap-frontend-components.md#nominal-heads),
[type aliases](nuis-bootstrap-frontend-components.md#type-alias-heads)
and [traits](nuis-bootstrap-frontend-components.md#trait-declarations).
Each of the three frozen compilers must verify, unpack and run each
component and fixture built by every producer. The script then runs
`frontend::parser::` for stage0 and each candidate, using the frozen
predecessor executable rather than its single-use receipt wrapper.
The driver requires shared control-flow and await tests in every lane.
It also checks that the differential, long-chain and simple-statement
reply validation tests run only in candidates. It cannot accept an
empty filter as proof of a native run.

Each requested check runs separately for each generation with its own temporary
projects and cold application caches. Only the compiler images are shared.
The [entry snapshot check](../../scripts/bootstrap/check-entry-snapshot.sh)
opens a temporary project entry through a FIFO on the supported Unix hosts.
The writer removes the path before sending the arithmetic source. All three
compilers must still produce identical NIR returning 23; a second open fails.
The fixture uses a pipe to expose a second read, not as a compiler dependency.

The [Data execution check](../../scripts/bootstrap/check-link-execution.sh)
builds `yir-run`, `nsld` and `nuis-host-runner` once for the three frozen
compilers. It compares the ordered effects of a scalar round trip and the
bytes and host results of the two-device NSB. No GPU is needed. The
two-compiler script alone compares link syntax, diagnostics and graph dumps;
it does not build these extra tools.

With no flag, `bash scripts/check-frontend-generations.sh` runs the CPU checks
without a window. The check freezes the default Rust stage0 and uses it to
build candidate 1. **Candidate 1** then compiles the component sources linked
into candidate 2. Cargo still builds the surrounding Rust executable. A test-only
wrapper records the seed's actual invocations inside those builds. For each
component the check requires a cache miss in both generations, native frontend
traces only in the second seed pass, and byte-identical source, tokens, AST,
NIR, YIR, handoff manifest and LLVM IR. When manufacturing the comparison
component, the second seed pass must itself use both single- and paired-token
comparisons and all six arithmetic and XOR operators. It must also shift,
reduce a tie and reduce a tighter pending operator through `infix_step_v1`.
Candidate 1 must use its own named call, member probe, field reduction and all four
argument decisions in `postfix.ns`, seven actions in `literal_fields.ns`, ten in
`declaration_fields.ns`, fourteen in `type_lists.ns`, 21 in `signature_lists.ns`, eight in `type_reference.ns`, ten in `enum_variants.ns`, six in `attribute_arguments.ns`, seven in `match_arms.ns`, 15 pattern and alternative markers in `match_patterns.ns`, nine actions in `destructure_fields.ns`, seven in `local_heads.ns` and eight in `blocks.ns`.
When compiling `control_flow.ns`, the seed must use eight statement actions
and six expression actions. Two of the latter report a missing `else` on
speculative probes that the block reader then rewinds to valid statements.
The `simple_statements.ns` seed must exercise seven successful actions.
The missing-semicolon action is checked on invalid input instead. The
[standalone runner](../../scripts/bootstrap/standalone.sh) compares cold
handoffs, LLVM, docs and each lane's direct AST and NIR dumps for the
new fixtures. The strict showcase also requires a valued return and
its terminator in the cold candidate log.

The `link_statements.ns` seed requires seven successful link actions.
Missing assignment, direction and terminator actions are checked separately
on rejected input. The [showcase Data profile](../../examples/projects/domains/ns_nova_image_showcase/fabric_plane.ns)
must exercise a typed `marker` during the strict image and window builds.
The `assignment_statements.ns` seed requires nine actions, including both
rewinds, both indexed writes, calls and print. The tenth action,
`late-assign`, is checked on invalid targets after a full expression.
The `statement_entry.ns` seed must use the six successful routes. No
component may probe unrelated local, control, simple or link readers
(their `other` traces are rejected). The nested module rejection is
checked on invalid syntax instead. See the [statement entry contract](nuis-bootstrap-frontend-components.md#statement-entry).
The strict showcase must also exercise a prefix rewind, call and indexed store.
Require local, control, simple, link and assignment-or-expression entry
traces there; value-position `match` is not a statement.
When manufacturing [`primary.ns`](../../tools/nuisc/components/primary.ns),
the first candidate must exercise all eleven successful heads and the five
successful parenthesis transitions. Unexpected tokens, EOF and missing
closers are checked on rejected inputs instead. Both strict showcase
builds require integer, text, both booleans, name, lambda, parenthesis,
value `if`, value `match` and grouping traces.
Each component built by the first candidate must record the five core
header actions (preview, `mod`, domain, unit, opening brace). Manufacturing
[`module_headers.ns`](../../tools/nuisc/components/module_headers.ns) also
requires the four import actions and the doc actions before and after imports.
The mixed header fixture adds the leading extern and trailing doc actions.
The device chain and both strict showcase builds must exercise imports.
Every component also needs the `fn`, name and parameter-boundary actions.
Manufacturing [`function_heads.ns`](../../tools/nuisc/components/function_heads.ns)
adds both declaration keywords and both metadata calls. The standalone
fixture also needs plain, test and benchmark `async` and a generic handoff.
Manufacturing [`nominal_heads.ns`](../../tools/nuisc/components/nominal_heads.ns)
and building its [fixture](../../scripts/bootstrap/fixtures/nominal_heads.ns)
require five actions per kind: keyword, name, generics, `where` and
the correct body reader. The strict showcase builds must also use both
kinds, but do not have to use generics or `where` on either one.
Manufacturing [`type_alias_heads.ns`](../../tools/nuisc/components/type_alias_heads.ns)
and checking the [alias fixture](../../scripts/bootstrap/fixtures/type_alias_heads.ns)
require nine successful actions. Both strict projects must read the
keyword and name, finish the attribute scan, consume `=`, delegate the
target and close at `;`. They need not use docs, generics or `where`.
Manufacturing [`trait_declarations.ns`](../../tools/nuisc/components/trait_declarations.ns)
and checking the [trait fixture](../../scripts/bootstrap/fixtures/trait_declarations.ns)
require 17 successful actions. The strict projects use 14: they exercise
typed signatures without requiring trait docs, method docs or a default
body. Test the remaining three on the standalone programs.
The member selector separately records its preamble stop,
function and close actions. [`module_items.ns`](../../tools/nuisc/components/module_items.ns)
also exercises docs, attributes, visibility, structures, enums, traits,
implementations, constants and type aliases. The two extern sites are
checked in the mixed fixture, not required of a CPU-only compiler component.
Both strict showcase builds must dispatch structures and aliases as well.
Both strict showcase builds exercise indexing, `?`, calls, methods, fields, bounds, type lists, function parameters, type references and unit variants.
Each cold candidate log must also show an `if` statement ending without
an alternative, a value condition with an `else` block and the missing
`else` from a speculative value probe. The synthetic fixtures alone
cannot satisfy these application checks.
All three infix decisions are required again in the strict showcase. The candidate must
recognize both `==` and `!=` while manufacturing the equality component and
while cold-building the selected strict showcase registration. Manufacturing
the equality component also requires all six statement assignment traces.
The identifier and token writer components exercise prefix `!` and `-`
during manufacture. The separate application probe covers prefix `*`.
Likewise both logical operators must be consumed during manufacture of their
own component and while compiling the showcase.
A fresh Cargo artifact alone is not evidence that the seed ran.

Both candidates must separately pass the application smoke against the same
frozen Rust stage0. The check uses one Cargo target tree, deletes its temporary
receipts and rebuilds the ordinary compiler on exit. This demonstrates
two-generation manufacture of the linked frontend components, **not** full
compiler self-hosting or identical platform executable bytes. Only the live
checks above establish GPU execution.

For a subsequent local build, `NUISC_TOKEN_HEX_STAGE0` can point directly
to a frozen, trusted component-seeded `nuisc` from a previous build. The
original Rust stage0 executable is not needed for that manufacture. Cargo
still builds the Rust host and independent verifier, and LLVM tools are still
required. Keep the original stage0 for the differential checks and rollback.
