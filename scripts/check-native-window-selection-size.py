"""Verify pending source edits and installed Metal pixels through the window responder."""
import io
import os
from pathlib import Path
import re
import subprocess
import sys

from native_preview_pixels import check_provider_frames, fnv1a64, pixels, ppm, preview_result, source_crop, source_upload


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
    last_tick = check_frames(bundle, work, views, last_tick)
    file_reopen = scratch / f"{lane}-compact" / "installed-4.rgba"
    assert (work / "installed-1.rgba").read_bytes() == file_reopen.read_bytes()
    print(f"strict-window-apply: {lane} applied the captured 30x71, not the live neighbor; "
          f"slot 3 {views[1][2]} matches file reopen, Finish(2)", flush=True)
    check_no_frame_apply(launcher, bundle, original, source)
    return last_tick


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


def provider_requests(count):
    return ["connect", *(f"dispatch:{i}" for i in range(count)), f"finish:{count}"]


def check_staging_stream(launcher, bundle, original, tail, frames, last_tick):
    # A second Space in the window sends an ordinary event. Force apply-staged
    # on the wire as well: an uncleared slot would now present the old crop.
    commands = [f"event 1,{ord(c)}\n".encode() for c in "C2358"]
    commands.extend([b"stage-selection\n", b"event 1,49\n", *tail, b"close 0,0\n"])
    run = subprocess.run([
        launcher, "run-artifact", bundle, "--native-session", "reload", "--open-args", "160,120",
        "--input-file", original, "--event-input", "stdin",
    ], input=b"".join(commands), capture_output=True, timeout=240,
        env=dict(os.environ, NUIS_TRACE_PROVIDER_REQUESTS="1"))
    assert run.returncode == 0, run.stderr
    assert re.findall(rb"^nuis: provider_request=(.*)$", run.stderr, re.M) == [
        request.encode() for request in provider_requests(len(frames))], run.stderr
    replies = io.BytesIO(run.stdout)
    previous = None
    for seq, command in enumerate([b"", *commands]):
        role = "open" if seq == 0 else "close" if seq == len(commands) else "event"
        count = int(seq in frames)
        if count:
            assert replies.readline() == f"nuis-event-v1\tframe\t{seq}\t160\t120\t76800\n".encode(), seq
            assert replies.read(76800) == frames[seq][0], seq
        prefix = f"nuis-event-v1\t{role}\t{seq}\t{count}\t".encode()
        reply = replies.readline()
        assert reply.startswith(prefix) and reply.endswith(b"\n"), (seq, reply[:100])
        state = reply[len(prefix):-1]
        if command == b"stage-selection\n" or (not count and command.startswith(b"replace ")):
            assert state and state == previous, (seq, "staging or rejected input changed State")
        previous = state
    # run-artifact appends its provider count after the native close ack.
    trailer = replies.read()
    assert trailer == f"  native_draw_provider_invocations: {len(frames)}\n".encode(), trailer[:160]
    return check_provider_frames(bundle, list(frames.values()), last_tick), run.stdout


