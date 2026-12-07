"""Check full/cropped/full native document delivery against source-coordinate oracles."""
import os
from pathlib import Path
import re
import shutil
import struct
import subprocess
import sys


from native_preview_pixels import fnv1a64, oracle, pixels, ppm, preview_result, source_crop, source_upload


def run_lane(launcher, bundle, directory, events):
    directory.mkdir()
    args = [launcher, "run-artifact", bundle, "--native-session", "batch", "--open-args", "2,56,30"]
    draws = []
    exports = []
    for command, source, expected in events:
        if command == "export-source":
            path = directory / f"crop-{len(exports)}.ppm"
            args.extend(["--export-source", path])
            exports.append((path, expected))
            continue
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
    assert deliveries == [int(cmd == "render") for cmd, _, _ in events if cmd != "export-source"] and frames == 0, deliveries
    for path, expected in exports:
        assert path.read_bytes() == expected, (directory.name, path.name, "original source rows")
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


def finish_loss_recovery(launcher, probe, bundle, directory, input_path, full, expected):
    directory.mkdir()
    source, preview = directory / "source.ppm", directory / "preview.ppm"
    (directory / "installed.rgba").write_bytes(expected[0])
    args = ["run-artifact", bundle, "--native-session", "batch",
            "--open-args", "2,56,30", "--input-file", input_path,
            "--event-command", "threshold=129", "--event-command", "render",
            "--event-command", "pan_x=-3", "--event-command", "pan_y=-7",
            "--export-source", source, "--close-args", "0,0", "--presented-frame-output", preview]
    env = dict(os.environ, NUIS_TRACE_PROVIDER_REQUESTS="1")

    def launch(exe, environment):
        run = subprocess.run([exe, *args], capture_output=True, text=True, timeout=240, env=environment)
        assert re.findall(r"^nuis: provider_request=(.*)$", run.stderr, re.M) == [
            "connect", "dispatch:0", "finish:1"], run.stderr
        assert run.stderr.count("nuis: native_session_frame=") == 1, run.stderr
        return run

    def device_completion():
        stream = (bundle / "nuis.runtime.provider-result-stream.toml").read_text()
        ticks = re.findall(r'^completion_wire = "nuis-yir-provider-physical-completion-v1\|shader\.clock\.frame\.v1\|'
                           r'apple\.mach-continuous\.v1\|metal\.command-buffer\.completed\|([1-9][0-9]*)"$', stream, re.M)
        assert len(ticks) == 1, stream
        assert (bundle / "nuis.runtime.provider-result.0000.bin").read_bytes() == expected[0]
        return int(ticks[0])

    lost = launch(probe, dict(env, NUIS_TEST_WINDOW_WIRE="drop-finish", NUIS_TEST_WINDOW_CONTROLS=str(directory)))
    assert lost.returncode == 87, (lost.returncode, lost.stderr)  # TransportInterrupted, not rejection
    assert "batch probe: dropped Closed(1) after verified Metal frame" in lost.stderr, lost.stderr
    assert "nuis: native_session_completed=" not in lost.stderr, lost.stderr
    assert not source.exists() and not preview.exists(), "output escaped without Finish receipt"
    first = device_completion()

    # No rebuild, cleanup or output relocation between these launches.
    recovered = launch(launcher, env)
    assert recovered.returncode == 0 and recovered.stderr.count("nuis: native_session_completed=1") == 1, recovered.stderr
    assert device_completion() > first, "recovery did not produce a new physical Metal completion"
    assert source.read_bytes() == source_crop(full, 53, 23) and preview.read_bytes() == expected[1]


