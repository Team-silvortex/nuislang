"""Close a strict reload window with its in-memory crop redraw at the provider barrier."""
import mmap
import os
from pathlib import Path
import re
import struct
import subprocess
import sys

from native_preview_pixels import (
    check_preview_bindings, check_provider_frames, fnv1a64, pixels, ppm, preview_result, source_upload,
)


# ReplyTap emits these markers only after checking both Metal readbacks
# against this lane's successful run and observing an advancing fence.
CASES = {
    "complete": ("upload", 0, None),
    "refuse": ("upload", 83, None),
    "adapter": ("adapter", 83, None),
    "output": ("output", 83, None),
    "sealed": ("sealed", 83, None),
    "host": ("host", 83, None),
    "lost-close": ("lost-close", 83, None),
    "interrupt": ("truncated", 87, ["Truncated", "1"]),
    "malformed": ("malformed", 88, ["Malformed"]),
    "stale": ("stale", 88, ["Stale"]),
}
HOST_CASES = ("host", "lost-close")
UNPUBLISHED = ("output", "sealed", *HOST_CASES)


def changed_pixel_hash(rgba):
    changed = bytearray(rgba)
    changed[-4] ^= 1  # Low bit of the last pixel's red channel, not its alpha.
    return fnv1a64(changed)


def received_hashes(rgba):
    # Reconstruct the transferred NUISPFD1 packet independently. Keep its
    # original seal; the receiving probe flips only the last payload bit.
    page = mmap.PAGESIZE
    size = (len(rgba) + page - 1) // page * page
    seal = fnv1a64(rgba)
    header = struct.pack("<8sIIQQQQQ", b"NUISPFD1", 1, page, 0, page, len(rgba), size, int(seal, 16))
    packet = header.ljust(page, b"\0")
    changed = rgba[:-1] + bytes([rgba[-1] ^ 1])
    return [seal, fnv1a64(changed), fnv1a64(packet + rgba.ljust(size, b"\0")),
            fnv1a64(packet + changed.ljust(size, b"\0"))]


def check_fence(fence, last_tick):
    tick = re.fullmatch(r"nuis-yir-provider-physical-completion-v1\|shader\.clock\.frame\.v1\|"
                        r"apple\.mach-continuous\.v1\|metal\.command-buffer\.completed\|([1-9]\d*)", fence)
    assert tick and int(tick[1]) > last_tick, (last_tick, fence)
    return int(tick[1])