def check_supersede(scratch, launcher, probe, bundle, lane, last_tick):
    root = scratch / f"{lane}-supersede"
    root.mkdir()
    source = pixels(63, 141)
    original = root / "original.ppm"
    original.write_bytes(ppm(63, 141, source))
    other = pixels(30, 71)
    replacement = root / "replacement.ppm"
    replacement.write_bytes(ppm(30, 71, other))
    short = root / "short.ppm"
    short.write_bytes(replacement.read_bytes()[:-1])
    full, staged, neighbor = [source_upload(source, 63, *rect)
                              for rect in [(0, 0, 63, 141), (17, 34, 30, 71), (16, 34, 30, 71)]]
    new = source_upload(other, 30, 0, 0, 30, 71)
    assert len({full, staged, neighbor, new}) == 4
    pending = source_crop(source, 16, 34, 63, width=30, height=71)
    from_file = source_crop(other, 7, 18, 30, width=15, height=35)
    from_crop = source_crop(source, 17 + 7, 34 + 18, 63, width=15, height=35)
    assert from_file != from_crop

    for path, winner, final in [
        (replacement, new, from_file),
        (short, neighbor, source_crop(source, 15, 34, 63, width=30, height=71)),
    ]:
        truncated = path == short
        view = preview_result(winner, threshold=False)
        # 8 is replace, 9 is apply-staged. Even a zero-frame replace retires the slot.
        frames = {9: view} if truncated else {8: view, 9: view}
        data = path.read_bytes()
        tail = [f"replace {len(data)} 1,32\n".encode() + data, b"apply-staged 1,32\n"]
        last_tick, _ = check_staging_stream(launcher, bundle, original, tail, frames, last_tick)
        last_tick = check_staging_window(
            scratch, probe, bundle, original, root / path.stem, last_tick,
            staging=["stage-selection", "1:18", f"open:{path}"],
            uploads=[full, neighbor] if truncated else [full, new, new],
            pending=pending, final=final, truncated=truncated)
        print(f"strict-window-supersede{'-short' if truncated else ''}: {lane} slot 3 {view[2]}, "
              f"stdin Finish({len(frames)}), window Finish({len(frames) + 1})", flush=True)

    # Reverse priority using the very same valid file. Open is window-local
    # until Space, so no replace command should reach the runtime this time.
    assert replacement.read_bytes() == ppm(30, 71, other)
    last_tick = check_staging_window(
        scratch, probe, bundle, original, root / "selection", last_tick,
        staging=[f"open:{replacement}", "stage-selection", "1:18"],
        uploads=[full, staged, staged], pending=pending, final=from_crop)
    print(f"strict-window-selection-wins: {lane} retained full save and live (16,34) export; "
          f"both redraws matched staged (17,34) slot 3 {fnv1a64(staged)}, nested export (24,52), "
          f"last tick {last_tick}, Finish(3)", flush=True)

    # Stage (17,34), move and stage (16,34), then leave (15,34) live.
    # In the stream, select inside the winning image between the two applies.
    # Even replaying the *same* snapshot would now draw the wrong pixels.
    live = source_upload(source, 63, 15, 34, 30, 71)
    nested = source_upload(source, 63, 16 + 7, 34 + 18, 15, 35)
    assert len({full, staged, neighbor, live, nested}) == 5
    tail = [b"stage-selection\n", b"event 1,49\n", b"apply-staged 1,32\n",
            b"event 1,67\n", b"apply-staged 1,32\n"]
    frames = {10: preview_result(neighbor, threshold=False), 12: preview_result(nested, threshold=False)}
    last_tick, transcript = check_staging_stream(launcher, bundle, original, tail, frames, last_tick)
    last_tick = check_staging_window(
        scratch, probe, bundle, original, root / "restaged", last_tick,
        staging=["stage-selection", "1:18", "stage-selection", "1:18"],
        uploads=[full, neighbor, neighbor],
        pending=source_crop(source, 15, 34, 63, width=30, height=71),
        final=source_crop(source, 23, 52, 63, width=15, height=35))
    print(f"strict-window-restaged: {lane} pending (15,34), both redraws matched (16,34) "
          f"{frames[10][2]}, second forced apply drew nested (23,52) {frames[12][2]}, "
          f"stdin Finish(2), window Finish(3), last tick {last_tick}", flush=True)
    retained, cleared = check_empty_stage(scratch, launcher, probe, bundle, lane, last_tick,
                                           original, source, full, staged)
    return {"restaged": transcript, "retained": retained, "cleared": cleared}


def check_empty_stage(scratch, launcher, probe, bundle, lane, last_tick, original, source, full, staged):
    # Both streams have already captured (17,34) and panned left. Leaving
    # selection mode is an edit, not a request to discard the captured bytes.
    reset, apply = b"event 1,90\n", b"apply-staged 1,32\n"
    last_tick, retained = check_staging_stream(
        launcher, bundle, original, [reset, apply],
        {9: preview_result(staged, threshold=False)}, last_tick)

    # Insert an empty capture before apply. Then select again and force a
    # second apply to check both the committed source and the consumed slot.
    fresh = source_upload(source, 63, 16, 35, 31, 70)
    assert len({full, staged, fresh}) == 3
    frames = {10: preview_result(full, threshold=False), 12: preview_result(fresh, threshold=False)}
    last_tick, cleared = check_staging_stream(
        launcher, bundle, original, [reset, b"stage-selection\n", apply, b"event 1,67\n", apply],
        frames, last_tick)
    last_tick = check_staging_window(
        scratch, probe, bundle, original, original.parent / "cleared", last_tick,
        staging=["stage-selection", "1:18", "Z:6", "stage-selection"],
        uploads=[full, full, full], pending=None,
        final=source_crop(source, 16, 35, 63, width=31, height=70))
    print(f"strict-window-cleared: {lane} reset alone kept {fnv1a64(staged)}, empty staging drew nothing; "
          f"both redraws matched full {frames[10][2]}, fresh (16,35) {frames[12][2]}, "
          f"stdin Finish(1)/Finish(2), window Finish(3), last tick {last_tick}", flush=True)
    return retained, cleared