def source_only_after_draw(launcher, bundle, directory, input_path, full):
    directory.mkdir()
    output = directory / "selection.ppm"
    # The preceding successful one-draw session left a real replay candidate.
    # Keep it in place: it belongs to that session, not this one.
    stream = bundle / "nuis.runtime.provider-result-stream.toml"
    payload = bundle / "nuis.runtime.provider-result.0000.bin"
    old_stream, old_frame = stream.read_bytes(), payload.read_bytes()
    assert b"frame_count = 1" in old_stream.splitlines() and len(old_frame) == 160 * 120 * 4

    run = subprocess.run([launcher, "run-artifact", bundle, "--native-session", "batch",
                          "--input-file", input_path, "--open-args", "2,56,30",
                          "--event-command", "pan_x=11", "--event-command", "pan_y=-13",
                          "--export-source", output, "--close-args", "0,0"],
                         capture_output=True, text=True, timeout=240,
                         env=dict(os.environ, NUIS_TRACE_PROVIDER_REQUESTS="1"))
    assert run.returncode == 0, run.stderr
    assert re.findall(r"^nuis: provider_request=(.*)$", run.stderr, re.M) == ["connect", "finish:0"], run.stderr
    assert re.findall(r"^\s*native_draw_provider_invocations: (\d+)$", run.stdout, re.M) == ["0"], run.stdout
    assert re.findall(r"^nuis: native_session_state=(\w+):", run.stderr, re.M) == [
        "open", "event", "event", "close"], run.stderr
    assert run.stderr.splitlines().count("nuis: native_session_completed=1") == 1, run.stderr
    assert not re.search(r"^nuis: native_session_(draw_event|present_event|frame)=", run.stderr, re.M), run.stderr
    assert list(directory.iterdir()) == [output] and output.read_bytes() == source_crop(full, 67, 17)
    assert stream.read_bytes() == old_stream and payload.read_bytes() == old_frame


def preview_documents(probe, batch, directory, documents, env, *, after_tick=0):
    count = len(documents)
    args = []
    previews = [directory / f"presented-{i}.ppm" for i in range(count)]
    if count == 1:
        args += ["--input-file", documents[0][0], "--event-command", "render",
                 "--presented-frame-output", previews[0]]
    else:
        for (document, _), output in zip(documents, previews):
            args += ["--event-file", document, "--event-frame-output", output, "--event-command", "render"]
    return check_preview_events(probe, batch, directory, args, [u for _, u in documents], env, after_tick)


def check_preview_events(probe, batch, directory, args, event_uploads, env, after_tick):
    """One entry per callback: None means no draw or delivery; source queries are not callbacks."""
    directory.mkdir()
    command = [probe, "run-artifact", batch, "--native-session", "batch", "--open-args", "1,0,0",
               *args, "--close-args", "0,0"]
    count = sum(upload is not None for upload in event_uploads)
    run = subprocess.run(command, cwd=directory, capture_output=True, text=True,
                         timeout=240, env=dict(env, NUIS_TEST_WINDOW_WIRE="capture-upload", NUIS_TEST_BATCH_UPLOAD_DIR=str(directory)))
    assert run.returncode == 0, run.stderr
    assert re.findall(r"^nuis: provider_request=(.*)$", run.stderr, re.M) == [
        "connect", *(f"dispatch:{i}" for i in range(count)), f"finish:{count}"], run.stderr
    assert re.findall(r"^\s*native_draw_provider_invocations: (\d+)$", run.stdout, re.M) == [str(count)], run.stdout
    assert run.stderr.splitlines().count("nuis: native_session_completed=1") == 1, run.stderr

    # Bind each upload, device result and delivered image to its own event.
    stream = (batch / "nuis.runtime.provider-result-stream.toml").read_text()
    header, *records = stream.split("[[frame]]\n")
    assert f"frame_count = {count}" in header.splitlines() and len(records) == count, stream
    digests, timeline = [], ["state=open"]
    for upload in event_uploads:
        if upload is None:
            timeline.append("state=event")
            continue
        i = len(digests)
        record = records[i]
        rgba, p6, digest = preview_result(upload, threshold=False)
        assert (directory / f"slot3-{i}.rgba").read_bytes() == upload, (i, "slot 3")
        calls = re.findall(r'^dispatch_arguments = "([^"]+)"$', record, re.M)
        assert len(calls) == 1 and f"fragment.storage.3:immutable-upload-le:u32:768:3072:{digest}" in calls[0].split("|"), record
        assert f"index = {i}" in record.splitlines(), record
        ticks = re.findall(r'^completion_wire = "nuis-yir-provider-physical-completion-v1\|shader\.clock\.frame\.v1\|'
                           r'apple\.mach-continuous\.v1\|metal\.command-buffer\.completed\|([1-9]\d*)"$', record, re.M)
        assert len(ticks) == 1 and int(ticks[0]) > after_tick, (i, ticks, after_tick)
        after_tick = int(ticks[0])
        assert (batch / f"nuis.runtime.provider-result.{i:04}.bin").read_bytes() == rgba, (i, "Metal RGBA")
        assert (directory / f"presented-{i}.ppm").read_bytes() == p6, (i, "presented P6")
        digests.append(digest)
        timeline.extend(["draw_event", "present_event",
                         f"frame=160x120;rgba8_fnv1a64={fnv1a64(rgba)};bytes={len(rgba)}", "state=event"])
    assert re.findall(r"^nuis: native_session_(draw_event|present_event|frame=.*|state=\w+)",
                      run.stderr, re.M) == timeline + ["state=close"], run.stderr
    return digests, after_tick