def check_held_bindings(work, outcome, views):
    """Return encoded frames and the last physical tick, which need not be a frame."""
    replies = [row.split("\t") for row in (work / "provider-replies.tsv").read_text().splitlines()]
    hello, *replies = replies
    assert len(hello) == 6 and hello[0] == "hello" and hello[2:4] == ["shader", "draw_instanced"], hello
    assert {p.name for p in work.glob("dispatch-*.txt")} == {"dispatch-0.txt", "dispatch-1.txt"}
    assert len(views) == 2 and views[0][2] != views[1][2]
    last_tick = 0
    frames = []
    for i, (rgba, _, digest) in enumerate(views):
        *target, wire = (work / f"dispatch-{i}.txt").read_text().splitlines()
        assert target == hello[1:], (i, target, hello)
        storage, uniform = check_preview_bindings(wire, digest)
        refused = i == 1 and outcome == "refuse"
        # A refusal has no frame echo. Check the entire request independently,
        # including the deliberate over-budget count in the Nuis variant.
        assert wire.split("|") == [
            "nuis-shader-fragment-uniform-storage-v1", "height:u64:120",
            f"instance_count:u64:{258 if refused else 1}", "vertex_count:u64:3",
            "width:u64:160", uniform, storage,
        ], (i, wire)
        if refused:
            assert replies == [["unprepared", "1"], ["rejected", "1", "Dispatch", "Execution"]], replies
            return frames, last_tick
        if i == 1 and outcome == "adapter":
            # The runner reads the storage packet before looking up the stage.
            # Its error, the Nuis worker's exit and last-reference release are
            # independent observations. None of them is a GPU completion.
            assert replies == [
                ["worker-exit", "1", "process-adapter", "-5", "5", "missing-entry"],
                ["released", "1", "3072", digest],
                ["rejected", "1", "Dispatch", "Execution"],
            ], replies
            return frames, last_tick
        if i == 1 and outcome in UNPUBLISHED:
            # A private device fence proves completion, not publication. The
            # failed output must match the selected pixels, not just its size.
            if outcome in HOST_CASES:
                assert replies and replies.pop(0) == ["received-mismatch", "1", *received_hashes(rgba)], replies
                cleanup = [["host-retired", "1", "packet-hash"]]
            elif outcome == "sealed":
                assert replies and replies.pop(0) == [
                    "sealed-mismatch", "1", fnv1a64(rgba), changed_pixel_hash(rgba)
                ], replies
                cleanup = [["discarded-output", "1", "1"],
                           ["worker-exit", "1", "process-adapter", "-7", "5", "sealed-pixel"]]
            else:
                cleanup = [["discarded-output", "1", "1"],
                           ["worker-exit", "1", "process-adapter", "-5", "5", "output-seal"]]
            assert replies and len(replies[0]) == 5, replies
            *unpublished, fence = replies.pop(0)
            assert unpublished == ["unpublished", "1", str(len(rgba)), fnv1a64(rgba)], unpublished
            last_tick = check_fence(fence, last_tick)
            if outcome == "lost-close":
                assert replies and len(replies[0]) == 4, replies
                *event, elapsed = replies.pop(0)
                assert event == ["lost-close", "2", "reaped"], event
                assert elapsed.isdecimal() and int(elapsed) < 3000, elapsed
            assert replies == cleanup + [
                ["released", "1", "3072", digest],
                ["rejected", "1", "Dispatch", "Execution"],
            ], replies
            return frames, last_tick
        assert replies and replies[0] == ["released", str(i), "3072", digest], (i, replies)
        replies.pop(0)
        assert replies and len(replies[0]) == 7, (i, replies)
        kind, seq, request_id, provider, echoed, payload, fence = replies.pop(0)
        assert [kind, seq, provider] == ["frame", str(i), "metal:apple-silicon-gpu"]
        assert request_id and (not frames or frames[0][0] == request_id), request_id
        assert echoed == wire and payload == fnv1a64(rgba), (i, echoed, payload)
        last_tick = check_fence(fence, last_tick)
        frames.append((request_id, fence))
    if outcome == "complete":
        assert replies == [["closed", "2"]], replies
    else:
        assert replies and replies.pop(0) == ["fault", "1", *CASES[outcome][2]], outcome
        # A short write fails dispatch 1. After a complete but invalid reply
        # the client disconnects instead of sending the next request (2).
        # The provider's best-effort diagnostic is not an execution refusal.
        exchange = ["1", "Dispatch"] if outcome == "interrupt" else ["2", "Receive"]
        assert replies in ([], [["rejected", *exchange, "Exchange"]]), replies
    return frames, last_tick


def check_reopen(scratch, lane, bundle, probe, previous_tick, outcome):
    suffix = {"adapter": "adapter-reopen", "output": "output-reopen",
              "sealed": "sealed-reopen", "host": "host-reopen",
              "lost-close": "lost-close-reopen", "stale": "reopen"}[outcome]
    work = scratch / f"{lane}-apply-{suffix}"
    work.mkdir()
    # Both the staged and panned rectangles still fit, so a dimension clamp
    # cannot accidentally clear a selection inherited from the failed run.
    width, height = 197, 119
    source = pixels(width, height)
    original = work / "landscape.ppm"
    original.write_bytes(ppm(width, height, source))
    upload = source_upload(source, width, 0, 0, width, height)
    full = preview_result(upload, threshold=False)
    selection = work / "selection.ppm"
    run = subprocess.run([
        scratch / "NativeWindow", probe, bundle, "160,120", "--registration", "reload",
        "--input-file", original, "--require-initial-frame", "--capture-installed", work / "installed.rgba",
        "--save-to", work / "saved.ppm", "--check-keys", f"export:{selection}", "save",
    ], cwd=work, capture_output=True, text=True, timeout=240,
        env=dict(os.environ, NUIS_TEST_WINDOW_WIRE="capture-upload", NUIS_TEST_BATCH_UPLOAD_DIR=str(work),
                 NUIS_TRACE_PROVIDER_REQUESTS="1"))
    assert run.returncode == 0, run.stdout + run.stderr
    assert re.findall(r"^nuis: provider_request=(.*)$", run.stderr, re.M) == [
        "connect", "dispatch:0", "finish:1"], run.stderr
    assert run.stderr.splitlines().count("nuis: native_session_completed=1") == 1, run.stderr
    assert run.stdout.splitlines() == [
        "ack=0 no-frame assignments=0",
        f"ack=1 frame=160x120 rgba8={int(fnv1a64(full[0]), 16):x} assignments=1",
        "source-export=no-selection assignments=1",
        "saved-presented assignment=1",
        "ack=3 no-frame assignments=1",
        "native-window-finished assignments=1",
    ], run.stdout
    (work / "acks").write_text(run.stdout)
    assert not selection.exists()
    assert (work / "slot3-0.rgba").read_bytes() == upload
    assert (work / "installed.rgba").read_bytes() == full[0]
    assert (work / "saved.ppm").read_bytes() == full[1]
    tick = check_provider_frames(bundle, [full], previous_tick, color_bindings=True, capture_dir=work)
    for name in ("nuis.runtime.provider-result.0000.bin", "nuis.runtime.provider-result-stream.toml"):
        (bundle / name).rename(work / name)
    print(f"strict-apply-{suffix}: {lane} {width}x{height} slot 3 {full[2]}, clock {previous_tick} -> {tick}; "
          "no selection, one installation, one save, Finish(1)", flush=True)


