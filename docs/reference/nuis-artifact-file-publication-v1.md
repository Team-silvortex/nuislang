# Artifact File Publication

Status: local CPU and Metal regressions and publication contract, 2026-12-13.
This is current implementation evidence, not a version or ABI change.

## Reproduced Failure

The original scalar-alias artifact workflow observed one `SIGKILL` without an
exact launch phase. A diagnostic rerun passed, which did not resolve it.

A smaller regression builds two minimal LLVM programs with different exit
codes and alternately restores their cache entries to one executable path.
Before the fix, the second image was killed with signal 9 on the local macOS
aarch64 host. `codesign --verify --strict` nevertheless reported a valid image
on disk. A hard-link test independently showed that restoration mutated the
old file identity.

In-place executable replacement is an actual defect, not an LLVM callback or
alias-analysis failure. Stale host executable/signature mapping state is
consistent with these observations; a specific kernel/AMFI rejection reason
is not established. Read-only system-log approval could not complete because
the approval-review service disconnected. The exact phase/PID of the earlier
isolated failure was not retained and cannot be retrospectively matched.

## Publication Contract

The shared `nuis-artifact` helpers have no ISA, backend, provider, signing,
execution or retry responsibility.

1. Exclusively create a private sibling file on the destination filesystem.
2. Write the full payload, or stream a copy from a regular source file.
3. Apply source permissions for copies and synchronize the staged file.
4. Publish with a same-directory rename, never an existing-identity overwrite.
5. Synchronize the parent directory on Unix and clean owned staging files.

Existing leaf symlinks and directories are rejected, not followed. Failures
before rename retain the old destination. A directory-sync failure after rename
reports failure but does not undo publication. This is not protection against
arbitrary parent-directory mutation or a multi-file bundle transaction.
Staging names do not extend destination names, retaining near-limit file names.
UTF-8 names are tested locally; Unix byte-name coverage is Linux-only because
the local filesystem rejects invalid UTF-8 names.