def portrait_selection(probe, batch, directory, landscape_view, portrait_view, raster, env, after_tick):
    center, edge = directory / "center.ppm", directory / "edge.ppm"
    args = []
    for i, (path, _) in enumerate([landscape_view, portrait_view]):
        args += ["--event-file", path, "--event-frame-output", directory / f"presented-{i}.ppm",
                 "--event-command", "render"]
    # The final render has no event-file: it must still read the committed portrait.
    args += ["--event-command", "zoom=2", "--export-source", center,
             "--event-command", "pan_x=999", "--event-command", "pan_y=999", "--export-source", edge,
             "--event-frame-output", directory / "presented-2.ppm", "--event-command", "render"]
    upload = source_upload(raster, 93, 13, 137, 80, 60)
    digests, _ = check_preview_events(probe, batch, directory, args,
                                      [landscape_view[1], portrait_view[1], None, None, None, upload],
                                      env, after_tick)
    for path, x, y in [(center, 6, 68), (edge, 13, 137)]:
        assert path.read_bytes() == source_crop(raster, x, y, stride=93), (path.name, "portrait RGB rows")
    return digests[-1]


def refused_event_capture(probe, batch, directory, portrait_view, env):
    directory.mkdir()
    portrait, upload = portrait_view
    first, missing = directory / "drawn.ppm", directory / "not-drawn.ppm"
    run = subprocess.run([probe, "run-artifact", batch, "--native-session", "batch", "--open-args", "1,0,0",
                          "--input-file", portrait, "--event-frame-output", first, "--event-command", "render",
                          "--event-frame-output", missing, "--event-command", "zoom=2", "--close-args", "0,0"],
                         cwd=directory, capture_output=True, text=True, timeout=240,
                         env=dict(env, NUIS_TEST_WINDOW_WIRE="capture-upload", NUIS_TEST_BATCH_UPLOAD_DIR=str(directory)))
    assert run.returncode != 0 and "1 document event(s) did not present a frame" in run.stderr, run.stderr
    assert re.findall(r"^nuis: provider_request=(.*)$", run.stderr, re.M) == ["connect", "dispatch:0", "finish:1"], run.stderr
    assert run.stderr.count("nuis: native_session_frame=") == 1 and not missing.exists(), run.stderr
    assert first.read_bytes() == preview_result(upload, threshold=False)[1], "lost the actual render output"


def sized_selection(probe, batch, directory, portrait, raster, env):
    width, height = 37, 109
    x, y = 93 - width, 197 - height
    resized, edge = directory / "resized.ppm", directory / "edge.ppm"
    args = ["--input-file", portrait, "--event-command", "zoom=2",
            "--event-command", f"crop_width={width}", "--event-command", f"crop_height={height}",
            "--export-source", resized, "--event-command", "pan_x=999", "--event-command", "pan_y=999",
            "--event-command", "crop_width=38", "--event-command", "crop_height=0", "--export-source", edge,
            "--event-frame-output", directory / "presented-0.ppm", "--event-command", "render"]
    upload = source_upload(raster, 93, x, y, width, height)
    digests, _ = check_preview_events(probe, batch, directory, args, [None] * 7 + [upload], env, 0)
    for path, ox, oy in [(resized, 6, 68), (edge, x, y)]:
        assert path.read_bytes() == source_crop(raster, ox, oy, 93, width=width, height=height), path
    return digests[0]


