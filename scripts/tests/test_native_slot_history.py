"""Five draws must expose the difference between undo and a second flip."""
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
try:
    from native_preview_pixels import fnv1a64
    from native_slot_history import History, appkit_keys, check_history_pair
    from native_slot_replay import check_crossed_histories, record_responder_keys
    from native_slot_window import check_window_success
finally:
    sys.path.pop(0)


class EditHistoryTests(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)

    def test_window_sends_four_edits_each_with_one_redraw(self):
        self.assertEqual(appkit_keys(2, ("GF",)), ["G:5", "F:3", " :49"])
        with self.assertRaises(AssertionError):
            appkit_keys(5, None)
        for edits, third in (("GFUU", "U:32"), ("GFFU", "F:3")):
            self.assertEqual(appkit_keys(5, edits),
                             ["G:5", " :49", "F:3", " :49", third, " :49", "U:32", " :49"])

    def recorded(self, edits, ticks, *, equal_luma=False):
        work = self.root / edits
        work.mkdir()
        mirrored = b"gray" if equal_luma else b"mirror"
        last = 1 if edits == "GFUU" else 2
        order = (0, 1, 2, 1, last)
        views = [((b"color", b"gray", mirrored)[i], b"ppm" + bytes([i]), "") for i in order]
        wires = [("color", "gray", "mirror")[i] for i in order]
        events = ["ack=0 no-frame assignments=0"]
        for index, (rgba, _, _) in enumerate(views):
            (work / f"installed-{index}.rgba").write_bytes(rgba)
            (work / f"slot7-{index}.rgba").write_bytes(b"ba" if order[index] == 2 else b"ab")
            if index:
                events.extend([f"responder-key={ord(edits[index - 1])}",
                               f"ack={2 * index} no-frame assignments={index}", "responder-key=32"])
            digest = int(fnv1a64(rgba), 16)
            events.append(f"ack={2 * index + 1} frame=160x120 rgba8={digest:x} assignments={index + 1}")
        events.extend(["saved-presented assignment=5", "ack=10 no-frame assignments=5",
                       "native-window-finished assignments=5"])
        (work / "saved.ppm").write_bytes(views[-1][1])

        def check(lines):
            run = subprocess.CompletedProcess([], 0, "\n".join(lines), "nuis: native_session_completed=1\n")
            check_window_success(run, work, views, edits=edits)
            return run

        record_responder_keys(check(events), work)
        return History(work, wires, ticks, tuple(fnv1a64(view[0]) for view in views)), events, check

    def pair(self, *, equal_luma=False):
        return (self.recorded("GFUU", (10, 12, 17, 21, 24), equal_luma=equal_luma)[0],
                self.recorded("GFFU", (31, 32, 43, 51, 56), equal_luma=equal_luma)[0])

    def test_history_keeps_only_its_five_payloads_and_stream_across_replacement(self):
        undo, _ = self.pair()
        image = self.root / "image"
        image.mkdir()
        names = [f"nuis.runtime.provider-result.{i:04}.bin" for i in range(5)]
        names.append("nuis.runtime.provider-result-stream.toml")
        for name in [*names, "nuis.runtime.provider-result.0005.bin", "nuis.runtime.provider-result.notes"]:
            (image / name).write_bytes(b"original")
        before = set(undo.captures.iterdir())
        undo.retain_stream(image)
        self.assertEqual({p.name for p in set(undo.captures.iterdir()) - before}, set(names))
        for name in names:
            (image / name).write_bytes(b"new")
            self.assertEqual((undo.captures / name).read_bytes(), b"original")

    def test_final_edit_never_installs_even_when_the_fifth_image_is_unchanged(self):
        for edits in ("GFUU", "GFFU"):
            _, events, check = self.recorded(edits, (10, 12, 17, 21, 24))
            for bad in [events[:14] + events[16:], events[:15] + [events[17]] + events[16:],
                        events[:17] + events[18:], events[:18] + events[17:], events[:-1] + events[-2:]]:
                with self.subTest(edits=edits, events=bad), self.assertRaises(AssertionError):
                    check(bad)

    def test_four_equal_draws_do_not_allow_repeated_clocks_or_swapped_history(self):
        undo, reflip = self.pair()
        check_history_pair(undo, reflip, 7)
        wrong = [
            reflip._replace(wires=[*reflip.wires[:3], "mirror", "mirror"]),
            reflip._replace(wires=undo.wires),
            reflip._replace(ticks=(31, 32, 43, 51, 43)),
            reflip._replace(ticks=(31, 32, 43, 51, 51)),
            reflip._replace(ticks=reflip.ticks[:4]),
            reflip._replace(captures=undo.captures),
        ]
        for bad in wrong:
            with self.subTest(history=bad), self.assertRaises(AssertionError):
                check_history_pair(undo, bad, 7)
        for name in ("installed-3.rgba", "slot7-3.rgba", "installed-4.rgba", "slot7-4.rgba"):
            path = reflip.captures / name
            before = path.read_bytes()
            path.write_bytes(before[::-1])
            with self.subTest(changed=name), self.assertRaises(AssertionError):
                check_history_pair(undo, reflip, 7)
            path.write_bytes(before)

    def test_equal_luma_requires_the_mirrored_upload_even_when_all_gray_pixels_match(self):
        undo, reflip = self.pair(equal_luma=True)
        self.assertEqual(undo.digests, reflip.digests)
        check_history_pair(undo, reflip, 7)
        (reflip.captures / "slot7-4.rgba").write_bytes(b"ab")
        with self.assertRaises(AssertionError):
            check_history_pair(undo, reflip, 7)

    def test_crossed_replay_swaps_only_keys_then_reopens_each_original(self):
        undo, reflip = self.pair()
        calls = []

        def replay(program, bundle, source, work, flag, *, stream_dir):
            recorded, other = (undo, reflip) if stream_dir == undo.captures else (reflip, undo)
            crossed = work != stream_dir
            calls.append((stream_dir, crossed))
            self.assertEqual(flag, "--recorded-keys")
            self.assertEqual((work / "responder-keys.txt").read_bytes(), (other if crossed else recorded).keys())
            for i in range(5):
                name = f"installed-{i}.rgba"
                self.assertEqual((work / name).read_bytes(), (stream_dir / name).read_bytes())
            frames = [f"frame {i} draw gpu {t}" for i, t in enumerate(recorded.ticks)]
            lines = frames[:4] if crossed else [*frames, "finished"]
            error = "provider runtime result dispatch arguments mismatch" if crossed else ""
            return subprocess.CompletedProcess([], int(crossed), "\n".join(["opened", *lines, ""]), error)

        with patch("native_slot_replay.replay_stream", side_effect=replay):
            check_crossed_histories("reader", "bundle", "image", ["hash", "shader", "op", "draw", "gpu"],
                                    undo, reflip)
        self.assertEqual(calls, [(h.captures, crossed) for h in (undo, reflip) for crossed in (True, False)])