def check(scratch, lane, bundle, probe, outcome):
    delivery, status, mutation = CASES[outcome]
    controls = scratch / f"{lane}-apply-close"
    work = controls if outcome in ("complete", "refuse") else scratch / f"{lane}-apply-{outcome}"
    work.mkdir()
    assert not list(bundle.glob("nuis.runtime.provider-result*")), "expected no stale provider outputs"
    source = pixels(63, 141)
    original = work / "original.ppm"
    original.write_bytes(ppm(63, 141, source))
    uploads = [source_upload(source, 63, *rect)
               for rect in [(0, 0, 63, 141), (17, 34, 30, 71), (16, 34, 30, 71)]]
    assert len(set(uploads)) == 3
    full, selected = [preview_result(upload, threshold=False) for upload in uploads[:2]]
    run = subprocess.run([
        scratch / "NativeWindow", probe, bundle, "160,120", "--registration", "reload",
        "--input-file", original, "--require-initial-frame", "--capture-installed", work / "installed.rgba",
        "--capture-drained", work / "drained.rgba", "--save-to", work / "pending.ppm",
        "--check-apply-close", "C:8", "2:19", "3:20", "5:23", "8:28", "stage-selection", "1:18",
    ], cwd=work, capture_output=True, text=True, timeout=240,
        env=dict(os.environ, NUIS_TEST_WINDOW_WIRE=f"hold-capture-{delivery}", NUIS_TEST_WINDOW_BARRIER=str(work),
                 NUIS_TEST_WINDOW_CONTROLS=str(controls), NUIS_TRACE_PROVIDER_REQUESTS="1"))
    assert run.returncode == status, (lane, outcome, run.returncode, run.stdout, run.stderr)
    assert (work / "received").is_file() and (work / "closing").is_file()
    instances = 258 if outcome == "refuse" else 1
    assert re.findall(r"^window probe.*$", run.stderr, re.M) == [
        f"window probe: released dispatch 1 instance_count={instances}"], run.stderr
    requests = ["connect", "dispatch:0", "dispatch:1"]
    if not status:
        requests.append("finish:2")
    assert re.findall(r"^nuis: provider_request=(.*)$", run.stderr, re.M) == requests, run.stderr
    # Check the actual input even when no result stream can be published.
    for seq, expected in enumerate(uploads[:2]):
        assert (work / f"slot3-{seq}.rgba").read_bytes() == expected, (lane, seq)
    frames, last_tick = check_held_bindings(work, outcome, [full, selected])

    acks = ["ack=0 no-frame assignments=0",
            f"ack=1 frame=160x120 rgba8={int(fnv1a64(full[0]), 16):x} assignments=1"]
    for seq, key in enumerate("C2358", 2):
        acks.extend([f"responder-key={ord(key)}", f"ack={seq} no-frame assignments=1"])
    acks.extend(["ack=7 no-frame assignments=1", "responder-key=49", "ack=8 no-frame assignments=1",
                 "responder-key=32", "saved-presented assignment=1", "responder-key=32",
                 "close-requested outstanding=event"])
    if not status:
        acks.extend(["ack=9 drained=160x120 assignments=1", "ack=10 no-frame assignments=1"])
    acks.extend(["retained-first-pixels bytes=76800", "retained-first-image assignments=1"])
    acks.append(f"native-window-failed missing-ack child-status={status} assignments=1" if status else
                "native-window-finished assignments=1")
    assert run.stdout.splitlines() == acks, run.stdout
    (work / "acks").write_text(run.stdout)
    assert (work / "pending.ppm").read_bytes() == full[1]
    assert (work / "installed.rgba").read_bytes() == full[0]
    if status:
        if outcome == "refuse":
            assert "Metal unbound draw count exceeds admitted vertex/instance budget" in run.stderr, run.stderr
        if outcome == "adapter" or outcome in UNPUBLISHED:
            assert "provider cleanup failed" not in run.stderr, run.stderr
            assert len(frames) == 1
        if outcome in HOST_CASES:
            cause = "received inherited-fd carrier packet hash mismatch; worker retirement failed:"
            assert run.stderr.count(cause) == int(outcome == "lost-close"), run.stderr
        assert "nuis: native_session_completed=" not in run.stderr
        assert not (work / "drained.rgba").exists()
        assert not list(bundle.glob("nuis.runtime.provider-result*"))
        case = "reject" if outcome == "refuse" else outcome
        print(f"strict-apply-{case}: {lane} slot 3 {selected[2]} at (17,34); {requests}; "
              f"{mutation[0] if mutation else 'Rejected(Execution)'} exit {status}, retained original, "
              "no drain, close ack or Finish", flush=True)
        if outcome == "sealed":
            print(f"strict-apply-sealed-mismatch: {lane} declared=stored={fnv1a64(selected[0])} "
                  f"actual={changed_pixel_hash(selected[0])}, process-adapter -7", flush=True)
        if outcome in HOST_CASES:
            original, changed, expected, actual = received_hashes(selected[0])
            print(f"strict-apply-host-mismatch: {lane} pixels {original} -> {changed}, packet "
                  f"{expected} -> {actual}; receiver released output and retired worker", flush=True)
        if outcome == "lost-close":
            rows = (work / "provider-replies.tsv").read_text().splitlines()
            elapsed = next(line.split("\t")[-1] for line in rows if line.startswith("lost-close\t"))
            print(f"strict-apply-retirement: {lane} one lost close 2; worker reaped in {elapsed} ms", flush=True)
        if outcome in UNPUBLISHED:
            print(f"strict-apply-unpublished: {lane} {len(selected[0])} bytes {fnv1a64(selected[0])}, "
                  f"clock {frames[0][1].split('|')[-1]} -> {last_tick}; discarded one output", flush=True)
        if outcome in ("stale", "adapter") or outcome in UNPUBLISHED:
            check_reopen(scratch, lane, bundle, probe, last_tick, outcome)
        return
    assert (work / "drained.rgba").read_bytes() == selected[0]
    check_provider_frames(bundle, [full, selected], color_bindings=True, capture_dir=work)
    stream = (bundle / "nuis.runtime.provider-result-stream.toml").read_text().split("[[frame]]\n")[1:]
    for record, (request_id, fence) in zip(stream, frames):
        assert f'request_id = "{request_id}"' in record.splitlines()
        assert f'completion_wire = "{fence}"' in record.splitlines()
    # Reopen the unchanged bundle without letting old results mask a failed launch.
    for name in ("nuis.runtime.provider-result.0000.bin", "nuis.runtime.provider-result.0001.bin",
                 "nuis.runtime.provider-result-stream.toml"):
        (bundle / name).rename(controls / name)
    print(f"strict-apply-close: {lane} saved and retained the full view; drained 30x71 at (17,34), "
          "one installation, one close, Finish(2)", flush=True)


if __name__ == "__main__":
    if not __debug__:
        sys.exit("the live evidence check requires Python assertions")
    scratch, lane, bundle, probe, outcome = sys.argv[1:]
    check(Path(scratch).resolve(), lane, Path(bundle).resolve(), Path(probe).resolve(), outcome)
