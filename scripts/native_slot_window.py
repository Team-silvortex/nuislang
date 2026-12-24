"""Shared AppKit entry and recovery through the uninstrumented CLI."""
import os
import re
import shutil
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory

from native_preview_pixels import (check_preview_bindings, check_provider_frames, fnv1a64, mirror_rows,
                                   pixels, ppm, preview_result, source_upload, storage_field)
from native_slot_history import (History, Replacement, appkit_keys, check_document_pair, check_history_pair,
                                 record_replacements, redraw_edits)
from native_slot_replay import (check_crossed_histories, check_missing_undo, check_replay_success,
                                check_replayed_pair, record_responder_keys, replay_stream)
from native_slot_records import (OUTPUT, RESULTS, SAMPLES, check_interrupted_refresh, check_records, check_session, file_identity,
                                 installation_snapshot, metal_tick, receipt_completion, registration_hash,
                                 withheld_output)

RESTART_FAULTS = {
    "partial-receipt": ("capture-partial-receipt", 2),
    "stream-install": ("capture-stream-install", 2),
    "short-stream-install": ("capture-stream-install", 1),
    "grow-stream-install": ("capture-stream-install", 2),
    "lost-finish-restart": ("capture-drop-first-frame", 1),
    "lost-finish-restart-gray": ("capture-drop-restart-gray", 2),
}


def window_input(scratch, lane, grid, *, xor_mask=0, size=(197, 93)):
    width, height = size
    source = pixels(width, height)
    if xor_mask:
        # Give each document distinct pixels without changing its dimensions.
        source = bytes(value ^ xor_mask for value in source)
    upload = source_upload(source, width, 0, 0, width, height, grid=grid)
    views = [preview_result(upload, threshold=False, grayscale=g, grid=grid) for g in (False, True)]
    original = scratch / f"{lane}.ppm"
    original.write_bytes(ppm(width, height, source))
    return original, upload, views


def check_request(work, target, upload, index, grid, slots):
    *actual, wire = (work / f"dispatch-{index}.txt").read_text().splitlines()
    assert actual == target, actual
    assert (work / f"slot{slots[1]}-{index}.rgba").read_bytes() == upload
    storage, uniform = check_preview_bindings(wire, fnv1a64(upload), grayscale=index > 0, slots=slots, grid=grid)
    assert wire.split("|") == [
        "nuis-shader-fragment-uniform-storage-v1", "height:u64:120", "instance_count:u64:1",
        "vertex_count:u64:3", "width:u64:160", uniform, storage], wire
    return wire


def open_window(scratch, program, bundle, original, work, env, *, frame_count=2, edits=None):
    keys = appkit_keys(frame_count, edits)
    capture = ["--capture-replacements", work] if any(isinstance(g, Replacement) for g in edits or ()) else []
    checkpoints = [work / f"retained-{i}.ppm" for i in range(keys.count("save"))]
    return subprocess.run([
        scratch / "NativeWindow", program, bundle, "160,120", "--registration", "reload",
        "--input-file", original, "--require-initial-frame",
        *(arg for i in range(frame_count) for arg in ("--capture-installed", work / f"installed-{i}.rgba")),
        *capture, *(arg for path in checkpoints for arg in ("--save-to", path)),
        "--save-to", work / "saved.ppm", "--check-keys", *keys, "save",
    ], cwd=work, capture_output=True, text=True, timeout=240, env=env)


def check_window_success(run, work, views, *, edits=None):
    assert run.returncode == 0, (run.returncode, run.stdout, run.stderr)
    assert run.stderr.splitlines().count("nuis: native_session_completed=1") == 1, run.stderr
    return check_presented_views(run, work, views, f"native-window-finished assignments={len(views)}", edits=edits)


def check_presented_views(run, work, views, terminal, *, edits=None):
    count = len(views)
    expected = [
        "ack=0 no-frame assignments=0",
        f"ack=1 frame=160x120 rgba8={int(fnv1a64(views[0][0]), 16):x} assignments=1",
    ]
    close, index = 2, 1
    no_frames = []
    for group in redraw_edits(count, edits):
        # Staging a document emits neither an event nor an acknowledgement.
        for key in () if isinstance(group, Replacement) else group:
            expected.extend([f"responder-key={ord(key)}", f"ack={close} no-frame assignments={index}"])
            close += 1
        if isinstance(group, Replacement) and group.rejected:
            expected.extend(["responder-key=32", f"ack={close} no-frame assignments={index}",
                             f"saved-presented assignment={index}"])
            no_frames.append((close, index))
            close += 1
            continue
        digest = int(fnv1a64(views[index][0]), 16)
        expected.extend(["responder-key=32",
                         f"ack={close} frame=160x120 rgba8={digest:x} assignments={index + 1}"])
        close += 1
        index += 1
    expected.extend([f"saved-presented assignment={count}", f"ack={close} no-frame assignments={count}", terminal])
    assert run.stdout.splitlines() == expected, run.stdout
    assert len(list(work.glob("installed-*"))) == count
    for i, (rgba, _, _) in enumerate(views):
        assert (work / f"installed-{i}.rgba").read_bytes() == rgba
    for i, (_, assignments) in enumerate(no_frames):
        assert (work / f"retained-{i}.ppm").read_bytes() == views[assignments - 1][1]
    assert (work / "saved.ppm").read_bytes() == views[-1][1]
    return tuple(no_frames)


