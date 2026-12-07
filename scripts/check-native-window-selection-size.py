"""Verify pending source edits and installed Metal pixels through the window responder."""
import os
from pathlib import Path
import re
import subprocess
import sys

from native_preview_pixels import check_provider_frames, pixels, ppm, preview_result, source_crop, source_upload


def check_key_replies(stdout, expected):
    replies = re.split(r"^responder-key=(\d+)$", stdout, flags=re.M)
    assert replies[1::2] == [str(code) for code, _, _ in expected], stdout
    for following, (_, draw, count) in zip(replies[2::2], expected):
        ack = re.search(r"^ack=\d+ (.+) assignments=(\d+)$", following, re.M)
        assert ack and int(ack[2]) == count, following
        assert (ack[1].startswith("frame=") if draw else ack[1] == "no-frame"), following


def check_frames(bundle, work, views, last_tick=0):
    for i, (rgba, _, _) in enumerate(views):
        assert (work / f"installed-{i}.rgba").read_bytes() == rgba, (work.name, i)
    return check_provider_frames(bundle, views, last_tick)


def check(scratch, launcher, bundle, lane):
    work = scratch / lane
    work.mkdir()
    source = pixels(157, 113)
    (work / "source.ppm").write_bytes(ppm(157, 113, source))
    full = preview_result(source_upload(source, 157, 0, 0, 157, 113), threshold=False)
    sized = preview_result(source_upload(source, 157, 38, 26, 64, 76), threshold=False)
    # The first replacement fits y=26 but not x=38; the second fits the new
    # x=26 but not y=26. Neither should center the selection or reset to 1x.
    tall, wide = pixels(90, 139), pixels(143, 89)
    (work / "tall.ppm").write_bytes(ppm(90, 139, tall))
    (work / "wide.ppm").write_bytes(ppm(143, 89, wide))
    (work / "short.ppm").write_bytes(ppm(143, 89, wide[:-1]))
    moved_x = preview_result(source_upload(tall, 90, 26, 26, 64, 76), threshold=False)
    moved_y = preview_result(source_upload(wide, 143, 26, 13, 64, 76), threshold=False)
    views = [full, sized, moved_x, moved_y]
    assert len({v[2] for v in views}) == 4
    save_slots = [("pending", 0), ("redraw", 1), ("staged", 1),
                  ("tall", 2), ("refused", 2), ("wide", 3)]
    assert not list(bundle.glob("nuis.runtime.provider-result*")), "expected a fresh bundle"
    run = subprocess.run([
        scratch / "NativeWindow", launcher, bundle, "160,120", "--registration", "reload",
        "--input-file", work / "source.ppm", "--require-initial-frame",
        *(arg for i in range(len(views)) for arg in ("--capture-installed", work / f"installed-{i}.rgba")),
        *(arg for name, _ in save_slots for arg in ("--save-to", work / f"saved-{name}.ppm")),
        "--check-keys", "Z:6", "j:38", "K:40", "k:40", f"export:{work / 'region.ppm'}",
        "save", " :49", "save",
        f"open:{work / 'tall.ppm'}", f"export:{work / 'staged-region.ppm'}", "save",
        " :49", f"export:{work / 'tall-region.ppm'}", "save",
        f"open:{work / 'short.ppm'}", " :49", f"export:{work / 'refused-region.ppm'}", "save",
        f"open:{work / 'wide.ppm'}", " :49", f"export:{work / 'wide-region.ppm'}", "save",
    ], cwd=work, capture_output=True, text=True, timeout=240,
        env=dict(os.environ, NUIS_TRACE_PROVIDER_REQUESTS="1"))
    assert run.returncode == 0, run.stdout + run.stderr
    assert re.findall(r"^nuis: provider_request=(.*)$", run.stderr, re.M) == [
        "connect", "dispatch:0", "dispatch:1", "dispatch:2", "dispatch:3", "finish:4"], run.stderr
    # Check the acknowledgement for each key, not just the final draw count.
    check_key_replies(run.stdout, [(c, False, 1) for c in (90, 106, 75, 107)] +
                      [(32, True, 2), (32, True, 3), (32, False, 3), (32, True, 4)])
    assert re.findall(r"^source-export=(.*)$", run.stdout, re.M) == [
        f"written assignments={i}" for i in (1, 2, 3, 3, 4)], run.stdout
    assert re.findall(r"^saved-presented assignment=(\d+)$", run.stdout, re.M) == [
        str(i + 1) for _, i in save_slots], run.stdout
    assert run.stdout.splitlines().count("native-window-finished assignments=4") == 1, run.stdout
    for name, raster, stride, x, y in [
            ("region", source, 157, 38, 26), ("staged-region", source, 157, 38, 26),
            ("tall-region", tall, 90, 26, 26), ("refused-region", tall, 90, 26, 26),
            ("wide-region", wide, 143, 26, 13)]:
        assert (work / f"{name}.ppm").read_bytes() == source_crop(raster, x, y, stride, width=64, height=76), name
    for name, i in save_slots:
        assert (work / f"saved-{name}.ppm").read_bytes() == views[i][1], name

    last_tick = check_frames(bundle, work, views)
    print(f"strict-window-selection: {lane} exported 64x76 at (38,26) before redraw; "
          f"replacements at (26,26) and (26,13); malformed input drew nothing and kept the first replacement; "
          f"slot 3 {moved_x[2]} -> {moved_y[2]}, Finish(4)", flush=True)
    return last_tick