def direct_full_document(probe, stage0, candidate, work):
    width, height = 197, 93
    original = pixels(width, height)
    source = work / "original.ppm"
    portrait = work / "portrait.ppm"
    source.write_bytes(ppm(width, height, original))
    # Identical raster and file length: only the dimensions in the header change.
    portrait.write_bytes(ppm(height, width, original))
    assert source.stat().st_size == portrait.stat().st_size
    landscape_view = (source, source_upload(original, width, 0, 0, width, height))
    portrait_view = (portrait, source_upload(original, height, 0, 0, height, width))
    assert landscape_view[1] != portrait_view[1], "fixture must expose a stale row stride"
    env = dict(os.environ, NUIS_TRACE_PROVIDER_REQUESTS="1")
    for key in ("NUIS_YIR_PROVIDER_DISPATCH_SOCKET", "NUIS_YIR_PROVIDER_RESULT_STREAM"):
        env.pop(key, None)
    for lane, batch in [("stage0", stage0), ("candidate", candidate)]:
        assert not list(batch.glob("nuis.runtime.provider-result*")), "expected a fresh batch bundle"
        digests, tick = preview_documents(probe, batch, work / lane, [landscape_view], env)
        print(f"strict-batch-full: {lane} original {width}x{height}; slot 3 {digests[0]}, "
              "one Metal draw, one delivered frame, Finish(1)", flush=True)
        pair, tick = preview_documents(probe, batch, work / f"{lane}-replacement",
                                    [landscape_view, portrait_view], env, after_tick=tick)
        print(f"strict-batch-replacement: {lane} {width}x{height} -> {height}x{width}; "
              f"slot 3 {pair[0]} -> {pair[1]}, two ordered Metal frames, Finish(2)", flush=True)
        edge = portrait_selection(probe, batch, work / f"{lane}-portrait-edit",
                                  landscape_view, portrait_view, original, env, tick)
        print(f"strict-batch-portrait-edit: {lane} source (6,68) -> (13,137), no edit draws; "
              f"redraw slot 3 {edge}, three ordered Metal frames, Finish(3)", flush=True)
        refused_event_capture(probe, batch, work / f"{lane}-no-frame", portrait_view, env)
        print(f"strict-batch-event-capture: {lane} non-drawing edit saved no stale frame", flush=True)
        digest = sized_selection(probe, batch, work / f"{lane}-sized", portrait, original, env)
        print(f"strict-batch-sized: {lane} 37x109 at (56,88), exact P6 and slot 3 {digest}, Finish(1)", flush=True)


def assert_source_only(run):
    assert "provider_request=" not in run.stderr and "native_draw_provider_invocations:" not in run.stdout, run.stderr
    assert not re.search(r"^nuis: native_session_(draw_event|present_event|frame)=", run.stderr, re.M), run.stderr


