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
29 with [module members](../reference/nuis-bootstrap-frontend-components.md#module-member-dispatch)), one entry
read per compiler with NIR `return 23`, and the windowless CPU edit and
undo sequence. Check the [three entry components](nuis-gamma-0.0.0-snapshot.md#what-changes-in-gamma)
and [seven subsequent decisions](nuis-gamma-0.0.0-snapshot.md#gamma-001)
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

Both the successful prefix followed by `=` and the failed expression probe
must restore the item cursor. [Block fixtures](../../scripts/bootstrap/blocks.sh)
exit 13/28/41, 16/34/50 and 9/17/9. The last one must also print exactly
`PT`, `PF`, `PT` respectively; identical wrong outputs do not count.

The default generation check also builds the [counted return fixture](../../tools/nuisc/tests/control_flow_syntax_native/counted_return_entry.ns)
in separate cold directories. Require exit **14** from stage0 and both
candidates, as well as identical handoffs and LLVM. A shared exit of 12 is
a lowering failure, not a parser mismatch. The zero-trip variant in the
ordinary-entry test must still exit 8.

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
and [public notes](../../site/gamma-0.0.1.html) together, and rerun the checks.
A development series, a Git commit, a tag and a published binary are
different events.
