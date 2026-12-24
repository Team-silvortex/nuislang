"""Replacement is a Space carrying a snapshot, not a synthetic draw or an edit."""
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
try:
    from native_preview_pixels import fnv1a64, storage_field
    from native_slot_history import History, Replacement, appkit_keys, check_document_pair, record_replacements
    from native_slot_replay import check_crossed_histories, check_replay_success, check_stale_replacement
    from native_slot_window import check_window_success
finally:
    sys.path.pop(0)


class DocumentReplayTests(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory(prefix="document replay ")
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        self.source = self.root / "new document.ppm"
        self.source.write_bytes(b"P6\n2 1\n255\nabcdef")

    def recording(self, name, *, recover=False):
        work = self.root / name
        work.mkdir()
        undo = name == "undo"
        key = "U" if undo else "F"
        edits = ("G", "F", key, Replacement(self.source), "U")
        keys = [71, 32, 70, 32, ord(key), 32, 32, 85, 32]
        no_frames = ()
        uploads = [b"11112222", b"11112222", b"22221111", b"11112222", b"33334444"]
        if recover:
            invalid = self.root / "short.ppm"
            invalid.write_bytes(self.source.read_bytes()[:-1])
            third = self.root / "third.ppm"
            third.write_bytes(b"P6\n2 1\n255\nghijkl")
            edits = (*edits[:-1], Replacement(invalid, rejected=True), Replacement(third), "U")
            keys[7:7] = [32, 32]
            (work / "replacement-9.bin").write_bytes(invalid.read_bytes())
            (work / "replacement-10.bin").write_bytes(third.read_bytes())
            no_frames = ((9, 5),)
            uploads.append(b"55556666")
        last = uploads[-1]
        uploads.append(last if undo else last[4:] + last[:4])
        (work / "responder-keys.txt").write_text("".join(f"{k}\n" for k in keys), encoding="ascii")
        (work / "replacement-8.bin").write_bytes(self.source.read_bytes())
        record_replacements(work, edits, no_frames)
        wires, digests = [], []
        # All grayscale readbacks look alike, even across the replacement.
        for i, texels in enumerate(uploads):
            rgba = b"gray" if i else b"color"
            (work / f"installed-{i}.rgba").write_bytes(rgba)
            (work / f"slot7-{i}.rgba").write_bytes(texels)
            uniform = "gray" if i else "color"
            wires.append(f"draw|{uniform}|" + storage_field(7, fnv1a64(texels), (2, 1)))
            digests.append(fnv1a64(rgba))
        ticks = (10, 14, 17, 23, 26, 27, 28) if undo else (32, 43, 51, 59, 60, 71, 73)
        return History(work, wires, ticks[:len(uploads)], tuple(digests), no_frames), edits

    def test_staged_open_binds_to_the_next_space_without_an_extra_key(self):
        history, edits = self.recording("undo")
        self.assertEqual(appkit_keys(6, edits),
                         ["G:5", " :49", "F:3", " :49", "U:32", " :49", f"open:{self.source}",
                          " :49", "U:32", " :49"])
        data = self.source.read_bytes()
        self.assertEqual((history.captures / "replacements.tsv").read_text(),
                         f"8\t{len(data)}\t{fnv1a64(data)}\n")

    def test_capture_rejects_wrong_sequence_or_wrong_file_even_at_the_same_size(self):
        history, edits = self.recording("undo")
        captured = history.captures / "replacement-8.bin"
        (history.captures / "replacements.tsv").unlink()
        wrong = captured.rename(history.captures / "replacement-7.bin")
        with self.assertRaises(AssertionError):
            record_replacements(history.captures, edits)
        wrong.rename(captured)
        captured.write_bytes(b"x" * len(self.source.read_bytes()))
        with self.assertRaises(AssertionError):
            record_replacements(history.captures, edits)
        self.assertFalse((history.captures / "replacements.tsv").exists())

    def test_refusal_is_bound_to_the_snapshot_and_the_previous_assignment(self):
        undo, edits = self.recording("undo")
        reflip, _ = self.recording("reflip")
        broken = self.root / "incomplete.ppm"
        broken.write_bytes(self.source.read_bytes()[:-1])
        edits = (*edits[:-1], Replacement(broken, rejected=True), "U")
        self.assertEqual(appkit_keys(6, edits)[-5:], [f"open:{broken}", " :49", "save", "U:32", " :49"])
        with self.assertRaises(AssertionError):
            appkit_keys(7, edits)
        for history in (undo, reflip):
            keys = history.keys().splitlines()
            keys.insert(7, b"32")
            (history.captures / "responder-keys.txt").write_bytes(b"\n".join(keys) + b"\n")
        refused = ((9, 5),)
        check_document_pair(undo._replace(no_frames=refused), reflip._replace(no_frames=refused), 7, (2, 1))
        with self.assertRaises(AssertionError):
            check_document_pair(undo._replace(no_frames=refused), reflip, 7, (2, 1))
        captured = undo.captures / "replacement-9.bin"
        captured.write_bytes(broken.read_bytes())
        for wrong in [(), ((8, 5),), ((9, 6),), refused * 2]:
            with self.subTest(wrong=wrong), self.assertRaises(AssertionError):
                record_replacements(undo.captures, edits, wrong)
        record_replacements(undo.captures, edits, refused)
        rows = (undo.captures / "replacements.tsv").read_text().splitlines()
        self.assertEqual(len(rows), 2)
        self.assertEqual(rows[1], f"9\t{captured.stat().st_size}\t{fnv1a64(captured.read_bytes())}\tno-frame")
        captured.write_bytes(self.source.read_bytes())
        with self.assertRaises(AssertionError):
            record_replacements(undo.captures, edits, refused)

    def test_no_frame_save_reads_the_still_installed_image_before_the_next_redraw(self):
        edits = (Replacement(self.source, rejected=True), "U")
        views = [(b"before", b"ppm1", ""), (b"after", b"ppm2", "")]
        for i, (rgba, _, _) in enumerate(views):
            (self.root / f"installed-{i}.rgba").write_bytes(rgba)
        (self.root / "saved.ppm").write_bytes(b"ppm2")
        retained = self.root / "retained-0.ppm"
        retained.write_bytes(b"ppm1")
        lines = [
            "ack=0 no-frame assignments=0",
            f"ack=1 frame=160x120 rgba8={int(fnv1a64(b'before'), 16):x} assignments=1",
            "responder-key=32", "ack=2 no-frame assignments=1", "saved-presented assignment=1",
            "responder-key=85", "ack=3 no-frame assignments=1", "responder-key=32",
            f"ack=4 frame=160x120 rgba8={int(fnv1a64(b'after'), 16):x} assignments=2",
            "saved-presented assignment=2", "ack=5 no-frame assignments=2", "native-window-finished assignments=2",
        ]

        def check(events):
            run = subprocess.CompletedProcess([], 0, "\n".join(events), "nuis: native_session_completed=1")
            return check_window_success(run, self.root, views, edits=edits)

        self.assertEqual(check(lines), ((2, 1),))
        for bad in [lines[:2] + lines[5:], lines[:4] + lines[5:], lines[:4] + lines[3:],
                    [*lines[:3], "ack=2 no-frame assignments=2", *lines[4:]]]:
            with self.subTest(bad=bad), self.assertRaises(AssertionError):
                check(bad)
        retained.write_bytes(b"ppm2")
        with self.assertRaises(AssertionError):
            check(lines)

    def test_no_frame_replay_cannot_skip_move_or_repeat_the_acknowledgement(self):
        target = [None, None, None, "draw", "gpu"]
        marker = "replacement-no-frame 9 5"
        frames = [f"frame {i} draw gpu {i+1}" for i in range(6)]

        def check(lines):
            run = subprocess.CompletedProcess([], 0, "\n".join(["opened", *lines, "finished"]), "")
            check_replay_success(run, target, (1, 2, 3, 4, 5, 6), ((9, 5),))

        check([*frames[:5], marker, frames[5]])
        for bad in [frames, [*frames, marker], [*frames[:5], marker, marker, frames[5]],
                    [*frames[:5], "replacement-no-frame 9 6", frames[5]]]:
            with self.subTest(bad=bad), self.assertRaises(AssertionError):
                check(bad)

    def test_repeated_pixels_do_not_authorize_old_uploads_or_changed_uniforms(self):
        undo, _ = self.recording("undo")
        reflip, _ = self.recording("reflip")
        self.assertEqual(undo.digests, reflip.digests)
        check_document_pair(undo, reflip, 7, (2, 1))
        for bad in [
            reflip._replace(ticks=(*reflip.ticks[:5], reflip.ticks[4])),
            reflip._replace(wires=[*reflip.wires[:5], reflip.wires[5].replace("gray", "color")]),
            reflip._replace(wires=[*reflip.wires[:4], *reflip.wires[1:3]]),
        ]:
            with self.assertRaises(AssertionError):
                check_document_pair(undo, bad, 7, (2, 1))
        # Substituting both earlier orientations, even consistently, is stale.
        for history in (undo, reflip):
            for index, old in [(4, 1), (5, 1 if history is undo else 2)]:
                history.wires[index] = history.wires[old]
                data = (history.captures / f"slot7-{old}.rgba").read_bytes()
                (history.captures / f"slot7-{index}.rgba").write_bytes(data)
        with self.assertRaisesRegex(AssertionError, "old upload reused"):
            check_document_pair(undo, reflip, 7, (2, 1))

    def test_after_refusal_neither_old_orientation_can_stand_in_for_the_third_upload(self):
        undo, edits = self.recording("undo", recover=True)
        reflip, _ = self.recording("reflip", recover=True)
        self.assertEqual(undo.digests, reflip.digests)
        self.assertEqual(appkit_keys(7, edits)[-5:],
                         ["save", f"open:{self.root / 'third.ppm'}", " :49", "U:32", " :49"])
        check_document_pair(undo, reflip, 7, (2, 1), after_refusal=True)
        for bad in (reflip._replace(ticks=(*reflip.ticks[:6], reflip.ticks[5])),
                    reflip._replace(no_frames=()),
                    reflip._replace(wires=[*reflip.wires[:6], reflip.wires[6].replace("gray", "color")])):
            with self.assertRaises(AssertionError):
                check_document_pair(undo, bad, 7, (2, 1), after_refusal=True)
        # Forge *matching* wires and storage on both paths, not just a changed digest.
        for stale in (b"11112222", b"22221111", b"33334444", b"44443333"):
            for history in (undo, reflip):
                end = stale if history is undo else stale[4:] + stale[:4]
                for i, data in enumerate([stale, end], 5):
                    history.wires[i] = "draw|gray|" + storage_field(7, fnv1a64(data), (2, 1))
                    (history.captures / f"slot7-{i}.rgba").write_bytes(data)
            with self.subTest(stale=stale), self.assertRaisesRegex(AssertionError, "old upload reused"):
                check_document_pair(undo, reflip, 7, (2, 1), after_refusal=True)

    def test_stale_third_image_controls_stop_after_the_refusal_not_after_a_sixth_draw(self):
        undo, _ = self.recording("undo", recover=True)
        seen = []

        def replay(program, bundle, original, work, flag, *, stream_dir):
            self.assertEqual((stream_dir, flag), (undo.captures, "--recorded-inputs"))
            self.assertEqual((work / "responder-keys.txt").read_bytes(), undo.keys())
            rows = (work / "replacements.tsv").read_text().splitlines()
            self.assertEqual(rows[:2], (undo.captures / "replacements.tsv").read_text().splitlines()[:2])
            data = work / "replacement-10.bin"
            if data.exists():
                self.assertEqual(data.read_bytes(), self.source.read_bytes())
                self.assertEqual(rows[2], "10" + rows[0][1:])
            seen.append((len(rows), data.exists()))
            lines = ["opened", *(f"frame {i} draw gpu {t}" for i, t in enumerate(undo.ticks[:5])),
                     "replacement-no-frame 9 5"]
            return subprocess.CompletedProcess([], 1, "\n".join(lines) + "\n",
                                               "provider runtime result dispatch arguments mismatch")

        with patch("native_slot_replay.replay_stream", side_effect=replay):
            check_stale_replacement("reader", "app", "input", ["hash", "shader", "draw", "draw", "gpu"], undo)
        self.assertEqual(seen, [(2, False), (3, True)])
        self.assertEqual((undo.captures / "replacement-10.bin").read_bytes(), (self.root / "third.ppm").read_bytes())

    def test_missing_document_and_wrong_history_have_different_boundaries(self):
        undo, _ = self.recording("undo")
        reflip, _ = self.recording("reflip")
        data = self.source.read_bytes()
        self.source.unlink()
        calls = []

        def replay(program, bundle, original, work, flag, *, stream_dir):
            current, other = (undo, reflip) if stream_dir == undo.captures else (reflip, undo)
            crossed = work != stream_dir
            count = 4 if flag == "--recorded-keys" else 5 if crossed else 6
            calls.append(count)
            self.assertEqual(flag, "--recorded-keys" if count == 4 else "--recorded-inputs")
            self.assertEqual((work / "responder-keys.txt").read_bytes(), (other if crossed else current).keys())
            self.assertEqual((work / "replacement-8.bin").read_bytes(), data)
            self.assertEqual((work / "replacements.tsv").read_bytes(), (stream_dir / "replacements.tsv").read_bytes())
            lines = ["opened", *(f"frame {i} draw gpu {t}" for i, t in enumerate(current.ticks[:count]))]
            if count == 6:
                lines.append("finished")
            error = "provider runtime result dispatch arguments mismatch" if count < 6 else ""
            return subprocess.CompletedProcess([], int(count < 6), "\n".join(lines) + "\n", error)

        with patch("native_slot_replay.replay_stream", side_effect=replay):
            check_crossed_histories("reader", "app", "input", ["hash", "shader", "draw", "draw", "gpu"],
                                    undo, reflip, replace=True)
        self.assertEqual(calls, [4, 5, 6, 4, 5, 6])