def provider_free(launcher, work, stage0, candidate, batch0, batch1, *, probe=None):
    full = pixels(160, 120)
    env = dict(os.environ, NUIS_TRACE_PROVIDER_REQUESTS="1")
    for key in ("NUIS_YIR_PROVIDER_DISPATCH_SOCKET", "NUIS_YIR_PROVIDER_RESULT_STREAM"):
        env.pop(key, None)
    for lane, crop, batch in [("stage0", stage0, batch0), ("candidate", candidate, batch1)]:
        directory = work / f"provider-free-{lane}"
        directory.mkdir()
        (directory / "input.ppm").write_bytes(ppm(160, 120, full))
        binary = directory / "crop"
        shutil.copy2(crop / "ns_nova_image_showcase", binary)
        common = ["--open-args", "56,30,80,60", "--input-file", "input.ppm"]
        close = ["--close-args", "0,0"]
        standalone = [binary, "--application-session", "crop"]
        first, second = (67, 17), (13, 41)
        exports = [("packaged", standalone, first), ("launcher", [launcher, "run-artifact", crop, "--native-session", "crop"], first)]
        if probe is not None:
            exports.append(("second", standalone, second))
        for front, commands, (x, y) in exports:
            output = directory / f"{front}.ppm"
            run = subprocess.run([*commands, *common, "--event-args", f"{x-56},{y-30}", "--export-source", output, *close],
                                 cwd=directory, env=env if front == "launcher" else dict(env, PATH=""),
                                 capture_output=True, text=True, timeout=240)
            assert run.returncode == 0 and run.stderr.splitlines().count("nuis: native_session_completed=1") == 1, run.stderr
            assert_source_only(run)
            assert output.read_bytes() == source_crop(full, x, y), (lane, front, "wrong panned source")

        # Different aspect ratio, header length and row stride. Pan past both edges;
        # the clipped rectangle includes the very last source pixel.
        width, height = 197, 93
        wide = pixels(width, height)
        edge = (width - 80, height - 60)
        (directory / "wide.ppm").write_bytes(ppm(width, height, wide))
        edge_path = directory / "edge.ppm"
        run = subprocess.run([*standalone, "--open-args", "56,30,80,60", "--input-file", "wide.ppm",
                              "--event-args", "999,999", "--export-source", edge_path, *close],
                             cwd=directory, env=dict(env, PATH=""), capture_output=True, text=True, timeout=240)
        assert run.returncode == 0 and run.stderr.splitlines().count("nuis: native_session_completed=1") == 1, run.stderr
        assert_source_only(run)
        assert edge_path.read_bytes() == source_crop(wide, *edge, stride=width), (lane, edge)

        # The default 80-wide selection cannot even open on this source. Feed the
        # published file to batch, but compute both oracles from the original.
        narrow = pixels(63, 141)
        (directory / "narrow.ppm").write_bytes(ppm(63, 141, narrow))
        sized_path = directory / "37x109.ppm"
        run = subprocess.run([*standalone, "--open-args", "5,7,37,109", "--input-file", "narrow.ppm",
                              "--event-args", "999,999", "--export-source", sized_path, *close],
                             cwd=directory, env=dict(env, PATH=""), capture_output=True, text=True, timeout=240)
        assert run.returncode == 0 and run.stderr.splitlines().count("nuis: native_session_completed=1") == 1, run.stderr
        assert_source_only(run)
        assert sized_path.read_bytes() == source_crop(narrow, 26, 32, 63, width=37, height=109), lane

        # Reopen the same binary one column outside the valid range. No stale crop
        # may be published, even if a subsequent pan would reach a valid origin.
        missing = directory / "outside.ppm"
        run = subprocess.run([*standalone, "--open-args", "27,32,37,109", "--input-file", "narrow.ppm",
                              "--event-args", "-1,0", "--export-source", missing, *close],
                             cwd=directory, env=dict(env, PATH=""), capture_output=True, text=True, timeout=240)
        assert run.returncode != 0 and "1 source export(s) had no selection" in run.stderr and not missing.exists(), run.stderr
        assert_source_only(run)

        for label, invalid in [("bad-width", ppm(width + 1, height, wide)),
                               ("bad-height", ppm(width, height - 1, wide))]:
            src, dst = directory / f"{label}.ppm", directory / f"{label}-crop.ppm"
            src.write_bytes(invalid)
            rejected = subprocess.run([*standalone, "--open-args", "0,0,80,60", "--input-file", src,
                                       "--export-source", dst, *close], cwd=directory, env=dict(env, PATH=""),
                                      capture_output=True, text=True, timeout=240)
            assert rejected.returncode != 0 and "1 source export(s) had no selection" in rejected.stderr, rejected.stderr
            assert not dst.exists() and "provider_request=" not in rejected.stderr, (lane, label)

        # The direct draw-capable entry must still fail even for a script that never asks to render.
        refused = directory / "refused.ppm"
        run = subprocess.run([batch / "ns_nova_image_showcase", "--application-session", "batch",
                              "--open-args", "2,56,30", "--input-file", "input.ppm", "--export-source", refused, *close],
                             cwd=directory, env=dict(env, PATH=""), capture_output=True, text=True, timeout=240)
        assert run.returncode != 0 and "strict draw requires a live provider; no reference fallback" in run.stderr, run.stderr
        assert "native_session_state=" not in run.stderr and "native_session_completed=" not in run.stderr
        assert not refused.exists() and not list(crop.glob("nuis.runtime.provider-result*"))
        print(f"strict-crop: {lane} standalone and launcher exported original (67,17) pixels without provider or replay; batch refused", flush=True)
        if probe is not None:
            assert not list(batch.glob("nuis.runtime.provider-result*")), "expected a fresh batch bundle"
            crops = [(directory / name, source_upload(full, 160, *origin, 80, 60))
                     for name, origin in [("packaged.ppm", first), ("second.ppm", second)]]
            one, tick = preview_documents(probe, batch, directory / "preview", crops[:1], env)
            print(f"strict-crop-live: {lane} slot 3 {one[0]} and preview match original crop; Finish(1)", flush=True)
            pair, tick = preview_documents(probe, batch, directory / "pair-preview", crops, env, after_tick=tick)
            assert len(set(pair)) == 2, "independent crops must have distinct uploads"
            print(f"strict-crop-pair: {lane} slot 3 {pair[0]} then {pair[1]}; two ordered Metal frames, Finish(2)", flush=True)
            edge_view = (edge_path, source_upload(wide, width, *edge, 80, 60))
            wide_digest, tick = preview_documents(probe, batch, directory / "edge-preview", [edge_view],
                                                  env, after_tick=tick)
            print(f"strict-crop-extent: {lane} {width}x{height} at {edge}; zero crop draws; "
                  f"slot 3 {wide_digest[0]}, one Metal frame, Finish(1)", flush=True)
            sized_view = (sized_path, source_upload(narrow, 63, 26, 32, 37, 109))
            digest, _ = preview_documents(probe, batch, directory / "sized-preview", [sized_view], env, after_tick=tick)
            print(f"strict-crop-sized: {lane} 63x141 -> 37x109 at (26,32), zero crop draws; "
                  f"slot 3 {digest[0]}, one Metal frame, Finish(1)", flush=True)


