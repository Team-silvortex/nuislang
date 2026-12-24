"""Verify the resized Metal publication boundary without a desktop."""
from pathlib import Path
import subprocess
import sys
import tempfile
from types import SimpleNamespace
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
try:
    from native_preview_pixels import fnv1a64, mirror_rows, preview_result, storage_field
    from native_slot_records import OUTPUT, installation_snapshot
    from native_slot_replay import check_replay_dispatch_rejection
    from native_slot_window import (RESULTS, check_draw_receipt, check_mirrored_storage,
                                    check_preserved_publication,
                                    check_requests, check_resized_commit, check_restart_clock,
                                    check_stream_install, check_uniform_only_redraw,
                                    check_window_success, check_write_failure)
finally:
    sys.path.pop(0)


class RecoveredReplayReceipts(unittest.TestCase):
    def test_second_dispatch_rejection_requires_only_the_recorded_first_delivery(self):
        mismatch = "provider runtime result dispatch arguments mismatch\n"
        color = "frame 0 draw gpu 45"
        first = f"opened\n{color}\n"
        check_replay_dispatch_rejection(subprocess.CompletedProcess([], 1, first, mismatch), color)
        for rc, output, error in [
            (1, "opened\n", mismatch), (1, first + color + "\n", mismatch),
            (1, first + "frame 1 draw gpu 46\n", mismatch),
            (1, first.replace("45", "46"), mismatch), (1, first + "finished\n", mismatch),
            (1, first, "provider runtime result stream is exhausted"), (0, first, mismatch),
        ]:
            with self.subTest(rc=rc, output=output, error=error), self.assertRaises(AssertionError):
                check_replay_dispatch_rejection(subprocess.CompletedProcess([], rc, output, error), color)

    def test_second_redraw_may_change_only_the_recorded_uniform(self):
        color = "draw|fragment.uniform.11:color|fragment.storage.7:source"
        gray = color.replace("color", "gray")
        check_uniform_only_redraw([color, gray], 11)
        for wire in (color, gray.replace("11:", "12:"), gray.replace("source", "changed"),
                     gray.replace("draw|", ""), gray + "|extra"):
            with self.subTest(wire=wire), self.assertRaises(AssertionError):
                check_uniform_only_redraw([color, wire], 11)

    def test_flip_reverses_texels_per_row_and_preserves_the_gray_uniform(self):
        grid = (3, 2)
        upload = b"rgbaABCD1234abcdWXYZ5678"
        mirrored = b"1234ABCDrgba5678WXYZabcd"
        self.assertEqual(mirror_rows(upload, grid=grid), mirrored)
        self.assertEqual(mirror_rows(mirrored, grid=grid), upload)
        before = storage_field(7, fnv1a64(upload), grid)
        after = storage_field(7, fnv1a64(mirrored), grid)
        color = f"draw|fragment.uniform.11:color|{before}"
        gray = color.replace("color", "gray")
        flipped = gray.replace(before, after)
        check_mirrored_storage([color, gray], [color, flipped], 7, grid, upload)
        for bad in ([gray, flipped], [color, gray], [color, flipped.replace("gray", "color")],
                    [color, flipped.replace("storage.7", "storage.3")],
                    [color, flipped.replace(after, storage_field(7, fnv1a64(upload[::-1]), grid))],
                    [color, flipped + "|extra"]):
            with self.subTest(wires=bad), self.assertRaises(AssertionError):
                check_mirrored_storage([color, gray], bad, 7, grid, upload)

    def test_identical_gray_output_does_not_identify_the_storage_upload(self):
        grid = (2, 1)
        upload = bytes((150, 0, 0, 255, 0, 77, 0, 255))
        flipped = mirror_rows(upload, grid=grid)
        a, b = (preview_result(row, threshold=False, grayscale=True, grid=grid)
                for row in (upload, flipped))
        self.assertEqual(a[:2], b[:2])  # Same RGBA readback and saved P6.
        self.assertNotEqual(a[2], b[2])
        color = f"color|{storage_field(7, a[2], grid)}"
        gray = f"gray|{storage_field(7, a[2], grid)}"
        mirror = f"gray|{storage_field(7, b[2], grid)}"
        check_mirrored_storage([color, gray], [color, mirror], 7, grid, upload)
        with self.assertRaises(AssertionError):
            check_mirrored_storage([color, gray], [color, gray], 7, grid, upload)

    def test_mirror_receipt_must_release_and_echo_the_second_upload(self):
        original, flipped, rgba = b"abcd1234", b"1234abcd", b"gray"
        wire = storage_field(7, fnv1a64(flipped), (2, 1))
        fence = ("nuis-yir-provider-physical-completion-v1|shader.clock.frame.v1|"
                 "apple.mach-continuous.v1|metal.command-buffer.completed|46")
        release = ["released", "1", "8", fnv1a64(flipped)]
        frame = ["frame", "1", "req", "metal:apple-silicon-gpu", wire, fnv1a64(rgba), fence]
        replies = [["released", "0", "8", fnv1a64(original)], ["frame", "0"], release, frame]
        self.assertEqual(check_draw_receipt(replies, 1, wire, flipped, rgba), 46)
        for row, field, stale in [(2, 1, "0"), (2, 3, fnv1a64(original)), (3, 1, "0"),
                                  (3, 4, storage_field(7, fnv1a64(original), (2, 1))),
                                  (3, 5, fnv1a64(b"color"))]:
            altered = [entry.copy() for entry in replies]
            altered[row][field] = stale
            with self.subTest(row=row, field=field), self.assertRaises(AssertionError):
                check_draw_receipt(altered, 1, wire, flipped, rgba)

    def test_requires_both_controls_and_one_matching_continuous_replay_per_lane(self):
        check = Path(__file__).resolve().parents[1] / "bootstrap" / "recovered-replay.sh"
        color, gray = fnv1a64(b"color"), fnv1a64(b"gray")
        seed = f"replay-delivery stage0-32x24 {color} {gray}"
        candidate = f"replay-delivery candidate-32x24 {color} {gray}"
        src, flip, result = map(fnv1a64, (b"source", b"flipped", b"mirror gray"))
        left = f"mirror-delivery stage0-32x24 {src} {flip} {result}"
        right = left.replace("stage0", "candidate")
        baseline = f"sequence-delivery stage0-32x24 {color} {gray} {result} 9 10 11"
        ticks = "9007199254740992 9007199254740993 9007199254740994"
        generated = f"sequence-delivery candidate-32x24 {color} {gray} {result} {ticks}"
        restored = f"undo-delivery stage0-32x24 {color} {gray} {result} {gray} 99 100 106 123"
        fourth = f"{ticks} 9007199254740995"
        undo = f"undo-delivery candidate-32x24 {color} {gray} {result} {gray} {fourth}"
        prefix = f"{color} {gray} {result} {gray}"
        history = [
            f"history-delivery {lane}-32x24 {action} {prefix} {last} {fourth} 9007199254740996"
            for lane in ("stage0", "candidate")
            for action, last in (("undo", gray), ("reflip", result))
        ]
        fresh, mirror = map(fnv1a64, (b"portrait gray", b"portrait mirror"))
        upload, reversed_upload = map(fnv1a64, (b"portrait", b"reversed"))
        documents = [
            f"document-delivery {lane}-32x24 {action} {prefix} {fresh} {last} {upload} {pixels} "
            f"{fourth} 9007199254740996 9007199254740997"
            for lane in ("stage0", "candidate")
            for action, last, pixels in (("undo", fresh, upload), ("reflip", mirror, reversed_upload))
        ]
        refused = [
            row.replace("document-delivery", "refused-delivery").rsplit(" ", 6)[0]
            + " " + " ".join(str(9007199254740998 + (i % 2) * 6 + j) for j in range(6)) + " 9 5"
            for i, row in enumerate(documents)
        ]
        latest, reflected = map(fnv1a64, (b"third gray", b"third mirror"))
        third, third_flip = map(fnv1a64, (b"third", b"flipped third"))
        resumed = [
            f"third-delivery {lane}-32x24 {action} {prefix} {fresh} {latest} {last} {upload} {third} {pixels} "
            + " ".join(str(9007199254741010 + i * 7 + j) for j in range(7)) + " 9 5"
            for lane in ("stage0", "candidate")
            for i, (action, last, pixels) in enumerate((("undo", latest, third), ("reflip", reflected, third_flip)))
        ]
        with tempfile.TemporaryDirectory(prefix="replay receipts ") as tmp:
            log = Path(tmp) / "run.log"
            out = Path(tmp) / "receipts"

            def check_log(*lines, histories=history, replacements=documents, refusals=refused, third_rows=resumed):
                log.write_text("\n".join((*lines, *histories, *replacements, *refusals, *third_rows)) + "\n",
                               encoding="utf-8")
                return subprocess.run(
                    ["bash", "-euo", "pipefail", "-c",
                     'source "$1"\ncheck_replay_receipts "$2" "$3"', "test", check, log, out],
                    capture_output=True, text=True,
                )

            run = check_log("unrelated output", left, seed, baseline, restored, "progress",
                            generated, right, candidate, undo)
            self.assertEqual(run.returncode, 0, run.stderr)
            self.assertEqual(out.read_text(encoding="utf-8"),
                             f"32x24 {color} {gray} {src} {flip} {result} {fresh} {mirror} {upload} {reversed_upload} "
                             f"{latest} {reflected} {third} {third_flip}\n")
            controls = (left, seed, baseline, restored, generated, right, candidate, undo)
            last = resumed[-1]
            for fault in [
                [], resumed[1:], resumed[:-1], [*resumed, last],
                [*resumed[:-1], last.replace("32x24", "24x32")],
                [*resumed[:-1], last.replace("reflip", "undo")],
                [*resumed[:-1], last.replace(" 9 5", " 10 5")],
                [*resumed[:-1], last.replace(" 9 5", " 9 6")],
                [*resumed[:-1], last.replace("9007199254741017", "9007199254741016")],
                [*resumed[:-1], last.replace("9007199254741023", "9007199254741022")],
                [*resumed[:-1], last.replace(fresh, gray)],
                [*resumed[:-1], last.replace(third_flip, third)],
                [*resumed[:-1], last.replace(reflected, fnv1a64(b"wrong"))],
                [row.replace(third, upload) for row in resumed],
                [row.replace(third_flip, reversed_upload) for row in resumed],
                [row.replace(third_flip, flip) for row in resumed],
                [row.replace(third, src) for row in resumed],
                [resumed[0].replace(f"{third} {third}", f"{third} {third_flip}"), *resumed[1:]],
                [resumed[0].replace("9007199254741010", "9007199254741009"), *resumed[1:]],
            ]:
                with self.subTest(third=fault):
                    self.assertNotEqual(check_log(*controls, third_rows=fault).returncode, 0)
                    self.assertEqual(out.read_bytes(), b"")
            last = refused[-1]
            for fault in [
                [], refused[1:], refused[:-1], [*refused, last],
                [*refused[:-1], last.replace("32x24", "24x32")],
                [*refused[:-1], last.replace("reflip", "undo")],
                [*refused[:-1], last.replace(mirror, fresh)],
                [*refused[:-1], last.replace(reversed_upload, upload)],
                [*refused[:-1], last.replace(" 9 5", " 8 5")],
                [*refused[:-1], last.replace(" 9 5", " 9 6")],
                [*refused[:-1], last.replace(" 9 5", "")],
                [*refused[:-1], last.replace("9007199254741004", "9007199254741003")],
                [*refused[:-1], last.replace("9007199254741009", "9007199254741008")],
                [refused[0].replace("9007199254740998", "9007199254740997"), *refused[1:]],
            ]:
                with self.subTest(refusals=fault):
                    self.assertNotEqual(check_log(*controls, refusals=fault).returncode, 0)
                    self.assertEqual(out.read_bytes(), b"")
            last = documents[-1]
            for fault in [
                [], documents[:-1], documents[1:], [*documents, last],
                [*documents[:-1], last.replace("reflip", "undo")],
                [*documents[:-1], last.replace("32x24", "24x32")],
                [*documents[:-1], last.replace(fresh, gray)],
                [*documents[:-1], last.replace(mirror, fresh)],
                [*documents[:-1], last.replace(reversed_upload, upload)],
                [*documents[:-1], last.replace(mirror, fnv1a64(b"different"))],
                [d.replace(upload, src) for d in documents],
                [d.replace(reversed_upload, flip) for d in documents],
                [d.replace(fresh, gray) for d in documents],
                [*documents[:-1], last.replace("9007199254740997", "9007199254740996")],
                [*documents[:-1], last.rsplit(" ", 1)[0]],
                [*documents[:-1], last + " 9007199254740998"],
            ]:
                with self.subTest(documents=fault):
                    self.assertNotEqual(check_log(*controls, replacements=fault).returncode, 0)
                    self.assertEqual(out.read_bytes(), b"")
            last = history[-1]
            for fault in [
                [], history[:-1], history[1:], [*history, last],
                [*history[:-1], last.replace("reflip", "undo")],
                [*history[:-1], last.replace("32x24", "24x32")],
                [*history[:-1], last.replace(prefix, f"{color} {gray} {result} {result}")],
                [*history[:-1], last.replace(f"{prefix} {result}", f"{prefix} {gray}")],
                [history[0].replace(f"{prefix} {gray}", f"{prefix} {result}"), *history[1:]],
                [*history[:-1], last.replace("9007199254740996", "9007199254740995")],
                [*history[:-1], last.replace("9007199254740996", "9007199254740993")],
                [*history[:-1], last.rsplit(" ", 1)[0]],
                [*history[:-1], last + " 9007199254740997"],
            ]:
                with self.subTest(history=fault):
                    self.assertNotEqual(check_log(*controls, histories=fault).returncode, 0)
                    self.assertEqual(out.read_bytes(), b"")
            for fault in [
                (), (seed,), (candidate,), (seed, candidate, candidate),
                (seed, seed, candidate), (seed, candidate.replace("32x24", "24x32")),
                (seed, f"replay-delivery candidate-32x24 {gray} {color}"),
                (seed.replace(gray, color), candidate.replace(gray, color)),
                (seed, candidate, candidate.replace("candidate", "other")),
                (seed, candidate + " extra"), (seed, candidate.replace(color, "0x0000")),
            ]:
                with self.subTest(lines=fault):
                    self.assertNotEqual(check_log(left, right, baseline, generated, restored, undo, *fault).returncode, 0)
                    self.assertEqual(out.read_bytes(), b"")
            for fault in [
                (), (left,), (right,), (left, right, right), (left, right + " extra"),
                (left, right.replace("32x24", "24x32")), (left, right.replace(src, color)),
                (left, right.replace(flip, "0x0000")), (left, right.replace(result, flip)),
                (left.replace(flip, src), right.replace(flip, src)),
                (left.replace(result, gray), right.replace(result, gray)),
            ]:
                with self.subTest(control=fault):
                    self.assertNotEqual(check_log(seed, candidate, baseline, generated, restored, undo, *fault).returncode, 0)
                    self.assertEqual(out.read_bytes(), b"")
            for fault in [
                (), (baseline,), (generated,), (baseline, generated, generated),
                (baseline, generated.replace("32x24", "24x32")),
                (baseline, generated.replace(result, gray)),
                (baseline.replace(gray, src), generated.replace(gray, src)),
                (baseline, generated.replace(ticks, "4 7 7")),
                (baseline, generated.replace(ticks, "4 7 6")),
                (baseline, generated.replace(ticks, "0 7 8")),
                (baseline, generated.replace(ticks, "1 2")),
                (baseline, generated.replace(ticks, "1 2 oops")),
            ]:
                with self.subTest(sequence=fault):
                    self.assertNotEqual(check_log(seed, candidate, left, right, restored, undo, *fault).returncode, 0)
                    self.assertEqual(out.read_bytes(), b"")
            for fault in [
                (), (restored,), (undo,), (restored, undo, undo),
                (restored, undo.replace("32x24", "24x32")),
                (restored, undo.replace(f"{result} {gray}", f"{result} {color}")),
                (restored, undo.replace(result, src)),
                (restored, undo.replace(fourth, "41 47 83 47")),
                (restored, undo.replace(fourth, "41 47 83 83")),
                (restored, undo.replace(fourth, "41 47 83")),
                (restored, undo.replace(fourth, "41 47 83 bad")),
                (restored, undo.replace(fourth, "41 47 83 89 101")),
            ]:
                with self.subTest(undo=fault):
                    self.assertNotEqual(check_log(seed, candidate, left, right, baseline, generated, *fault).returncode, 0)
                    self.assertEqual(out.read_bytes(), b"")


