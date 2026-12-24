# Frontend comparison: Shader bindings, cache and delivery failures

Use the [compiler pair setup](nuis-bootstrap-token-hex.md#reproduce-or-roll-back) and the
[three-generation driver](nuis-bootstrap-token-hex.md#seed-the-next-generation). Commands
below that use `$STAGE0` and `$CANDIDATE` compare **one** pair. Results
are bounded to the named test runs and hardware; adding a component
does not rerun every historical probe.

See also: [Window edits and batch delivery](nuis-bootstrap-showcase-window.md).

## Relocated fragment slots

Use the [compiler pair](nuis-bootstrap-token-hex.md#reproduce-or-roll-back) on an Apple Silicon desktop.

```sh
bash scripts/check-token-hex-bootstrap.sh "$STAGE0" "$CANDIDATE" --showcase-reload-slots-live
```

The [slot check](../../scripts/check-native-window-slots.py) gives each compiler a private
project and Galaxy tree. It changes only `UNIFORM_SLOT` and `STORAGE_SLOT` in
[PixelMagicImageSurface](../../stdlib/pixelmagic/lib/image_surface.ns) from 2/3 to 11/7
before compiling. Both CPU sources must match the original. Host arguments and inline
`nuis_const(NAME, slot)` declarations must agree. Manifests and emitted assets stay intact.

Each subshell selects its own `stdlib` and relative paths. Source builds require Cargo and
the toolchain sources. [nuisc](../../tools/nuisc/src/aot_native_runner.rs) and
[yir-pack-aot](../../tools/yir-pack-aot/src/host_runtime_library.rs) use their own manifests,
so an application may live outside the repo or inside an unrelated Cargo workspace.

The check tracks the YIR bind set and packet through normalized WGSL, Metal asset hash,
reflection, buffer parameters and dispatch. For fresh bundles without a result stream,
skip [cache invalidation](#shader-only-cache-invalidation) and run the window check alone.

```sh
bash scripts/check-native-window-presentation.sh --reload-slots-pair "$STAGE0_OUT" "$CANDIDATE_OUT"
```

Each row starts a fresh session. In the first two the probe records the request and changes
one resource name before preflight. Only successful worker dispatch sends count.

| Live arguments | Worker sends | Window outcome |
| --- | ---: | --- |
| Uniform 2, storage 7 | 0 | Uniform rejection, exit 83 |
| Uniform 11, storage 3 | 0 | Storage rejection, exit 83 |
| Uniform 11, storage 7 | 2 | Color, G then Space for gray, save, `Finish(2)` |

**M2, 2026-12-13.** Stage0 verified both cold builds on `e62d911b` with local edits.
Handoffs, LLVM, render projection and Metal source matched. Both refusals in each lane
ended at dispatch 0 without retry, upload carrier, installation, save or publication.
The same bundles rendered a 197x93 P6 twice. Independent 32x24 samples matched
(3072 bytes, FNV-1a `0x6243173e17d201a9`). Only the gray bit changed. Metal asset `0x9ce1fa445fb90c78`
produced matching replies, receipts and installed 160x120 pixels. The second completion
advanced and Save wrote gray. These ticks identify the fresh run after the Cargo workspace fix.

| Compiler | SHA-256 | Last Metal completion tick |
| --- | --- | ---: |
| Stage0 | `be43e41b0b9e113318be2518e32ed7b56f121f716f38e85ecfeb3cdd74a910c4` | `154683153428033` |
| Component-seeded candidate | `ee212cbbb1754e024751125868b10f04e11a89860f994713abbaac01b902aba5` | `154684191424341` |

## Shared slot declarations

**M2, 2026-12-13.** Fresh [slot checks](#relocated-fragment-slots) changing only the two
shader constants reproduced the 11/7 Metal asset, upload and all three outcomes above.
Both CPU sources, cold handoffs and LLVM matched. Stage0 verified both manifests.
For the separate [recovery and replay check](nuis-artifact-file-publication-v1.md#replaying-the-recovered-pair)
use the same compiler pair with the stream growth flags, or use the
[three-compiler gate](nuis-bootstrap-token-hex.md#seed-the-next-generation) with
`--showcase-reload-replay-live`.

| Compiler | SHA-256 | Last Metal completion tick |
| --- | --- | ---: |
| Stage0 | `e760883236bc513bbaafd8d88c1a3e5a11f9e66433b72b8091aaf75086c4290a` | 154763174706135 |
| Component-seeded candidate | `8105c6eb656ee0fefe9fd25d3156c121933f2ac3ee017db6c5d51abdadd3a145` | 154764165128269 |

These were fresh builds. Reopening an executable by itself does not test
whether a shader-only edit invalidates an existing compiler cache entry.

## Shader-only cache invalidation

The full [slot check](#relocated-fragment-slots) keeps the independent
11/7 cold builds as controls. It also gives each compiler one private
project, one cache and one reusable output directory:

1. Compile the default 2/3 layout into the reusable directory. Restore it
   into an empty control directory. Require a miss then a hit at key A.
2. Change only `UNIFORM_SLOT` and `STORAGE_SLOT` in the imported shader
   to 11/7. Keep the CPU source, compiler, project directory and registration
   unchanged. Rebuild in place and restore into a second empty directory.
   Require a miss then a hit at key B, with A still present.
3. Verify every manifest with stage0. Match its cache state, key and root
   against the compiler log and project cache. The imported shader must be
   listed in the verbose cache inputs. A and B must differ in key, YIR
   identity and Metal asset, not just in log output.
4. Compare the restored executable with its own miss. Compare source,
   tokens, AST, NIR, YIR, LLVM, handoff, render table and Metal bytes both
   within each layout and against the independent clean 11/7 control for B.
5. [Roll back and reapply in place](#in-place-slot-switching). Require hits
   on A and B and compare each result with its own empty-directory control.
6. [Move the first output aside and repair a damaged entry](#detached-cache-restoration).
   Remove the private cache and source tree. Run the stale-slot checks and
   the color/gray window against the hit on B's repaired entry, not the
   rebuild or the clean control.
7. [Keep only the compiled artifact](#standalone-slot-delivery) for each
   lane. Remove both application trees and restore to new directories.
8. [Test post-restore drift](#post-restore-shader-drift), repair in place,
   then [switch standalone images](nuis-artifact-file-publication-v1.md#standalone-image-replacement)
   and [reject an inconsistent upgrade](nuis-artifact-file-publication-v1.md#rejected-render-upgrade).
9. With debug tools and `NUIS_TEST_UPGRADE_ROLLBACK=1`, interrupt the
   [manifest write](nuis-artifact-file-publication-v1.md#failed-upgrade-rollback)
   and verify rollback in both installers. Then interrupt the materializer
   [after shader retirement](nuis-artifact-file-publication-v1.md#rollback-after-shader-retirement)
   and check the original files, including the handwritten Metal file and note.
10. [Block the incoming Metal path](nuis-artifact-file-publication-v1.md#occupied-upgrade-destination)
    and verify the original windows without repair. In rollback mode, also
    [retry 2/3 in place](nuis-artifact-file-publication-v1.md#retry-after-retirement-rollback)
    in separate fixtures, compare with clean installs, then
    [upgrade the launched applications](nuis-artifact-file-publication-v1.md#upgrade-after-a-live-session) to 11/7.
    To interrupt only the final provider reply after both presentations,
    combine rollback mode with [`NUIS_TEST_LOST_FINISH=1`](nuis-artifact-file-publication-v1.md#lost-finish-receipt).
    To also interrupt the next session before its first delivery, select
    [`NUIS_TEST_LOST_FINISH_RESTART=1`](nuis-artifact-file-publication-v1.md#interrupted-restart-after-lost-finish)
    instead. To present new color and interrupt the gray reply, use
    [`NUIS_TEST_LOST_FINISH_RESTART_GRAY=1`](nuis-artifact-file-publication-v1.md#lost-gray-after-restart).
    For a write error rather than transport loss, use
    [`NUIS_TEST_PARTIAL_PROVIDER_RECEIPT=1`](nuis-artifact-file-publication-v1.md#partial-provider-receipt-write).
    To fail the final rename after installing both new frames and their receipt, use
    [`NUIS_TEST_PROVIDER_STREAM_INSTALL=1`](nuis-artifact-file-publication-v1.md#provider-stream-install-rollback).
    To switch from two frames to one and fail after retiring the second
    frame, use [`NUIS_TEST_SHORT_PROVIDER_STREAM=1`](nuis-artifact-file-publication-v1.md#short-provider-stream-rollback).
    For the reverse transition from a successful `Finish(1)`, use
    [`NUIS_TEST_GROW_PROVIDER_STREAM=1`](nuis-artifact-file-publication-v1.md#growing-provider-stream-rollback).
    Select only one receipt scenario per run.

For a device-independent check, run
`cargo test --locked -j1 -p nuisc --lib imported_shader_slot_content_changes_the_project_cache_key`.
It holds the resolved project and imported module path fixed and changes a
single digit (2 to 9 and back). The key must change and then return to A.
This checks content sensitivity, not native execution or reuse of a populated
output directory.

**Earlier fresh-directory run, M2, 2026-12-13.** Using the
[same compiler images](#shared-slot-declarations),
both lanes passed `miss -> hit -> miss -> hit`. Each key below identifies both
the miss and the subsequent hit for that layout. Cache keys are local to
the compiler and project inputs; they are not portable golden values.

| Layout | Stage0 key | Candidate key | Metal asset in both lanes |
| --- | --- | --- | --- |
| Uniform 2, storage 3 | `dce612db90627d89` | `aec893a77fb9d888` | `0x17e2aa9bcee3e0f0` |
| Uniform 11, storage 7 | `1a7ef95cfd9f5f9b` | `322e9f54387a1eb2` | `0x9ce1fa445fb90c78` |

Both restored 11/7 bundles rejected each stale slot before a worker send
(exit 83, no frame). Both then reopened, uploaded the same 3072 bytes
(`0x6243173e17d201a9`) for color and gray, installed the expected pixels
after one Metal draw per frame, saved the gray P6 and ended at `Finish(2)`.
Last completion ticks were 154788842741393 for stage0 and 154790004911574
for the candidate. No cache eviction or in-place output replacement is
implied by these fresh-directory restores.

## In-place slot switching

The same `--showcase-reload-slots-live` command now exercises
`2/3 -> 11/7 -> 2/3 -> 11/7` in one destination per compiler. A handwritten
Metal file with a similar name and a nested note exist before the first
build. The note changes after both cache entries are written. Neither file
may enter either cache or either clean restore. Both must survive in place,
including the edit. Each manifest must name only the selected project Metal
asset, and the previous generated asset must disappear from disk.

`nuisc compile` copies only declared outputs and the required native host
inputs across the cache boundary. It retires a superseded project render
asset only after a successful build, using the previous manifest's kind,
content-derived name, length and hash. It does not sweep a filename pattern.
Still-referenced assets, modified files and symlinks are not retired.
This is not a transaction over the entire directory or a guarantee that
user files at the exact paths needed for new build outputs are protected.

For the file-level tests without a window, run:

```sh
cargo test --locked -j1 -p nuisc --lib -- cache:: native_compile_embeds_real_relocatable_host_objects --test-threads=1
python3 -B -m unittest discover -s scripts/tests -p test_native_window_slots.py
```

**M2, 2026-12-13.** Each lane passed the two misses, two clean control
hits and two in-place hits. The rollback and reapplication matched their
respective control executables byte for byte. The Metal hashes matched
the earlier fresh-directory run above.

| Compiler | Default key, including rollback | Relocated key, including reapplication |
| --- | --- | --- |
| Stage0 | `ac746ed474850f7e` | `e7912da50b5ceb60` |
| Component-seeded candidate | `ade129af1ebbfce6` | `05b6a2aaa44342e4` |

After the private caches were removed, each restored 11/7 bundle rejected
the stale uniform and storage slots separately (exit 83, zero worker sends
and no frame). Each then uploaded the expected 3072 bytes
(`0x6243173e17d201a9`) twice, drew color and gray once each on Metal,
installed both expected RGBA frames, saved the expected gray P6 and closed
at `Finish(2)`. Final completion ticks: 154818764344010 (stage0) and
154819754644613 (candidate).

## Detached cache restoration

Previously the verifier read paths recorded by the first build. Moving that
directory caused a miss even at an unchanged key. Leaving it intact could
hide a damaged cache copy. The cache now checks its own files **before**
copying outputs. It uses the old paths only to identify direct children of
the recorded output directory. The manifest, including its embedded copy,
is regenerated for the destination and verified there before reporting a hit.

The cache-only `nuis.compile-cache.v1.fnv1a64` covers the key, ordered local
filenames, lengths, Unix execution bits and file contents, including host
objects, shim, manifest, envelope and compiled artifact. Missing or mismatched
records cause a rebuild. This local checksum detects accidental damage; it
does not authenticate a publisher or replace the AOT verifier. It is not
copied into the application. Extra user files are outside its inventory.

With the [two compiler images](nuis-bootstrap-token-hex.md#reproduce-or-roll-back), the CLI control
requires no GPU:

```sh
python3 -B scripts/check-compile-cache-relocation.py "$STAGE0" "$CANDIDATE"
```

For each compiler the control builds `argv_runtime_demo`, moves its output
aside, and restores into an empty directory. It puts the good original back,
flips one bit in the cached LLVM file and requires a miss at the same key.
It moves the repair directory aside before demanding another hit. The
executable, LLVM, YIR and both host objects match their producing build.
Stage0 verifies every new manifest and each CLI invocation must return zero.

**M2, 2026-12-13.** Both lanes passed `miss -> hit -> miss -> hit` at one
key per compiler (stage0 `50dca6857e09be98`, candidate `707a2a549c7debd4`).
These are observations, not portable expected keys.

The [strict slots gate](#relocated-fragment-slots) also moves the original
11/7 output aside, requires a hit into an empty directory, then flips one
bit in the cached Metal source. It requires the restored source bytes to
match the clean control after rebuilding. Moving the repair directory aside
must not prevent the final hit, whose executable must match the repair.

**Strict 11/7 run, M2, 2026-12-13.** Stage0 (`e30e9e50d00f09b2`) and the
candidate (`2e3880589f3d139a`) each recorded `hit -> miss -> hit` for
detached restore, damage and recovery. Both recovered Metal sources hashed
to `0x9ce1fa445fb90c78`. With the private source and cache removed, both
rejected each stale slot before dispatch (exit 83, zero sends, no frame).
The valid sessions uploaded identical 3072-byte samples
(`0x6243173e17d201a9`), installed color and gray once each, saved the
expected gray P6 and ended at `Finish(2)` after two Metal draws. Last ticks:
154840509978928 (stage0) and 154841508730647 (candidate). These launches
used restored output trees, not just the standalone compiled artifact.

## Standalone slot delivery

The last phase of `--showcase-reload-slots-live` tests what the application
producer must ship. Each delivery directory starts with one regular file,
`nuis.compiled.artifact`. Both temporary application projects, their imported
sources, builds and caches are gone before either application is restored.
The previous 2/3 artifacts for the rollback check stay in separate directories.

The receiving toolchain runs `nuis materialize-artifact` with an empty
`PATH`. Its inputs are the embedded checkpoints, not files at the original
build paths. This does **not** mean the artifact is stripped of source or
that the consumer can dispense with the Nuis toolchain and its registered
backends. The executable is restored, not recompiled. The same domain writer
as a normal build regenerates the project shader from verified YIR and
checks the render table, project Metal and contribution table against the
embedded manifest by kind, filename, length and FNV-1a. The output paths
for the clock protocol and heterogeneous plan must point into the new tree.

The corresponding compiler verifies each restored manifest. The JSON file
list must match the entire new directory, without a cache stamp or provider
results. Each window then repeats both stale-slot refusals and the two real
draws. The gate compares SHA-256 receipts over the executable, YIR, LLVM,
handoff, shader assets and plans, both dispatch descriptions, both storage
uploads, both installed RGBA frames and the saved P6. Request IDs and
completion ticks are checked per session, not compared across launches.
The independent pixel oracle still checks both runs against the input.

**M2, 2026-12-13.** Both compilers' repaired hits restored **44 files**
apiece. The 197x93 input, 32x24 storage grid and 160x120 output gave
these identical FNV-1a values in all four successful sessions:

| Checked bytes | Hash |
| --- | --- |
| Project Metal, uniform 11 and storage 7 | `0x9ce1fa445fb90c78` |
| Both 3072-byte uploads | `0x6243173e17d201a9` |
| Installed RGBA, color | `0x51d1cfabdc988757` |
| Installed RGBA, grayscale | `0x8216fe21a8837896` |
| Saved grayscale P6 | `0x4de7eb99101f22ca` |

Each session completed two Metal draws, installed each frame once and
closed with `Finish(2)`. Each stale uniform or storage probe exited 83
without a worker send or a frame. The combined SHA-256 matched before
and after within each lane (prefixes: stage0 `42e8019c04f1bff5`, candidate
`93fa0a47eef2edfa`). These receipts include the lane's own executable;
the cross-compiler comparison checks the target, asset, wires and pixels.

## Post-restore shader drift

The `--materialize` phase of the slot check now tests the strict launcher
as well as the restored manifest. Only files freshly created inside the
test delivery are modified. Each case changes exactly one byte:

| File | Change | Expected artifact kind |
| --- | --- | --- |
| Project Metal | `buffer(11)` to `buffer(10)` | `domain_code_asset_shader_render_0` |
| Render table | Last hex digit of `content_hash` | `domain_codegen_table_shader_render` |

Run `nuis run-artifact` with registration `reload`, a valid P6 and request
tracing. Require exit 1, no stdout, no connection attempt, no provider
results and a single error naming the file, kind and both independently
calculated hashes. The bad bytes must still be present. This is a local
manifest failure, not the stale binding rejection (83) after connection.

After **each** failure, materialize from the unchanged delivery file over
the same output directory. Verify its manifest with the producing compiler,
compare the repaired bytes with the original and recheck the delivery
file's SHA-256. The final window pair follows both repairs and the in-place upgrade.

**M2, 2026-12-13, focused run.** Independent stage0 and candidate builds
passed the initial window pair. After both project trees were removed,
all four changed-file launches exited 1 before connection. Every repair
restored the 44-file inventory. The final pair matched the original
uploads, installed frames and saved P6 at `Finish(2)` (receipt prefixes
`3b238617b429e94c` and `e00cc3bbe88a907c` respectively). This run used
fresh builds directly, not the longer cache-switch sequence.

## Resized preview grid

Use the same Apple Silicon desktop and compiler setup as for the
[slot check](#relocated-fragment-slots). Run the full comparison or, for
fresh pairs built with `--prepare-grid` and `--prepare-transposed`, just the
window phase (omit the last pair for the original 40x20 check):

```sh
bash scripts/check-token-hex-bootstrap.sh "$STAGE0" "$CANDIDATE" --showcase-reload-grid-live
bash scripts/check-native-window-presentation.sh --reload-grid-pair \
  "$WIDE_STAGE0" "$WIDE_CANDIDATE" "$TALL_STAGE0" "$TALL_CANDIDATE"
```

Both private variants keep uniform 11, storage 7, the 197x93 P6 and the
160x120 presentation. Between variants only the two public grid constants in
[the shader module](../../stdlib/pixelmagic/lib/image_surface.ns) change.
The runner compares the CPU source files byte for byte. Each compiler
must resolve the dimensions in CPU code and expand `nuis_const` in inline
WGSL before YIR; the window check inspects the emitted Metal index as well.
The [Nuis sampler](../../stdlib/pixelmagic/lib/pixels.ns) and the
[independent pixel check](../../scripts/native_preview_pixels.py) sample
column `floor(x * 197 / grid_w)` and row `floor(y * 93 / grid_h)`. Each texel
covers 4x6 display pixels at 40x20 and 8x3 at 20x40. The checker also verifies the reflected
count, emitted Metal array and guarded read bound, and the bytes released
at each reply. The default showcase still samples 32x24.

**M2, 2026-12-13.** Both cold builds produced identical handoffs and LLVM;
stage0 verified both manifests. The Metal asset was `0x133618d751182ccb`.
In the first session the probe replaced only the storage upload with a
separately sampled 32x24 image and its valid descriptor (3072 bytes,
`0x6243173e17d201a9`). Both lanes rejected it at dispatch 0 with exit 83,
zero worker sends, no upload carrier, no retry and no installed or saved frame.
Neither published a result stream.

Reopening the same bundles without the substitution delivered color and gray.
Each frame used the same 3200 upload bytes (`0xb7246411287dc26d`), one
worker send, one advancing Metal completion and one installation. The saved
P6 matched the gray preview. Both windows ended at `Finish(2)`.

| Compiler | SHA-256 | Last Metal completion tick |
| --- | --- | ---: |
| Stage0 | `011f9f515b73c602a7fe106d4ed62edc5a270581aae31bde63bab42de02b0b33` | `154712500555738` |
| Component-seeded candidate | `1f136718d1f192c6eee321e7f5ddf52159cab96bbe286f40440c7b5dca3bf9bd` | `154713218382140` |

## Equal-length grid comparison

**M2, 2026-12-13, shared constants.** Both compiler lanes rebuilt both
layouts from source. Handoffs and LLVM matched within each pair, and stage0
verified all four manifests. Each bundle rejected the valid old 3072-byte
upload before a worker send (exit 83, no frame). Reopening delivered one
color and one gray frame, one draw per frame, then `Finish(2)`.

| Grid | Metal asset | Uploaded bytes (FNV-1a 64) | Last tick, stage0 | Last tick, candidate |
| --- | --- | --- | ---: | ---: |
| 40x20 | `0x133618d751182ccb` | `0xb7246411287dc26d` | 154744147249192 | 154744850443274 |
| 20x40 | `0xc35dafead47ed711` | `0x0e86e01402571f05` | 154745576869212 | 154746289127703 |

Stage0 SHA-256: `c47d67024fe0a4be3a6a71ba5d3d39f980bd326117b7a01c53907117b9520137`.
Candidate SHA-256: `b4555adfc3c682f0c9343f2c971100a793fe9623783313b2cbd48f3a6f7392c6`.

At each draw the slots, uniforms and 3200-byte storage length matched across
grids. The upload, Metal output and installed pixels matched the independent
oracle for their own grid and differed across grids. This proves the static
sampling and indexing agreement, not runtime resizing or provider detection
of a transposed upload. The provider sees a flat array; the strict bridge's
1024-element limit still applies.

## Held draw binding identity

Use `--showcase-reload-close-live` to isolate the close race. Each strict
bundle first renders the original and replacement through the ordinary
launcher as separate controls. In the race, the test launcher pauses after
decoding dispatch 1, before forwarding it to the real Metal provider. While
that request is outstanding the window saves the first frame, queues another
Space and requests close twice. Only then is dispatch 1 released unchanged.
The gate compares the saved PPM with the original RGB and the drained frame
with the replacement control. It also checks the original image object's
identity and bytes after drain, exactly two dispatches, one Finish and one
close acknowledgement. This orders host close intent against the provider
request; it does not establish GPU preemption or physical compositor timing.

This gate also applies a session-owned 30x71 crop at (17,34) from a
63x141 original, with no replacement file. After Command-Return, moving
left must not change the captured source. The barrier waits for the
apply redraw, not for the preceding edit or staging acknowledgements.
The pending save and the sole installed image must match the full view;
only the drain may contain the selected pixels. Both slot-3 uploads,
device readbacks and advancing Metal completion ticks are checked against
the original coordinates. A second Space queued while waiting is discarded;
two close gestures must yield just one close ack and `Finish(2)`.

The same gate reopens each unchanged bundle for **both** file replacement
and in-memory apply, with the successful provider results moved out of
its output directory. Each compiler and input path has its own successful
control. After close intent the held draw runs on Metal. Before touching
the reply, the test adapter checks both full device readbacks against that
control and requires the second physical clock to advance. Three fresh
sessions per path distinguish transport failure from completion failure:

| Replacement reply delivered after close intent | Required exit |
| --- | --- |
| Genuine header and fence, socket closed one payload byte early | 87 (interrupted transport) |
| Complete pixels, damaged completion tag | 88 (invalid completion) |
| Complete pixels, first frame's fence replayed | 88 (invalid completion) |

In all three cases the window must retain the first image and saved PPM
with no retry, drain, Finish, successful close receipt or partial replay.
For a staged input, compare the two decoded slot-3 buffers with independent
source samples, including the snapshot at (17,34) rather than the new
selection at (16,34). Require the exact request list through dispatch 1
and the window transcript through ack 8 followed by a missing-ack failure,
not ack 9 or 10. Compare both compilers' uploads, installed bytes, pending
save and acknowledgement transcript. Correct pixels alone are not proof
that the consumer received a valid completion.

After the stale **in-memory** reply, the gate immediately opens a new
window on the same bundle with a 197x119 P6. Both previous rectangles
still fit at their original coordinates. The first source export must
report `no-selection` without creating a file; Save must capture the
new full view. Neither command may draw. Check the decoded 32x24 upload,
Metal readback, installed bitmap and saved P6 against the new source.
Session numbering must restart at dispatch 0, but the physical completion
clock must exceed the actual tick captured **before** replacing the
previous draw's fence with its predecessor. Require a single installation,
one close ack and `Finish(1)`. This is recovery in a new process, not
resumption of the failed callback.

`--showcase-reload-reject-live` repeats that ordering with a temporary Nuis
source variant. The first draw still requests one instance. After that frame
commits, the replacement requests 258 (the provider admits at most 256).
The barrier delays the request without editing it or manufacturing an error.
Each file must still render when opened by itself. In the held session the
required outcome is a provider budget diagnostic and exit 83, not a lost
connection or successful close. The original bitmap and the pending save
must survive unchanged; there must be no retry, drained pixels, Finish,
close acknowledgement or published partial replay.

The same rejection gate covers the **in-memory** crop without changing
the adapter budget or inventing a failure reply. The test launcher captures
the original dispatch 1 and slot-3 payload before signaling the close
barrier, then forwards the unchanged request after close intent. Compare both 3072-byte
uploads to independent samples of the 63x141 source: first the full image,
then the 30x71 snapshot at (17,34), not the live selection at (16,34).
The expected sequence ends at `connect → dispatch:0 → dispatch:1`.
The two close gestures must yield a missing event ack with the child's
`Rejected(Execution)` status (83), not a drain or successful close.
No GPU completion is claimed for a request rejected before execution.

The [apply gate](../../scripts/check-native-window-apply-close.py) compares
both requests with the provider's Hello target and checks the full canonical
arguments, including the slot-2 color uniform. The
[reply tap](../../tools/nuis/tests/support/completion_tap.rs) records each
provider reply before injection in a private, per-launch trace. A late
frame must match its own sequence, arguments and payload hash. On normal
close the same request ID and physical fence must appear in the persisted
result. On execution refusal the trace ends with a dispatch-1 rejection:
there is no frame echo, second physical fence or Closed receipt.

Fault injection records are written separately from the shared diagnostic
stream, only after the modified reply is sent or the short write is shut
down. A best-effort exchange error while writing dispatch 1 or waiting for
request 2 is not an execution refusal. The original frame's physical fence
is evidence of work even when the client cannot validate the delivered
reply. Neither this fence nor closing the window proves descriptor release.

**Binding rerun, 2026-12-12.** M2, base `6263f57f` plus working-tree changes.
Both gates used independent cold outputs. Stage0 verified both manifests per
gate; the handoffs and LLVM matched within each pair. Frozen binary SHA-256:

| Compiler | SHA-256 |
| --- | --- |
| Stage0 | `b7d40486028b3346dbe458c807c33221fee5d1f6709b3f438c64794b9a3f1ef0` |
| Component-seeded candidate | `490cd3fd26756df0a133b216fbd5bf5b77583d3d936f297c54c06c604b8a9506` |

| In-memory input | Slot 3 FNV-1a | Metal RGBA FNV-1a | Window effect |
| --- | --- | --- | --- |
| 63x141 original | `0x16442e365f3dcc03` | `0xcad421c9dad50d41` | Installed once and saved while pending |
| 30x71 at (17,34), one instance | `0x91a2c6423de20e49` | `0x41343781bd95dabf` | Drained only, then `Finish(2)` |
| Same selection, 258 instances | `0x91a2c6423de20e49` | No frame | Dispatch 1 rejected (Execution), exit 83 |

The slot-2 uniform stayed at `0xfcef8eef66b1afa9`. The over-budget source
variant has its own YIR target. The comparison uses each session's Hello,
not an assumed node number shared between variants. Neither path retried
the draw or replaced the original image.

Both lanes also passed the post-device faults for replacement and in-memory
apply: interrupted delivery exited 87, malformed and stale receipts exited
88. The second physical frame was observed before injection, but none of
these windows installed or drained it. After stale apply, a new session on
the same artifact opened the 197x119 input with no selection and finished
once at `Finish(1)`. Actual dispatch-1 to fresh dispatch-0 clocks were
`153809434818176 → 153810208412841` (stage0) and
`153818755236572 → 153819557913877` (candidate). Compare only within a lane.

### Unix upload carriers

The Unix worker image cache uses `std.provider-worker.unix.aot-v31`. The
worker builds the receipt using the original descriptor count, closes its
input and control descriptors, then sends the receipt with the still-live
outputs. An input close error suppresses the success reply. The host borrows
the prepared upload for the send rather than duplicating it. This does not
change the wire format or require a callback to release its input at close.

The test-only [carrier observer](../../tools/nsdb/src/provider_carrier_watch.rs)
opens an independent handle before unlinking the backing file. A nonblocking
lock must conflict while the original open file description is held, including
while an SCM_RIGHTS message is queued. At the provider frame boundary, before
fault injection or forwarding, the independent handle must acquire the lock.
The probe reads the actual carrier payload and compares its length and FNV-1a
with the sampled upload. The observation is scoped to this synchronous probe
thread; it does not count individual close calls, independent opens, GPU buffers
or memory mappings.

Run the [transport tests](../../tools/nsdb/src/provider_worker_upload_tests.rs)
with `cargo test --locked -j1 -p nsdb --lib provider_worker_transport_unix::tests::upload`.
The paired close and refusal commands below enable the additional checks
for in-memory apply. They require one released carrier per returned frame
and none for an over-budget second dispatch. The worker failure case in the
transport tests is an invalid invocation after handoff, **not** a failure
inside a running Metal adapter.

**Carrier witness, 2026-12-12.** M2, base `6263f57f` with working-tree changes.
The focused [apply check](../../scripts/check-native-window-apply-close.py)
used four cold `reload` builds (normal and over-budget for each compiler).
Stage0 verified all four manifests, 41 artifacts and seven metadata entries
each. Both pairs matched on the handoff manifest, five stage files and LLVM.

| Compiler | SHA-256 | Pre-replay clock → new session clock |
| --- | --- | --- |
| Stage0 | `c4c0ba2b336d740ffc0800e57bfea618ff66e0582f9fa20bf244eb119800642f` | `153848180034732 → 153849041598118` |
| Component-seeded candidate | `19d8f4f7e6cc30198eca98612d8322b7fe77b937dd7e9e76b585a75082b069ea` | `153849017350682 → 153849805275955` |

Across the ten held sessions, 18 carrier releases matched the 3072-byte
original or selection samples above. Both dispatch-1 refusals had no second
carrier. The complete, refusal, short, damaged and stale cases exited
0, 83, 87, 88 and 88 respectively. Two additional fresh windows after
stale replies each installed once and ended at `Finish(1)`; those launches
checked recovery, not carrier locks. All 41 corresponding request captures,
uploads, acknowledgements, saves and bitmaps matched between compiler lanes.

### Adapter failure after upload

The `--showcase-reload-close-live` gate includes a held in-memory apply
with a valid one-instance request. After the window requests close, the
[test-only probe](../../tools/nuis/examples/window_wire_probe.rs) substitutes
a missing vertex entry for **one adapter invocation**. Neither the YIR
target, admitted arguments, MSL asset nor the descriptor is changed.
The [real runner](../../tools/nsdb/provider-runners/metal_rgba8_render.m)
reads and hashes storage and builds the Metal library before stage lookup.
Its missing-entry diagnostic comes from that worker's private stderr pipe,
not from the window log. The failure occurs **before** command submission.

The worker's `process-adapter -5` receipt is not its exit status. The
[Unix transport](../../tools/nsdb/src/provider_worker_transport_unix.rs)
stops issuing requests and waits up to two seconds for actual exit. Forced
cleanup is not a natural exit. The [logical lease](../../tools/nsdb/src/provider_session_registry.rs)
retires the failed request without advancing its completed sequence and
permits cleanup only. This fixes a spurious second error about closing an
active request. Neither cleanup nor exit creates a frame or a close receipt.

**Focused M2 run, 2026-12-12.** Base `6263f57f` plus working-tree changes,
same compiler hashes as the carrier witness above. Stage0 verified both
independent cold builds (41 artifacts and seven metadata entries each).
The handoff manifest, five stage files and LLVM matched. In each lane:

- Frame 0 was installed and saved once. Dispatch 1 used the selected
  3072 bytes (`0x91a2c6423de20e49`), not the full image.
- The probe saw the missing-entry failure, worker error `-5`, natural
  worker exit `5` and release of the selected carrier before
  `Rejected(Dispatch, 1, Execution)`. The window exited `83` without a retry,
  second fence, drain, second installation, close acknowledgement, Finish
  or persisted result stream.
- The same bundle then loaded a fresh 197x119 image with no selection.
  One upload (`0x5e2a9d03d73b65dd`), installation and save preceded
  `Finish(1)`. From frame 0 to the new frame the clocks advanced
  `153872323161748 → 153873235364351` (stage0) and
  `153874267034323 → 153875115493763` (candidate). Seven failure-window
  captures and five reopen captures matched byte for byte across lanes.

### Completed Draw Without Publication

The same close barrier also covers a failure **after** Metal completion.
To run the failed write, [worker rejection](#changed-pixels-after-sealing),
[host rejection](#changed-pixels-after-transfer) and [lost close reply](#lost-worker-close-reply)
checks on Apple Silicon with two independently built
`native-session-aot-bundle:reload` directories and no old result streams:

```sh
bash scripts/check-native-window-presentation.sh --reload-output-pair "$STAGE0_OUT" "$CANDIDATE_OUT"
```

Use the original build directories, not copies. The strict native launcher
checks that the requested directory resolves to the verified manifest's
output directory before starting a session. A raw copy could otherwise
run the original binary and write its results back into the original tree.
For relocation, materialize the standalone artifact in the new directory.

Only the test probe arms dispatch 1. A separately cached build of the
[Metal runner](../../tools/nsdb/provider-runners/metal_rgba8_render.m)
waits for the command buffer, reads the texture and writes all RGBA bytes.
It checks those bytes against the actual carrier and confirms the hash slot
is still zero. It closes its descriptor and the final hash write fails with
`EBADF`. The runner reports ready only after a successful write.
The worker checks the count of successful output closes before reporting
the adapter error. The [reply observer](../../tools/nuis/tests/support/completion_tap.rs)
reads the physical clock from the reaped worker's private diagnostics.
It is not a client completion or a committed frame.

**Focused M2 run, 2026-12-13.** Base `e62d911b` plus working-tree changes.
Both builds missed the compile cache. Stage0 verified 41 artifacts and
seven metadata entries per build. The handoff manifest, five stage files
and LLVM matched byte for byte. Compare clocks only within a row.

| Compiler | SHA-256 | Frame 0 → unpublished draw → reopened frame |
| --- | --- | --- |
| Stage0 | `60901dfe7cc61d5bfd0be9e567e31170cb10fcdf19955f323cc0689f40b88c0c` | `154598004154712 → 154598026196716 → 154598503424493` |
| Component-seeded candidate | `9efc6d463766c999adbbabc4dcbd47af28af2fd5426420bb6c42647d1f137835` | `154598093616794 → 154598114578351 → 154598625911821` |

Both lanes released the 3072-byte selection upload (`0x91a2c6423de20e49`)
and discarded one unpublished 76800-byte result (`0x41343781bd95dabf`).
The worker reported `process-adapter -5` and exited naturally with code 5.
Dispatch 1 was rejected with `Execution`; the window exited 83. Frame 0
remained installed once. No retry, drain, close acknowledgement, Finish
or provider result stream occurred. The same bundle then opened a fresh
197x119 document with no selection, installed and saved once, and completed
`Finish(1)`. Seven failure and five recovery captures matched across lanes.

The [Unix multi-output test](../../tools/nsdb/src/provider_worker_lease_tests.rs)
also seals the primary result and fails the audit write on a reused worker.
With `carrier-probes` enabled, it requires both output handles to be
discarded together. This is not evidence of GPU memory reclamation.

### Changed Pixels After Sealing

On dispatch 1 the test runner now has a second, mutually exclusive fault.
It writes the pixels and their hash, flushes `status=ready`, confirms the
stored seal, then flips the low bit of the last pixel's red channel and
exits successfully. It never changes the input or either hash. The
[worker](../../tools/nuisc/src/aot_c_shim_provider_worker_process_adapter.rs)
recomputes the hash before transferring any output rights. A mismatch is
`process-adapter -7`, not the adapter write error `-5`. Both paths check
the output close count; a discrepancy would instead report `-8`.

Only bounded receipt fields and the mismatch details go to the worker's
private diagnostic. The [checker](../../scripts/check-native-window-apply-close.py)
derives the expected original and modified RGBA hashes from the source
selection, not from the adapter. The physical clock must advance even
though the client receives no frame or completion for this dispatch.

**Focused M2 run, 2026-12-13.** Base `e62d911b` plus working-tree changes.
Stage0 verified both cold builds (41 artifacts and seven metadata entries
each). The handoff manifest, five stage files and LLVM matched.

| Compiler | SHA-256 | Frame 0 → rejected draw → reopened frame |
| --- | --- | --- |
| Stage0 | `287c9ca35f20f09d284c1a99e2d40077bd3054ae96ecf99dd8897fc394a216e2` | `154612060106150 → 154612081025669 → 154612427098102` |
| Component-seeded candidate | `76e2d91a815da5d3590dc99516c48890ee08b1e77654da5d1a01ade599de1f7b` | `154612843379482 → 154612864745283 → 154613206626252` |

Both lanes read `0x41343781bd95dabf` from the receipt and the header, but
computed `0xf1f3617bd7f5342e` over the 76800 bytes. The worker discarded
one output and exited 5. The selected 3072-byte upload was released before
the dispatch rejection. Both windows retained frame 0, exited 83 and did
not retry, drain, acknowledge close, send Finish or publish a result stream.
Each original bundle reopened with no selection, installed and saved the
new document once, and ended at `Finish(1)`. The seven failure and five
reopen captures matched across lanes.

The Unix two-output regression changes only the sealed audit payload and
requires both handles to be discarded, including the valid primary.

### Changed Pixels After Transfer

The worker now succeeds in this case. It transfers a valid `NUISPFD1`
packet and a ready Metal receipt. Only the opt-in [receiving probe](../../tools/nsdb/src/provider_carrier_host_probe.rs)
checks the original packet, payload and seal, then flips the low bit of the
last payload byte without updating the seal. The ordinary host packet check
must reject it before mapping the result. The [pixel checker](../../scripts/check-native-window-apply-close.py)
reconstructs the header, page padding and both payloads from the selected
source pixels. A worker error, a stale fence or an incorrect byte change
cannot substitute for this observation.

The [lease manager](../../tools/nsdb/src/provider_worker_lease.rs) drops
the outputs as a set. The worker has advanced its wire sequence, so the
host sends one internal `__close__` at the next sequence and reaps it.
This does **not** acknowledge a window close or commit the failed draw.
The probe checks that the received descriptors no longer refer to the
original files. A separate Unix test changes only the second output after
the first has been admitted locally. Neither escapes, the worker cannot be
reused and the previous successful pair remains readable.

**M2 run, 2026-12-13.** Two fresh cold builds with the compiler hashes
above matched on the handoff manifest, five stage files and LLVM IR.
Stage0 verified 41 artifacts and seven metadata entries in each bundle.
Both lanes observed the same change in the 76800-byte payload
(`0x41343781bd95dabf` to `0x41343681bd95d90c`) and the full packet
(`0x5d2824d6459a8a1e` to `0x77fb08e79ede7bd1` on this page size).

| Compiler | Frame 0 | Unpublished draw | Reopened frame |
| --- | --- | --- | --- |
| Stage0 | `154628787488682` | `154628792321138` | `154629189276977` |
| Component-seeded candidate | `154629641846785` | `154629646104448` | `154629979885837` |

Each window kept the first image installed once. Dispatch 1 returned
`Rejected(Execution)` (exit 83) without retry, drain, window close ack,
Finish or result stream. The unchanged bundle then opened a 197x119
document without a selection, installed and saved once, and completed
`Finish(1)`. Seven failure captures and five reopen captures matched
between lanes. This tests a cooperating worker at retirement, not loss of
the internal close reply or device memory reclamation.

### Lost Worker Close Reply

In the `lost-close` case the host has already rejected draw 1 for a packet
hash mismatch. The [test tap](../../tools/nsdb/src/provider_carrier_host_probe.rs)
observes one internal `__close__` send at sequence 2. It verifies the real
reply's lease, sequence, child PID, status and empty payload, then consumes
it before the normal receiver can read it. No second request is sent.
The host observes the child exiting successfully but never credits a close
receipt. The local diagnostic appends the retirement failure to the hash
mismatch; the client still sees `Rejected(Dispatch, 1, Execution)`.

[Unix retirement](../../tools/nsdb/src/provider_worker_retirement.rs)
uses a single two-second deadline for the terminal exchange and process
exit, separate from the ordinary draw timeout. If the child stalls, the
host requests termination and polls for at most another 250 ms. A child
still unconfirmed then is handed to a background waiter, not marked reaped.
[Transport tests](../../tools/nsdb/src/provider_worker_transport_unix_tests.rs)
use a sleeping child with a shorter test deadline, both with and without
a valid socket receipt. They verify forced exit, one close and no reuse.
These tests do not simulate a process stuck beyond the kill grace period.

**M2 focused rerun, 2026-12-13.** Fresh reload bundles from the compiler
pair above, with the same selected pixels and packet hashes. Time to observe
exit is measured from the worker close send, not from GPU submission.

| Compiler | Frame 0 | Unpublished draw | Close to reap | Reopened frame |
| --- | --- | --- | --- | --- |
| Stage0 | `154649442395043` | `154649447054194` | 2 ms | `154649812479024` |
| Component-seeded candidate | `154650302108491` | `154650306784229` | 2 ms | `154650722458428` |

Both windows retained frame 0 once and exited 83 without a retry, drain,
window close acknowledgement, Finish or result stream. Each unchanged
bundle reopened in a **fresh session** with a 197x119 document, no old
selection, one installation, one save and `Finish(1)`. The seven failure
captures and five reopen captures matched byte for byte across lanes.

### Earlier close witnesses

**Staged refusal witness, 2026-12-12.** Apple M2, macOS arm64, base
`6263f57` (beta-0.19.9) plus the working-tree probe and test changes.
Independent frozen debug binaries, identified by SHA-256:

| Compiler | SHA-256 |
| --- | --- |
| Default stage0 | `0945ca2591988cbc4e90797fe2c5fb82cf0b2365a7102b82ad30c20f1040b280` |
| Candidate seeded by that stage0 | `960e865d1b502c4c9d502c7b7bcaed27f4ebefb5422c3d322c591ab6f0672db2` |

```sh
bash scripts/check-token-hex-bootstrap.sh "$STAGE0" "$CANDIDATE" --showcase-reload-reject-live
cargo test --locked -j1 -p yir-runtime-host --lib event_stream::commit_tests
cargo test --locked -j1 -p yir-core --lib session_input_bytes
```

Both strict builds produced identical handoffs and LLVM, with native
frontend traces only on the candidate. Stage0 verified both manifests.
In both staged runs, ack 1 installed the full view, acks 2–8 carried no
frame, and the queued Space was dropped. After two close gestures the
probe released dispatch 1 with `instance_count=258`. The provider reported
`Metal unbound draw count exceeds admitted vertex/instance budget`.
Both request traces stopped at dispatch 1; the window reported
`native-window-failed missing-ack child-status=83 assignments=1`, without
ack 9 or a close ack. The second upload matched the selected 30x71 region
(slot 3 FNV-1a `0x91a2c6423de20e49`). All 76,800 installed RGBA bytes and
the saved P6 matched the full-view control; no drain file or provider
results appeared.

**Staged completion witness, 2026-12-12.** Same M2, base revision and
compiler SHA-256s as above, with the combined upload and reply probe.
The unchanged showcase (one instance per draw) was cold-built separately:

```sh
bash scripts/check-token-hex-bootstrap.sh "$STAGE0" "$CANDIDATE" --showcase-reload-close-live
```

Stage0 verified both manifests; the handoffs and LLVM matched. Each lane
first drained the staged crop once, retaining the original view, then
acknowledged close once and finished with `Finish(2)`. The same artifact
was reopened separately for each fault after removing the control results
from the bundle. Observed window and child exit codes matched:

| Staged dispatch 1 after close intent | Stage0 | Candidate |
| --- | ---: | ---: |
| Last payload byte withheld | 87 | 87 |
| Complete payload, damaged completion tag | 88 | 88 |
| Complete payload, dispatch 0 completion replayed | 88 | 88 |

All six fault runs matched the original and staged uploads (second slot-3
FNV-1a `0x91a2c6423de20e49`). Both readbacks and the advancing physical
clock were verified **before** the injected fault. Each trace was exactly
`connect → dispatch:0 → dispatch:1`; ack 1 was the only frame, acks 2–8
carried none, and the window reported `missing-ack` with one installation.
The first image, its 76,800 RGBA bytes and pending P6 were retained. No
retry, drain, close ack, Finish or provider result appeared. This tests
reply delivery after device work, not cancellation of that work.

**Fresh window after replay, 2026-12-12.** The extended
`--showcase-reload-close-live` run used the same M2 and compiler hashes
above. After each staged replay failed with exit 88, the unchanged bundle
opened the 197x119 document without a rebuild or result cleanup. Observed
physical ticks in the same clock domain (not portable timing targets):

| Compiler | Actual dispatch 1 before replay | Reopened dispatch 0 |
| --- | ---: | ---: |
| Stage0 | 153252082309827 | 153253103257071 |
| Seeded candidate | 153264629675514 | 153265467564545 |

Both traces were exactly `connect → dispatch:0 → finish:1`. The 3072-byte
slot-3 upload (FNV-1a `0x5e2a9d03d73b65dd`), 160x120 Metal output,
installed pixels and saved P6 matched independent full-document samples.
Ack 1 installed the only frame. The source query consumed sequence 2,
reported `no-selection` and wrote nothing; Save captured that single
installation. Ack 3 closed without a frame, and both windows exited 0.
The two lanes' transcripts, uploads, installed RGBA and saves were identical.

For the separate `window` registration (no staged document), run:

```sh
bash scripts/check-token-hex-bootstrap.sh "$STAGE0" "$CANDIDATE" --showcase-window-reject-live
```

Both compilers cold-build the same private copy of the showcase. Only the
frame-dependent instance count changes: the first draw is within the Metal
budget and the second exceeds it. Each bundle first presents normally to
establish its pixel baseline, then runs the visible-first close probe. On M2,
both runs retained the original image (one assignment; all 76,800 bytes
matched the baseline). The client attempted one connection and dispatches 0
and 1 only. The second draw was explicitly rejected, not drained: no second
event or close acknowledgement, no partial result stream, and no successful
close. The presenter propagated launcher exit **83**. Missing acknowledgement
alone is not a rejection code: even a zero child exit without the required
acknowledgement is a window failure. The ordering tested here is close intent
before the host consumes the event reply, not GPU cancellation.

To distinguish transport loss from an explicit refusal, use the unmodified
showcase and the same two frozen compilers:

```sh
bash scripts/check-token-hex-bootstrap.sh "$STAGE0" "$CANDIDATE" --showcase-window-disconnect-live
```

Each exact bundle first runs with the ordinary launcher: the first bitmap is
installed, and a valid second draw can be drained on close. The disconnect
run uses a separately built test launcher with the same manifest checks and
supervisor. Its request reader serves dispatch 0 normally, then half-closes
the provider socket after reading dispatch 1, before executing it or writing
any reply. The bundle and presenter are unchanged; ordinary builds have no
fault-injection switch. On M2 both compiler lanes exit **87** (transport
interrupted), keep the original image and publish neither a second event nor
a successful close. The gate checks the wire attempts, all installed bytes
against the successful first result, and absence of a drain or partial output.

For a complete reply with invalid completion evidence, run:

```sh
bash scripts/check-token-hex-bootstrap.sh "$STAGE0" "$CANDIDATE" --showcase-window-completion-live
```

For each unchanged bundle the gate first records both successful Metal results,
then checks disconnect (87), a malformed completion tag (88), and replay of
frame 0's otherwise valid completion on frame 1 (88). For the last two cases
the test launcher checks both original pixel buffers against that bundle's
normal installed and drained bitmaps and requires the physical clock to have
advanced. Only then does it change the completion field and flush the full
second reply. The window must keep the first image with one assignment, send
no retry, and exit without acknowledging the failed event or close. This is
failure after device execution, not cancellation of the GPU draw.

After the stale-completion process exits with 88, the same gate explicitly
opens a new window on the **same bundle and output directory**, using ordinary
`nuis`. This is not a retry by the failed session. The new view starts with
zero assignments. Its initial redraw installs the first image; a Space event
through the AppKit responder asks the Nuis callback for the next one. The gate
reads back both installed bitmaps and compares each with its own new Metal
result and with the corresponding pre-failure pixels. It requires a new
connection, dispatches 0 and 1, one Finish at 2, a single close acknowledgement
and exit 0. Neither frame is drain-only in this launch.
