"""Shared AppKit entry and recovery through the uninstrumented CLI."""
import os
import re
import shutil
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory

from native_preview_pixels import (check_preview_bindings, check_provider_frames, fnv1a64,
                                   pixels, ppm, preview_result, source_upload)
from native_slot_records import (OUTPUT, SAMPLES, check_interrupted_refresh, check_records, check_session, file_identity,
                                 installation_snapshot, metal_tick, receipt_completion, registration_hash,
                                 withheld_output)

RESULTS = (Path("nuis.runtime.provider-result.0000.bin"), Path("nuis.runtime.provider-result.0001.bin"),
           Path("nuis.runtime.provider-result-stream.toml"))
RESTART_FAULTS = {
    "partial-receipt": ("capture-partial-receipt", 2),
    "stream-install": ("capture-stream-install", 2),
    "short-stream-install": ("capture-stream-install", 1),
    "grow-stream-install": ("capture-stream-install", 2),
    "lost-finish-restart": ("capture-drop-first-frame", 1),
    "lost-finish-restart-gray": ("capture-drop-restart-gray", 2),
}


def window_input(scratch, lane, grid, *, xor_mask=0):
    width, height = 197, 93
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
    storage, uniform = check_preview_bindings(wire, fnv1a64(upload), grayscale=index == 1, slots=slots, grid=grid)
    assert wire.split("|") == [
        "nuis-shader-fragment-uniform-storage-v1", "height:u64:120", "instance_count:u64:1",
        "vertex_count:u64:3", "width:u64:160", uniform, storage], wire
    return wire


def open_window(scratch, program, bundle, original, work, env, *, frame_count=2):
    assert frame_count in (1, 2)
    keys = ["G:5", " :49"] if frame_count == 2 else []
    return subprocess.run([
        scratch / "NativeWindow", program, bundle, "160,120", "--registration", "reload",
        "--input-file", original, "--require-initial-frame",
        *(arg for i in range(frame_count) for arg in ("--capture-installed", work / f"installed-{i}.rgba")),
        "--save-to", work / "saved.ppm", "--check-keys", *keys, "save",
    ], cwd=work, capture_output=True, text=True, timeout=240, env=env)


def check_window_success(run, work, views):
    assert run.returncode == 0, (run.returncode, run.stdout, run.stderr)
    assert run.stderr.splitlines().count("nuis: native_session_completed=1") == 1, run.stderr
    check_presented_views(run, work, views, f"native-window-finished assignments={len(views)}")


def check_presented_views(run, work, views, terminal):
    count = len(views)
    assert count in (1, 2)
    expected = [
        "ack=0 no-frame assignments=0",
        f"ack=1 frame=160x120 rgba8={int(fnv1a64(views[0][0]), 16):x} assignments=1",
    ]
    if count == 2:
        expected.extend([
            "responder-key=71", "ack=2 no-frame assignments=1", "responder-key=32",
            f"ack=3 frame=160x120 rgba8={int(fnv1a64(views[1][0]), 16):x} assignments=2",
        ])
    expected.extend([f"saved-presented assignment={count}", f"ack={2 * count} no-frame assignments={count}", terminal])
    assert run.stdout.splitlines() == expected, run.stdout
    assert len(list(work.glob("installed-*"))) == count
    for i, (rgba, _, _) in enumerate(views):
        assert (work / f"installed-{i}.rgba").read_bytes() == rgba
    assert (work / "saved.ppm").read_bytes() == views[-1][1]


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


