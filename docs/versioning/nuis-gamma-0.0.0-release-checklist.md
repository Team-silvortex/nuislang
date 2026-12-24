# Nuis gamma-0.0 Validation Checklist

Check the [dated snapshot](nuis-gamma-0.0.0-snapshot.md) first.
Run from the repository root. Paths to a seed, LLVM and scratch storage
belong to the invoking environment, never to a tracked checkout.

## Repository and status

Run the [Build workflow](../../.github/workflows/build.yml) gates and
check the live task selection. A green workflow is not a full test run.

```sh
export CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1
unset NUISC_TOKEN_HEX_STAGE0
python3 -B -m unittest discover -s scripts/tests
python3 -B scripts/check-text-encoding.py
bash scripts/check-doc-links.sh
cargo fetch --locked
python3 -B scripts/check-workspace-architecture.py
bash scripts/check-host-absolute-paths.sh
cargo build --workspace --locked
cargo test --locked -p nuisc --test file_line_limit
cargo test --locked -p nuis --bin nuis -- dev_tensor mainline bootstrap_status --test-threads=2
cargo run -q --locked -p nuis --bin nuis -- dev-tensor --json | jq -e '
  .drift_status == "clean" and .drift_check_count > 0 and
  .drift_check_count == .drift_check_passed_count and
  (.mainline_actionable_frontier | length > 0)'
git diff --check
```