def collect_results(bundle, work):
    for name in RESULTS:
        shutil.move(bundle / name, work / name)


def check_receipt_refusal(run, work, *, mismatch=False):
    reason = ("registration refresh rejected prior output: mismatched-input_evidence_hash"
              if mismatch else f"registration refresh requires prior provider output: missing `{OUTPUT}`")
    assert run.returncode == 1, (run.returncode, run.stdout, run.stderr)
    diagnostics = [line for line in run.stderr.splitlines() if "registration refresh" in line]
    assert diagnostics == [reason], run.stderr
    assert "nuis: provider_request=" not in run.stderr and "nuis: native_session_completed=" not in run.stderr
    assert run.stdout.splitlines() == ["native-window-failed missing-ack child-status=1 assignments=0"], run.stdout
    assert not list(work.glob("installed-*")) and not (work / "saved.ppm").exists()
    return reason


def check_transport_loss(run, work, target, reason, *, color=None):
    assert run.returncode == 87, (run.returncode, run.stdout, run.stderr)
    assert reason in run.stderr, run.stderr
    assert "nuis: native_session_completed=" not in run.stderr and "provider cleanup failed" not in run.stderr
    requests = ["connect", "dispatch:0"]
    acks = ["ack=0 no-frame assignments=0"]
    installed = []
    if color is not None:
        requests.append("dispatch:1")
        # G commits a filter edit, not a frame. Space must not commit event 3.
        acks.extend([f"ack=1 frame=160x120 rgba8={int(fnv1a64(color), 16):x} assignments=1",
                     "responder-key=71", "ack=2 no-frame assignments=1", "responder-key=32"])
        installed.append(work / "installed-0.rgba")
        assert installed[0].read_bytes() == color
    acks.append(f"native-window-failed missing-ack child-status=87 assignments={len(installed)}")
    assert re.findall(r"^nuis: provider_request=(.*)$", run.stderr, re.M) == requests, run.stderr
    assert run.stdout.splitlines() == acks, run.stdout
    assert list(work.glob("installed-*")) == installed and not (work / "saved.ppm").exists()
    return captured_replies(work, target, len(requests) - 1)


def captured_replies(work, target, count):
    assert len(list(work.glob("dispatch-*.txt"))) == len(list(work.glob("slot*.rgba"))) == count
    # The tap records the server's best-effort error before the closed socket
    # rejects it. The client must still see transport loss, not a rejection.
    hello, *encoded = [row.split("\t") for row in (work / "provider-replies.tsv").read_text().splitlines()]
    assert hello == ["hello", *target], hello
    return encoded


def check_first_disconnect(run, work, target):
    reason = "native draw provider: window probe disconnected before dispatch 0 reply"
    encoded = check_transport_loss(run, work, target, reason)
    assert (work / "worker-sends").read_text() == "0\n"
    assert encoded == [["rejected", "0", "Receive", "Exchange"]], encoded


def check_lost_frame(run, work, target, wires, upload, pixels, prior_tick):
    count = len(wires)
    assert count == len(pixels) and count in (1, 2)
    ordinal = "first" if count == 1 else "second"
    reason = f"runtime IPC flush failed: lost {ordinal} completed frame"
    encoded = check_transport_loss(run, work, target, reason, color=pixels[0] if count == 2 else None)
    assert encoded[count * 2:] == [["fault", str(count - 1), f"Lost{ordinal.title()}Frame"],
                                  ["rejected", str(count - 1), "Dispatch", "Exchange"]], encoded
    return check_completed_draws(work, encoded, wires, upload, pixels, prior_tick)


def check_draw_receipt(encoded, i, wire, upload, rgba):
    released, frame = encoded[2 * i:2 * i + 2]
    assert released == ["released", str(i), str(len(upload)), fnv1a64(upload)], released
    assert len(frame) == 7 and frame[:2] == ["frame", str(i)] and frame[2], frame
    assert frame[3:6] == ["metal:apple-silicon-gpu", wire, fnv1a64(rgba)], frame
    return metal_tick(frame[6])


def check_completed_draws(work, encoded, wires, upload, pixels, prior_tick):
    count = len(wires)
    assert count == len(pixels)
    assert (work / "worker-sends").read_text() == f"{count}\n"
    assert len(list(work.glob("completed-*.rgba"))) == count
    ticks = []
    for i, (wire, rgba) in enumerate(zip(wires, pixels)):
        assert (work / f"completed-{i}.rgba").read_bytes() == rgba
        tick = check_draw_receipt(encoded, i, wire, upload, rgba)
        assert tick > prior_tick, "physical completion was not fresh"
        ticks.append(tick)
        prior_tick = tick
    return ticks


def check_restart_clock(bundle, first_frame, prior_tick, tick, *, frame_count=2):
    completion, first_tick = receipt_completion(bundle)
    assert f'completion_wire = "{completion}"' in first_frame.splitlines()
    if frame_count == 1:
        assert prior_tick < first_tick == tick
    else:
        assert frame_count == 2 and prior_tick < first_tick < tick
    return first_tick


def check_requests(run, count):
    expected = ["connect", *(f"dispatch:{i}" for i in range(count)), f"finish:{count}"]
    assert re.findall(r"^nuis: provider_request=(.*)$", run.stderr, re.M) == expected, run.stderr


