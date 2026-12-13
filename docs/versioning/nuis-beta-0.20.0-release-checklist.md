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

For beta-0.20.3, run the [simulated device checks](../reference/nustar-capability-split-boundary.md#independent-branches-and-a-cpu-join)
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
