"""Check crop/filter undo across successful and rejected document replacements."""
import os
from pathlib import Path
import re
import subprocess
import sys

from native_batch_preview import preview_documents
from native_crop_scenario import REPLACEMENT_SIZE, crop_scenario
from native_preview_pixels import (check_preview_bindings, check_provider_frames, fnv1a64, pixels, ppm,
                                   preview_result, source_crop, source_upload)


def mirror_rows(upload):
    # Mirror the 32 sampled RGBA texels in each row, not the 30 source
    # columns, the bytes within a texel, or the screen-space alpha stamp.
    assert len(upload) == 32 * 24 * 4
    return b"".join(upload[pos:pos + 4] for row in range(0, len(upload), 32 * 4)
                    for pos in range(row + 31 * 4, row - 1, -4))


def reopened_uploads(work, color_view, rejected):
    # Read the actual Save output after checking it against the source oracle.
    saved = (work / "saved-3.ppm").read_bytes()
    assert saved == color_view[1]
    rgb = saved[len(b"P6\n160 120\n255\n"):]
    center = source_crop(rgb, 40, 30)
    for name in ("reloaded.ppm", "restored.ppm", "pending-replacement.ppm"):
        assert (work / name).read_bytes() == center, name
    if rejected:
        shifted = source_crop(rgb, 41, 30)
        assert shifted != center
        for name in ("before-refusal.ppm", "after-refusal.ppm"):
            assert (work / name).read_bytes() == shifted, name
    sampled = source_upload(rgb, 160, 0, 0, 160, 120)
    # F acts on the new P6 samples, even though the saved image is itself mirrored.
    flipped = mirror_rows(sampled)
    assert flipped != sampled
    return flipped, sampled, flipped


