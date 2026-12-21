# Nuis beta-0.20 Validation Checklist

Use Git for the [minor entry](nuis-beta-0.20.0-snapshot.md). From the repository
root, reproduce the [Build workflow](../../.github/workflows/build.yml):

```sh
export CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1
python3 -B -m unittest discover -s scripts/tests
python3 -B scripts/check-text-encoding.py
bash scripts/check-doc-links.sh
cargo fetch --locked
python3 -B scripts/check-workspace-architecture.py
bash scripts/check-host-absolute-paths.sh
cargo build --workspace --locked
```

Check the current task, staged input and callback commit boundaries separately:

```sh
cargo test --locked -p nuis --bin nuis dev_tensor -- --test-threads=1
cargo test --locked -p yir-runtime-host --lib event_stream::commit_tests
cargo test --locked -p yir-domain-shader --lib fragment_resources
cargo test --locked -p nuisc --lib tests_mock_device
cargo test --locked -p nuis-artifact --lib file_publication
cargo test --locked -p nsdb --lib provider_runtime_result_stream
```

For beta-0.20.9, use the [source checkpoint](https://github.com/Team-silvortex/nuislang/tree/9797bc2668b0287181b9164067c9782c168fe527).
Install `jq` and `ar`; make LLVM `opt` and
`clang` available on PATH or set [`NUISC_LLVM_BIN`](../reference/nuis-bootstrap-token-hex.md#reproduce-or-roll-back)
to their shared directory. Check the project handoff, artifact relocation and
[two frontend generations](../reference/nuis-bootstrap-token-hex.md#seed-the-next-generation):

```sh
cargo test --locked -p nuisc --lib -- frontend:: pipeline_tests:: \
  runtime_relocation_rejects_incomplete_build_lock_metadata tests_guard_return_postfix --test-threads=1
cargo test --locked -p nuisc --test checkpoint_inspection -- --test-threads=1
cargo test --locked -p nuis --bin nuis -- candidate_entry_ materialize_documented_declarations \
  materialize_bound_declarations --test-threads=1
cargo test --locked -p nuis --test compiler_structural_projection_candidate \
  pure_nuis_candidate_produces_an_attested_equivalent_stage1_component -- --exact
bash scripts/check-frontend-generations.sh
```

The project test checks an attested stage1 component, not a replacement
compiler. The [candidate](../reference/nuis-compiler-candidate-production.md#rebuilding-the-entry-handoff)
must reject drift in the regenerated payloads before publication, including a
different YIR with matching NIR.

The two cold generation builds must agree on handoffs and LLVM output for
all nineteen components. The [entry snapshot](../../scripts/bootstrap/check-entry-snapshot.sh)
must use one read per compiler and produce identical NIR with `return 23`.
For the three new components, compare stage0 and each candidate on both
successful execution and rejection:

| Probe | CLI diagnostics | Selected native exits (zero, one, two extra arguments) |
| --- | ---: | --- |
| [Attribute arguments](../../scripts/bootstrap/attribute-arguments.sh) | 40 | 18, 31, 44 |
| [Match arms](../../scripts/bootstrap/match-arms.sh) | 51 | 14, 27, 50 |
| [Match patterns](../../scripts/bootstrap/match-patterns.sh) | 30 | 24, 25, 43 for nested fields; 41, 42, 9 for a single-field struct |

Run all [six pattern fixtures](../reference/nuis-bootstrap-frontend-components.md#match-patterns).
Check that `|` separates alternatives and `||` stays in the guard. Plain
payload projections must not require enum tags, and an inactive variant
must not supply a tested field. Retain the [enum variant check](../reference/nuis-bootstrap-frontend-components.md#enum-variants)
with 36 diagnostics and exits 17, 63 and 87.

Run these focused regressions on the [previous checkpoint](https://github.com/Team-silvortex/nuislang/tree/745856d49c13bade0d331f2070835da6b81d735e)
and the release checkout with `NUISC_TOKEN_HEX_STAGE0` unset. Repeat on
the release checkout for each candidate. Set `NUISC_TOKEN_HEX_STAGE0`
only for those commands, pointing to the [frozen predecessor](../reference/nuis-bootstrap-token-hex.md#seed-the-next-generation)
(stage0 for generation one, generation one for generation two).
Compare failure names and diagnostics, not just totals.

```sh
cargo test --locked -p nuisc --test control_flow_syntax_native -- while_let match --test-threads=1
cargo test --locked -p nuisc --lib -- lowering::tests_async lowering::tests_loop --test-threads=2
cargo test --locked -p nuisc --no-fail-fast --test state_compile --test task_compile \
  --test bootstrap_cli -- match command_bootstrap_cli --test-threads=2
```

The last two commands have known failures at this checkpoint. See the
[dated baseline](nuis-beta-0.20.0-snapshot.md#beta-0209) before triage.

On Apple Silicon with WindowServer and Metal, use
`bash scripts/check-frontend-generations.sh --showcase-image-live --showcase-window-live`
to add the [image and window checks](../reference/nuis-development-tensor-mainline.md#desktop-reproduction).
Keep the no-argument run above for the windowless CPU edit and undo sequence.
Compare pixels and slot returns across redraws and close. A drained frame
must not replace the last visible frame.

Run the [simulated device checks](../reference/nustar-capability-split-boundary.md#independent-branches-and-a-cpu-join)
without a GPU or a window session:

```sh
bash scripts/check-mock-device.sh
```

Verify that each host launch needs only the NSB in its working directory.
The chain must preserve the producer-to-consumer dependency. In the fork,
hold each receipt in turn and verify the other device commits before release.
Both orders must give one CPU join and return `47` for input `6`. Reject
missing commit edges and an invented dependency between independent devices.

On Apple Silicon with Metal and a desktop session, run the device tests:

```sh
cargo test --locked -p nsdb --lib --features carrier-probes -- --test-threads=1
cargo test --locked -p nuis --bin nuis artifact_device_sample_shader_render -- --test-threads=1
```

For independent compiler lanes, [prepare stage0 and the candidate](../reference/nuis-bootstrap-token-hex.md)
and set `STAGE0` and `CANDIDATE` to the two compiler paths:

```sh
bash scripts/check-token-hex-bootstrap.sh "$STAGE0" "$CANDIDATE" --showcase-reload-close-live
bash scripts/check-token-hex-bootstrap.sh "$STAGE0" "$CANDIDATE" --showcase-reload-reject-live
bash scripts/check-token-hex-bootstrap.sh "$STAGE0" "$CANDIDATE" --showcase-reload-slots-live
```

For the slot gate, compare each compiler's [standalone delivery](../reference/nuis-bootstrap-token-hex.md#standalone-slot-delivery)
with its own control. The [in-place replacement](../reference/nuis-artifact-file-publication-v1.md#standalone-image-replacement)
must retire only obsolete generated shaders, keep both user files outside
the publication report and reproduce both Metal frames.

For beta-0.20.2 run the additional fault injections in
[shortening](../reference/nuis-artifact-file-publication-v1.md#short-provider-stream-rollback)
and [growing](../reference/nuis-artifact-file-publication-v1.md#growing-provider-stream-rollback)
the provider stream. Verify the previous publication before restarting,
then check the newly committed frame count and both user files.

Check [the actual request, fence and release evidence](../reference/nuis-bootstrap-token-hex.md#unix-upload-carriers).
An over-budget refusal and a failed adapter both exit 83 but only the latter
acquires the second upload. Neither should install another frame or acknowledge
a normal close. A workspace build alone does not verify device behavior.
