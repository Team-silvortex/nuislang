"""Close a strict reload window with its in-memory crop redraw at the provider barrier."""
import os
from pathlib import Path
import re
import subprocess
import sys

from native_preview_pixels import check_provider_frames, fnv1a64, pixels, ppm, preview_result, source_upload


def check(scratch, lane, bundle, probe):
    work = scratch / f"{lane}-apply-close"
    work.mkdir()
    assert not list(bundle.glob("nuis.runtime.provider-result*")), "expected no stale provider outputs"
    source = pixels(63, 141)
    original = work / "original.ppm"
    original.write_bytes(ppm(63, 141, source))
    full, selected, neighbor = [
        preview_result(source_upload(source, 63, *rect), threshold=False)
        for rect in [(0, 0, 63, 141), (17, 34, 30, 71), (16, 34, 30, 71)]]
    assert len({view[2] for view in (full, selected, neighbor)}) == 3
    run = subprocess.run([
        scratch / "NativeWindow", probe, bundle, "160,120", "--registration", "reload",
        "--input-file", original, "--require-initial-frame", "--capture-installed", work / "installed.rgba",
        "--capture-drained", work / "drained.rgba", "--save-to", work / "pending.ppm",
        "--check-apply-close", "C:8", "2:19", "3:20", "5:23", "8:28", "stage-selection", "1:18",
    ], cwd=work, capture_output=True, text=True, timeout=240,
        env=dict(os.environ, NUIS_TEST_WINDOW_WIRE="hold-dispatch", NUIS_TEST_WINDOW_BARRIER=str(work),
                 NUIS_TRACE_PROVIDER_REQUESTS="1"))
    assert run.returncode == 0, run.stdout + run.stderr
    assert (work / "received").is_file() and (work / "closing").is_file()
    assert run.stderr.splitlines().count("window probe: released dispatch 1 instance_count=1") == 1, run.stderr
    assert re.findall(r"^nuis: provider_request=(.*)$", run.stderr, re.M) == [
        "connect", "dispatch:0", "dispatch:1", "finish:2"], run.stderr

    acks = ["ack=0 no-frame assignments=0",
            f"ack=1 frame=160x120 rgba8={int(fnv1a64(full[0]), 16):x} assignments=1"]
    for seq, key in enumerate("C2358", 2):
        acks.extend([f"responder-key={ord(key)}", f"ack={seq} no-frame assignments=1"])
    acks.extend(["ack=7 no-frame assignments=1", "responder-key=49", "ack=8 no-frame assignments=1",
                 "responder-key=32", "saved-presented assignment=1", "responder-key=32",
                 "close-requested outstanding=event", "ack=9 drained=160x120 assignments=1",
                 "ack=10 no-frame assignments=1", "retained-first-pixels bytes=76800",
                 "retained-first-image assignments=1", "native-window-finished assignments=1"])
    assert run.stdout.splitlines() == acks, run.stdout
    assert (work / "pending.ppm").read_bytes() == full[1]
    assert (work / "installed.rgba").read_bytes() == full[0]
    assert (work / "drained.rgba").read_bytes() == selected[0]
    check_provider_frames(bundle, [full, selected])
    print(f"strict-apply-close: {lane} saved and retained the full view; drained 30x71 at (17,34), "
          "one installation, one close, Finish(2)", flush=True)


if __name__ == "__main__":
    if not __debug__:
        sys.exit("the live evidence check requires Python assertions")
    scratch, lane, bundle, probe = sys.argv[1:]
    check(Path(scratch).resolve(), lane, Path(bundle).resolve(), Path(probe).resolve())