def check_finish_loss(run, work, views):
    assert run.returncode == 87, (run.returncode, run.stdout, run.stderr)
    assert "runtime IPC flush failed: lost Finish receipt" in run.stderr, run.stderr
    assert "nuis: native_session_completed=" not in run.stderr and "provider cleanup failed" not in run.stderr
    check_requests(run, 2)
    check_presented_views(run, work, views, "native-window-failed after-close-ack child-status=87 assignments=2")


def check_frame_receipts(frames, encoded, count=2):
    assert len(frames) == count
    for index, frame in enumerate(frames):
        reply = encoded[2 * index + 1]
        for key, value in (("request_id", reply[2]), ("completion_wire", reply[6])):
            assert re.findall(rf'^{key} = "([^"]+)"$', frame, re.M) == [value], (key, reply)


def check_published_pair(bundle, before, frames, encoded):
    # A lost Closed is not a failed dispatch: persistence already happened.
    assert encoded[4:] == [["closed", "2"], ["fault", "2", "LostFinish"],
                           ["rejected", "2", "Finish", "Exchange"]], encoded
    check_frame_receipts(frames, encoded)
    after = installation_snapshot(bundle)
    assert after.keys() - before.keys() == set(RESULTS)
    check_session(before, {k: v for k, v in after.items() if k not in RESULTS}, first=False)
    return after


def check_preserved_publication(bundle, published, views, capture, grid, slots, published_tick):
    # Compare identities as well as bytes: even replacing an old file with an
    # identical copy would mean the interrupted session published something.
    current = installation_snapshot(bundle)
    if len(views) == 1:
        assert not (bundle / RESULTS[1]).exists(), "uncommitted second frame survived rollback"
        check_payload_manifest(bundle, 1)
    assert current.keys() == published.keys(), current.keys() ^ published.keys()
    for name, identity in published.items():
        assert current[name] == identity, f"interrupted restart changed {name}"
    assert check_provider_frames(bundle, views, capture_dir=capture, slots=slots, grid=grid) == published_tick


def check_checkpoints(work, published, checkpoints):
    expected = [f"{published[name][-1].hex()}  {name}" for name in RESULTS]
    for checkpoint in checkpoints:
        recorded = (work / f"{checkpoint}.sha256").read_text().splitlines()
        assert recorded == expected, f"published pair changed at {checkpoint}"


def check_gray_checkpoints(work, published):
    check_checkpoints(work, published, ("after-color", "before-gray-drop"))


def check_partial_receipt(work, published):
    check_checkpoints(work, published, ("during-write",))
    assert file_identity(work / "live-receipt")[-1] == published[OUTPUT][-1]
    stage = work / "partial"
    assert {p.name for p in stage.iterdir()} == {p.name for p in (*RESULTS, OUTPUT)}
    total = int((work / "receipt-size").read_text())
    partial = (stage / OUTPUT).stat().st_size
    assert 0 < partial == total // 2 < total, (partial, total)
    for name in RESULTS:
        assert file_identity(stage / name)[-1] != published[name][-1], f"stale staged result: {name}"
    return stage


def check_payload_manifest(directory, count):
    assert count > 0
    stream = (directory / RESULTS[-1]).read_text()
    header, *frames = stream.split("[[frame]]\n")
    assert re.findall(r"^frame_count = (.*)$", header, re.M) == [str(count)]
    assert len(frames) == count
    if count == 1:
        assert str(RESULTS[1]) not in stream
    for i, frame in enumerate(frames):
        name = f"nuis.runtime.provider-result.{i:04}.bin"
        payload = (directory / name).read_bytes()
        for key, value in (("index", str(i)), ("payload_path", f'"{name}"'),
                           ("payload_byte_length", str(len(payload))), ("payload_hash", f'"{fnv1a64(payload)}"')):
            assert re.findall(rf"^{key} = (.*)$", frame, re.M) == [value], (i, key)


def check_stream_install(work, published, first_reply, *, frame_count=2):
    journal, replacement = work / "journal", work / "replacement"
    names = {*RESULTS, OUTPUT} & published.keys()
    assert {RESULTS[0], RESULTS[-1], OUTPUT} <= names
    assert frame_count in (1, 2)
    incoming = {*RESULTS[:frame_count], RESULTS[-1], OUTPUT}
    assert {p.name for p in journal.iterdir()} == {name.name for name in names}
    assert {p.name for p in replacement.iterdir()} == {name.name for name in incoming}
    for name in names:
        old = published[name][-1]
        assert file_identity(journal / name)[-1] == old, f"wrong rollback version: {name}"
        if name in incoming:
            assert file_identity(replacement / name)[-1] != old, f"stale replacement: {name}"
    # The Metal receipt describes the first draw, not the last presented frame.
    completion, _ = receipt_completion(replacement)
    assert completion == first_reply[6], "replacement receipt names another completion"
    digest, = re.findall(r'^native_output_hash = "([^"]+)"$', (replacement / OUTPUT).read_text(), re.M)
    assert digest == first_reply[5], "replacement receipt names another frame"
    if names != incoming:
        check_payload_manifest(replacement, frame_count)
    return replacement