def check_completed_draws(work, encoded, wires, upload, pixels, prior_tick):
    count = len(wires)
    assert count == len(pixels)
    assert (work / "worker-sends").read_text() == f"{count}\n"
    assert len(list(work.glob("completed-*.rgba"))) == count
    ticks = []
    for i, (wire, rgba) in enumerate(zip(wires, pixels)):
        assert (work / f"completed-{i}.rgba").read_bytes() == rgba
        released, frame = encoded[2 * i:2 * i + 2]
        assert released == ["released", str(i), str(len(upload)), fnv1a64(upload)], released
        assert len(frame) == 7 and frame[:2] == ["frame", str(i)] and frame[2], frame
        assert frame[3:6] == ["metal:apple-silicon-gpu", wire, fnv1a64(rgba)], frame
        tick = metal_tick(frame[6])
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
    assert count in (1, 2)
    stream = (directory / RESULTS[-1]).read_text()
    header, *frames = stream.split("[[frame]]\n")
    assert re.findall(r"^frame_count = (.*)$", header, re.M) == [str(count)]
    assert len(frames) == count
    if count == 1:
        assert str(RESULTS[1]) not in stream
    for i, frame in enumerate(frames):
        payload = (directory / RESULTS[i]).read_bytes()
        for key, value in (("index", str(i)), ("payload_path", f'"{RESULTS[i]}"'),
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


def check_replayed_pair(program, bundle, original, work, target, ticks):
    """Reopen the committed stream in the embedded runtime, outside the live process."""
    before = installation_snapshot(bundle)

    def consume(directory):
        return subprocess.run([program, bundle / "ns_nova_image_showcase.yir", original,
                               directory / RESULTS[-1], work], capture_output=True, text=True, timeout=180)

    run = consume(bundle)
    assert run.returncode == 0 and not run.stderr, (run.returncode, run.stdout, run.stderr)
    assert run.stdout.splitlines() == [
        "opened", f"frame 0 {target[3]} {target[4]} {ticks[0]}",
        f"frame 1 {target[3]} {target[4]} {ticks[1]}", "finished"], run.stdout
    assert installation_snapshot(bundle) == before, "replay changed the publication"

    # Keep the installed pair intact. Substitute the equally sized color payload for gray.
    with TemporaryDirectory(dir=work) as tmp:
        changed = Path(tmp)
        for name in RESULTS:
            shutil.copyfile(bundle / (RESULTS[0] if name == RESULTS[1] else name), changed / name)
        failed = consume(changed)
        assert failed.returncode == 1 and not failed.stdout, (failed.returncode, failed.stdout, failed.stderr)
        assert failed.stderr.splitlines() == [
            f"provider runtime result payload `{RESULTS[1]}` identity mismatch"], failed.stderr
    assert installation_snapshot(bundle) == before, "rejected replay changed the publication"


def check_write_failure(run, work, views, *, stream_install=False):
    assert run.returncode == 85, (run.returncode, run.stdout, run.stderr)
    reason = (f"failed to install provider result `{RESULTS[-1]}`" if stream_install
              else "injected partial provider receipt write")
    assert reason in run.stderr and "rollback incomplete" not in run.stderr, run.stderr
    assert "nuis: native_session_completed=" not in run.stderr and "provider cleanup failed" not in run.stderr
    check_requests(run, len(views))
    check_presented_views(run, work, views, f"native-window-failed after-close-ack child-status=85 assignments={len(views)}")


def probe_window(scratch, probe, bundle, original, work, env, mode, *, frame_count=2):
    work.mkdir()
    fault = dict(env, NUIS_TEST_WINDOW_WIRE=mode,
                 NUIS_TEST_BATCH_UPLOAD_DIR=str(work), NUIS_TEST_WINDOW_CONTROLS=str(work))
    return open_window(scratch, probe, bundle, original, work, fault, frame_count=frame_count)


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
    return original, views, wires, ticks[-1]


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
        print(f"{lane}: exit 0, one color delivery, Finish(1), Metal tick {tick}; "
              f"RGBA {fnv1a64(views[0][0])}, {len(published)} files", flush=True)
        original, views, attempted, prior_tick = interrupt_restart(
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
                original, views, attempted, prior_tick = interrupt_restart(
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
            check_replayed_pair(interrupt_probe.with_name("reload_replay"), bundle, original, work,
                                target, (first_tick, tick))
            print(f"{lane}: replay matched installed color and gray; changed payload 1 rejected before open",
                  flush=True)
        change = "added" if growing else "retired"
        print(f"{lane}: {slots}, Metal draws={count}, Finish({count}), last tick {tick}; "
              f"only frame 1 {change}", flush=True)
    else:
        collect_results(bundle, work)
        print(f"{lane}: {slots}, 2 Metal draws, color + gray, Finish(2), last tick {tick}", flush=True)
    return wires, [fnv1a64(rgba) for rgba, _, _ in views]