def replacement_uploads(work):
    # Use a third shape so neither the old stride nor the rejected file can
    # accidentally produce the right samples. Undo left horizontal flip on.
    width, height = REPLACEMENT_SIZE
    rgb = pixels(width, height)
    assert (work / "complete.ppm").read_bytes() == ppm(width, height, rgb)
    assert not (work / "stale-selection.ppm").exists()
    w, h = width // 2, height // 2
    x, y = (width - w) // 2, (height - h) // 2
    center = source_crop(rgb, x, y, width, width=w, height=h)
    assert (work / "new-center.ppm").read_bytes() == center
    live = source_crop(rgb, x + 1, y + 1, width, width=w, height=h)
    assert live != center and (work / "new-live.ppm").read_bytes() == live
    assert not (work / "applied-selection.ppm").exists()
    # Address the original P6 directly. Neither the exported center nor the
    # mirrored preview is a source of truth for the document after Apply.
    nw, nh = w // 2, h // 2
    nx, ny = x + (w - nw) // 2, y + (h - nh) // 2
    nested = source_crop(rgb, nx, ny, width, width=nw, height=nh)
    assert (work / "new-nested.ppm").read_bytes() == nested
    assert not (work / "pending-nested.ppm").exists()
    assert not (work / "applied-nested.ppm").exists()
    iw, ih = nw // 2, nh // 2
    inner = source_crop(rgb, nx + (nw - iw) // 2, ny + (nh - ih) // 2, width, width=iw, height=ih)
    assert (work / "inner-center.ppm").read_bytes() == inner
    full = source_upload(rgb, width, 0, 0, width, height)
    captured = source_upload(rgb, width, x, y, w, h)
    panned = source_upload(rgb, width, x + 1, y + 1, w, h)
    second = source_upload(rgb, width, nx, ny, nw, nh)
    # The 23-row document fills 24 sample rows: repeat row zero, not row 22.
    row = 32 * 4
    assert second[:row] == second[row:2 * row] != second[2 * row:3 * row]
    samples = (full, captured, second)
    mirrored = tuple(mirror_rows(upload) for upload in samples)
    assert len({*samples, *mirrored, panned, mirror_rows(panned)}) == 8
    return mirrored


def check_bindings(bundle, uploads, *, undo_flip):
    stream = (bundle / "nuis.runtime.provider-result-stream.toml").read_text()
    args = re.findall(r'^dispatch_arguments = "([^"]+)"$', stream, re.M)
    assert len(args) == len(uploads), args
    fixed_storage = []
    fixed_uniform = []
    for i, (wire, upload) in enumerate(zip(args, uploads)):
        gray = i == 1 or (i == 2 and undo_flip)
        storage, expected = check_preview_bindings(wire, fnv1a64(upload), grayscale=gray)
        fixed_storage.append(wire.replace(expected, "uniform"))
        fixed_uniform.append(wire.replace(storage, "storage"))
    # Only storage may change across reloads, turning F off and undoing F.
    unchanged = fixed_uniform if undo_flip else fixed_storage
    assert unchanged[1] == unchanged[2], args
    assert len(set(fixed_uniform[2:])) == 1, args
    if len(args) > 3:
        assert args[3] == args[5] and args[3] != args[4], args
    return args


def check_replies(stdout, views, edits, saves, scenario):
    keys = f"C2358{edits}1 U C"
    exports = ["written assignments=1", "no-selection assignments=2", "written assignments=3"]
    if edits == "FG":
        keys += "Z CZF "
        exports.append("written assignments=4")
        if scenario.rejected_open:
            keys += "C2 Z"
            exports.extend(["written assignments=5"] * 2)
        keys += "U CZ C24 CZ C"
        exports.extend(["written assignments=6", "written assignments=6",
                        "no-selection assignments=7", "written assignments=7",
                        "written assignments=7", "no-selection assignments=8", "written assignments=8",
                        "no-selection assignments=8", "no-selection assignments=9", "written assignments=9"])
    assert re.findall(r"^responder-key=(\d+)$", stdout, re.M) == [str(ord(k)) for k in keys], stdout
    assert re.findall(r"^source-export=(.*)$", stdout, re.M) == exports, stdout
    assert re.findall(r"^saved-presented assignment=(\d+)$", stdout, re.M) == [str(i + 1) for i in saves], stdout
    expected = []
    installed = 0
    events, refused_seq = scenario.session_events()
    for seq, event in enumerate(events):
        if event.startswith("export:"):
            continue
        detail = "no-frame"
        if event in ("initial", " :49") and seq != refused_seq:
            digest = int(fnv1a64(views[installed][0]), 16)
            detail = f"frame=160x120 rgba8={digest:x}"
            installed += 1
        expected.append(f"ack={seq} {detail} assignments={installed}")
    assert installed == len(views), stdout
    expected.append(f"native-window-finished assignments={installed}")
    assert [line for line in stdout.splitlines() if line.startswith(("ack=", "native-window-finished"))] == expected, stdout


def run_window(scratch, probe, bundle, work, original, scenario, count, saves):
    run = subprocess.run([
        scratch / "NativeWindow", probe, bundle, "160,120", "--registration", "reload",
        "--input-file", original, "--require-initial-frame",
        *(arg for i in range(count) for arg in ("--capture-installed", work / f"installed-{i}.rgba")),
        *(arg for i in range(len(saves)) for arg in ("--save-to", work / f"saved-{i}.ppm")),
        "--check-keys", *scenario.actions,
    ], cwd=work, capture_output=True, text=True, timeout=240,
        env=dict(os.environ, NUIS_TEST_WINDOW_WIRE="capture-upload", NUIS_TEST_BATCH_UPLOAD_DIR=str(work),
                 NUIS_TRACE_PROVIDER_REQUESTS="1"))
    assert run.returncode == 0, run.stdout + run.stderr
    assert re.findall(r"^nuis: provider_request=(.*)$", run.stderr, re.M) == [
        "connect", *(f"dispatch:{i}" for i in range(count)), f"finish:{count}"], run.stderr
    return run


def check(scratch, probe, bundle, lane, edits, last_tick, *, reject=False):
    case = {"G": "crop-filter", "GF": "crop-flip", "FG": "crop-mirrored-gray"}[edits]
    if reject:
        assert edits == "FG"
        case = "crop-rejected-replacement"
    work = scratch / f"{case}-{lane}"
    work.mkdir()
    source = pixels(63, 141)
    original = work / "original.ppm"
    original.write_bytes(ppm(63, 141, source))
    full = source_upload(source, 63, 0, 0, 63, 141)
    crop = source_upload(source, 63, 17, 34, 30, 71)
    live = source_upload(source, 63, 16, 34, 30, 71)
    mirrored = mirror_rows(crop)
    assert len({full, crop, live, mirrored, mirror_rows(live)}) == 5
    # Both two-edit orders apply the same image. Undo keeps the first edit.
    applied = mirrored if "F" in edits else crop
    restored = mirrored if edits == "FG" else crop
    undo_flip = edits == "GF"
    views = [preview_result(full, threshold=False),
             preview_result(applied, threshold=False, grayscale=True),
             preview_result(restored, threshold=False, grayscale=undo_flip)]
    assert views[1][0] != views[2][0]
    if not last_tick:
        assert not list(bundle.glob("nuis.runtime.provider-result*")), "expected a fresh provider stream"
    reopen = edits == "FG"
    count = 9 if reopen else 3
    # Expected installed view at each Save, independent of the scripted keys.
    saves = [0, 1, 1, 2]
    if reopen:
        saves.extend([2, 3, 3, 4])
        if reject:
            saves.extend([4, 4])
        saves.extend([4, 5, 5, 6, 6, 7, 7, 8])
    scenario = crop_scenario(work, edits, reject=reject)
    run = run_window(scratch, probe, bundle, work, original, scenario, count, saves)
    assert original.read_bytes() == ppm(63, 141, source)
    assert (work / "live.ppm").read_bytes() == source_crop(source, 16, 34, 63, width=30, height=71)
    assert not (work / "absent.ppm").exists()
    # Selecting again must address the applied crop, not the original or its live neighbor.
    assert (work / "nested.ppm").read_bytes() == source_crop(source, 17 + 7, 34 + 18, 63, width=15, height=35)
    expected_uploads = [full, applied, restored]
    if reopen:
        replacements = reopened_uploads(work, views[2], reject)
        assert set(replacements).isdisjoint(expected_uploads)
        expected_uploads.extend(replacements)
        views.extend(preview_result(upload, threshold=False) for upload in replacements)
        assert len({bytes(v[0]) for v in views[:5]}) == 5
        for upload in replacement_uploads(work):
            assert upload not in expected_uploads
            view = preview_result(upload, threshold=False)
            assert all(view[0] != previous[0] for previous in views)
            expected_uploads.append(upload)
            views.append(view)
    check_replies(run.stdout, views, edits, saves, scenario)
    uploads = [(work / f"slot3-{i}.rgba").read_bytes() for i in range(count)]
    assert uploads == expected_uploads, (case, lane, [fnv1a64(u) for u in uploads])
    args = check_bindings(bundle, uploads, undo_flip=undo_flip)
    for i, (rgba, _, _) in enumerate(views):
        assert (work / f"installed-{i}.rgba").read_bytes() == rgba, (lane, "installed", i)
    for i, index in enumerate(saves):
        assert (work / f"saved-{i}.ppm").read_bytes() == views[index][1], (lane, "save", i)
    tick = check_provider_frames(bundle, views, last_tick, capture_dir=work)
    change = (f"slot 3 {fnv1a64(applied)} -> {fnv1a64(restored)}, uniform.x 69645 unchanged" if undo_flip
              else f"slot 3 {fnv1a64(applied)} unchanged, uniform.x 69645 -> 4109")
    if reject:
        print(f"strict-replacement-refusal: {lane} no draw, retained save and raw (41,30), "
              f"undo restored {views[5][2]}", flush=True)
    elif reopen:
        print(f"strict-crop-reopen: {lane} slot 3 {views[2][2]} -> {views[3][2]}, "
              f"RGBA {fnv1a64(views[3][0])}, one replacement draw, raw (40,30)", flush=True)
        print(f"strict-reopened-flip: {lane} slot 3 {views[3][2]} -> {views[4][2]} -> {views[5][2]}, "
              f"uniform unchanged, two fresh redraws, RGBA {fnv1a64(views[4][0])} -> {fnv1a64(views[5][0])}",
              flush=True)
    if reopen:
        width, height = REPLACEMENT_SIZE
        print(f"strict-complete-replacement: {lane} {case} {width}x{height}, "
              f"slot 3 {views[6][2]}, RGBA {fnv1a64(views[6][0])}, one new draw", flush=True)
        print(f"strict-recovered-crop: {lane} {case} slot 3 {views[7][2]}, RGBA {fnv1a64(views[7][0])}, "
              "one mirrored draw from (49,23), raw nested (73,34)", flush=True)
        print(f"strict-consecutive-crop: {lane} {case} slot 3 {views[8][2]}, RGBA {fnv1a64(views[8][0])}, "
              "one mirrored draw from (73,34), raw 24x11 at (85,40)", flush=True)
    print(f"strict-{case}: {lane} {change}, "
          f"RGBA {fnv1a64(views[1][0])} -> {fnv1a64(views[2][0])}, "
          f"nested (24,52), last tick {tick}, Finish({count})", flush=True)
    return run.stdout, args, work, tick


def inner_document(work):
    # Pin the final rectangle independently of the window's sequence of half selections.
    source = work / "inner-center.ppm"
    rgb = pixels(197, 93)
    raw = source_crop(rgb, 85, 40, 197, width=24, height=11)
    assert source.read_bytes() == raw, (work, "window export")
    return source, source_upload(rgb, 197, 85, 40, 24, 11)


def check_batch_handoff(probe, batch, control, recovered):
    # Both exports are identical. Require a new physical receipt even on the second launch.
    tick = recovered[-1]
    for _, bindings, work, _ in (control, recovered):
        source, upload = inner_document(work)
        original = source.read_bytes()
        assert upload != mirror_rows(upload)
        assert all(upload != (work / f"slot3-{i}.rgba").read_bytes() for i in range(len(bindings)))
        output = work / "batch"
        digests, tick = preview_documents(probe, batch, output, [(source, upload)],
                                          dict(os.environ, NUIS_TRACE_PROVIDER_REQUESTS="1"), after_tick=tick)
        assert source.read_bytes() == original, "batch modified the window export"
        rgba = (batch / "nuis.runtime.provider-result.0000.bin").read_bytes()
        assert all(rgba != (work / f"installed-{i}.rgba").read_bytes() for i in range(len(bindings)))
        print(f"strict-window-batch: {work.name} raw 24x11 {fnv1a64(original)}, slot 3 {digests[0]}, "
              f"RGBA {fnv1a64(rgba)}, tick {tick}, one color frame, Finish(1)", flush=True)


def compare_frames(left, right):
    _, bindings, reference, _ = left
    _, other_bindings, actual, _ = right
    assert bindings == other_bindings, "dispatch arguments differ"
    for i in range(len(bindings)):
        for name in (f"slot3-{i}.rgba", f"installed-{i}.rgba"):
            assert (reference / name).read_bytes() == (actual / name).read_bytes(), name


def compare_builds(stage0, candidate):
    replies, _, reference, _ = stage0
    other_replies, _, actual, _ = candidate
    assert replies == other_replies, "window replies differ"
    compare_frames(stage0, candidate)
    outputs = {p.name for p in reference.glob("*.ppm")}
    assert outputs == {p.name for p in actual.glob("*.ppm")}
    for name in outputs:
        assert (reference / name).read_bytes() == (actual / name).read_bytes(), name


def compare_draw(left, i, right, j):
    _, left_args, left_dir, _ = left
    _, right_args, right_dir, _ = right
    assert left_args[i] == right_args[j], (left_dir, right_dir)
    for name in ("slot3-{}.rgba", "installed-{}.rgba"):
        assert (left_dir / name.format(i)).read_bytes() == (right_dir / name.format(j)).read_bytes(), name
    # Save 2 is the still-installed frame while undo is pending.
    saved = (0, 1, 3)
    assert (left_dir / f"saved-{saved[i]}.ppm").read_bytes() == (right_dir / f"saved-{saved[j]}.ppm").read_bytes()


if __name__ == "__main__":
    if not __debug__:
        sys.exit("the live evidence check requires Python assertions")
    scratch, probe, stage0, candidate, *batches = (Path(arg).resolve() for arg in sys.argv[1:])
    if len(batches) not in (0, 2) or len({stage0, candidate, *batches}) != 2 + len(batches):
        sys.exit("expected independent reload and optional batch pairs")
    results = {"G": [], "GF": [], "FG": []}
    refusals = []
    for index, (lane, bundle) in enumerate((("stage0", stage0), ("candidate", candidate))):
        tick = 0
        for edits, runs in results.items():
            run = check(scratch, probe, bundle, lane, edits, tick)
            runs.append(run)
            tick = run[-1]
        # Undoing F must reproduce the first gray draw of the G-only control.
        compare_draw(results["GF"][-1], 2, results["G"][-1], 1)
        # F then G and G then F must agree before undo, including both bindings.
        compare_draw(results["FG"][-1], 1, results["GF"][-1], 1)
        refused = check(scratch, probe, bundle, lane, "FG", tick, reject=True)
        compare_frames(results["FG"][-1], refused)
        refusals.append(refused)
        if batches:
            check_batch_handoff(probe, batches[index], results["FG"][-1], refused)
    for runs in results.values():
        compare_builds(*runs)
    compare_builds(*refusals)
    print("strict-crop-filter: stage0 and candidate matched acks, bindings, uploads, installs, saves and exports")
    print("strict-crop-flip: both undo draws reproduced the unmirrored gray control")
    print("strict-crop-mirrored-gray: both edit orders matched before undo; undo G kept the mirrored crop")
    print("strict-replacement-refusal: both builds matched all nine control draws including consecutive crops")