def check_resized_commit(bundle, published, frame_count):
    current = installation_snapshot(bundle)
    assert frame_count in (1, 2)
    assert (RESULTS[1] in published) == (frame_count == 1)
    assert current.keys() ^ published.keys() == {RESULTS[1]}, "only frame 1 may enter or leave"
    assert (bundle / RESULTS[1]).is_file() == (frame_count == 2)
    assert not any((bundle / name).exists() for name in (".nuis-provider-stage", ".nuis-rollback"))
    for name, identity in current.items():
        if name == RESULTS[1]:
            continue  # Newly added payload, validated against its own stream record below.
        if name in (RESULTS[0], RESULTS[-1], OUTPUT):
            assert identity[-1] != published[name][-1], f"stale result: {name}"
        else:
            assert identity == published[name], f"resized commit changed {name}"
    check_payload_manifest(bundle, frame_count)


def check_uniform_only_redraw(wires, uniform_slot):
    """Both live requests already passed the layout and pixel checks."""
    color, gray = (wire.split("|") for wire in wires)
    assert len(color) == len(gray), wires
    changed = [(a, b) for a, b in zip(color, gray) if a != b]
    prefix = f"fragment.uniform.{uniform_slot}:"
    assert len(changed) == 1 and all(field.startswith(prefix) for field in changed[0]), wires


def check_mirrored_storage(wires, mirrored, slot, grid, upload):
    """Require the same first draw and change just the second storage digest."""
    color, gray = wires
    mirror_color, mirror_gray = mirrored
    assert mirror_color == color, "flip affected frame 0"
    check_storage_only_redraw(gray, mirror_gray, slot, grid, upload)


def check_storage_only_redraw(gray, mirror_gray, slot, grid, upload):
    before = storage_field(slot, fnv1a64(upload), grid)
    after = storage_field(slot, fnv1a64(mirror_rows(upload, grid=grid)), grid)
    fields = gray.split("|")
    assert before != after and fields.count(before) == 1, gray
    fields[fields.index(before)] = after
    assert mirror_gray.split("|") == fields, (gray, mirror_gray)


def check_write_failure(run, work, views, *, stream_install=False):
    assert run.returncode == 85, (run.returncode, run.stdout, run.stderr)
    reason = (f"failed to install provider result `{RESULTS[-1]}`" if stream_install
              else "injected partial provider receipt write")
    assert reason in run.stderr and "rollback incomplete" not in run.stderr, run.stderr
    assert "nuis: native_session_completed=" not in run.stderr and "provider cleanup failed" not in run.stderr
    check_requests(run, len(views))
    check_presented_views(run, work, views, f"native-window-failed after-close-ack child-status=85 assignments={len(views)}")


def probe_window(scratch, probe, bundle, original, work, env, mode, *, frame_count=2, edits=None):
    work.mkdir()
    fault = dict(env, NUIS_TEST_WINDOW_WIRE=mode,
                 NUIS_TEST_BATCH_UPLOAD_DIR=str(work), NUIS_TEST_WINDOW_CONTROLS=str(work))
    return open_window(scratch, probe, bundle, original, work, fault, frame_count=frame_count, edits=edits)


def check_captured_stream(image, captures, target, uploads, views, grid, slots, last_tick):
    """Join each released upload and physical fence to its saved payload."""
    count = len(views)
    assert len(uploads) == count
    assert (captures / "worker-sends").read_text() == f"{count}\n"
    wires = [check_request(captures, target, pixels, i, grid, slots) for i, pixels in enumerate(uploads)]
    check_payload_manifest(image, count)
    final_tick = check_provider_frames(image, views, last_tick=last_tick, capture_dir=captures,
                                       slots=slots, grid=grid)
    frames = (image / RESULTS[-1]).read_text().split("[[frame]]\n")[1:]
    replies = captured_replies(captures, target, count)
    assert replies[2 * count:] == [["closed", str(count)]], replies
    check_frame_receipts(frames, replies, count)
    ticks = tuple(check_draw_receipt(replies, i, wires[i], pixels, views[i][0])
                  for i, pixels in enumerate(uploads))
    assert ticks[-1] == final_tick
    assert receipt_completion(image) == (replies[1][6], ticks[0])
    return wires, ticks


def check_sequence_bindings(sequence, grid, slots, upload):
    color, gray, mirror = sequence
    check_uniform_only_redraw((color, gray), slots[0])
    check_storage_only_redraw(gray, mirror, slots[1], grid, upload)


def check_undo_redraw(captures, wires, ticks, storage_slot):
    """Undo restores the draw arguments and bytes, not the earlier completion."""
    assert len(wires) == len(ticks) == 4
    assert wires[3] == wires[1], "undo changed the gray dispatch"
    assert ticks[1] < ticks[2] < ticks[3], "undo did not complete after the mirror"
    for prefix in (f"slot{storage_slot}", "installed"):
        gray = (captures / f"{prefix}-1.rgba").read_bytes()
        assert (captures / f"{prefix}-3.rgba").read_bytes() == gray, f"undo changed {prefix} bytes"