def check_staging_window(scratch, probe, bundle, original, work, last_tick, *,
                         staging, uploads, pending, final, truncated=False):
    work.mkdir()
    views = [preview_result(upload, threshold=False) for upload in uploads]
    final_key = "1:18" if truncated else "C:8"

    run = subprocess.run([
        scratch / "NativeWindow", probe, bundle, "160,120", "--registration", "reload",
        "--input-file", original, "--require-initial-frame",
        *(arg for i in range(len(views)) for arg in ("--capture-installed", work / f"installed-{i}.rgba")),
        *(arg for i in range(3) for arg in ("--save-to", work / f"saved-{i}.ppm")),
        "--check-keys", "C:8", "2:19", "3:20", "5:23", "8:28", *staging,
        f"export:{work / 'pending.ppm'}", "save", " :49",
        f"export:{work / 'after.ppm'}", "save", " :49", "save", final_key, f"export:{work / 'final.ppm'}",
    ], cwd=work, capture_output=True, text=True, timeout=240,
        env=dict(os.environ, NUIS_TEST_WINDOW_WIRE="capture-upload", NUIS_TEST_BATCH_UPLOAD_DIR=str(work),
                 NUIS_TRACE_PROVIDER_REQUESTS="1"))
    assert run.returncode == 0, run.stdout + run.stderr
    assert re.findall(r"^nuis: provider_request=(.*)$", run.stderr, re.M) == provider_requests(len(views)), run.stderr
    after = 1 if truncated else 2
    total = len(views)
    # File Open is window-local. Staging takes a wire sequence number
    # without passing through the ordinary key responder.
    edits = [action for action in staging if not action.startswith("open:")]
    keys = "".join(action[0] for action in edits if action != "stage-selection")
    check_key_replies(run.stdout, [(ord(c), False, 1) for c in "C2358" + keys] +
                      [(32, not truncated, after), (32, True, total), (ord(final_key[0]), False, total)])
    pending_seq = 7 + len(edits)
    close_seq = pending_seq + 6
    assert re.findall(r"^ack=(\d+) ", run.stdout, re.M) == [
        str(i) for i in range(close_seq + 1) if i - pending_seq not in (0, 2, 5)], run.stdout
    for seq, edit in enumerate(edits, 7):
        if edit == "stage-selection":
            assert f"ack={seq} no-frame assignments=1" in run.stdout.splitlines(), run.stdout
    exports = [("pending", pending, 1), ("after", pending if truncated else None, after),
               ("final", final, total)]
    expected_exports = []
    for name, data, assignment in exports:
        path = work / f"{name}.ppm"
        if data is None:
            assert not path.exists(), path
            expected_exports.append(f"no-selection assignments={assignment}")
        else:
            assert path.read_bytes() == data, path
            expected_exports.append(f"written assignments={assignment}")
    assert re.findall(r"^source-export=(.*)$", run.stdout, re.M) == expected_exports, run.stdout
    assert re.findall(r"^saved-presented assignment=(\d+)$", run.stdout, re.M) == ["1", str(after), str(total)]
    assert run.stdout.splitlines()[-2:] == [
        f"ack={close_seq} no-frame assignments={total}", f"native-window-finished assignments={total}"]
    (work / "acks").write_text(run.stdout)
    for i, upload in enumerate(uploads):
        assert (work / f"slot3-{i}.rgba").read_bytes() == upload, (work, i)
    for i, assignment in enumerate([1, after, total]):
        assert (work / f"saved-{i}.ppm").read_bytes() == views[assignment - 1][1], (work, i)
    return check_frames(bundle, work, views, last_tick)


if __name__ == "__main__":
    if not __debug__:
        sys.exit("the live evidence check requires Python assertions")
    scratch, launcher, stage0, candidate, probe = (Path(arg).resolve() for arg in sys.argv[1:])
    transcripts = {}
    for lane, bundle in [("stage0", stage0), ("candidate", candidate)]:
        last_tick = check(scratch, launcher, bundle, lane)
        last_tick = check_compact(scratch, launcher, bundle, lane, last_tick)
        last_tick = check_apply(scratch, launcher, bundle, lane, last_tick)
        transcripts[lane] = check_supersede(scratch, launcher, probe, bundle, lane, last_tick)
    for case, replies in transcripts["stage0"].items():
        assert replies == transcripts["candidate"][case], (case, "wire replies differ")
    files = ["acks", "final.ppm"]
    for i in range(3):
        files.extend([f"slot3-{i}.rgba", f"installed-{i}.rgba", f"saved-{i}.ppm"])
    for case in ("selection", "restaged", "cleared"):
        reference = scratch / "stage0-supersede" / case
        actual = scratch / "candidate-supersede" / case
        for name in files + ([] if case == "cleared" else ["pending.ppm"]):
            assert (reference / name).read_bytes() == (actual / name).read_bytes(), (case, name)
    print("strict-window-selection-wins: stage0 and candidate matched uploads, frames, exports, saves and acks")
    print("strict-window-restaged: both window outputs and strict wire replies matched")
    print("strict-window-cleared: both window outputs and both strict control streams matched")