def main():
    launcher, probe, stage0, candidate, work = map(Path, sys.argv[1:])
    full, compact = pixels(160, 120), pixels(80, 60)
    a, b = work / "full.ppm", work / "compact.ppm"
    a.write_bytes(ppm(160, 120, full))
    b.write_bytes(ppm(80, 60, compact))
    initial, small, entire, centered, interior, top_right, bottom_left = expected = [
        oracle(full, 160, 56, 30, 80, 60), oracle(compact, 80, 0, 0, 80, 60),
        oracle(full, 160, 0, 0, 160, 120), oracle(full, 160, 40, 30, 80, 60),
        oracle(full, 160, 53, 23, 80, 60), oracle(full, 160, 80, 0, 80, 60), oracle(full, 160, 0, 60, 80, 60)]
    assert len({view[1] for view in expected}) == len({view[2] for view in expected}) == len(expected)
    events = [("threshold=129", None, None), ("render", a, initial), ("render", b, small),
              ("zoom=2", None, None), ("pan_x=13", None, None), ("render", None, small),
              ("render", a, entire), ("zoom=2", None, None), ("zoom=2", None, None),
              ("render", None, centered),
              ("pan_x=13", None, None), ("pan_y=-7", None, None),
              ("export-source", None, source_crop(full, 53, 23)), ("render", None, interior),
              ("pan_x=9223372036854775807", None, None), ("pan_y=-9223372036854775808", None, None),
              ("export-source", None, source_crop(full, 80, 0)), ("render", None, top_right),
              ("pan_x=-9223372036854775808", None, None),
              ("pan_y=9223372036854775807", None, None), ("render", None, bottom_left),
              ("zoom=1", None, None), ("pan_y=13", None, None), ("render", None, entire),
              ("zoom=2", None, None)]  # close must not flush a pending edit
    for lane, bundle in [("stage0", stage0), ("candidate", candidate)]:
        directory = work / lane
        run_lane(launcher, bundle, directory, events)
        archive_results(bundle, directory)
        # Export before the first draw and after a pending edit. Close must
        # save the displayed image, not the new selection or a rerender.
        before, after, displayed = (directory / f"{name}.ppm" for name in ("before", "after", "displayed"))
        read_only = subprocess.run([launcher, "run-artifact", bundle, "--native-session", "batch",
                                    "--input-file", a, "--open-args", "2,56,30", "--export-source", before,
                                    "--event-command", "threshold=129", "--event-command", "render",
                                    "--event-command", "pan_x=-3", "--event-command", "pan_y=-7",
                                    "--export-source", after, "--close-args", "0,0", "--presented-frame-output", displayed],
                                   capture_output=True, text=True, timeout=240,
                                   env=dict(os.environ, NUIS_TRACE_PROVIDER_REQUESTS="1"))
        assert read_only.returncode == 0, read_only.stderr
        assert re.findall(r"^nuis: provider_request=(.*)$", read_only.stderr, re.M) == ["connect", "dispatch:0", "finish:1"]
        assert before.read_bytes() == source_crop(full, 56, 30) and after.read_bytes() == source_crop(full, 53, 23)
        assert displayed.read_bytes() == initial[1]
        keep = directory / "one-draw"
        keep.mkdir()
        archive_results(bundle, keep)
        rejected, recovered = directory / "edit.ppm", directory / "retained-view.ppm"
        missing = directory / "no-selection.ppm"
        run = subprocess.run([launcher, "run-artifact", bundle, "--native-session", "batch",
                              "--input-file", a, "--open-args", "2,56,30", "--event-command", "threshold=129",
                              "--event-file", b, "--event-frame-output", rejected, "--event-command", "zoom=1",
                              "--event-file", a, "--event-frame-output", recovered, "--event-command", "render",
                              "--event-command", "zoom=1", "--export-source", missing,
                              "--close-args", "0,0"], capture_output=True, text=True, timeout=240,
                             env=dict(os.environ, NUIS_TRACE_PROVIDER_REQUESTS="1"))
        assert run.returncode != 0 and "1 document event(s) did not present a frame" in run.stderr, run.stderr
        assert re.findall(r"^nuis: provider_request=(.*)$", run.stderr, re.M) == ["connect", "dispatch:0", "finish:1"], run.stderr
        assert "1 source export(s) had no selection" in run.stderr and not missing.exists(), run.stderr
        assert not rejected.exists() and recovered.read_bytes() == initial[1]
        print(f"strict-batch-extents: {lane} matched nine explicit draws and raw pan crops; pre-draw and pending-edit exports preserved the displayed frame", flush=True)
        finish_loss_recovery(launcher, probe, bundle, directory / "lost-finish", a, full, initial)
        print(f"strict-batch-finish: {lane} lost Closed(1), exited 87 with no exports; fresh Metal draw exported both original paths", flush=True)
        source_only_after_draw(launcher, bundle, directory / "source-only", a, full)
        print(f"strict-batch-source-only: {lane} matched the (67,17) RGB crop; zero draws or deliveries, Finish(0)", flush=True)


def archive_results(bundle, directory):
    for path in bundle.glob("nuis.runtime.provider-result.*.bin"):
        path.rename(directory / path.name)
    stream = bundle / "nuis.runtime.provider-result-stream.toml"
    stream.rename(directory / stream.name)


if __name__ == "__main__":
    if not __debug__:
        sys.exit("the live evidence check requires Python assertions")
    if sys.argv[1:2] == ["--provider-free"]:
        provider_free(*(Path(arg).resolve() for arg in sys.argv[2:]))
    elif sys.argv[1:2] == ["--crop-live"]:
        provider_free(*(Path(arg).resolve() for arg in sys.argv[3:]), probe=Path(sys.argv[2]).resolve())
    elif sys.argv[1:2] == ["--batch-full"]:
        direct_full_document(*(Path(arg).resolve() for arg in sys.argv[2:]))
    else:
        main()