Cache storage and restoration use streaming atomic file copies, preserving
bytes and source permissions without mutating a previously launched inode.
This file-level mechanism does not change cache keys or add execution retries.
Separately, [compile-cache admission](nuis-bootstrap-token-hex.md#detached-cache-restoration)
checks the selected files in the entry before copying them and verifies the
regenerated manifest against the new destination. A damaged entry triggers
compilation, not a retry of a running application.

For the embedded `window-aot-bundle`, the cache also fingerprints and
restores `bundle.txt`. This file declares the window capabilities checked
by `run-artifact`, even though that profile does not include it in its
artifact hash list. A cache entry missing the file cannot produce a hit.

`nuis materialize-artifact` uses the same publisher for its embedded host binary.
On Unix the new file is private and non-executable, regardless of previous
destination permissions. The complete restored manifest is verified before
native/session executable permissions are enabled. `nuis-self-contained-image`
remains non-executable data here. Other support files do not acquire a whole
bundle atomicity guarantee.

## Standalone Image Replacement

Compilation and `nuis materialize-artifact` share one retirement rule for
content-addressed project Metal files. Before publishing, capture the old
manifest's render records only if the manifest is a regular file for the
destination and the records name direct children with the expected hashed
filenames. Missing or unusable ownership information disables cleanup.
Never scan for files to delete by wildcard.

After successful publication, keep every name still in the new output set.
Remove a superseded file only if it is still a regular file with the old
length and FNV-1a. Preserve edits, symlinks and unlisted lookalikes. The
materialization JSON lists the files written by this invocation, not
everything that happens to be in the directory. None of this makes a
multi-file upgrade transactional.

The [strict reload check](nuis-bootstrap-token-hex.md#standalone-slot-delivery)
keeps one `nuis.compiled.artifact` per revision per compiler. In each lane,
restore 11/7, repair the two drift cases, roll back to 2/3 and install 11/7
again without clearing the destination. Check the draw bindings, render
table, active Metal file and exact published file list at each step. A
handwritten Metal file named by its own hash and a nested note edited after
rollback must survive and stay outside that list. The final Metal window
must match the original 11/7 control, including uploads and installed RGBA.

**M2, 2026-12-13, focused run.** The previous materializer reported 44
files but left both project shaders after a 2/3 to 11/7 replacement.
Using fresh builds of both revisions from stage0 and the candidate,
the two lanes ran the window controls and discarded the project trees,
builds and caches. Each lane then passed both drift repairs and the
11/7 to 2/3 to 11/7 sequence. Each final 44-file report excluded both
user files. Stale bindings failed before worker dispatch. The valid
windows matched their respective controls (SHA-256 receipt prefixes
`5db2762c2d622044`, `acfa695a94ba9add`) with two draws and `Finish(2)`.
This focused run did not repeat the compile-cache switching sequence.

## Rejected Render Upgrade

When replacing an installation with a build manifest, both
`nuis materialize-artifact` and `nuisc unpack-artifact` preflight incoming
applications with bound checkpoints. The verifier uses the already decoded
input, restores it in a temporary directory and verifies the new manifest
before either command can write to the installation. This adds a temporary
round trip on replacement. [Write rollback](#failed-upgrade-rollback) starts
only after this check passes.

The strict slot check changes one hex digit of the older 2/3 image's embedded
render-table hash without changing its YIR, host binary or section lengths.
Both commands must exit 1 with a render inventory mismatch and no success
report. Compare the file set, device, inode, mode, modification time and
SHA-256 after each rejection, then verify and launch the installed 11/7
image without repairing it. A non-GPU native-session regression also checks
that the executable and manifest survive and the same five states run again.

**Focused run, M2, 2026-12-13.** Before preflight, materialization reported
the mismatch but changed or added 42 files and left the host non-executable.
Stage0 and the component-seeded candidate each installed 11/7 from an isolated
artifact and ran a window control. With preflight, both commands rejected
the inconsistent 2/3 image in each lane without changing any of the 44
installed files or four nsdb records. Relaunching without repair reproduced
each lane's window receipt (SHA-256 prefixes `8eda4de8ac33a586` and
`293ab9c801f9ac62` respectively), including the original uploads, one
color frame and one gray frame, two Metal draws and `Finish(2)`.

## Occupied Upgrade Destination

After verifying the incoming image, both installation commands keep the
temporary tree alive for one more check. Walk that tree, not the installed
directory. For each staged file, its destination must be absent or a regular
file. An existing directory needed for a subtree must be a real directory.
Do not follow links at those paths or inspect unrelated user files. This
uses the files regenerated from the verified image, not paths from the
original build or a list of known backends.

The [strict reload check](nuis-bootstrap-token-hex.md#standalone-slot-delivery)
creates a directory with a marker at the project Metal filename observed
in the successful 2/3 restore. Both commands must reject the **unmodified**
2/3 artifact with that exact destination in the diagnostic. Leave the
directory in place while relaunching the installed 11/7 image. A separate
CPU regression occupies the incoming LLVM checkpoint and repeats the
original session without a GPU.

Preflight catches existing path conflicts. It neither reserves names nor
rolls back writes after a concurrent change, disk error or process exit.

**Focused run, M2, 2026-12-13.** On separate stage0 installations before
the fix, each command changed 24 files before reporting the directory
conflict. The materializer also changed the host mode from 0755 to 0600.
After the fix, stage0 and the component-seeded candidate independently
restored both valid images to empty directories. In each 11/7 installation,
both commands rejected the 2/3 image before changing any of the 44 installed
files, four nsdb records or the marker. With the directory still in place,
both applications reproduced their respective window receipts (SHA-256
prefixes `cd652abefb18be88` and `df9134f21f002dbf`). Each session uploaded
the same 3,072 bytes twice, presented color and gray exactly once each and
closed with `Finish(2)`. The host and manifest retained their identities,
permissions and bytes after relaunch. This run did not repeat cache switching.

## Failed Upgrade Rollback

When replacing a bound application, both installers use the verified
temporary tree to identify the exact destinations. Before writing, rename
existing targets into a private `.nuis-rollback` directory on the same
filesystem and record absent targets. A hard link alone would not protect
an original against a truncating writer. Unrelated files stay in place.
The materializer also journals the retirement of verified stale shaders.

On a reported error, reverse the journal: move the originals back, remove
new files and remove newly created directories only when empty. A failed
restore retains the remaining originals and reports the recovery directory.
Both installers refuse a pending journal even if the manifest is missing.
On success, discard the journal after verification. A cleanup failure after
commit reports a warning, not a rolled-back installation.

This is single-writer error recovery, **not** atomic visibility for readers.
Do not launch or update the installation concurrently. Power loss and process
termination have no automatic recovery guarantee. Fresh installs and unbound
images do not acquire this rollback behavior.

With debug tools, set `NUIS_TEST_UPGRADE_ROLLBACK=1` for the
[strict slot gate](nuis-bootstrap-token-hex.md#standalone-slot-delivery).
The first probe selects only the temporary installation's manifest. The injected
error follows real writes of the host, domain assets, compiled artifact and
half the manifest. Require that exact error, no success output, identical
file snapshots, no new Metal asset or journal, and a verified old manifest.
Release binaries do not include the fault hooks.

**Focused run, M2, 2026-12-13.** Stage0 and the component-seeded candidate
independently built 11/7 and 2/3. After removing the build trees and caches,
each installed 11/7 application ran a window control. Both commands failed
halfway through the incoming 2/3 manifest in each lane (four exit codes of
1, no success report). After each failure all 48 files matched by device,
inode, mode, mtime and SHA-256. Neither the new shader nor the journal
remained. With no repair, both windows repeated their respective receipts
(SHA-256 prefixes `c7b1afddb739929f`, `562e4b99884c6e1f`), including two
3,072-byte uploads, color and gray frames, two Metal draws and `Finish(2)`.
Separate installations completed 11/7 to 2/3 and back and a successful
2/3 unpack. This run did not repeat warm-cache switching.

## Rollback After Shader Retirement

The second debug probe targets `nuis materialize-artifact` only.
`nuisc unpack-artifact` does not retire superseded project shaders. The
materializer verifies the incoming application before retiring the previous
asset. Select the exact 11/7 asset from the installed render table, not
a wildcard. The fault requires both a saved regular file in the journal
and an absent original path. A missing input or an earlier refusal cannot
satisfy this check.

After the failure, compare the file set and each file's device, inode, mode,
modification time and SHA-256. Check the handwritten content-addressed
Metal file and edited nested note separately. Require the same 11/7 YIR,
render table and shader, no new 2/3 asset, no journal and a valid manifest
before launching again without repair.

**Focused run, M2, 2026-12-13.** Stage0 and the component-seeded candidate
each built their own tools and both images. The project trees, builds and
caches were removed before restoration. Both materializers exited 1 at
retirement of the 11/7 asset (`0x9ce1fa445fb90c78`), without a success report.
All 50 files in each installation matched: 44 application files, four nsdb
records, the handwritten Metal file and the note. Neither the incoming
2/3 shader (`0x17e2aa9bcee3e0f0`) nor the journal remained.

On direct relaunch, each window matched its own control (SHA-256 receipt
prefixes `4bf804b605afcc9a` and `8943d9ba6dd09977`, respectively) with a
later completion tick. Each session made two 3,072-byte uploads
(`0x6243173e17d201a9`), drew color and gray once each and ended at
`Finish(2)`. After relaunch the executable, manifest, render table, shader
and both user files still matched their original identities and bytes.
This focused check did not repeat the warm-cache sequence.

## Retry After Retirement Rollback

With `NUIS_TEST_UPGRADE_ROLLBACK=1`, the strict slot gate preserves the
occupied-path fixture and sets up two other directories per compiler:
a clean 2/3 control and an 11/7 application with a handwritten Metal file
and an edited note. In the latter, interrupt installation of 2/3 after
retiring the 11/7 shader. Verify rollback, remove the fault settings and
pass the same artifact to the same directory without clearing or repairing it.

Check the directory identity, incoming file identity and hash, published
inventory and both user files. Only the 2/3 project shader may remain in
the manifest. Compare its YIR, bindings, Metal source, host, uploads,
window pixels and saved P6 with the clean installation. Independently
replace uniform 2 with 11 and storage 3 with 7 in the test adapter. Each
stale request must fail before the worker receives a draw.

**Focused run, M2, 2026-12-13.** Stage0 and the component-seeded candidate
each built both layouts and their own installer. Both rollbacks preserved
46 files (44 application files and two user files). Both retries reused
the original 2/3 artifact and directory, replaced `0x9ce1fa445fb90c78` with
`0x17e2aa9bcee3e0f0`, reported 44 files and left no rollback directory.
The user files retained their identities and contents through launch.

The retry receipts matched the respective clean 2/3 controls (SHA-256
prefixes `270ec1c88887601f` and `252979f91a83b9a0`). Each retry used uniform
2 and storage 3, uploaded 3,072 bytes twice (`0x6243173e17d201a9`), drew
color and gray once each and closed at `Finish(2)`. All four individual
stale bindings exited 83 with zero worker sends and no delivery. These
fixtures first launched after the retry; the run did not replay warm-cache
switching or replace an installation containing prior nsdb records.

## Upgrade after a live session

The debug slot gate continues from the two successful 2/3 retries. Keep
each directory in place. The window harness collects the result stream
and frame payloads separately; it leaves the nsdb trace, decoder manifest,
device sample and Metal output in the installation. The next materialization
must **not** claim or rewrite those four paths or either user file. Check
device, inode, mode, modification time and SHA-256, not just the file count.
The only name removed is the 2/3 project shader; the only new one is 11/7.
Unknown files are not exempted by an nsdb filename prefix.

Previously, launch reused the old device sample and failed looking for YIR
`0x0001408f34baf34b` even though the new application verified. Now the strict
native draw path compares the registration with the verified application's
YIR. On a mismatch, it derives a new sample from the installed plan and
verified assets. Nsdb requires a single matching target apart from the YIR
identity, identical sample metadata outside the input evidence, and prior
provider output matching both the original input and its hash. Missing or
inconsistent evidence is not a reason to overwrite the registration.
Only after those checks may launch replace the sample atomically. The old
output is not frame input; the provider publishes its own new result.

**M2, 2026-12-13, focused run.** Stage0 and the component-seeded candidate
each upgraded 44 installed files, preserving four nsdb records and two
user files. Each started directly without a negative probe first. The
YIR changed to `0x901fb42be8b24c7b`, and the sample and output named
`0x9ce1fa445fb90c78` instead of `0x17e2aa9bcee3e0f0`. The trace, decoder
manifest, installed files and user files retained their identities.
The 11/7 windows uploaded 3,072 bytes twice (`0x6243173e17d201a9`), installed
color and gray once each and closed at `Finish(2)`. Each delivery matched
its clean 11/7 control (SHA-256 prefixes `01a2d32bf378a5f8` for stage0 and
`09049e8eaf6624e6` for the candidate). This run used standalone artifacts;
it did not repeat the warm-cache matrix or test concurrent upgrades.

## Missing prior provider output

This case concerns a **stale registration after upgrade**, not a clean
first launch. The old 2/3 sample is present, but the 11/7 application
cannot confirm its origin without the matching provider output.

To select the recovery variant of the debug slot gate on macOS, use:

```sh
NUIS_TEST_UPGRADE_ROLLBACK=1 NUIS_TEST_WITHHOLD_RECEIPT=1 \
  bash scripts/check-token-hex-bootstrap.sh "$STAGE0" "$CANDIDATE" --showcase-reload-slots-live
```

Use only the temporary installations created by the gate. After the
successful 2/3 session and in-place upgrade, move the old Metal receipt
out of each directory. The AppKit host invokes the regular
`nuis run-artifact` command with `--native-session reload` on both attempts.
The recovery variant uses the real CLI instead of the wire probe for
this last pair of launches. It checks the dispatch arguments in the result
stream and the actual displayed pixels, not an intercepted upload copy.

**M2, 2026-12-13, focused stage0 and component-seeded candidate run.**
Both exited 1 with zero assignments and the diagnostic:

```text
registration refresh requires prior provider output: missing `nuis.nsdb.provider-output.metal-apple-silicon-gpu.toml`
```

Neither session connected to a provider, submitted a draw, delivered a
frame, saved an image or recreated the missing file. All 49 remaining file
identities matched. Renaming just the original receipt back restored all
50 identities, including modes, modification times and SHA-256. No
reinstall, rebuild or registration repair ran between attempts.

Both windows then reported one connect, dispatches 0 and 1, and
`Finish(2)`. The Metal completions, 11/7 bindings, color and grayscale
window captures and saved preview matched the pixel oracle. Only the
sample and output records changed after collecting the frame stream.
The 44 installed files and two user files were unchanged. The test did
not substitute a different valid receipt at the window boundary, exercise
concurrent launches, repeat the warm-cache matrix or cover other backends.

## Mismatched prior provider output

A receipt for the **incoming** shader is not evidence of the **previous**
registration. In each compiler lane, keep the successful 11/7 control's
Metal receipt. After the launched 2/3 application is upgraded in place,
check both receipts against their own device samples, including the full
input evidence and its FNV-1a hash. Check the two YIR and shader identities
and require distinct input hashes. Copy the control receipt byte for byte
over the held-out 2/3 receipt, without changing the installed sample.

Select this case instead of the missing-file case:

```sh
NUIS_TEST_UPGRADE_ROLLBACK=1 NUIS_TEST_MISMATCH_RECEIPT=1 \
  bash scripts/check-token-hex-bootstrap.sh "$STAGE0" "$CANDIDATE" --showcase-reload-slots-live
```

**M2, 2026-12-13, focused run.** Both stage0 and the component-seeded
candidate rendered the control and the 2/3 application before substitution.
The AppKit window used the regular `nuis run-artifact --native-session reload`
entry for refusal and recovery. Each refusal exited 1 with zero image
assignments, no provider connection or dispatch, and this diagnostic:

```text
registration refresh rejected prior output: mismatched-input_evidence_hash
```

All 50 files matched the pre-launch snapshot, including the substituted
receipt. The donor was unchanged. Restoring only the original receipt by
rename recovered all original identities. The same command then submitted
two 11/7 draws, presented color and grayscale once each, saved the expected
preview and closed at `Finish(2)`. The result stream carried the new YIR,
expected binding arguments and increasing Metal completion ticks. The
44 installed files, two user files, trace and decoder manifest did not
change. The sample and provider output were refreshed after recovery.

This checks a registration mismatch, not receipt authenticity against a
trust anchor. The focused run did not repeat the warm-cache matrix, test
concurrent writers or cover a provider failure after registration refresh.

## Interruption After Registration Refresh

Refreshing the device sample is not a frame commit. A launched 2/3
installation upgraded **in place** to 11/7 can have a new sample and an
older Metal output at the same time. That output describes the last
successful session. It must not be presented as a frame of the new one.

```sh
NUIS_TEST_UPGRADE_ROLLBACK=1 NUIS_TEST_INTERRUPT_REFRESH=1 \
  bash scripts/check-token-hex-bootstrap.sh "$STAGE0" "$CANDIDATE" --showcase-reload-slots-live
```

Use this instead of either prior-receipt fault. Keep the install path
fixed: a moved manifest does not establish ownership of shaders at its
new location. The test inverts the original 197x93 RGB input so neither
expected view can match either previous frame.

1. The test-only window probe captures the first decoded dispatch and its
   32x24 upload, then closes the reply channel **before** forwarding it
   to a worker. The provider encodes a best-effort `Receive/Exchange`
   error. The window cannot receive that reply and must report transport
   loss (87), not a delivered execution rejection (83). No retry, worker
   send, frame, saved image, result stream or successful close is allowed.
2. Check the new YIR and shader in the sample. Only this file may change;
   compare file identities and contents, including the old output, before
   starting another process. Do not clear records or reinstall.
3. Reopen the same directory with the regular `nuis` CLI. The first draw
   must match the captured request. Check the first physical Metal
   completion against both the prior receipt's tick and the new stream.
   Require two fresh views, the saved preview, and `Finish(2)`. The
   refreshed sample must not be rewritten during recovery.

**M2, 2026-12-13, focused run.** Both stage0 and the component-seeded
candidate exited 87 with one decoded dispatch, zero worker sends and
zero image assignments. In each directory the other 49 files were
unchanged, including the 2/3 receipt. The regular CLI then delivered
exactly one color and one grayscale frame, with these physical ticks:

| Compiler | Prior first frame | New color | New grayscale |
| --- | ---: | ---: | ---: |
| stage0 | 155175441930902 | 155179505741063 | 155179512345927 |
| Candidate | 155177169340766 | 155180495542480 | 155180499147065 |

Both lanes matched the 3,072-byte upload (`0x12c6e61b4cea7101`) and
the expected installed RGBA bytes (color `0x9c2057e34aa7155f`, gray
`0xef2536cfc85b652b`). The 44 installation files, two user files, trace
and decoder manifest retained their identities. This run used cold
builds and the paired window gates, not the entire warm-cache matrix.
It does not test a lost reply after GPU execution or process termination
during a write.

## Lost First Metal Completion

Use a separate pair of launched 2/3 installations upgraded in place to
11/7. Select only this fault, not the pre-worker interruption above:

```sh
NUIS_TEST_UPGRADE_ROLLBACK=1 NUIS_TEST_LOST_FIRST_FRAME=1 \
  bash scripts/check-token-hex-bootstrap.sh "$STAGE0" "$CANDIDATE" --showcase-reload-slots-live
```

The window probe waits for a complete provider `Frame(0)`, captures its
RGBA payload in the test directory and parses the physical completion.
It then closes the reply channel **before writing even the length prefix**
to the native client. The provider's subsequent `Dispatch/Exchange`
error is recorded before its failed write, not delivered to the client.

- Require one dispatch, one worker send and one upload release. Match
  the provider's argument echo, upload hash and exact device pixels to
  the independent preview calculation. Exit 87 alone is insufficient.
- Require zero window assignments, no retry or successful close, and
  no new stream, saved image or committed output. Only the registration
  may change. The captured frame is test evidence, not an installed file.
- Restart using the ordinary CLI without repairing the directory. Repeat
  the same color request and require its first physical clock to exceed
  the lost completion, not just the older on-disk receipt. Check the
  new receipt against that frame before accepting grayscale and `Finish(2)`.

**M2, 2026-12-13, focused run.** Both cold-build lanes ran the 2/3
controls and the upgraded 11/7 applications. Each interrupted session
sent the 3,072-byte upload (`0x12c6e61b4cea7101`) to the worker exactly
once. The returned color bytes matched the oracle (`0x9c2057e34aa7155f`).
Both windows exited 87 without any image assignment, retry or publication.
Only the sample changed; the previous output remained byte- and identity-
identical. These are physical Metal ticks within each lane:

| Compiler | Prior receipt | Undelivered color | Restart color | Restart gray |
| --- | ---: | ---: | ---: | ---: |
| stage0 | 155193677516253 | 155196775935281 | 155197165087270 | 155197168446559 |
| Candidate | 155195284567606 | 155197629257656 | 155197986679776 | 155197989909357 |

Without the probe, both windows issued exactly two draws and displayed
color and grayscale once each, saved the expected preview and closed at
`Finish(2)`. Neither restart rewrote the refreshed sample. The 44 installed
files, two user files, trace and decoder manifest retained their identities
throughout. This exercises loss of the whole first reply, not GPU reset,
partial delivery or loss after a visible frame.

## Lost Grayscale Completion

To interrupt the second draw rather than the first, run:

```sh
NUIS_TEST_UPGRADE_ROLLBACK=1 NUIS_TEST_LOST_SECOND_FRAME=1 \
  bash scripts/check-token-hex-bootstrap.sh "$STAGE0" "$CANDIDATE" --showcase-reload-slots-live
```

The upgraded 11/7 window acknowledges the initial color presentation
(event 1) and the `G` filter edit without a frame (event 2). Space asks
for a grayscale render (event 3). The test tap captures both completed
device frames, but closes the reply channel before writing any part of
the second one. Both dispatches must use the same source bytes at slot 7
and their respective color and gray uniforms at slot 11.

The window must exit 87 with just one color assignment. No event 3
acknowledgement, close, save or partial result stream is allowed. The
previous provider output must survive. Restart through the ordinary CLI
without reinstalling and require both requests to match, with completion
ticks newer than the lost gray frame.

The window exposes committed acknowledgements, not the terminated child's
memory. A separate [stream driver test](../../crates/yir-runtime-host/src/native_application_session/event_stream_commit_tests.rs)
reads the retained state after a callback error. It verifies that a failed
redraw cannot undo a successful edit or add its own state change:

```sh
cargo test --locked -j1 -p yir-runtime-host --lib failed_redraw_keeps_the_presented_frame_and_committed_edit_only
```

**M2, 2026-12-13, focused run.** Both cold-build lanes presented the
color frame once and acknowledged the filter edit. Each sent exactly
two draws, with the same 3,072-byte upload (`0x12c6e61b4cea7101`).
Both GPU readbacks matched the expected bytes: color `0x9c2057e34aa7155f`,
gray `0xef2536cfc85b652b`. Only color reached the view. Both windows
exited 87 without a retry or event 3 acknowledgement. At that point only
the registration had changed among the 50 files; no session results were
published. The separate driver test retained 18 (10 + 3 + 5), not 118.

| Compiler | Previous receipt | Presented color | Lost gray | Restart color | Restart gray |
| --- | ---: | ---: | ---: | ---: | ---: |
| stage0 | 155221372254565 | 155225317253191 | 155225320352837 | 155225716739999 | 155225719945996 |
| Candidate | 155223316818839 | 155226179255968 | 155226182464014 | 155226550928319 | 155226554023858 |

The ordinary CLI reopened each unchanged directory, redrew both views
once in order, saved the gray preview and completed `Finish(2)`. These
physical ticks show that the new color frame followed even the undelivered
gray frame. Neither restart reused an earlier completion.

## Lost Finish Receipt

Use the same paired compilers and macOS Metal desktop as the
[slot check](nuis-bootstrap-token-hex.md#relocated-fragment-slots):

```sh
NUIS_TEST_UPGRADE_ROLLBACK=1 NUIS_TEST_LOST_FINISH=1 \
  bash scripts/check-token-hex-bootstrap.sh "$STAGE0" "$CANDIDATE" --showcase-reload-slots-live
```

The window's `ack=4` confirms that the Nuis close callback returned.
It does **not** confirm provider finalization. After both color and gray
have been presented, the provider closes the worker and publishes the
output receipt, both RGBA payloads and their stream. The test tap sees
the encoded `Closed(2)` but closes the reply channel before sending even
its length prefix. The provider's subsequent `Finish/Exchange` rejection
cannot reach the client either.

Require exactly one connection, dispatches 0 and 1, and one `Finish(2)`.
The window must exit 87 after the close callback with two assignments,
no success report and no retry. The explicit save of the displayed gray
preview happened before close; it is not a deferred batch export.

Before restarting, compare the two persisted payloads byte for byte with
the expected views and match both request IDs, bindings and physical
completion clocks to the captured replies. Only the sample and Metal
receipt may change among the previous 50 files. Leave all three new
result files in place and reopen the same directory through ordinary
`nuis`. Both Metal completions must be newer than the published gray
frame. This checks lost transport after publication, not crash durability.

**M2, 2026-12-13, focused run.** Each cold-built application ran at 2/3
before the in-place upgrade to 11/7. Both upgraded windows exited 87
after exactly two worker sends, two presentations and one `Finish(2)`.
The 3,072-byte upload (`0x12c6e61b4cea7101`) was identical for both
draws. The installed and persisted RGBA matched the expected color
(`0x9c2057e34aa7155f`) and gray (`0xef2536cfc85b652b`) bytes.

| Compiler | Published color | Published gray | Restart color | Restart gray |
| --- | ---: | ---: | ---: | ---: |
| stage0 | 155254184633531 | 155254187897148 | 155254583973309 | 155254587413910 |
| Candidate | 155255046182552 | 155255049444588 | 155255422994072 | 155255426273349 |

Both ordinary restarts completed `Finish(2)` successfully without
reinstallation or removing the previous stream. The 44 installed files,
two user files, trace and decoders retained their identities in each lane.

## Interrupted Restart After Lost Finish

```sh
NUIS_TEST_UPGRADE_ROLLBACK=1 NUIS_TEST_LOST_FINISH_RESTART=1 \
  bash scripts/check-token-hex-bootstrap.sh "$STAGE0" "$CANDIDATE" --showcase-reload-slots-live
```

Keep the [lost Finish](#lost-finish-receipt) session's two payloads,
stream and Metal receipt in the upgraded installation. Snapshot every
file before opening a second window. Its 197x93 input uses a different
RGB mask (`0x5a` instead of `0xff`), so neither expected view can be
mistaken for either published frame.

1. On the first restart, capture the real Metal color readback but drop
   its reply before the first byte reaches the client. Require one draw,
   exit 87, zero assignments, no save, no retry and no `Finish`.
2. Before any subsequent launch, verify the entire inventory, including
   device, inode, mode, modification time and SHA-256. Read both old
   payloads and validate their stream against the original dispatches.
3. Reopen the second document in place with the ordinary CLI. The first
   request must match the interrupted one, but its physical completion
   must be newer. Require fresh color and gray views and a successful
   `Finish(2)`. No result files are moved between the three sessions.

**M2, 2026-12-13, focused run.** Both independent cold builds ran at
2/3 and were upgraded in place to 11/7. The paired window check then
exited 87, 87 and 0 in each lane. The first session's two persisted
payloads (`0x9c2057e34aa7155f`, `0xef2536cfc85b652b`) matched their
GPU readbacks after the second failure. All 53 files retained their
identities. The interrupted draw uploaded `0x2c18bdcae7e65451` and
completed color `0x324051f0e3b61a4f` without any presentation. The final
session displayed that color and gray `0x507f2dfc525ceee4` once each.

| Compiler | Published color | Published gray | Undelivered color | Fresh color | Fresh gray |
| --- | ---: | ---: | ---: | ---: | ---: |
| stage0 | 155271004624741 | 155271009232601 | 155271577377971 | 155272375893913 | 155272387462213 |
| Candidate | 155274079353924 | 155274083351779 | 155274488204320 | 155274881154923 | 155274884849679 |

These completion ticks establish ordering within each run. This tests
transport loss before delivery, not interruption during a disk write.

## Lost Gray After Restart

```sh
NUIS_TEST_UPGRADE_ROLLBACK=1 NUIS_TEST_LOST_FINISH_RESTART_GRAY=1 \
  bash scripts/check-token-hex-bootstrap.sh "$STAGE0" "$CANDIDATE" --showcase-reload-slots-live
```

Start with the [same published pair](#interrupted-restart-after-lost-finish)
and change documents on restart. This time the window must install the
new color image once and acknowledge the filter edit. Drop the grayscale
reply after the GPU completes it. Require exit 87, two draws, one
assignment, no acknowledgement for the failed redraw, no save, no
`Finish` and no retry.

The test-only probe hashes both old payloads and their stream when the
gray request arrives (after color presentation), then again just before
dropping its reply. Compare both observations to the original publication.
After exit, check every file identity and revalidate both old frames
against the old requests **before** opening another window. This samples
the publication boundary; it does not test a crash during a disk write.

Reopen the new document through the ordinary CLI without reinstalling.
Both requests must match the interrupted session, and both new physical
completions must follow its undelivered gray frame.

**M2, 2026-12-13, focused run.** Both cold-built applications ran at
2/3 and were upgraded in place to 11/7. The three windows in each lane
exited 87, 87 and 0. The first published color `0x9c2057e34aa7155f`
and gray `0xef2536cfc85b652b` before losing `Closed(2)`. Both live
checkpoints matched the SHA-256 of each original payload and the lane's
own stream. All 53 files retained their identities after the second exit.

The restart uploaded `0x2c18bdcae7e65451` for both draws. Only the new
color (`0x324051f0e3b61a4f`) reached the window. Gray
(`0x507f2dfc525ceee4`) completed but was not delivered. The final launch
displayed both once, saved the gray preview and completed `Finish(2)`.

| Compiler | Published gray | New color | Lost gray | Fresh color | Fresh gray |
| --- | ---: | ---: | ---: | ---: | ---: |
| stage0 | 155285776960146 | 155286144381325 | 155286147558095 | 155286560356126 | 155286563716374 |
| Candidate | 155287038331600 | 155287470822706 | 155287474313436 | 155287847911703 | 155287851324483 |

## Partial Provider Receipt Write

```sh
NUIS_TEST_UPGRADE_ROLLBACK=1 NUIS_TEST_PARTIAL_PROVIDER_RECEIPT=1 \
  bash scripts/check-token-hex-bootstrap.sh "$STAGE0" "$CANDIDATE" --showcase-reload-slots-live
cargo test --locked -j1 -p nsdb --lib provider_runtime_result_stream_tests
```

The [nsdb publisher](../../tools/nsdb/src/provider_runtime_publication.rs)
stages complete runtime payloads, stream and provider receipts together in
an exclusively created `.nuis-provider-stage`. It synchronizes each file
before reserving live destinations with the artifact rollback journal.
The stream is installed last. Superseded numbered payloads are retired
through the same journal. An ordinary staging failure leaves live files
alone; a returned error during replacement triggers rollback. Neither
directory is reused if already occupied. This is not a crash recovery
protocol or snapshot isolation for concurrent readers.

The [window probe](../../tools/nuis/examples/window_wire_probe.rs) starts
from the [published pair after lost Finish](#lost-finish-receipt). It
renders a new document, then injects a write error **after** writing and
syncing half of the replacement receipt. At that instant, the staged
frames and stream must match both new dispatches and their completion
clocks. Both live payloads, the live stream and the live receipt must
still match the old publication. The ordinary CLI cannot arm this fault.

**M2, 2026-12-13, focused run.** Each cold build ran at 2/3 and upgraded
in place to 11/7. Both lanes exited 87 after the first published pair,
85 on the replacement (`Finish/Finalization`, no retry), then 0 on the
ordinary restart. Both replacement frames were displayed once, but the
write error preserved all 53 files, including the old Metal receipt. No
staging or rollback directory remained. Without reinstalling, both
restarts rendered and committed the new pair (`0x324051f0e3b61a4f`,
`0x507f2dfc525ceee4`) and completed `Finish(2)`.

| Compiler | Partial receipt bytes | Uncommitted color | Uncommitted gray | Committed color | Committed gray |
| --- | ---: | ---: | ---: | ---: | ---: |
| stage0 | 14414 | 155302098986534 | 155302102202036 | 155302523013339 | 155302527813909 |
| Candidate | 14415 | 155303405360910 | 155303408626524 | 155303792172908 | 155303795422755 |

The live fault occurs during staging. A separate device-independent test
blocks retirement after the new payload and receipt move, and checks
that the old payloads, receipt and stream return before an in-place retry.

## Provider Stream Install Rollback

```sh
NUIS_TEST_UPGRADE_ROLLBACK=1 NUIS_TEST_PROVIDER_STREAM_INSTALL=1 \
  bash scripts/check-token-hex-bootstrap.sh "$STAGE0" "$CANDIDATE" --showcase-reload-slots-live
cargo test --locked -j1 -p nsdb --lib failed_stream_install_rolls_back_both_frames_and_receipt_before_retry
```

Start from the [lost Finish receipt](#lost-finish-receipt) and redraw a
different document in the same installation. Unlike a [partial staged
write](#partial-provider-receipt-write), this fault requires three
simultaneous observations before the last rename:

| Location | Required observation |
| --- | --- |
| Installation | Both new payloads and the new provider receipt are in place. No live result stream exists. |
| `.nuis-provider-stage` | Only the new stream remains. Each frame must match its dispatch, request ID, pixels and Metal completion. |
| `.nuis-rollback` | Both prior payloads, the old stream and old receipt match the last published SHA-256 values. |

The [window probe](../../tools/nuis/examples/window_wire_probe.rs) copies
the evidence before nsdb withholds the staged stream. The final rename
then fails through the normal filesystem path. An earlier error or a
successful close cannot satisfy the test. The [recovery check](../../scripts/native_slot_window.py)
requires the original file identities and bytes after rollback, no
staging or journal residue, and a fresh ordinary CLI session without
reinstalling. This covers a returned error, not a process crash, power
loss or isolation of concurrent readers.

**M2, 2026-12-13, focused run.** Stage0 and the candidate each cold-built
the strict 2/3 and 11/7 layouts, launched 2/3, then upgraded to 11/7 in
place. Each lane exited 87 after publishing the original pair and losing
the reply. On the new document each sent two draws, presented color and
gray exactly once each, and received a single `Finish/Finalization`
rejection (exit 85) instead of `Closed(2)`. Both restored all 53 originals
by device, inode, mode, mtime and SHA-256. This includes both old frames,
their stream and the provider receipt. Neither temporary directory remained.

| Compiler | Original pair (87) | Rolled-back pair (85) | Committed pair (0) |
| --- | --- | --- | --- |
| stage0 | 155334801171015, 155334804340136 | 155335177564585, 155335181046628 | 155335577514336, 155335580734719 |
| Candidate | 155336050718017, 155336053879980 | 155336884643670, 155336888418578 | 155337642011240, 155337648146739 |

Each cell lists physical Metal completion ticks in color, gray order.
Without reinstalling, the ordinary CLI repeated the new upload
(`0x2c18bdcae7e65451`, not the old `0x12c6e61b4cea7101`) on fresh
ticks, committed color `0x324051f0e3b61a4f` and gray `0x507f2dfc525ceee4`,
and completed `Finish(2)`. Both installations retained the same 44
installed files and two user files.

## Short Provider Stream Rollback

```sh
NUIS_TEST_UPGRADE_ROLLBACK=1 NUIS_TEST_SHORT_PROVIDER_STREAM=1 \
  bash scripts/check-token-hex-bootstrap.sh "$STAGE0" "$CANDIDATE" --showcase-reload-slots-live
cargo test --locked -j1 -p nsdb --lib shorter_stream_install_failure_restores_retired_tail_until_clean_finish
```

Start with the same [published pair](#lost-finish-receipt). The next
document saves its color view and closes without requesting gray. At
the [last rename](#provider-stream-install-rollback), the journal must
still contain the old pair, stream and receipt. The new frame 0 and
receipt must be installed, frame 1 absent, and the new single-frame
stream still staged. Withhold that stream and require the actual rename
to fail. A failure before retirement cannot satisfy the probe.

The clean restart uses the same application directory and input, with
the ordinary CLI. Verify the new stream references only payload 0 with
the expected length, hash and fresh Metal clock. Leave the stream and
payload in place: the test must not remove the stale frame on behalf of
nsdb. Compare every unrelated file by identity as well as content.

**M2, 2026-12-13, focused run.** Independent cold builds ran at 2/3
before the in-place 11/7 upgrade. Both lanes lost the first published
`Finish(2)` acknowledgement (87). Each shorter session sent one draw,
delivered one color frame and received exactly one `Finish/Finalization`
rejection (85), without retry. Both restored all 53 file identities
and hashes, including frame 1, the stream and the receipt.

| Compiler | Original color and gray | Failed single draw | Committed single draw |
| --- | --- | ---: | ---: |
| stage0 | 155361028813848, 155361032400535 | 155361405632139 | 155361801237049 |
| Candidate | 155362330135587, 155362333320172 | 155362704112749 | 155363069991127 |

Both ordinary restarts advanced past the failed Metal completion, used
upload `0x2c18bdcae7e65451`, presented color `0x324051f0e3b61a4f` once
and exited 0 at `Finish(1)`. Disk readback confirmed 52 files per
application: only payload 1 disappeared. Payload 0, the stream and the
receipt changed together; the other 49 files retained their identities.
Neither temporary directory remained. This is a returned rename error,
not a power-loss test.

## Growing Provider Stream Rollback

```sh
NUIS_TEST_UPGRADE_ROLLBACK=1 NUIS_TEST_GROW_PROVIDER_STREAM=1 \
  bash scripts/check-token-hex-bootstrap.sh "$STAGE0" "$CANDIDATE" --showcase-reload-slots-live
cargo test --locked -j1 -p nsdb --lib growing_stream_install_failure_removes_only_the_new_tail
```

Unlike [shortening](#short-provider-stream-rollback), growth starts with
a successful ordinary CLI `Finish(1)`. A second document renders color
and gray. Before withholding the staged stream, the [window probe](../../tools/nuis/examples/window_wire_probe.rs)
enumerates the journal and installation independently. The journal
must contain the old frame 0, stream and receipt, never a backup for
frame 1. The live files must contain both new payloads and their receipt
but no stream. Match the pending stream to both dispatches, physical
completions and pixel buffers.

After the last rename fails, the old publication must return with the
same file identities and no second payload. Restart the same application
through the ordinary CLI without repair. Keep both new payloads and the
stream in place for readback. Only the second payload may be added;
frame 0, stream and receipt must change, and unrelated files must not.

**M2, 2026-12-13, focused run.** Both compilers cold-built the two
layouts independently. After the launched 2/3 applications upgraded
to 11/7, the ordinary CLI committed color `0x9c2057e34aa7155f` once
and exited 0. The fault run sent two draws and delivered each new frame
once. The only `Finish(2)` returned `Finish/Finalization` (85). The
second payload disappeared and all 52 originals matched by device,
inode, mode, mtime and SHA-256. Neither temporary directory remained.

| Compiler | Committed single draw | Failed color and gray | Committed color and gray |
| --- | ---: | --- | --- |
| stage0 | 155388127166840 | 155388612671211, 155388616024013 | 155388977466552, 155388980770991 |
| Candidate | 155389460892037 | 155389824137737, 155389827680306 | 155390193051537, 155390196587246 |

The ordinary CLI restarted in place using the same new input and
completed `Finish(2)` (0) on fresh Metal ticks. Independent readback
found 53 files in each application, with the receipt naming the new
first completion, color `0x324051f0e3b61a4f` and gray `0x507f2dfc525ceee4`.
The 44 installed files and two user files retained their identities.
This verifies rollback on a returned filesystem error and disk readback,
not crash recovery or execution of the recovered stream by a replay client.

## Replaying the recovered pair

The [growth command](#growing-provider-stream-rollback) now runs a separate
[replay consumer](../../tools/nuis/examples/reload_replay.rs) after each
successful restart, before temporary files disappear. It uses the installed
YIR, the P6 passed to the restart and the committed stream. The embedded
`reload` callbacks read the input on their calling thread. The strict native
window still requires a live provider.

The first redraw and Space must reproduce the two installed RGBA8 buffers
byte for byte. G changes the filter without a new completion. The
[paired check](../../scripts/native_slot_replay.py) compares the draw node,
resource and recorded ticks in order. Successful close requires an empty
replay queue. A private copy with the color bytes in the second payload
must fail identity checking before open. Conversely, opening the intact
stream with the same-sized P6 from the first `Finish(1)` must succeed.
Its upload differs, so the first dispatch must reject the arguments before
frame 0.

With the correct P6, omit G but still send Space. The two recorded draws
must differ only in the uniform binding: storage identity, slot layout and
draw geometry stay fixed. The first color frame must be delivered once.
The second dispatch still requests color, so it must fail before taking
the gray frame. No second delivery, new fence or successful close is valid.
Reopen the same stream in a fresh session and restore G before Space.
Both frames and their original completion ticks must match the first
successful replay. No attempt may change the installed files.

To isolate storage identity, keep G and insert F (horizontal flip)
before Space. Neither edit may produce a frame. Materialize the same
`nuis.compiled.artifact` in a separate directory for the Metal control.
Do not copy an installation: its manifest identifies its original root.
Check the YIR bytes before opening the control. Its first request must
match the original exactly. For the second, compare every request field:
only the storage digest may change. Check the actual uploaded bytes by
reversing the order of complete RGBA texels within each sampled row,
not the bytes within a pixel or the rows of the P6. Verify the rendered
gray pixels independently. The same callbacks, YIR and input must replay
this flipped recording successfully but reject the unflipped recording
at the second dispatch, after only the original color delivery.
The [second-draw test](../../crates/yir-runtime-host/src/provider_result_draw_tests.rs)
checks that the gray payload stays queued, the original completion
remains visible and the failed dispatch stages no new fence.

The [host regression](../../crates/yir-runtime-host/src/provider_result_draw_tests.rs)
changes just one bit of one pixel with the same slots, length and uniform.
The queue must retain its head and emit no draw. Supplying the matching
binding to that queue must still consume the head exactly once. This is a
queue-level check, not a retry by the application.

To read an existing capture independently, keep the manifest alongside its
two payloads and the original `installed-0.rgba` and `installed-1.rgba` in
`$CAPTURES`. Run from the repository root.

```sh
cargo run --locked -p nuis --example reload_replay -- \
  "$BUNDLE/ns_nova_image_showcase.yir" "$INPUT_PPM" \
  "$BUNDLE/nuis.runtime.provider-result-stream.toml" "$CAPTURES"
```

With the **unflipped** recording, append one option after `"$CAPTURES"`:

- `--skip-grayscale` changes the second uniform but keeps the upload.
- `--flip-after-grayscale` keeps the gray uniform but mirrors the second upload.

Expect exit 1, only `opened` and the original `frame 0` line on stdout,
and `provider runtime result dispatch arguments mismatch` on stderr.
Run the original command again without the flag. It must exit 0 after
`opened`, `frame 0`, `frame 1` and `finished`. The failed session is
terminal; recovery does not retry a draw inside it.

**M2, 2026-12-23.** Run
`bash scripts/check-frontend-generations.sh --showcase-reload-replay-live`
with Metal and WindowServer. Stage0 ran once alongside each candidate.
All four installations recovered from a failed stream commit (85), then
published `Finish(2)` in place. Each offline replay reproduced both
160x120 RGBA8 captures byte for byte, with the recorded draw site and
completion ticks. The [gate](../../scripts/bootstrap/recovered-replay.sh)
compared the 32x24 grid and ordered color (`0x324051f0e3b61a4f`) and gray
(`0x507f2dfc525ceee4`) digests across runs, not the absolute clock values.
Every lane rejected the damaged copy before open and the prior input at
first dispatch. Linux synthetic tests do not require a live Metal provider.

**Second-draw uniform check, M2, 2026-12-23.** All four recovered streams
had the same storage upload for both draws. Only the slot 11 uniform
changed. Omitting G returned exit 1 at dispatch 1 in every run. Each
failed replay reported just the recorded color tick, never a duplicate,
gray delivery or `finished`. A fresh replay with G restored returned 0,
matched the original captures byte for byte and left the files intact.
Ticks identify a delivery within its recording, not across runs.

| Compiler | Skip G: only delivery | Reopen with G: color, gray |
| --- | ---: | --- |
| stage0 alongside gen1 | 8314321825520 | 8314321825520, 8314322569296 |
| gen1 | 8315522074190 | 8315522074190, 8315522798197 |
| stage0 alongside gen2 | 8348676873770 | 8348676873770, 8348677576910 |
| gen2 | 8349878563543 | 8349878563543, 8349879255513 |

**Second-draw storage check, M2, 2026-12-23.** The same independent
gate ran G, F, Space against both recordings in all four installations.
Each mirrored control published two draws and one `Finish(2)`; replay
matched the installed mirrored gray frame (`0x04662bd929192b3c`).
Against the original stream, the edit sequence returned 1 after color
only. Omitting F on a fresh reader restored both original frames and
ticks without changing either installation.

**Shared-recording cross-check, M2, 2026-12-23.** In a separate run, the
three cold builds (stage0, gen1 and gen2) produced byte-identical YIR.
Each consumed the same two recordings from stage0. To reproduce, point
the first argument of the replay command at each build's YIR in turn;
keep the P6, the selected stream and its capture directory fixed.
Use `--flip-after-grayscale` for G, F, Space and no flag for G, Space.

| Recorded after color | Wrong sequence: only tick (exit 1) | Matching sequence on reopen (exit 0) |
| --- | ---: | --- |
| G, Space | 8411992978357 | 8411992978357, 8411994269490 |
| G, F, Space | 8412885963133 | 8412885963133, 8412886739835 |

All six mismatches reported `provider runtime result dispatch arguments mismatch`
without a second delivery. All six fresh readers matched the corresponding
installed frames and finished. Neither recording changed. The second
requests had the same slot 11 uniform (`0xef2d37299df759e5`), but slot 7
contained different permutations of the 768 texels: `0x2c18bdcae7e65451`
versus `0xfcbb43c8fdb95471` (FNV-1a over 3072 bytes).

The same cross-check also ran with an equal-luma P6. Each of its 93 rows
had 98 pixels of RGB (150, 0, 0) followed by 99 of (0, 77, 0).
The two 160x120 Metal gray captures matched in **all 76,800 bytes**
(`0x20d9812348c4a177`). Their storage digests were `0x596d9b59b9424c25`
and `0x710521cd43614c25`. All three readers still rejected both wrong
sequences after color and accepted both correct sequences on reopen.
This extra run uses the same recorded streams across generations, unlike
the independent recovery gate. The desktop-free [fixture checks](../../scripts/tests/test_native_short_stream.py)
exercise the equal-luma pair without claiming a hardware draw.

## Continuous three-frame replay

The same `--showcase-reload-replay-live` gate also records a complete edit
sequence in **one** new native window. The recovered and flipped pairs
above are controls, not inputs to the recording. The [window check](../../scripts/native_slot_window.py)
requires one connection, dispatches 0, 1 and 2, then one `Finish(3)`
and `Closed(3)`. G and F each acknowledge an edit without a delivery.
The window assigns three images in order and saves the last.

| Draw | Trigger | Slot 11 uniform | Slot 7 storage | Installed RGBA8 |
| --- | --- | --- | --- | --- |
| 0 | Initial color | `0xfcef8eef66b1afa9` | `0x2c18bdcae7e65451` | `0x324051f0e3b61a4f` |
| 1 | G, Space | `0xef2d37299df759e5` | `0x2c18bdcae7e65451` | `0x507f2dfc525ceee4` |
| 2 | F, Space | `0xef2d37299df759e5` | `0xfcbb43c8fdb95471` | `0x04662bd929192b3c` |

These FNV-1a digests summarize the 197x93 P6 fixture. The check compares
the actual 32x24 RGBA uploads, complete dispatch arguments and 160x120
captures. Only the uniform may change at draw 1. Only the ordering of
the stored texels may change at draw 2. The provider's three release
records and physical completions must match the three committed payloads.
Each tick must advance past the immediately preceding one.

To replay a retained recording, keep its stream beside its three payloads
and use the original P6 and `installed-0.rgba` through `installed-2.rgba`:

```sh
cargo run --locked -p nuis --example reload_replay -- \
  "$BUNDLE/ns_nova_image_showcase.yir" "$INPUT_PPM" \
  "$BUNDLE/nuis.runtime.provider-result-stream.toml" "$CAPTURES" --three-frames
```

The [consumer](../../tools/nuis/examples/reload_replay.rs) opens one
read-only YIR session and sends the same edits and redraws. Expect
`opened`, exactly three `frame` lines numbered 0 through 2, then
`finished`. Each line names the recorded draw node, resource and
completion tick. Offline close checks an empty queue; it does not submit
another Metal draw or send a second live `Finish`.

**Cross-generation replay, M2, 2026-12-23.** The stage0, gen1 and gen2
builds produced byte-identical YIR. Each native application recorded both
P6 fixtures. For each row below, keep the P6, committed stream and captures
fixed and run the command above with each build's YIR in turn. All 18
combinations matched the installed frames and the three recorded ticks.

| P6 | Recorder | Color | Gray | Mirrored gray |
| --- | --- | ---: | ---: | ---: |
| Standard | stage0 | `8498312496292` | `8498313226842` | `8498313790750` |
| Standard | gen1 | `8519296656997` | `8519297480082` | `8519298147880` |
| Standard | gen2 | `8520685863745` | `8520686569800` | `8520687112730` |
| Equal luma | stage0 | `8499670524963` | `8499671217195` | `8499671773259` |
| Equal luma | gen1 | `8516547891745` | `8516548594286` | `8516549126766` |
| Equal luma | gen2 | `8517915447374` | `8517916143357` | `8517916683948` |

For the equal-luma P6 above, the final two captures were byte-identical
but had different uploads and distinct completions. In all 18 combinations,
omitting `--three-frames` stopped after two deliveries with one unconsumed
frame. Using `--flip-after-grayscale` stopped after color with an argument
mismatch. Both failures exited 1 without printing `finished`. Reopening
with `--three-frames` reproduced the original output without modifying the
recording.

**Independent recoveries, M2, 2026-12-23.** The full gate also compared
stage0 to gen1, then stage0 to gen2, after rolling back and retrying a
two-frame publication. All four windows recorded the same three images
and bindings. Each reader matched its own new clocks; comparisons
between separate windows checked content, not absolute ticks.

## Undo replay with a fresh clock

The same `--showcase-reload-replay-live` gate records a separate **four-draw
session** in one window. It does not append a frame to the three-draw control.
The [Nuis callback](../../examples/projects/domains/ns_nova_image_showcase/main.ns)
sends U to [PixelMagic](../../stdlib/pixelmagic/lib/preview_edits.ns) to consume
the last undo entry, not to toggle F again. G, F and U acknowledge edits
without drawing. Only the initial render and three Space keys deliver frames.

| Draw | Action | Window assignment | Uniform 11 | Storage 7 |
| --- | --- | ---: | --- | --- |
| 0 | Open document in color | 1 | Color | Original |
| 1 | G, Space | 2 | Gray | Original |
| 2 | F, Space | 3 | Gray | Mirrored |
| 3 | U, Space | 4 | Gray | Original |

The [capture check](../../scripts/native_slot_window.py) compares draws 1
and 3 by complete dispatch arguments, all 3,072 upload bytes and all 76,800
installed RGBA8 bytes. Each draw must have a separate upload release,
physical completion and indexed result. The window saves the last image.
One connection carries dispatches 0 through 3, one `Finish(4)` and one
`Closed(4)`. The last tick must be newer than **draw 2**, not merely different
from the earlier gray tick.

For read-only replay, keep all four result payloads beside their stream.
The capture directory contains the four `installed-*.rgba` files and
`responder-keys.txt`: the application character codes observed by the
window, one decimal Unicode scalar per line (`71, 32, 70, 32, 85, 32` in
this run). They are not physical keyboard positions. Run:

```sh
cargo run --locked -p nuis --example reload_replay -- \
  "$BUNDLE/ns_nova_image_showcase.yir" "$INPUT_PPM" \
  "$BUNDLE/nuis.runtime.provider-result-stream.toml" "$CAPTURES" --recorded-keys
```

This feeds the captured keys into one new reader. The key list is separate
test evidence; the provider stream records draws, not keystrokes. A missing
or malformed list must not select a preset. Replay must produce four ordered
deliveries with their original ticks and close with an empty queue. It
does not send a second live finish. To guard against a hard-coded replay,
the gate first removes only U from a copy of the input log. Space still
requests the fourth draw, but the mirrored storage disagrees with the
recording. The reader exits 1 after three deliveries, without `finished`.
The original files then replay in full. Using `--three-frames` instead
leaves one unconsumed frame and exits 1, not a successful close.

**Cross-generation replay, M2, 2026-12-23.** Three cold builds produced
identical YIR. Each recorded both P6 fixtures. One runtime replayed the
captured keys with each build's YIR against all six recordings (18 combinations).
All four ticks matched in order. On the equal-luma image, draws 1, 2 and 3
look identical but only draws 1 and 3 have equal bindings. On the standard
image, both gray draws without a mirror had uniform 11 `0xef2d37299df759e5`,
storage 7 `0x2c18bdcae7e65451` and installed RGBA8 `0x507f2dfc525ceee4`.

| P6 | Recorder | Color | Gray | Mirrored gray | Restored gray |
| --- | --- | ---: | ---: | ---: | ---: |
| Standard | stage0 | `8612760343575` | `8612761086849` | `8612761670424` | `8612762300687` |
| Standard | gen1 | `8615137721188` | `8615139462858` | `8615140779416` | `8615142110019` |
| Standard | gen2 | `8618337701077` | `8618338714330` | `8618339472496` | `8618340377393` |
| Equal luma | stage0 | `8621336649264` | `8621337538154` | `8621338286158` | `8621339041837` |
| Equal luma | gen1 | `8623236247163` | `8623236963070` | `8623237524876` | `8623238091017` |
| Equal luma | gen2 | `8624940987683` | `8624941730568` | `8624942320360` | `8624942907991` |

**Independent recoveries, M2, 2026-12-23.** Separately from this matrix,
`bash scripts/check-frontend-generations.sh --showcase-reload-replay-live`
paired stage0 with gen1, then stage0 with gen2. After each recovery, the
gate materialized a fresh copy of the same standalone artifact for the
edit sequences. All four windows reproduced the standard image sequence
in one four-draw session each. Each reader matched its own four ticks;
the comparison between windows required equal content, not equal clocks.

**Invalid fourth result.** In a separate equal-luma recording, three
test copies each changed a single field in draw 3 and used the corresponding
stream checksum. Repeating draw 1's tick or using one tick before draw 2
failed with a stale physical clock. Substituting draw 2's mirrored upload
identity failed with a dispatch arguments mismatch. All three readers
exited 1 after just the first three deliveries, without `finished`.
Reopening the original delivered all four frames and ticks unchanged.
Missing, empty and malformed key lists, including a surrogate code point
or a missing last Space, failed before opening the replay session.

To check the [replay queue and clocks](../../crates/yir-runtime-host/src/provider_result_draw_tests.rs)
and the [recording assertions](../../scripts/tests/test_native_replay_sequence.py)
without a display or Metal:

```sh
cargo test --locked -p yir-runtime-host --lib -- replay_undo_flip
python3 -B -m unittest discover -s scripts/tests -p 'test_native_replay_sequence.py'
```

## Same frame, different history

The fourth draw alone cannot tell whether U consumed an undo entry or F
created a new one. The [Nuis window callback](../../examples/projects/domains/ns_nova_image_showcase/main.ns)
passes both edits to [PixelMagic](../../stdlib/pixelmagic/lib/preview_edits.ns).
Both windows start on the same 197x93 P6. Each letter below is followed
by one Space. The letter changes state without presenting; Space redraws.

| Draw index | Undo path | Second-flip path | Expected presentation |
| ---: | --- | --- | --- |
| 0 | Open | Open | Color |
| 1 | G | G | Gray |
| 2 | F | F | Mirrored gray |
| 3 | U | F | Gray in both windows |
| 4 | U | U | Gray after undo, mirrored gray after the second flip |

At index 3 the undo path has no history left. The second flip saved
the mirror, so U can restore it. The [native CPU fixture](../../scripts/bootstrap/fixtures/preview_edits/main.ns)
checks the undo slot directly. The [window comparison](../../scripts/native_slot_history.py)
checks complete dispatch arguments, 3,072 upload bytes and 76,800 installed
RGBA8 bytes across both paths through index 3. At index 4 all three must
equal draw 1 or draw 2, respectively. Uniform 11 stays gray. Only the
second-flip path changes storage 7 on the last redraw. Even when nothing
changes, the final Space must produce its own completion.

Run the full recovery and replay check on Apple Silicon with a desktop:

```sh
bash scripts/check-frontend-generations.sh --showcase-reload-replay-live
```

Each path uses one live session from open to `Finish(5)`. The gate checks
five worker sends, five upload releases, five indexed results with advancing
Metal ticks, five ordered window assignments, one finish and one `Closed(5)`.
The saved P6 must match the fifth assignment. The
[recorder](../../scripts/native_slot_history.py) retains each committed stream
and its five payloads before the next recording replaces them.
The [replay check](../../scripts/native_slot_replay.py) swaps
only the observed key logs in temporary copies. Both readers must deliver
the first four frames with the **receiving stream's** original clocks,
then exit 1 on a dispatch arguments mismatch without a fifth delivery or
`finished`. Reopening with the matching keys must read all five, in order,
without a live dispatch or a write to the recordings.

The queue and capture checks also run without Metal:

```sh
cargo test --locked -p yir-runtime-host --lib -- replay_edit_history
python3 -B -m unittest discover -s scripts/tests -p 'test_native_slot_history.py'
```

**Cross-generation replay, M2, 2026-12-23.** Stage0, gen1 and gen2 each
compiled the Nuis edit fixture to native code (exit 0; identical AST,
NIR, YIR and LLVM IR). Each showcase build recorded both paths on the
standard P6 and the equal-luma P6. The six standard recordings below show
why equal bindings do not imply the same completion. Ticks belong to the
recording, not to the image or the compiler generation.

| Recorder | Edits | Open | Gray | Mirror | Gray again | Last U |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| stage0 | G F U U | `8712821123462` | `8712821812287` | `8712822342309` | `8712822888947` | `8712823428898` |
| stage0 | G F F U | `8713210241388` | `8713210943700` | `8713211493415` | `8713212041895` | `8713212590096` |
| gen1 | G F U U | `8715431392830` | `8715432324915` | `8715433020931` | `8715433821176` | `8715435092618` |
| gen1 | G F F U | `8715035932033` | `8715036685325` | `8715037292502` | `8715037894435` | `8715038583773` |
| gen2 | G F U U | `8717173432640` | `8717174155491` | `8717174738049` | `8717175307219` | `8717175874714` |
| gen2 | G F F U | `8717557775331` | `8717558738016` | `8717559490592` | `8717560341823` | `8717561100994` |

All 12 live sessions closed once at `Finish(5)`. The 60 installed frames
matched the committed payloads byte for byte. On the standard input, the
last U kept `0x507f2dfc525ceee4` or restored `0x04662bd929192b3c`, respectively.
On the equal-luma input, draws 1 through 4 all produced `0x20d9812348c4a177`.
The two uploads still differed on the last draw.

Each recording was read using all three builds' byte-identical showcase YIR
with the same offline runtime. All 36 matching replays reproduced the five
deliveries and their original ticks. All 36 crossed-key replays stopped after
four deliveries, including when the fifth image looked identical. Restoring
the keys required neither a new draw nor a change to the committed stream.

**Separate installation recovery check.** The full gate above paired
stage0 with gen1 and then stage0 with gen2. Each of the four recovered
builds ran both histories from its standalone artifact on the standard
input. All eight sessions matched the bindings and pixels above, closed
once at `Finish(5)` and replayed their own five ticks. All 40 completions
were distinct. These sessions are separate from the 36 cross-build replays.

**Fifth-frame controls.** On both inputs, dropping just the last U still
replayed the undo recording: the undo slot was already empty. On the
second-flip path, the same omission left the upload unmirrored and the
fifth dispatch failed. Dropping the final redraw left one unconsumed frame;
an extra Space exhausted the stream without delivering a sixth. Substituting
the third or fourth completion for the fifth in a copy with an updated
stream checksum failed with a stale clock after four deliveries. Reopening
the unmodified recordings reproduced all five ticks.

## Replacing the Document Before Undo

What should undo restore after a file change? The previous **filter**, not
the previous **document**. Start each path in its own strict native
`reload` window. Keep the window and provider connection open throughout.
Frames below are one-based; the provider dispatch indices start at zero.

| Frame | Consumed undo | Second flip | Expected source and appearance |
| --- | --- | --- | --- |
| 1 | Initial render | Initial render | 197x93 landscape, color |
| 2 | G, Space | G, Space | Landscape, gray |
| 3 | F, Space | F, Space | Landscape, mirrored gray |
| 4 | U, Space | F, Space | Landscape, gray; only the second path still has an undo entry |
| 5 | Open, Space | Open, Space | 93x197 portrait, gray |
| 6 | U, Space | U, Space | Portrait, gray on the first path and mirrored gray on the second |

Open stages bytes but sends no event. Event 1 draws the initial frame.
Events 3, 5 and 7 are redraws. Event 8 is the Space that carries the
replacement; event 9 is U with no draw. Event 10 is an ordinary Space
with **no** attachment. This last draw tests retention of the accepted
input, not just use of a temporary candidate. The close acknowledgement
at 11 must leave exactly six window assignments.

Run the three-generation gate on a Mac with WindowServer and Metal:

```sh
bash scripts/check-frontend-generations.sh --showcase-reload-replay-live
```

The [window check](../../scripts/native_slot_window.py) uses two P6s of
54,977 bytes each. It checks every 32x24 slot-7 upload and 160x120
installed image against [independent sampling](../../scripts/native_preview_pixels.py).
The gray uniform at slot 11 stays fixed from frame 2 onwards. Only the
storage field changes on replacement, and again on the final redraw
of the second path. Equal pixels still require fresh completions.
Require six dispatches, six upload releases, six increasing Metal clocks
and a single `Finish(6)` / `Closed(6)`. Match the save to the last frame.

**Replay inputs.** The AppKit probe records attachments only with
`--capture-replacements` in file-backed `--check-keys` mode. It captures
the actual bytes on the consuming Space, not a path to reopen. The
[recorder](../../scripts/native_slot_history.py) checks those bytes and
the observed responder codes, not just the requested key script.
The input log belongs to the test capture, not the installed application
or the provider stream. Keep the initial P6, the bundle YIR and a copy
of the capture if running the [reader](../../tools/nuis/examples/reload_replay.rs)
independently:

```sh
cargo run --locked -p nuis --example reload_replay -- \
  "$BUNDLE/ns_nova_image_showcase.yir" "$INPUT_PPM" \
  "$CAPTURES/nuis.runtime.provider-result-stream.toml" "$CAPTURES" --recorded-inputs
```

The capture includes the stream and six payloads, `installed-0.rgba`
through `installed-5.rgba`, `responder-keys.txt`, `replacement-8.bin` and
`replacements.tsv`. Each tab-separated row gives the event number, byte
count and FNV-1a-64 identity. Events must increase and name a Space.
Three columns require one presentation. A fourth column, the literal
`no-frame`, records an observed [refusal](#replaying-a-refused-replacement).
The reader checks the bounded snapshots before opening the session.
The [shared delivery path](../../crates/yir-runtime-host/src/application_session.rs)
keeps a replacement only after one presentation and successful delivery.
This is synchronous input binding, not an asynchronous lifetime guarantee.

Move the portrait away before replay. With `--recorded-keys` alone the
old document reaches the fifth dispatch; reject before delivery. Swap
only the keys between the captures while retaining their attachments:
the first five deliveries must match, then the storage binding must fail.
Neither mismatch may print `finished` or modify the recording. Reopen with
the matching inputs and reproduce all six ticks without a live provider.

**Three-build check, Apple M2, 2026-12-23.** Stage0, gen1 and gen2 each
compiled the showcase with slots 11/7. Each standalone application
recorded both paths on two input pairs. The 12 live windows closed once
each at `Finish(6)`. All 72 completion ticks were distinct. For the
standard pair, the last three physical completion ticks were:

| Recorder | Edit before frame 4 | Frame 4 | Frame 5 | Frame 6 |
| --- | --- | ---: | ---: | ---: |
| stage0 | U | `8812783619514` | `8812784214832` | `8812784818975` |
| stage0 | F | `8813208138090` | `8813209628621` | `8813211237393` |
| gen1 | U | `8815843550040` | `8815844090477` | `8815844642337` |
| gen1 | F | `8815446802806` | `8815447581069` | `8815448241550` |
| gen2 | U | `8818346256311` | `8818346884333` | `8818347482887` |
| gen2 | F | `8818787015758` | `8818787628587` | `8818788222261` |

| Standard pair | Slot 7 upload | Installed RGBA8 |
| --- | --- | --- |
| Frame 4, both paths | `0x2c18bdcae7e65451` | `0x507f2dfc525ceee4` |
| Frame 5, both paths; frame 6 if frame 4 used U | `0x708a9548f059f2dd` | `0x2ebd665697fa52b7` |
| Frame 6 if frame 4 used F | `0x56ed83e75a7df6d5` | `0x041cad69f54fe77f` |

The measured portrait attachment was `8 / 54977 / 0xc9861568af71d652`.
Slot 11 stayed at `0xef2d37299df759e5` throughout the gray draws. Each
installed frame matched its published payload byte for byte, and every
save matched the RGB bytes from the sixth assignment.

For a control where the readback cannot distinguish the documents, split
each row at `floor(width / 2)`. Use RGB (150, 0, 0) and (0, 77, 0) in
the landscape, (121, 0, 77) and (0, 48, 150) in the portrait. All four
colors have the same weighted luma. Frames 2 through 6 all produced
`0x20d9812348c4a177`, yet the portrait uploads were `0x7c06e59a586e1425`
and `0x73e9a5b8a2b71425`, distinct from both landscape orientations.

The same offline runtime read each recording with all three builds'
byte-identical YIR. All 36 matching runs reproduced exactly six deliveries
and their original clocks. All 36 key-only runs stopped after four;
all 36 crossed-key runs stopped after five, even on equal-luma images.

**Separate installation recovery check.** The full gate paired stage0
with gen1, then stage0 with gen2. Each of the four restored applications
ran both paths on the standard input. All eight sessions matched the
uploads and pixels above, closed once at `Finish(6)` and replayed their
own six ticks. These 48 ticks and the 72 from the independent recordings
were all distinct. The gate also verified all 30 frontend components;
the candidates still use the shared lowering and runtime.

**Sixth-frame controls.** In private copies of each stream, give frame 6
the completion tick of frame 4 or 5 and recompute the stream checksum.
All 24 runs rejected the stale clock after exactly five deliveries.
Restoring the original stream restored all six ticks. Omitting only the
final U still worked on the consumed-undo path but failed after five
deliveries on the second-flip path. Reattaching the same portrait on the
last Space preserved both results. A changed, unsampled byte in the
snapshot with the original manifest failed before open. A correctly
identified landscape in place of the portrait failed after frame 4.

### Replaying a Refused Replacement

Repeat both histories above through the first portrait presentation.
Then stage the original landscape **without its last RGB byte**. Deliver
all 54,976 declared bytes on Space. The transport succeeds. PixelMagic
rejects the incomplete image in the Nuis callback; this is not a short
read on the wire, a provider failure or an instruction to skip an event.

| Event | Input | What the window must observe |
| ---: | --- | --- |
| 8 | Space with the valid portrait | Fifth assignment, portrait gray |
| 9 | Space with the truncated landscape | No frame. Save the still displayed fifth assignment now, before U. |
| 10 | U | No frame. Consume only the edit still available on the second-flip path. |
| 11 | Space without an attachment | Sixth assignment, portrait gray or mirrored portrait gray, with its own completion |
| 12 | Close | One `Finish(6)` and one `Closed(6)`, no seventh draw |

The [Nuis state test](../../tools/nuisc/tests/ns_nova_application_session/reload_history.rs)
checks rejection both before and after accepting the portrait. It reads
the candidate during the callback, then checks the accepted input's first
and last sample, the full committed state, the undo slot and the previous
completion witnesses. The [stream test](../../crates/yir-runtime-host/src/native_application_session/event_stream_commit_tests.rs)
also checks that an attempted counter change on the refused event is
discarded, while the following ordinary edit can commit without a frame.

The test capture keeps both snapshots, including `replacement-9.bin`.
For the standard pair the log contains these two tab-separated rows:

```text
8	54977	0xc9861568af71d652
9	54976	0xf9ca5adc17699f0c	no-frame
```

The marker is an expectation, not a replay command. The reader calls
`deliver_input_event` with the captured bytes. It emits
`replacement-no-frame 9 5` between frames 4 and 5 (zero-based) only if
no frame appeared and both state and completion witnesses stayed equal.
The next draw must consume the sixth recorded result, not a synthetic
completion for the refusal. Missing or changed bytes fail before open.

Before opening a recorded-input session, require an installed image for
the initial render and each Space except explicit refusals. Omitting the
whole refusal row or just its marker would otherwise request seven draws
from six captures. On the undo path the next two draws look identical:
the bad Space could spend the last result and fail only on the next key.
The full log must now fail **before any delivery**. This is a lower bound,
not permission to drop an event or ignore an unconsumed provider result.

Two controls exercise the callback rather than this count check. Mark the
valid portrait as refused: fail after four deliveries. Or end the log on
the bad Space and remove its marker: the six expected images exist, but
the callback supplies no sixth frame. Fail after five. Neither control
may print `finished`.

**Apple M2, 2026-12-23.** Stage0, gen1 and gen2 each built and restored
their own 11/7 application. Both edit histories ran on both the standard
and equal-luma input pairs: 12 live windows, each with one connection,
six dispatches, six releases and one `Finish(6)`. All 72 Metal completion
ticks were distinct. Saving immediately after rejection reproduced the
fifth image in all 12 windows. The sixth frame matched the corresponding
uninterrupted history:

| Input pair | Edit before frame 4 | Slot 7 on frame 6 | Installed RGBA on frame 6 |
| --- | --- | --- | --- |
| Standard | U | `0x708a9548f059f2dd` | `0x2ebd665697fa52b7` |
| Standard | F | `0x56ed83e75a7df6d5` | `0x041cad69f54fe77f` |
| Equal luma | U | `0x7c06e59a586e1425` | `0x20d9812348c4a177` |
| Equal luma | F | `0x73e9a5b8a2b71425` | `0x20d9812348c4a177` |

With both attachment paths moved away, the shared replay reader ran
each capture against all three independently compiled YIR files. All
36 matching replays preserved the six recorded ticks. Key-only replay
stopped after four deliveries; crossing the histories stopped after the
fifth and its no-frame acknowledgement. The last two rows show why the
upload must be checked even when presentation bytes are identical.
Offline replay reads the committed results; it does not dispatch Metal.

Separately, the paired recovery gate above ran stage0 beside gen1 and
again beside gen2. Each of those four windows recorded both histories
with and without the bad input. In the eight refusal sessions, event 9
retained assignment 5 and all six draws matched their clean controls.
Their 48 physical ticks were distinct from each other and from the 72 in
the independent matrix. The gate compared content across builds and
checked clocks within each recording, not against another window's time.

Run the input, queue and state checks without a GPU:

```sh
cargo test --locked -p nuis --example reload_replay
cargo test --locked -p yir-runtime-host --lib -- replay_document_history replacement_redraw refused_redraw
cargo test --locked -p nuisc --test ns_nova_application_session reload_history
python3 -B -m unittest discover -s scripts/tests -p 'test_native_slot_documents.py'
```

### Third Document After Refusal

Run `bash scripts/check-frontend-generations.sh --showcase-reload-replay-live`
on a Metal host. Keep the same window, connection and edit history
throughout each recording. The first four draws follow the [two histories](#same-frame-different-history):
color, gray, mirrored gray, then gray via U or a second F. Both paths now
look the same. The second F leaves a mirror to undo; U does not.

| Event | Input | Delivered so far | Required effect |
| --- | --- | ---: | --- |
| 8 | Space with portrait | 5 | Commit the 93x197 document. |
| 9 | Space with truncated landscape | 5 | Reject it. Save and verify the still-installed fifth image. |
| 10 | Space with third P6 | 6 | Sample the new document, not the previous portrait. |
| 11 | U | 6 | Consume the remaining edit if present. No draw. |
| 12 | Space, no attachment | 7 | Sample the third image again. Mirror it only on the second-F path. |
| 13 | Close | 7 | One `Finish(7)`, one close acknowledgement. |

The two valid replacements have equal dimensions and byte lengths.
For the standard input the second portrait uses the same RGB generator
with each byte XORed by `0xa5`. The [capture](../../scripts/native_slot_history.py)
appends `10`, `54977` and `0x9262d06aa27ea55b` as the third row of
`replacements.tsv`. Event 9 keeps its own bytes and `no-frame` marker.
On draw 6 only storage changes. Grayscale remains enabled in uniform 11.
The 32x24 upload on binding 7, not just the 160x120 readback, must match
the third document. Neither orientation of either earlier image is valid.

**Apple M2, 2026-12-23.** Independent stage0, gen1 and gen2 builds each
ran both histories on ordinary and equal-luma inputs. The twelve sessions
produced 84 distinct physical completion ticks and 84 upload releases.
Each retained save matched frame 5, and all seven installed frames per
session matched their provider payloads. In the equal-luma control the
third image uses RGB (92, 0, 154) and (63, 0, 231) on its left and right.

| Input | Orientation | Slot 7 upload | Installed RGBA |
| --- | --- | --- | --- |
| Standard | Upright | `0x08336ad9744be22d` | `0xb4c12528d69bfd68` |
| Standard | Mirrored | `0x62d21268761daacd` | `0x18b13aecc3fe5140` |
| Equal luma | Upright | `0xde8eab2ec2ed7425` | `0x20d9812348c4a177` |
| Equal luma | Mirrored | `0xf6f4f023e8447425` | `0x20d9812348c4a177` |

After moving all three attachment paths, the shared reader replayed
the captured inputs against each of the three YIR builds. All 36 runs
reproduced their original seven ticks and the refusal. Replaying keys
alone stops after four frames. Dropping just the third attachment or
substituting the earlier portrait with its **correct** identity stops
after five frames and `replacement-no-frame 9 5`. Swapping just the keys
stops after six, even on identical gray pixels. None may print `finished`.
The [queue tests](../../crates/yir-runtime-host/src/provider_result_draw_tests.rs)
separately reject stale sixth or seventh clocks and verify that a wrong
upload leaves the next recorded result unconsumed. Offline replay never
dispatches a new Metal draw.

The same 12 sessions were recorded again with the [function head reader](nuis-bootstrap-frontend-components.md#function-heads)
in the candidates. On private copies of each result stream, replacing
completion 6 with 5, or 7 with 5 or 6, and recomputing the stream checksum
stopped the reader after 5, 6 and 6 deliveries respectively. All 36
controls reported a stale clock, not a checksum error. Replaying the
untouched streams then delivered all seven frames in each case.

The two paired runs of the generation gate independently recorded
eight seven-frame sessions (stage0 and one candidate, both histories,
twice). Their 56 completion ticks were distinct from each other and
from the 84 above. Count physical completions only: replay must return
the recorded ticks, not manufacture another set.

## Regression Coverage

Tests cover retained identities, streaming bytes/permissions, injected partial
write cleanup, missing sources, directory/symlink rejection, complete old/new
reader views, non-executable writes, UTF-8 names and near-limit names. The native
cache regression executes six alternating restorations with exact exit codes,
without retry.

A frontdoor workflow launches a session, restores its cache, removes the source
and project manifest, then materializes and launches the standalone artifact
four times at the same path. Replacements require fresh identities, byte-exact
binaries, complete matching session states and no staging-file leftovers. A
symlink destination must not modify its referent.

Scalar-alias tests retain variant, phase and input diagnostics. Abnormal
`SIGKILL` records binary SHA-256, file identity and a failure-only macOS signature
check. Explicit `NUIS_NATIVE_WORKFLOW_KEEP_FAILED=1` retains a failed test fixture;
default/successful tests clean up. Arithmetic negative tests require exactly
the open state and cannot accept host `SIGKILL` as expected failure evidence.

The local checkpoint passed 140 artifact-library unit tests (10 publication
tests), six compiler-cache tests, four source-free workflow tests, 26 tensor
tests and one host-path policy test: 177 selected tests, excluding reruns.
The rebuilt CLI reports 1693 clean drift checks and clean coverage, hierarchy
and lineage. All 49 changed/new text files pass UTF-8 and file-size limits;
2992 local documentation links resolve. This is not a full-workspace run.

Run sequentially from the repository root:

```sh
CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1 cargo test --locked -j1 -p nuis-artifact --lib -- --test-threads=1 --quiet
CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1 cargo test --locked -j1 -p nuisc --lib -- cache:: aot_application_bundle::tests::render_assets --test-threads=1 --quiet
CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1 cargo test --locked -j1 -p nuis --test native_session_workflow -- rejected_render_upgrade native_cache_and_repeated_materialization native_scalar_alias_copies native_post_loop_snapshots native_full_width_nested_returns --test-threads=1 --quiet
```

These are local host checks, not fresh Linux/Windows certification. The repair
does not widen callback signatures, proof budgets or the persistent-session
score; see the [scalar loop proof](nuis-native-scalar-loop-snapshots-v1.md).