Confirm that the [session history](../reference/nuis-development-tensor.md#session-history)
resolves against the checkout and its digest matches. The active task
must be readable without running any historical command.

## Frontend handoff

Install `jq` and `ar`. Supply LLVM `opt` and `clang` on PATH or via
`NUISC_LLVM_BIN`. Use a private Cargo target when another build is active.
The [driver](../../scripts/check-frontend-generations.sh) freezes stage0,
uses it to build generation one, then uses generation one for generation
two. It restores the default compiler on exit.

```sh
bash scripts/check-frontend-generations.sh --parser-tests
```

Require one cold handoff per component and matching LLVM for both seeds
(22 at Gamma entry, 23 with [control flow](../reference/nuis-bootstrap-frontend-components.md#control-flow),
24 with [simple statements](../reference/nuis-bootstrap-frontend-components.md#simple-statements),
25 with [Data links](../reference/nuis-bootstrap-frontend-components.md#link-statements),
26 with [assignment dispatch](../reference/nuis-bootstrap-frontend-components.md#assignments-and-expression-statements),
27 with [statement entry](../reference/nuis-bootstrap-frontend-components.md#statement-entry),
28 with [primary expressions](../reference/nuis-bootstrap-frontend-components.md#primary-expressions),
29 with [module members](../reference/nuis-bootstrap-frontend-components.md#module-member-dispatch),
30 with [module headers](../reference/nuis-bootstrap-frontend-components.md#module-headers),
31 with [function heads](../reference/nuis-bootstrap-frontend-components.md#function-heads),
32 with [nominal heads](../reference/nuis-bootstrap-frontend-components.md#nominal-heads),
33 with [type alias heads](../reference/nuis-bootstrap-frontend-components.md#type-alias-heads),
34 with [trait declarations](../reference/nuis-bootstrap-frontend-components.md#trait-declarations)), one entry
read per compiler with NIR `return 23`, and the windowless CPU edit and
undo sequence. Check the [three entry components](nuis-gamma-0.0.0-snapshot.md#what-changes-in-gamma),
[seven decisions in Gamma 0.0.1](nuis-gamma-0.0.0-snapshot.md#gamma-001)
and [five declaration components in Gamma 0.0.2](nuis-gamma-0.0.0-snapshot.md#gamma-002)
on both candidates. The optional `--parser-tests` switch runs the parser
unit tests separately from the CLI comparisons. To reproduce a subset
manually, set `NUISC_TOKEN_HEX_STAGE0` to the [frozen predecessor](../reference/nuis-bootstrap-token-hex.md#seed-the-next-generation)
for that invocation only, leaving it unset for stage0.

```sh
cargo test --locked -p nuisc --lib -- parser_destructure_tests parser_local_heads_tests parser_blocks_tests --test-threads=1
```

At entry this selects 12 stage0 tests and 16 in each candidate, including
three recursive parser comparisons and a wide destructuring list. Do not
count a stage0-only run as evidence of the native parser.

For control flow, the following narrower filter also works in all three
builds. Each candidate must compare 10,240 statement and 5,760 value
inputs to the recursive reference and run both long-chain tests.

```sh
cargo test --locked -p nuisc --lib -- parser_control_ --test-threads=1
cargo test --locked -p nuisc --lib -- parser_simple_statements --test-threads=1
cargo test --locked -p nuisc --lib -- parser_link_statements --test-threads=1
cargo test --locked -p nuisc --lib -- parser_assignment --test-threads=1
cargo test --locked -p nuisc --lib -- parser_statement_entry --test-threads=1
cargo test --locked -p nuisc --lib -- parser_primary --test-threads=1
cargo test --locked -p nuisc --lib -- parser_module_items --test-threads=1
cargo test --locked -p nuisc --lib -- parser_module_headers --test-threads=1
cargo test --locked -p nuisc --lib -- parser_function_heads --test-threads=1
cargo test --locked -p nuisc --lib -- parser_nominal_heads --test-threads=1
cargo test --locked -p nuisc --lib -- frontend::tests_consts_aliases:: only_a_captured_borrowed_parameter_skips_owned_transfer --test-threads=1
```

For simple statements require 23,040 comparisons per candidate and 36
matching CLI diagnostics. Verify loop exits 12/27/32 and exact stdout
`BAC` (exit 0) and `BT` (exit 34). A successful expression await must
not appear as a statement dispatch in the tail fixture.

For `link`, require 34,560 comparisons per candidate, 46 CLI diagnostics
and the same AST as explicit Data calls. The [execution check](../../scripts/bootstrap/check-link-execution.sh)
must observe 23 then 50 and the final print of 51. Compare the three NSBs
byte for byte and require 14, -28 and 28 when replaying inputs 0, 6 and -2.
Do not substitute the CPU-only binary's exit code for Data execution.

For [assignment dispatch](../../scripts/bootstrap/assignment-statements.sh),
require 60,480 comparisons per candidate, 69 matching diagnostics and
exact stdout `AIVCIV123\nGBZ` with exits 30/38/18. Require `IV`/17 for the
stateful index and `BIVSIVIVIVIVIIV`/0 for the borrowed receiver, slices,
five operators and explicit double evaluation. Check both postfix rewinds,
the late plain assignment and the difference between assignment and equality.

For [statement entry](../../scripts/bootstrap/statement-entry.sh), require all
six successful routes while manufacturing the component, 21,504 comparisons
per candidate and 20 matching CLI diagnostics. Reject unrelated keyword
probes and any statement entry for the value-only tail. Require `MA` with
exits 9/25/40 and, via `yir-run`, Data 16 followed by prints 8 then 19.

For [primary expressions](../../scripts/bootstrap/primary.sh), require all
11 successful heads and five parenthesis actions during manufacture, 25,600
AST/error and cursor comparisons per candidate, and 30 matching CLI errors.
Require two lifted lambdas, distinct group and singleton tuple shapes, and
exact stdout/exit pairs `A`/45, `B`/78 and `C`/111 from each native build.

For [module members](../../scripts/bootstrap/module-items.sh), require
12 actions during manufacture and both extern sites in the mixed fixture.
Check 7,680 selection, tree/error and cursor comparisons per candidate,
42 matching CLI diagnostics and seven documented items. Require `M` once
and exits 52/63/74 from the three argument counts.
For [module constants](../../scripts/bootstrap/fixtures/module_constants.ns),
require 7/3/5 from the same three argument counts. Check the unshadowed
call lowers to `keep(7)` and that all compilers reject a wrong-typed local,
an unknown name and an extra argument.

For [module headers](../../scripts/bootstrap/module-headers.sh), require 11
actions during manufacture and all 13 successful actions in the fixture.
Compare 3,840 single- and multi-module cases per candidate, 16 CLI errors,
ordered imports, all three module doc positions and the first body doc.
Check `H` once and exits 11/21/31. The source-free device check must also
exercise imports after two adjacent device modules. Reject updates with
a missing semicolon, a doc comment between imports or a duplicate import
without changing the committed NSB.

For [function heads](../../scripts/bootstrap/function-heads.sh), require
seven actions when manufacturing the component and all eleven successful
actions in the fixture. Check 5,760 parser comparisons per candidate,
24 identical CLI diagnostics, both label forms, and `F` once with exit 42.

For [nominal heads](../../scripts/bootstrap/nominal-heads.sh), require all
ten successful actions during manufacture and on the fixture, plus both
body handoffs in each showcase build. Each candidate must match 4,992
parser cases, 32 syntax errors and eight bound errors. Verify that the
struct and enum predicates survive into the AST and the record variant
retains its bounds in NIR. Require native exits 13/25/39. In the
`--parser-tests` run, require 18 artifact-only handoffs: for every
producer/reader pair verify both relocated manifests and compare each
restored executable with its original before granting execute permission.
The component must exit 0 and the fixture must repeat 13/25/39.

For [type alias heads](../../scripts/bootstrap/type-alias-heads.sh), require
nine successful actions in the component and fixture and six core actions
on each strict project. Compare 6,288 parser cases per candidate, 40 syntax
errors and 12 semantic errors. Keep the alias in the AST, expand it in NIR
and require exits 25/41/57. Repeat the [artifact-only check](../../scripts/bootstrap/declaration-artifacts.sh)
on this component and fixture (18 more handoffs).

For [traits](../../scripts/bootstrap/trait-declarations.sh), require all
17 successful actions during manufacture and on the fixture, plus 14
on each strict project. Compare 9,392 cases per candidate, including
the final cursor and parser modes. Separately check a 4,097-method
list, 62 syntax errors and 18 semantic errors. Require ordered docs,
a distinct empty body and required signature, a synthesized default
and an explicit override. The final 18 handoffs bring the total to 54.
All three component self-checks must exit 0. The trait fixture must
return 71/66/97, not just identical results across builds.
For the [import project](../../scripts/bootstrap/fixtures/trait_import/nuis.toml),
require all 17 actions on the imported trait. Check distinct `i64` and
`Packet` call chains in NIR, the inherited and overridden weights, and
exits 123/125/127. Compile the project, not the entry file in isolation.

Both the successful prefix followed by `=` and the failed expression probe
must restore the item cursor. [Block fixtures](../../scripts/bootstrap/blocks.sh)
exit 13/28/41, 16/34/50 and 9/17/9. The last one must also print exactly
`PT`, `PF`, `PT` respectively; identical wrong outputs do not count.

The default generation check also builds the [counted return fixture](../../tools/nuisc/tests/control_flow_syntax_native/counted_return_entry.ns)
in separate cold directories. Require exit **14** from stage0 and both
candidates, as well as identical handoffs and LLVM. A shared exit of 12 is
a lowering failure, not a parser mismatch. The zero-trip variant in the
ordinary-entry test must still exit 8.

To exercise the recovered stream on Apple Silicon, run
`bash scripts/check-frontend-generations.sh --showcase-reload-replay-live`.
Require a [successful replay](../reference/nuis-artifact-file-publication-v1.md#replaying-the-recovered-pair)
and rejection of a changed second payload before open in **each** lane.
Supplying the previous same-sized P6 to the valid stream must open but
reject the changed upload at the first dispatch, without a frame.
Omit G but keep Space: the second dispatch must fail after exactly the
original color delivery. Restore G in a fresh replay of the same files;
require both installed frames and completion ticks without a live draw.
Keep G and add F before Space. Require the same rejection boundary with
an unchanged gray uniform and only the second storage upload mirrored.
Verify this edit sequence against its own Metal recording, then omit F
and replay the original pair unchanged. Require matching grids, uploads
and color, gray and mirrored gray pixel digests across both runs.

Also require [one continuous recording](../reference/nuis-artifact-file-publication-v1.md#continuous-three-frame-replay)
per lane: color, G then Space, F then Space, `Finish(3)`. The first
transition changes only the uniform; the second changes only storage.
No edit or close may install an image. Match all three deliveries and
their original physical ticks on read-only replay.

Repeat in one [four-draw session](../reference/nuis-artifact-file-publication-v1.md#undo-replay-with-a-fresh-clock)
with U then Space after the mirror. Require equal bindings, upload and
installed bytes on draws 1 and 3, four advancing physical ticks and one
`Finish(4)`. Omit only U from a copy of the captured keys: Space must
still request the fourth frame but the reader must reject its storage
binding after exactly three deliveries. Replay the unmodified input with
`--recorded-keys` and match all four ticks in order.

Compare [two five-draw sessions](../reference/nuis-artifact-file-publication-v1.md#same-frame-different-history):
G F U U and G F F U, with Space after each letter. Match all bindings,
uploads and installed pixels through draw 3. Draw 4 must repeat draw 1
for the first path and draw 2 for the second, each with a fresh tick.
Require one `Finish(5)` per session. Swap only the keys and reject after
four deliveries in both directions. Restore the original keys and replay
all five frames with the original completion ticks.

Repeat with a [replacement before undo](../reference/nuis-artifact-file-publication-v1.md#replacing-the-document-before-undo).
After draw 3, open the portrait P6 and press Space. Compare uploads and
installed pixels against the new document at draws 4 and 5. Only the
second-flip path must end mirrored. Require one `Finish(6)` per session.
Move the replacement away. Match all six ticks with `--recorded-inputs`;
omit the attachment or cross only the keys to stop after four or five
deliveries respectively.

Repeat with a [refused P6](../reference/nuis-artifact-file-publication-v1.md#replaying-a-refused-replacement)
between the accepted replacement and U. Save and compare assignment 5
immediately. Require one zero-frame acknowledgement for event 9, six
draws and six releases, no extra completion and one `Finish(6)`. Replay
the captured bytes, not their paths. Fail on both false and missing
`no-frame` markers.

Before U, also try a [third document](../reference/nuis-artifact-file-publication-v1.md#third-document-after-refusal)
in the same session. Keep assignment 5 after the refusal. Require the
new upload on draw 6 and only its own undo-dependent orientation on draw
7. Verify unchanged grayscale uniform, seven distinct completions, seven
releases and one `Finish(7)`. Without the third attachment or with the
earlier portrait in its place, replay must stop after five frames and
the no-frame acknowledgement. Crossed keys must stop after six.

## Host and application

Run on Apple Silicon with WindowServer and Metal, separately from the
CPU-only run. Never substitute a reference execution for an unavailable
device. Check uploaded and presented pixels, one delivery per successful
draw, and the late frame drained without replacing the first on close.

```sh
bash scripts/check-frontend-generations.sh --showcase-image-live --showcase-window-live
```

See the [application receipts](../reference/nuis-bootstrap-showcase-window.md#live-window-comparison)
and the [native proof index](../reference/nuis-native-session-proof-index.md).
Report host, device, compiler seed and omitted lanes with each result.

## Regressions and version identity

```sh
cargo test --locked -p nuisc --test memory_compile -- --test-threads=1
cargo test --locked -p nuisc --lib -- control_loops::returns::invariants --test-threads=2
cargo test --locked -p nuisc --test control_flow_syntax_native -- --test-threads=1
cargo test --locked -p nuis --bin nuis -- --exact --test-threads=1 \
  tests::stdlib_and_artifact::checks_stdlib_source_modules \
  tests::artifact_runtime_run_artifact::build_report_json_exposes_shader_result_enum_bundle_summary \
  tests::artifact_runtime_run_artifact::run_artifact_accepts_ready_nsld_entrypoint_when_legacy_binary_is_missing
```

Compare failing names, expected values and observed results with the
[entry baseline](nuis-gamma-0.0.0-snapshot.md#evidence-and-remaining-work)
and the [Beta regression commands](nuis-beta-0.20.0-release-checklist.md).
Do not mark known failures green or suppress a new failure with an old count.

Run `cargo test --locked -p nuis --bin nuis -- --test-threads=1` separately
on a host with the required local IPC and device access. A sandbox unable
to bind a Unix socket is not a provider refusal. Verify real execution
and compare the list of failures with the focused commands.

Verify the source commit separately from later documentation commits.
The original Gamma entry used the next patch number by mistake. Take the
newest matching commit on the first-parent chain and compare its hash with
the dated snapshot, not just its subject:

```sh
git log --first-parent --format='%h %cs %s' --grep='^gamma-0\.0\.[0-9][0-9]*$' -1
```

Link the tested source, update the [dated snapshot](nuis-gamma-0.0.0-snapshot.md)
and [public notes](../../site/gamma-0.0.2.html) together, and rerun the checks.
A development series, a Git commit, a tag and a published binary are
different events.