def check_compact(scratch, launcher, bundle, lane, last_tick):
    work = scratch / f"{lane}-compact"
    work.mkdir()
    source = pixels(63, 141)
    (work / "source.ppm").write_bytes(ppm(63, 141, source))
    views = [preview_result(source_upload(source, 63, *rect), threshold=False)
             for rect in [(0, 0, 63, 141), (16, 35, 31, 70), (17, 34, 30, 71), (16, 34, 30, 71)]]
    assert len({v[2] for v in views}) == len(views)
    # The exported file at 1x must reproduce view 2, not the neighbor (view 3)
    # left on screen. A repeated digest still requires a new physical completion.
    views.append(views[2])
    save_slots = [("before", 0), ("after", 1), ("pending-fine", 1), ("after-fine", 2),
                  ("staged-reopen", 3), ("reopened", 4)]
    run = subprocess.run([
        scratch / "NativeWindow", launcher, bundle, "160,120", "--registration", "reload",
        "--input-file", work / "source.ppm", "--require-initial-frame",
        *(arg for i in range(len(views)) for arg in ("--capture-installed", work / f"installed-{i}.rgba")),
        *(arg for name, _ in save_slots for arg in ("--save-to", work / f"{name}.ppm")),
        "--check-keys", "Z:6", f"export:{work / 'absent.ppm'}",
        "C:8", f"export:{work / 'crop.ppm'}", "save", " :49", "save",
        "2:19", "3:20", "5:23", "8:28", f"export:{work / 'fine.ppm'}", "save", " :49", "save",
        "1:18", " :49", f"open:{work / 'fine.ppm'}", f"export:{work / 'staged-rows.ppm'}", "save",
        " :49", f"export:{work / 'old-selection.ppm'}", "save", "C:8", f"export:{work / 'nested.ppm'}",
    ], cwd=work, capture_output=True, text=True, timeout=240, env=dict(os.environ, NUIS_TRACE_PROVIDER_REQUESTS="1"))
    assert run.returncode == 0, run.stdout + run.stderr
    check_key_replies(run.stdout, [(90, False, 1), (67, False, 1), (32, True, 2)] +
                      [(ord(c), False, 2) for c in "2358"] +
                      [(32, True, 3), (49, False, 3), (32, True, 4), (32, True, 5), (67, False, 5)])
    assert re.findall(r"^nuis: provider_request=(.*)$", run.stderr, re.M) == [
        "connect", "dispatch:0", "dispatch:1", "dispatch:2", "dispatch:3", "dispatch:4", "finish:5"], run.stderr
    assert re.findall(r"^source-export=(.*)$", run.stdout, re.M) == [
        "no-selection assignments=1", "written assignments=1", "written assignments=2",
        "written assignments=4", "no-selection assignments=5", "written assignments=5"], run.stdout
    assert re.findall(r"^saved-presented assignment=(\d+)$", run.stdout, re.M) == [
        str(i + 1) for _, i in save_slots], run.stdout
    assert run.stdout.splitlines().count("native-window-finished assignments=5") == 1, run.stdout
    assert not (work / "absent.ppm").exists()
    assert (work / "crop.ppm").read_bytes() == source_crop(source, 16, 35, 63, width=31, height=70)
    assert (work / "fine.ppm").read_bytes() == source_crop(source, 17, 34, 63, width=30, height=71)
    assert (work / "staged-rows.ppm").read_bytes() == source_crop(source, 16, 34, 63, width=30, height=71)
    assert not (work / "old-selection.ppm").exists()
    assert (work / "nested.ppm").read_bytes() == source_crop(source, 17 + 7, 34 + 18, 63, width=15, height=35)
    for name, i in save_slots:
        assert (work / f"{name}.ppm").read_bytes() == views[i][1], name
    last_tick = check_frames(bundle, work, views, last_tick)
    print(f"strict-window-compact: {lane} 63x141 -> 31x70 at (16,35) -> 30x71 at (17,34); "
          f"same-window reopen {views[3][2]} -> {views[4][2]}, fresh full view, "
          f"nested export 15x35 at original (24,52), Finish(5)", flush=True)
    return last_tick