def check_edit_recordings(scratch, nuis, probe, bundle, original, work, env, grid, slots, target, upload, wires, last_tick):
    """Record each script in one window, then replay its own committed stream."""
    before = installation_snapshot(bundle)
    flipped = mirror_rows(upload, grid=grid)
    color = preview_result(upload, threshold=False, grid=grid)
    gray = preview_result(upload, threshold=False, grayscale=True, grid=grid)
    mirror = preview_result(flipped, threshold=False, grayscale=True, grid=grid)
    assert color[0] == (bundle / RESULTS[0]).read_bytes()
    assert gray[0] == (bundle / RESULTS[1]).read_bytes()
    with TemporaryDirectory(dir=work) as tmp:
        # A manifest is bound to its installation root. Restore the same
        # standalone artifact, never copy or rewrite the live manifest.
        artifact = bundle.parent / "nuis.compiled.artifact"
        identity = file_identity(artifact)
        image = Path(tmp) / "image"
        subprocess.run([nuis, "materialize-artifact", artifact, image, "--json"], cwd=artifact.parent,
                       stdout=subprocess.DEVNULL, check=True, timeout=180)
        yir = "ns_nova_image_showcase.yir"
        assert (image / yir).read_bytes() == (bundle / yir).read_bytes()
        assert not list(image.glob("nuis.runtime.provider-result*"))

        def record_and_replay(captures, uploads, views, prior, option, *, edits=None):
            run = probe_window(scratch, probe, image, original, captures, env, "capture-slots",
                               frame_count=len(views), edits=edits)
            no_frames = check_window_success(run, captures, views, edits=edits)
            check_requests(run, len(views))
            actual, ticks = check_captured_stream(image, captures, target, uploads, views, grid, slots, prior)
            recorded = installation_snapshot(image)
            program = probe.with_name("reload_replay")
            if option in ("--recorded-keys", "--recorded-inputs"):
                record_responder_keys(run, captures)
                if option == "--recorded-inputs":
                    record_replacements(captures, edits, no_frames)
                if len(views) == 4:
                    check_missing_undo(program, bundle, original, image, captures, target, ticks)
                    assert installation_snapshot(image) == recorded, "missing U changed the recording"
            run = replay_stream(program, bundle, original, captures, option, stream_dir=image)
            check_replay_success(run, target, ticks, no_frames)
            assert installation_snapshot(image) == recorded, "replay changed the recording"
            digests = tuple(fnv1a64((captures / f"installed-{i}.rgba").read_bytes()) for i in range(len(ticks)))
            return History(captures, actual, ticks, digests, no_frames)

        pair = record_and_replay(Path(tmp) / "mirror", (upload, flipped), (color, mirror), last_tick,
                                 "--flip-after-grayscale", edits=("GF",))
        mirrored = pair.wires
        check_mirrored_storage(wires, mirrored, slots[1], grid, upload)

        # G and F now have separate Space redraws. No control payload is copied
        # into this stream: the provider must publish three fresh completions.
        captures = Path(tmp) / "sequence"
        triple = record_and_replay(captures, (upload, upload, flipped), (color, gray, mirror),
                                   pair.ticks[-1], "--three-frames")
        sequence = triple.wires
        check_sequence_bindings(sequence, grid, slots, upload)
        assert sequence == [*wires, mirrored[1]], "continuous draws differ from controls"

        # Redraw all four frames in one connection; U must undo F, not G.
        restored = Path(tmp) / "undo"
        restored_history = record_and_replay(
            restored, (upload, upload, flipped, upload), (color, gray, mirror, gray), triple.ticks[-1], "--recorded-keys")
        undo, undo_ticks = restored_history.wires, restored_history.ticks
        assert undo[:3] == sequence, "undo recording changed the prefix"
        check_undo_redraw(restored, undo, undo_ticks, slots[1])

        # Both paths redraw gray at index 3. Only F leaves the mirror in history.
        histories = {}
        prior = undo_ticks[-1]
        for name, edits, last_upload, last_view in (("undo", "GFUU", upload, gray),
                                                    ("reflip", "GFFU", flipped, mirror)):
            path = Path(tmp) / f"history-{name}"
            history = record_and_replay(path, (upload, upload, flipped, upload, last_upload),
                                        (color, gray, mirror, gray, last_view), prior, "--recorded-keys", edits=edits)
            assert history.wires[:4] == undo, "history changed the four-draw prefix"
            history.retain_stream(image)
            histories[name] = history
            prior = history.ticks[-1]
        check_history_pair(histories["undo"], histories["reflip"], slots[1])
        check_crossed_histories(probe.with_name("reload_replay"), bundle, original, target,
                                histories["undo"], histories["reflip"])
        receipts = {name: (h.digests, h.ticks) for name, h in histories.items()}

        # The two portraits share dimensions and length, not pixels. Only
        # the final Space after U draws the current document without attaching it.
        replacement, fresh, (_, new_gray) = window_input(Path(tmp), "portrait", grid, size=(93, 197))
        third, latest, (_, latest_gray) = window_input(Path(tmp), "third", grid, size=(93, 197), xor_mask=0xA5)
        # Send every declared byte, but omit the last P6 sample. Only the
        # Nuis callback can refuse it; this is not a broken stdin transfer.
        broken = Path(tmp) / "truncated.ppm"
        broken.write_bytes(original.read_bytes()[:-1])
        invalid = Replacement(broken, rejected=True)
        controls, refused, resumed = {}, {}, {}
        for label, documents, extra, images, previews in (
            ("document", controls, (), (fresh,), (new_gray,)),
            ("refused", refused, (invalid,), (fresh,), (new_gray,)),
            ("third", resumed, (invalid, Replacement(third)), (fresh, latest), (new_gray, latest_gray)),
        ):
            reversed_upload = mirror_rows(images[-1], grid=grid)
            reversed_view = preview_result(reversed_upload, threshold=False, grayscale=True, grid=grid)
            for name, key, final, view in (("undo", "U", images[-1], previews[-1]),
                                           ("reflip", "F", reversed_upload, reversed_view)):
                path = Path(tmp) / f"{label}-{name}"
                history = record_and_replay(path, (upload, upload, flipped, upload, *images, final),
                                            (color, gray, mirror, gray, *previews, view), prior, "--recorded-inputs",
                                            edits=("G", "F", key, Replacement(replacement), *extra, "U"))
                assert history.wires[:4] == histories[name].wires[:4]
                history.retain_stream(image)
                documents[name] = history
                prior = history.ticks[-1]
            check_document_pair(documents["undo"], documents["reflip"], slots[1], grid,
                                after_refusal=documents is resumed)
        replacement.rename(Path(tmp) / "moved.ppm")
        broken.rename(Path(tmp) / "moved-truncated.ppm")
        third.rename(Path(tmp) / "moved-third.ppm")
        replacements = []
        for documents in (controls, refused, resumed):
            check_crossed_histories(probe.with_name("reload_replay"), bundle, original, target,
                                    documents["undo"], documents["reflip"], replace=True)
            for name, h in documents.items():
                if documents is not controls:
                    assert h.no_frames == ((9, 5),)
                    # With a subsequent third image only the first five draws match.
                    for i in range(5 if documents is resumed else 6):
                        assert h.draw(i, slots[1]) == controls[name].draw(i, slots[1]), (name, i)
                uploads = tuple(fnv1a64(h.draw(i, slots[1])[1]) for i in range(4, len(h.ticks)))
                replacements.append((name, h.digests, uploads, h.ticks, h.no_frames))
        assert file_identity(artifact) == identity, "edit control changed the artifact"
    assert installation_snapshot(bundle) == before, "edit control changed the original application"
    return ((fnv1a64(upload), fnv1a64(flipped), fnv1a64(mirror[0])), (triple.digests, triple.ticks),
            (restored_history.digests, undo_ticks), receipts, replacements)


