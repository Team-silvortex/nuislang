"""Verify the resized Metal publication boundary without a desktop."""
from pathlib import Path
import sys
import tempfile
from types import SimpleNamespace
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
try:
    from native_preview_pixels import fnv1a64
    from native_slot_records import OUTPUT, installation_snapshot
    from native_slot_window import (RESULTS, check_preserved_publication, check_requests,
                                    check_resized_commit, check_restart_clock,
                                    check_stream_install, check_window_success, check_write_failure)
finally:
    sys.path.pop(0)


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