def check_apply(scratch, launcher, bundle, lane, last_tick):
    work = scratch / f"{lane}-apply"
    work.mkdir()
    source = pixels(63, 141)
    original = work / "source.ppm"
    original.write_bytes(ppm(63, 141, source))
    views = [preview_result(source_upload(source, 63, *r), threshold=False)
             for r in [(0, 0, 63, 141), (17, 34, 30, 71)]]
    run = subprocess.run([
        scratch / "NativeWindow", launcher, bundle, "160,120", "--registration", "reload",
        "--input-file", original, "--require-initial-frame", "--capture-installed", work / "installed-0.rgba",
        "--capture-installed", work / "installed-1.rgba", "--save-to", work / "before.ppm",
        "--check-keys", "C:8", "2:19", "3:20", "5:23", "8:28", "stage-selection", "1:18",
        f"export:{work / 'neighbor.ppm'}", "save", " :49", f"export:{work / 'absent.ppm'}",
        "C:8", f"export:{work / 'nested.ppm'}",
    ], cwd=work, capture_output=True, text=True, timeout=240, env=dict(os.environ, NUIS_TRACE_PROVIDER_REQUESTS="1"))
    assert run.returncode == 0, run.stdout + run.stderr
    check_key_replies(run.stdout, [(ord(c), False, 1) for c in "C23581"] +
                      [(32, True, 2), (67, False, 2)])
    assert re.findall(r"^ack=7 (.+)$", run.stdout, re.M) == ["no-frame assignments=1"], run.stdout
    assert re.findall(r"^source-export=(.*)$", run.stdout, re.M) == [
        "written assignments=1", "no-selection assignments=2", "written assignments=2"], run.stdout
    assert re.findall(r"^nuis: provider_request=(.*)$", run.stderr, re.M) == [
        "connect", "dispatch:0", "dispatch:1", "finish:2"], run.stderr
    assert run.stdout.splitlines().count("native-window-finished assignments=2") == 1, run.stdout
    assert not (work / "absent.ppm").exists()
    assert original.read_bytes() == ppm(63, 141, source)
    assert (work / "neighbor.ppm").read_bytes() == source_crop(source, 16, 34, 63, width=30, height=71)
    assert (work / "before.ppm").read_bytes() == views[0][1]
    assert (work / "nested.ppm").read_bytes() == source_crop(source, 24, 52, 63, width=15, height=35)
    check_frames(bundle, work, views, last_tick)
    file_reopen = scratch / f"{lane}-compact" / "installed-4.rgba"
    assert (work / "installed-1.rgba").read_bytes() == file_reopen.read_bytes()
    print(f"strict-window-apply: {lane} applied the captured 30x71, not the live neighbor; "
          f"slot 3 {views[1][2]} matches file reopen, Finish(2)", flush=True)
    check_no_frame_apply(launcher, bundle, original, source)


def check_no_frame_apply(launcher, bundle, original, source):
    # G would change both filter and undo. Without presentation neither its
    # proposed state nor its replacement document may survive the callback.
    run = subprocess.run([
        launcher, "run-artifact", bundle, "--native-session", "reload", "--open-args", "160,120",
        "--input-file", original, "--event-input", "stdin",
    ], input=b"event 1,67\nstage-selection\napply-staged 1,71\nexport\nevent 1,50\napply-staged 1,50\nexport\nclose 0,0\n",
        capture_output=True, timeout=120, env=dict(os.environ, NUIS_TRACE_PROVIDER_REQUESTS="1"))
    assert run.returncode == 0, run.stderr
    assert re.findall(rb"^nuis: provider_request=(.*)$", run.stderr, re.M) == [b"connect", b"finish:0"], run.stderr
    def state(seq):
        matches = re.findall(rb"^nuis-event-v1\tevent\t%d\t0\t([^\n]+)$" % seq, run.stdout, re.M)
        assert len(matches) == 1, seq
        return matches[0]
    assert state(1) == state(2) == state(3)
    for seq, x in [(4, 16), (7, 18)]:
        data = source_crop(source, x, 35, 63, width=31, height=70)
        assert (b"nuis-event-v1\texport\t%d\t%d\n" % (seq, len(data)) +
                data + b"nuis-event-v1\texport-end\t%d\n" % seq) in run.stdout, seq
    print("strict-window-apply: no-frame replacement discarded, staged input consumed, Finish(0)", flush=True)


if __name__ == "__main__":
    if not __debug__:
        sys.exit("the live evidence check requires Python assertions")
    scratch, launcher, stage0, candidate = (Path(arg).resolve() for arg in sys.argv[1:])
    for lane, bundle in [("stage0", stage0), ("candidate", candidate)]:
        last_tick = check(scratch, launcher, bundle, lane)
        last_tick = check_compact(scratch, launcher, bundle, lane, last_tick)
        check_apply(scratch, launcher, bundle, lane, last_tick)