class ShortStreamTests(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory(prefix="short stream ")
        self.addCleanup(scratch.cleanup)
        self.work = Path(scratch.name)
        self.journal = self.work / "journal"
        self.new = self.work / "replacement"
        self.journal.mkdir()
        self.new.mkdir()
        for name in (*RESULTS, OUTPUT):
            (self.journal / name).write_bytes(b"old:" + name.name.encode())
        self.published = installation_snapshot(self.journal)
        self.wire = ("nuis-yir-provider-physical-completion-v1|shader.clock.frame.v1|"
                     "apple.mach-continuous.v1|metal.command-buffer.completed|45")
        self.digest = fnv1a64(b"new color")
        (self.new / RESULTS[0]).write_bytes(b"new color")
        (self.new / RESULTS[-1]).write_text(
            f'frame_count = 1\n[[frame]]\nindex = 0\npayload_path = "{RESULTS[0]}"\n'
            f'payload_byte_length = 9\npayload_hash = "{self.digest}"\ncompletion_wire = "{self.wire}"\n')
        (self.new / OUTPUT).write_text(f'native_output_completion_clock_evidence = "session:physical={self.wire}"\n'
                                       f'native_output_hash = "{self.digest}"\n')

    def test_tail_must_be_in_journal_and_not_in_installation(self):
        reply = ["frame", "0", "draw", "device", "args", self.digest, self.wire]

        def inspect():
            return check_stream_install(self.work, self.published, reply, frame_count=1)

        self.assertEqual(inspect(), self.new)
        tail = self.journal / RESULTS[1]
        (self.new / RESULTS[1]).write_bytes(tail.read_bytes())
        with self.assertRaises(AssertionError):
            inspect()
        (self.new / RESULTS[1]).unlink()
        tail.write_bytes(b"not the previous gray frame")
        with self.assertRaises(AssertionError):
            inspect()
        tail.unlink()
        with self.assertRaises(AssertionError):
            inspect()

    def test_success_retires_only_frame_one_and_replaces_every_commit_record(self):
        note = self.new / "nuis.runtime.provider-result.0001.bin.notes"
        note.write_bytes(b"user")
        before = {**installation_snapshot(self.new), **self.published}
        check_resized_commit(self.new, before, 1)
        stream = self.new / RESULTS[-1]
        correct = stream.read_text()
        for field, wrong in (("index = 0", "index = 1"), (str(RESULTS[0]), str(RESULTS[1])),
                             ("byte_length = 9", "byte_length = 8"), (self.digest, "other")):
            stream.write_text(correct.replace(field, wrong))
            with self.subTest(field=field), self.assertRaises(AssertionError):
                check_resized_commit(self.new, before, 1)
        stream.write_text(correct)
        for name in (RESULTS[0], RESULTS[-1], OUTPUT):
            path = self.new / name
            original = path.read_bytes()
            path.write_bytes((self.journal / name).read_bytes())
            with self.subTest(stale=name), self.assertRaises(AssertionError):
                check_resized_commit(self.new, before, 1)
            path.write_bytes(original)
        (self.new / RESULTS[1]).write_bytes(b"left over")
        with self.assertRaises(AssertionError):
            check_resized_commit(self.new, before, 1)
        (self.new / RESULTS[1]).unlink()
        note.unlink()
        with self.assertRaises(AssertionError):
            check_resized_commit(self.new, before, 1)

    def test_growth_requires_a_new_tail_only_in_the_incoming_generation(self):
        (self.journal / RESULTS[1]).unlink()
        before = installation_snapshot(self.journal)
        reply = ["frame", "0", "draw", "device", "args", self.digest, self.wire]
        tail = self.new / RESULTS[1]
        stream = self.new / RESULTS[-1]
        new_gray = b"fresh gray"
        manifest = (stream.read_text().replace("frame_count = 1", "frame_count = 2") +
                    f'[[frame]]\nindex = 1\npayload_path = "{RESULTS[1]}"\n'
                    f'payload_byte_length = {len(new_gray)}\npayload_hash = "{fnv1a64(new_gray)}"\n')
        stream.write_text(manifest)
        with self.assertRaises(AssertionError):
            check_stream_install(self.work, before, reply)
        tail.write_bytes(new_gray)
        self.assertEqual(check_stream_install(self.work, before, reply), self.new)
        check_resized_commit(self.new, before, 2)
        phantom = self.journal / RESULTS[1]
        phantom.write_bytes(new_gray)
        with self.assertRaises(AssertionError):
            check_stream_install(self.work, before, reply)
        phantom.unlink()
        for bad in (manifest.replace(str(RESULTS[1]), str(RESULTS[0])),
                    manifest.replace("index = 1", "index = 0"),
                    manifest.replace(fnv1a64(new_gray), self.digest)):
            stream.write_text(bad)
            with self.assertRaises(AssertionError):
                check_resized_commit(self.new, before, 2)
        stream.write_text(manifest)
        tail.unlink()
        with self.assertRaises(AssertionError):
            check_resized_commit(self.new, before, 2)

    def test_old_single_frame_cannot_hide_an_orphan_after_rollback(self):
        before = installation_snapshot(self.new)
        (self.new / RESULTS[1]).write_bytes(b"leftover gray")
        with self.assertRaisesRegex(AssertionError, "uncommitted second frame"):
            check_preserved_publication(self.new, before, [(b"new color", b"rgb", None)],
                                         None, (32, 24), (11, 7), 45)

    def test_only_one_delivery_and_one_finish_for_rejection_and_restart(self):
        views = [(b"new color", b"rgb", None)]
        (self.work / "installed-0.rgba").write_bytes(views[0][0])
        (self.work / "saved.ppm").write_bytes(views[0][1])
        acks = ("ack=0 no-frame assignments=0\n"
                f"ack=1 frame=160x120 rgba8={int(self.digest, 16):x} assignments=1\n"
                "saved-presented assignment=1\nack=2 no-frame assignments=1\n")
        requests = ("nuis: provider_request=connect\nnuis: provider_request=dispatch:0\n"
                    "nuis: provider_request=finish:1\n")
        rejected = SimpleNamespace(
            returncode=85, stdout=acks + "native-window-failed after-close-ack child-status=85 assignments=1",
            stderr=requests + f"failed to install provider result `{RESULTS[-1]}`")
        check_write_failure(rejected, self.work, views, stream_install=True)
        success = SimpleNamespace(returncode=0, stdout=acks + "native-window-finished assignments=1",
                                  stderr=requests + "nuis: native_session_completed=1")
        check_requests(success, 1)
        check_window_success(success, self.work, views)
        for extra in ("dispatch:1", "finish:1", "finish:2"):
            with self.subTest(extra=extra), self.assertRaises(AssertionError):
                check_requests(SimpleNamespace(stderr=requests + "nuis: provider_request=" + extra), 1)
        success.stdout += "\n" + acks.splitlines()[1]
        with self.assertRaises(AssertionError):
            check_window_success(success, self.work, views)
        frame = (self.new / RESULTS[-1]).read_text()
        self.assertEqual(check_restart_clock(self.new, frame, 44, 45, frame_count=1), 45)
        for prior, last in ((45, 45), (44, 46)):
            with self.assertRaises(AssertionError):
                check_restart_clock(self.new, frame, prior, last, frame_count=1)