def interrupt_restart(scratch, probe, lane, bundle, grid, slots, target, env,
                      published, prior_views, capture, prior_tick, fault):
    mode, count = fault
    work = scratch / f"{lane}-restart"
    original, upload, views = window_input(scratch, work.name, grid, xor_mask=0x5A)
    # A lost first reply interrupts a two-view script. Only the shorter
    # publication deliberately ends the script after color.
    stream_install = mode == "capture-stream-install"
    if stream_install:
        views = views[:count]
    assert all(new[0] != old[0] for new in views for old in prior_views)
    failed = probe_window(scratch, probe, bundle, original, work, env, mode, frame_count=len(views))
    wires = [check_request(work, target, upload, i, grid, slots) for i in range(count)]
    expected = [view[0] for view in views[:count]]
    if mode == "capture-partial-receipt" or stream_install:
        check_write_failure(failed, work, views, stream_install=stream_install)
        replies = captured_replies(work, target, count)
        assert replies[2 * count:] == [["rejected", str(count), "Finish", "Finalization"]], replies
        ticks = check_completed_draws(work, replies, wires, upload, expected, prior_tick)
        if stream_install:
            pending = check_stream_install(work, published, replies[1], frame_count=count)
            if count == 1:
                point = "stream install after retiring frame 1"
            elif len(prior_views) == 1:
                point = "stream install after adding frame 1"
            else:
                point = "stream install after both new frames and receipt moved"
        else:
            pending = check_partial_receipt(work, published)
            point = f"{(pending / OUTPUT).stat().st_size} receipt bytes"
        assert check_provider_frames(pending, views, last_tick=prior_tick, capture_dir=work,
                                     slots=slots, grid=grid) == ticks[-1]
        check_frame_receipts((pending / RESULTS[-1]).read_text().split("[[frame]]\n")[1:], replies, count)
        summary = f"exit 85, deliveries={count}, Finish({count}) rejected at {point}"
    else:
        ticks = check_lost_frame(failed, work, target, wires, upload, expected, prior_tick)
        if count == 2:
            check_gray_checkpoints(work, published)
        summary = f"exit 87, deliveries={count - 1}, no Finish"
    check_preserved_publication(bundle, published, prior_views, capture, grid, slots, prior_tick)
    assert not any((bundle / name).exists() for name in (".nuis-provider-stage", ".nuis-rollback"))
    print(f"{lane}: restart {summary}, worker sends={count}; "
          f"Metal ticks {ticks}, upload {fnv1a64(upload)}, RGBA {[fnv1a64(p) for p in expected]}; "
          f"prior frames={len(prior_views)}, all {len(published)} files unchanged", flush=True)
    return original, upload, views, wires, ticks[-1]


