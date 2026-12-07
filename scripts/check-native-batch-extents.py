"""Check full/cropped/full native document delivery against source-coordinate oracles."""
import os
from pathlib import Path
import re
import struct
import subprocess
import sys


def pixels(width, height):
    return bytes(channel for y in range(height) for x in range(width)
                 for channel in ((x + width) % 256, (3 * y + height) % 256, (7 * x + 5 * y) % 256))


def ppm(width, height, rgb):
    return f"P6\n{width} {height}\n255\n".encode() + rgb


def oracle(src, stride, x0, y0, span):
    upload, rgba, rgb = bytearray(), bytearray(), bytearray()
    for row in range(24):
        line = bytearray()
        for col in range(32):
            pos = 3 * (stride * (y0 + row * span // 32) + x0 + col * span // 32)
            sample = src[pos:pos + 3]
            upload.extend(sample + b"\xff")
            r, g, b = (255 - c for c in sample)
            value = 255 if (77 * r + 150 * g + 29 * b + 128) // 256 >= 129 else 0
            line.extend(bytes((value, value, value, 213 if row == col == 0 else 255)) * 5)
        rgba.extend(line * 5)
        rgb.extend(b"".join(line[i:i + 3] for i in range(0, len(line), 4)) * 5)
    h = 0xcbf29ce484222325
    for byte in upload:
        h = ((h ^ byte) * 0x100000001b3) & 0xffffffffffffffff
    return (rgba, ppm(160, 120, rgb), f"0x{h:016x}")


def run_lane(launcher, bundle, directory, events):
    directory.mkdir()
    args = [launcher, "run-artifact", bundle, "--native-session", "batch", "--open-args", "2,56,30"]
    draws = []
    for command, source, expected in events:
        output = None
        if source is not None:
            output = directory / f"view-{len(draws)}.ppm"
            args.extend(["--event-file", source, "--event-frame-output", output])
        args.extend(["--event-command", command])
        if expected is not None:
            draws.append((expected, output))
    run = subprocess.run(args + ["--close-args", "0,0"], capture_output=True, text=True,
                         env=dict(os.environ, NUIS_TRACE_PROVIDER_REQUESTS="1"), timeout=240)
    assert run.returncode == 0, run.stderr
    count = len(draws)
    assert f"native_draw_provider_invocations: {count}" in run.stdout, run.stdout
    assert re.findall(r"^nuis: provider_request=(.*)$", run.stderr, re.M) == [
        "connect", *(f"dispatch:{i}" for i in range(count)), f"finish:{count}"], run.stderr
    # Tie presentations to individual callbacks; a correct total alone could
    # hide an eager edit draw followed by a skipped render.
    frames = 0
    deliveries = []
    for line in run.stderr.splitlines():
        if line.startswith("nuis: native_session_frame="):
            frames += 1
        elif line.startswith("nuis: native_session_state=event:"):
            deliveries.append(frames)
            frames = 0
    assert deliveries == [int(cmd == "render") for cmd, _, _ in events] and frames == 0, deliveries
    stream = (bundle / "nuis.runtime.provider-result-stream.toml").read_text()
    calls = re.findall(r'^\s*dispatch_arguments = "([^"]+)"', stream, re.M)
    assert len(calls) == count, calls
    uniform = struct.pack("<4f", 4109, 266 + 32768 + 65536 * 129, 134, 0).hex()
    for i, ((rgba, result, upload), output) in enumerate(draws):
        assert (bundle / f"nuis.runtime.provider-result.{i:04}.bin").read_bytes() == rgba, (directory.name, i, "Metal RGBA")
        if output is not None:
            assert output.read_bytes() == result, (directory.name, i, "exported P6")
        fields = calls[i].split("|")
        assert f"fragment.storage.3:immutable-upload-le:u32:768:3072:{upload}" in fields, calls[i]
        assert any(re.fullmatch(r"fragment\.uniform\.2:immutable-le:f32:4:[^:]+:" + uniform, f)
                   for f in fields), calls[i]


def main():
    launcher, stage0, candidate, work = map(Path, sys.argv[1:])
    full, compact = pixels(160, 120), pixels(80, 60)
    a, b = work / "full.ppm", work / "compact.ppm"
    a.write_bytes(ppm(160, 120, full))
    b.write_bytes(ppm(80, 60, compact))
    initial, small, entire, centered = expected = [
        oracle(full, 160, 56, 30, 80), oracle(compact, 80, 0, 0, 80),
        oracle(full, 160, 0, 0, 160), oracle(full, 160, 40, 30, 80)]
    assert len({view[1] for view in expected}) == len({view[2] for view in expected}) == 4
    events = [("threshold=129", None, None), ("render", a, initial), ("render", b, small),
              ("zoom=2", None, None), ("render", None, small),  # compact stays full
              ("render", a, entire), ("zoom=2", None, None), ("zoom=2", None, None),
              ("render", None, centered), ("zoom=1", None, None), ("render", None, entire),
              ("zoom=2", None, None)]  # close must not flush a pending edit
    for lane, bundle in [("stage0", stage0), ("candidate", candidate)]:
        directory = work / lane
        run_lane(launcher, bundle, directory, events)
        # The following is a fresh launch of this bundle, not a replay.
        for path in bundle.glob("nuis.runtime.provider-result.*.bin"):
            path.rename(directory / path.name)
        stream = bundle / "nuis.runtime.provider-result-stream.toml"
        stream.rename(directory / stream.name)
        rejected, recovered = directory / "edit.ppm", directory / "retained-view.ppm"
        run = subprocess.run([launcher, "run-artifact", bundle, "--native-session", "batch",
                              "--input-file", a, "--open-args", "2,56,30", "--event-command", "threshold=129",
                              "--event-file", b, "--event-frame-output", rejected, "--event-command", "zoom=1",
                              "--event-file", a, "--event-frame-output", recovered, "--event-command", "render",
                              "--close-args", "0,0"], capture_output=True, text=True, timeout=240,
                             env=dict(os.environ, NUIS_TRACE_PROVIDER_REQUESTS="1"))
        assert run.returncode != 0 and "1 document event(s) did not present a frame" in run.stderr, run.stderr
        assert re.findall(r"^nuis: provider_request=(.*)$", run.stderr, re.M) == ["connect", "dispatch:0", "finish:1"], run.stderr
        assert not rejected.exists() and recovered.read_bytes() == initial[1]
        print(f"strict-batch-extents: {lane} matched six explicit Metal redraws, three document exports, zero edit draws and one Finish", flush=True)


if __name__ == "__main__":
    if not __debug__:
        sys.exit("the live evidence check requires Python assertions")
    main()
