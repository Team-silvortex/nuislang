"""Continuous draw, undo and clock checks that need no desktop."""
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
try:
    from native_preview_pixels import fnv1a64, storage_field
    from native_slot_replay import check_missing_undo, check_replay_success, record_responder_keys
    from native_slot_window import (check_requests, check_sequence_bindings,
                                    check_undo_redraw, check_window_success)
finally:
    sys.path.pop(0)


class ContinuousReplay(unittest.TestCase):
    def test_each_transition_may_change_only_one_binding(self):
        upload = b"abcd1234"
        first = storage_field(7, fnv1a64(upload), (2, 1))
        last = storage_field(7, fnv1a64(b"1234abcd"), (2, 1))
        color = f"draw|width:160|fragment.uniform.11:color|{first}"
        gray = color.replace("color", "gray")
        mirror = gray.replace(first, last)
        check_sequence_bindings((color, gray, mirror), (2, 1), (11, 7), upload)
        for frames in [
            (color, color, mirror), (color, mirror, gray), (color, gray, gray),
            (color, gray, mirror.replace("gray", "color")),
            (color, gray, mirror.replace("160", "120")),
            (color, gray, mirror.replace(".7:", ".3:")),
        ]:
            with self.subTest(frames=frames), self.assertRaises(AssertionError):
                check_sequence_bindings(frames, (2, 1), (11, 7), upload)

    def recorded_window(self, *, undo=False):
        views = [(b"color", b"first", ""), (b"gray", b"second", ""), (b"mirror", b"last", "")]
        color, gray, mirror = (int(fnv1a64(view[0]), 16) for view in views)
        events = [
            "ack=0 no-frame assignments=0",
            f"ack=1 frame=160x120 rgba8={color:x} assignments=1",
            "responder-key=71", "ack=2 no-frame assignments=1", "responder-key=32",
            f"ack=3 frame=160x120 rgba8={gray:x} assignments=2",
            "responder-key=70", "ack=4 no-frame assignments=2", "responder-key=32",
            f"ack=5 frame=160x120 rgba8={mirror:x} assignments=3",
        ]
        if undo:
            views.append(views[1])
            events.extend([
                "responder-key=85", "ack=6 no-frame assignments=3", "responder-key=32",
                f"ack=7 frame=160x120 rgba8={gray:x} assignments=4",
                "saved-presented assignment=4", "ack=8 no-frame assignments=4",
                "native-window-finished assignments=4",
            ])
        else:
            events.extend(["saved-presented assignment=3", "ack=6 no-frame assignments=3",
                           "native-window-finished assignments=3"])
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        work = Path(scratch.name)
        for i, view in enumerate(views):
            (work / f"installed-{i}.rgba").write_bytes(view[0])
        (work / "saved.ppm").write_bytes(views[-1][1])

        def check(lines):
            run = subprocess.CompletedProcess([], 0, "\n".join(lines), "nuis: native_session_completed=1\n")
            check_window_success(run, work, views)

        check(events)
        return work, events, check

    def test_edit_keys_do_not_deliver_and_only_space_redraws(self):
        work, events, check = self.recorded_window()
        for bad in [events[:2] + events[1:], events[:6] + events[8:],
                    events[:7] + [events[9]] + events[8:], events[:9] + events[10:]]:
            with self.subTest(events=bad), self.assertRaises(AssertionError):
                check(bad)
        (work / "installed-2.rgba").write_bytes(b"gray")
        with self.assertRaises(AssertionError):
            check(events)

    def test_undo_ack_must_precede_the_only_restored_delivery(self):
        work, events, check = self.recorded_window(undo=True)
        trace = subprocess.CompletedProcess([], 0, "\n".join(events), "")
        record_responder_keys(trace, work)
        self.assertEqual((work / "responder-keys.txt").read_bytes(), b"71\n32\n70\n32\n85\n32\n")
        for bad in [events[:10] + ["responder-key=70"] + events[11:],
                    events[:11] + [events[13]] + events[12:],
                    events[:13] + events[14:], events[:14] + events[13:]]:
            with self.subTest(events=bad), self.assertRaises(AssertionError):
                check(bad)

    def test_key_recording_preserves_observed_codes_without_replacing_the_script(self):
        with tempfile.TemporaryDirectory() as tmp:
            work = Path(tmp)
            trace = "responder-key=103\nack=2 no-frame assignments=1\nresponder-key=32\nresponder-key=32"
            record_responder_keys(subprocess.CompletedProcess([], 0, trace, ""), work)
            self.assertEqual((work / "responder-keys.txt").read_bytes(), b"103\n32\n32\n")
            with self.assertRaises(AssertionError):
                record_responder_keys(subprocess.CompletedProcess([], 0, "ack=2 no-frame", ""), work)

    def test_missing_undo_control_keeps_the_last_redraw_and_original_captures(self):
        work, events, _ = self.recorded_window(undo=True)
        record_responder_keys(subprocess.CompletedProcess([], 0, "\n".join(events), ""), work)
        before = {p.name: p.read_bytes() for p in work.iterdir()}

        def replay(program, bundle, original, changed, flag, *, stream_dir):
            self.assertNotEqual(changed, work)
            self.assertEqual(flag, "--recorded-keys")
            self.assertEqual((changed / "responder-keys.txt").read_bytes(), b"71\n32\n70\n32\n32\n")
            for i in range(4):
                name = f"installed-{i}.rgba"
                self.assertEqual((changed / name).read_bytes(), before[name])
            delivered = "opened\nframe 0 draw gpu 41\nframe 1 draw gpu 47\nframe 2 draw gpu 83\n"
            return subprocess.CompletedProcess([], 1, delivered, "provider runtime result dispatch arguments mismatch")

        with patch("native_slot_replay.replay_stream", side_effect=replay) as reader:
            check_missing_undo("reader", "app", "input", "image", work, ["hash", "shader", "op", "draw", "gpu"],
                               (41, 47, 83, 109))
            reader.assert_called_once()
        self.assertEqual({p.name: p.read_bytes() for p in work.iterdir()}, before)

    def test_undo_requires_identical_bytes_and_bindings_but_an_independent_tick(self):
        wires = ("color", "gray", "mirror", "gray")
        ticks = (41, 47, 83, 89)
        with tempfile.TemporaryDirectory() as tmp:
            work = Path(tmp)
            for i in (1, 3):
                (work / f"slot7-{i}.rgba").write_bytes(b"upload")
                (work / f"installed-{i}.rgba").write_bytes(b"gray")
            check_undo_redraw(work, wires, ticks, 7)
            for wrong in ("mirror", "color"):
                with self.assertRaises(AssertionError):
                    check_undo_redraw(work, (*wires[:3], wrong), ticks, 7)
            for stale in (47, 82, 83):
                with self.assertRaises(AssertionError):
                    check_undo_redraw(work, wires, (*ticks[:3], stale), 7)
            for name in ("slot7-3.rgba", "installed-3.rgba"):
                path = work / name
                before = path.read_bytes()
                path.write_bytes(before[::-1])
                with self.assertRaises(AssertionError):
                    check_undo_redraw(work, wires, ticks, 7)
                path.write_bytes(before)

    def test_finish_follows_exactly_the_recorded_dispatches(self):
        def run(requests):
            trace = "".join(f"nuis: provider_request={req}\n" for req in requests)
            return subprocess.CompletedProcess([], 0, "", trace)

        for count in (3, 4, 5, 6):
            draws = ["connect", *(f"dispatch:{i}" for i in range(count))]
            finish = f"finish:{count}"
            check_requests(run(draws + [finish]), count)
            for tail in [[], [f"finish:{count - 1}"], [finish, finish], [draws[-1], finish]]:
                with self.subTest(count=count, tail=tail), self.assertRaises(AssertionError):
                    check_requests(run(draws + tail), count)

    def test_replay_must_match_each_recorded_tick_not_just_the_endpoints(self):
        target = ["hash", "shader", "draw_instanced", "draw", "gpu"]
        ticks = (41, 47, 83)
        frames = ["frame 0 draw gpu 41", "frame 1 draw gpu 47", "frame 2 draw gpu 83"]

        def run(lines):
            return subprocess.CompletedProcess([], 0, "\n".join(["opened", *lines, "finished"]), "")

        check_replay_success(run(frames), target, ticks)
        for bad in [frames[:2], frames + frames[-1:], frames[:1] + frames, frames[::-1],
                    [frames[0], "frame 1 draw gpu 48", frames[2]],
                    [*frames[:2], "frame 2 draw gpu 47"]]:
            with self.subTest(frames=bad), self.assertRaises(AssertionError):
                check_replay_success(run(bad), target, ticks)
        with self.assertRaises(AssertionError):
            check_replay_success(run([*frames[:2], "frame 2 draw gpu 47"]), target, (41, 47, 47))
        check_replay_success(run([*frames, "frame 3 draw gpu 89"]), target, (*ticks, 89))
        for wrong in [[], [frames[1]], ["frame 3 draw gpu 47"], ["frame 3 draw gpu 90"],
                      ["frame 3 draw gpu 89"] * 2]:
            with self.subTest(undo=wrong), self.assertRaises(AssertionError):
                check_replay_success(run(frames + wrong), target, (*ticks, 89))