def run_cli_window(scratch, nuis, bundle, original, work, env, views, grid, slots, target, prior_tick, prior_hash):
    count = len(views)
    run = open_window(scratch, nuis, bundle, original, work, env, frame_count=count)
    check_window_success(run, work, views)
    check_requests(run, count)
    tick = check_provider_frames(bundle, views, last_tick=prior_tick, slots=slots, grid=grid)
    assert registration_hash(bundle) != prior_hash, "registration was not refreshed"
    stream = (bundle / "nuis.runtime.provider-result-stream.toml").read_text()
    header, *frames = stream.split("[[frame]]\n")
    assert f'source_yir_fnv1a64 = "{target[0]}"' in header.splitlines()
    wires = []
    for i, frame in enumerate(frames):
        for key, value in zip(("module", "instruction", "node", "resource"), target[1:]):
            assert f'{key} = "{value}"' in frame.splitlines(), (i, key)
        wire, = re.findall(r'^dispatch_arguments = "([^"]+)"$', frame, re.M)
        check_preview_bindings(wire, views[i][2], grayscale=bool(i), slots=slots, grid=grid)
        wires.append(wire)
    return wires, frames[0], tick


def recover_window(scratch, nuis, lane, bundle, grid, slots, target, asset, *, donor=None, interrupt_probe=None,
                   recovery=None):
    restart_fault = RESTART_FAULTS.get(recovery)
    growing = recovery == "grow-stream-install"
    lose_finish = recovery == "lost-finish" or (restart_fault is not None and not growing)
    assert (interrupt_probe is not None) == (growing or lose_finish or recovery in ("interrupt", "lost-frame", "lost-gray"))
    original, upload, views = window_input(scratch, lane, grid, xor_mask=255 if interrupt_probe else 0)
    work = scratch / lane
    work.mkdir()
    env = dict(os.environ, NUIS_TRACE_PROVIDER_REQUESTS="1")
    assert not list(bundle.glob("nuis.runtime.provider-result*"))
    prior_hash = registration_hash(bundle)
    prior_tick = 0
    if interrupt_probe is not None:
        assert donor is None and not interrupt_probe.samefile(nuis)
        _, prior_tick = receipt_completion(bundle)
        before = installation_snapshot(bundle)
    if growing:
        # Establish a real, acknowledged Finish(1). Never manufacture a short
        # publication by deleting a frame from the original two-view script.
        baseline = scratch / f"{lane}-single"
        baseline.mkdir()
        views = views[:1]
        _, first, tick = run_cli_window(scratch, nuis, bundle, original, baseline, env, views,
                                        grid, slots, target, prior_tick, prior_hash)
        check_restart_clock(bundle, first, prior_tick, tick, frame_count=1)
        check_payload_manifest(bundle, 1)
        check_records(bundle, asset, target[0], fnv1a64(views[0][0]))
        published = installation_snapshot(bundle)
        assert published.keys() - before.keys() == {RESULTS[0], RESULTS[-1]}
        check_session(before, {k: v for k, v in published.items() if k not in RESULTS}, first=False)
        refreshed = published[SAMPLES]
        prior_input = original
        print(f"{lane}: exit 0, one color delivery, Finish(1), Metal tick {tick}; "
              f"RGBA {fnv1a64(views[0][0])}, {len(published)} files", flush=True)
        original, upload, views, attempted, prior_tick = interrupt_restart(
            scratch, interrupt_probe, lane, bundle, grid, slots, target, env,
            published, views, None, tick, restart_fault)
    elif interrupt_probe is not None:
        interrupted = scratch / f"{lane}-interrupted"
        mode, count = ("capture-drop-window-finish", 2) if lose_finish else {
            "interrupt": ("capture-disconnect-first", 1),
            "lost-frame": ("capture-drop-first-frame", 1),
            "lost-gray": ("capture-drop-second-frame", 2),
        }[recovery]
        failed = probe_window(scratch, interrupt_probe, bundle, original, interrupted, env, mode)
        attempted = [check_request(interrupted, target, upload, i, grid, slots) for i in range(count)]
        if lose_finish:
            check_finish_loss(failed, interrupted, views)
            replies = captured_replies(interrupted, target, count)
            ticks = check_completed_draws(interrupted, replies, attempted, upload, [v[0] for v in views], prior_tick)
            tick = check_provider_frames(bundle, views, last_tick=prior_tick, capture_dir=interrupted,
                                         slots=slots, grid=grid)
            frames = (bundle / RESULTS[-1]).read_text().split("[[frame]]\n")[1:]
            published = check_published_pair(bundle, before, frames, replies)
            refreshed = published[SAMPLES]
            check_records(bundle, asset, target[0], fnv1a64(views[0][0]))
            assert registration_hash(bundle) != prior_hash
            assert [check_restart_clock(bundle, frames[0], prior_tick, tick), tick] == ticks
            # Leave both payloads and their stream in place for the uninstrumented restart.
            prior_tick = ticks[-1]
            print(f"{lane}: exit 87 after close ack, 2 worker sends, 2 deliveries, Finish(2) once; "
                  f"published Metal ticks {ticks}, upload {fnv1a64(upload)}, "
                  f"RGBA {[fnv1a64(v[0]) for v in views]}", flush=True)
            if restart_fault is not None:
                original, upload, views, attempted, prior_tick = interrupt_restart(
                    scratch, interrupt_probe, lane, bundle, grid, slots, target, env,
                    published, views, interrupted, prior_tick, restart_fault)
        elif recovery != "interrupt":
            # Require the restart to advance past even the never-delivered frame.
            expected = [v[0] for v in views[:count]]
            ticks = check_lost_frame(failed, interrupted, target, attempted, upload, expected, prior_tick)
            print(f"{lane}: prior {prior_tick}, Metal ticks {ticks}, RGBA {[fnv1a64(p) for p in expected]}", flush=True)
            prior_tick = ticks[-1]
        else:
            check_first_disconnect(failed, interrupted, target)
        if not lose_finish:
            refreshed = check_interrupted_refresh(bundle, before, asset, target[0])
            print(f"{lane}: upload {fnv1a64(upload)}, exit 87, worker sends={0 if recovery == 'interrupt' else count}, "
                  f"deliveries={count - 1}; "
                  "only registration changed, previous receipt intact", flush=True)
    else:
        substitute = None
        if donor is not None:
            donor_hash = registration_hash(donor)
            assert prior_hash != donor_hash, "expected two independent registrations"
            substitute = donor / OUTPUT
            print(f"{lane}: prior input {prior_hash}, substitute input {donor_hash}", flush=True)
        with withheld_output(bundle, substitute):
            failed = open_window(scratch, nuis, bundle, original, work, env)
            diagnostic = check_receipt_refusal(failed, work, mismatch=donor is not None)
        print(f"{lane}: {diagnostic}; exit 1, no connection or delivery; only receipt restored", flush=True)

    count = len(views)
    wires, first, tick = run_cli_window(scratch, nuis, bundle, original, work, env, views,
                                        grid, slots, target, prior_tick, prior_hash)
    if interrupt_probe is not None:
        assert wires[:len(attempted)] == attempted, "restart changed the interrupted draw sequence"
        assert file_identity(bundle / SAMPLES) == refreshed, "restart rewrote the new registration"
        first_tick = check_restart_clock(bundle, first, prior_tick, tick, frame_count=count)
        print(f"{lane}: previous and restarted first Metal ticks {prior_tick} < {first_tick}", flush=True)
    if count == 1 or growing:
        check_resized_commit(bundle, published, count)
        if growing:
            check_uniform_only_redraw(wires, slots[0])
            (source, flipped, gray), (sequence, ticks), (undo, undo_ticks), histories, documents = check_edit_recordings(
                scratch, nuis, interrupt_probe, bundle, original, work, env, grid, slots, target, upload, wires, tick)
            pair = check_replayed_pair(interrupt_probe.with_name("reload_replay"), bundle, original, work,
                                       target, (first_tick, tick), prior_input=prior_input)
            print(f"mirror-delivery {lane} {source} {flipped} {gray}", flush=True)
            print(f"replay-delivery {lane} {pair[0]} {pair[1]}", flush=True)
            assert sequence == (*pair, gray), "three-frame recording differs from pair controls"
            print("sequence-delivery", lane, *sequence, *ticks, flush=True)
            print(f"{lane}: one session, 3 Metal draws, Finish(3) once; "
                  "replay matched each installed frame and original tick", flush=True)
            assert undo == (*sequence, pair[1]), "undo must return to the first gray frame"
            print("undo-delivery", lane, *undo, *undo_ticks, flush=True)
            print(f"{lane}: one session, 4 Metal draws, Finish(4) once; "
                  "undo restored gray bindings and pixels with a fresh completion", flush=True)
            for name, (pixels, clocks) in histories.items():
                print("history-delivery", lane, name, *pixels, *clocks, flush=True)
                print(f"{lane}: {name}, 5 Metal draws, Finish(5) once; "
                      "crossed keys rejected after four deliveries, original replay restored", flush=True)
            for name, pixels, uploads, clocks, no_frames in documents:
                if len(clocks) == 7:
                    print("third-delivery", lane, name, *pixels, *uploads, *clocks, *no_frames[0], flush=True)
                    print(f"{lane}: {name}, accepted a third image after refusal; "
                          "7 Metal draws, Finish(7) once; stale portrait stopped after five, crossed keys after six",
                          flush=True)
                    continue
                if no_frames:
                    print("refused-delivery", lane, name, *pixels, *uploads, *clocks, *no_frames[0], flush=True)
                    print(f"{lane}: {name}, truncated replacement retained assignment 5; "
                          "6 Metal draws, Finish(6) once; replay preserved the no-frame event", flush=True)
                    continue
                print("document-delivery", lane, name, *pixels, *uploads, *clocks, flush=True)
                print(f"{lane}: {name}, 6 Metal draws, Finish(6) once; missing replacement stopped at four, "
                      "crossed keys at five, moved input replayed from snapshot", flush=True)
            print(f"{lane}: mirrored control replayed; storage-only mismatch after frame 0; "
                  "unflipped replay restored both original ticks", flush=True)
            print(f"{lane}: replay matched installed color and gray; changed payload 1 rejected before open; "
                  "prior input rejected before frame 0; skipped grayscale rejected after frame 0 only; "
                  "unchanged pair replayed after reopen",
                  flush=True)
        change = "added" if growing else "retired"
        print(f"{lane}: {slots}, Metal draws={count}, Finish({count}), last tick {tick}; "
              f"only frame 1 {change}", flush=True)
    else:
        collect_results(bundle, work)
        print(f"{lane}: {slots}, 2 Metal draws, color + gray, Finish(2), last tick {tick}", flush=True)
    return wires, [fnv1a64(rgba) for rgba, _, _ in views]
