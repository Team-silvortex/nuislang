"""Pin native window inputs and session event numbers without requiring a GPU."""
from pathlib import Path
import runpy
import struct
import sys
import tempfile
import unittest

SCRIPTS = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(SCRIPTS))
try:
    from native_crop_scenario import crop_scenario
    from native_preview_pixels import check_dispatch_receipt, check_provider_frames, fnv1a64
    window = runpy.run_path(str(SCRIPTS / "check-native-window-crop-filter.py"))
    close = runpy.run_path(str(SCRIPTS / "check-native-window-apply-close.py"))
finally:
    sys.path.pop(0)


class CropScenarioTests(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory(prefix="nuis crop ")
        self.addCleanup(scratch.cleanup)
        self.work = Path(scratch.name)

    def test_local_open_and_save_do_not_advance_the_session(self):
        for edits, expected_spaces, close, saves in (
            ("G", [11, 14], 17, 4),
            ("GF", [12, 15], 18, 4),
            ("FG", [12, 15, 19, 24, 26, 31, 39, 46], 50, 16),
        ):
            with self.subTest(edits=edits):
                scenario = crop_scenario(self.work, edits)
                events, refused = scenario.session_events()
                self.assertIsNone(refused)
                self.assertEqual(events[:2], ["open", "initial"])
                self.assertEqual(events[close:], ["close"])
                self.assertEqual([i for i, key in enumerate(events) if key == " :49"], expected_spaces)
                self.assertEqual(scenario.actions.count("save"), saves)
                self.assertFalse(any(key == "save" or key.startswith("open:") for key in events))

    def test_one_byte_short_replacement_inserts_one_no_frame_space_then_resumes(self):
        control = crop_scenario(self.work, "FG")
        scenario = crop_scenario(self.work, "FG", reject=True)
        events, refused = scenario.session_events()
        self.assertEqual(refused, 28)
        self.assertEqual(events[25:31], [
            "C:8", "2:19", f"export:{self.work / 'before-refusal.ppm'}",
            " :49", f"export:{self.work / 'after-refusal.ppm'}", "Z:6",
        ])
        self.assertEqual(events[:25] + events[31:], control.session_events()[0])
        pos = scenario.actions.index(f"open:{self.work / 'short.ppm'}")
        self.assertEqual(scenario.actions[pos + 1:pos + 4], ("save", " :49", "save"))
        self.assertEqual(scenario.actions.count("save"), 18)
        for name, width, height, missing in (("short", 160, 120, 1), ("complete", 197, 93, 0)):
            data = (self.work / f"{name}.ppm").read_bytes()
            header = f"P6\n{width} {height}\n255\n".encode()
            self.assertTrue(data.startswith(header))
            self.assertEqual(len(data) - len(header), width * height * 3 - missing)

    def test_recovered_crop_is_staged_before_pan_and_applied_once(self):
        for reject, stage in ((False, 35), (True, 41)):
            with self.subTest(reject=reject):
                scenario = crop_scenario(self.work, "FG", reject=reject)
                events, _ = scenario.session_events()
                self.assertEqual(events[stage - 1:stage + 8], [
                    f"export:{self.work / 'new-center.ppm'}", "stage-selection",
                    "2:19", "4:21", f"export:{self.work / 'new-live.ppm'}",
                    " :49", f"export:{self.work / 'applied-selection.ppm'}",
                    "C:8", f"export:{self.work / 'new-nested.ppm'}",
                ])
                pending = scenario.actions.index(f"export:{self.work / 'new-live.ppm'}")
                self.assertEqual(scenario.actions[pending + 1:pending + 4], ("save", " :49", "save"))

    def test_second_apply_survives_full_view_without_opening_an_export(self):
        for reject, stage in ((False, 43), (True, 49)):
            with self.subTest(reject=reject):
                scenario = crop_scenario(self.work, "FG", reject=reject)
                events, _ = scenario.session_events()
                self.assertEqual(events[stage:], [
                    "stage-selection", "Z:6", f"export:{self.work / 'pending-nested.ppm'}",
                    " :49", f"export:{self.work / 'applied-nested.ppm'}",
                    "C:8", f"export:{self.work / 'inner-center.ppm'}", "close",
                ])
                start = scenario.actions.index(f"export:{self.work / 'new-center.ppm'}")
                self.assertFalse(any(a.startswith("open:") for a in scenario.actions[start:]))
                self.assertEqual(scenario.actions[-6:-3], ("save", " :49", "save"))

    def test_invalid_sequences_do_not_create_inputs(self):
        for edits, reject in (("G", True), ("GF", True), ("GG", False)):
            with self.assertRaises(ValueError):
                crop_scenario(self.work, edits, reject=reject)
        self.assertEqual(list(self.work.iterdir()), [])

    def test_nested_pixels_use_original_coordinates_and_repeat_the_first_row(self):
        # Construct the expected exports directly, without the live check's
        # crop, sampling or row-reversal helpers.
        def pixel(x, y):
            return bytes(((x + 197) % 256, (3 * y + 93) % 256, (7 * x + 5 * y) % 256))

        for name, left, top, width, height in (
            ("complete", 0, 0, 197, 93),
            ("new-center", 49, 23, 98, 46),
            ("new-live", 50, 24, 98, 46),
            ("new-nested", 73, 34, 49, 23),
            ("inner-center", 85, 40, 24, 11),
        ):
            body = b"".join(pixel(x, y) for y in range(top, top + height) for x in range(left, left + width))
            (self.work / f"{name}.ppm").write_bytes(f"P6\n{width} {height}\n255\n".encode() + body)

        _, _, upload = window["replacement_uploads"](self.work)
        # 23 -> 24 nearest samples give rows 34, 34, 35, ..., 56.
        expected = b"".join(
            pixel(73 + col * 49 // 32, y) + b"\xff"
            for y in (34, *range(34, 57)) for col in reversed(range(32))
        )
        self.assertEqual(upload, expected)

        source, upload = window["inner_document"](self.work)
        self.assertEqual(source, self.work / "inner-center.ppm")
        # Neither the old flip nor the width of the previous crop may leak into batch.
        self.assertEqual(upload, b"".join(
            pixel(85 + i * 3 // 4, 40 + j * 11 // 24) + b"\xff"
            for j in range(24) for i in range(32)
        ))
        source.write_bytes(source.read_bytes()[:-1])
        with self.assertRaises(AssertionError):
            window["inner_document"](self.work)

    def test_identical_batch_pixels_need_fresh_completion_and_unique_color_bindings(self):
        def uniform(mode):
            data = struct.pack("<4f", mode, 266, 134, 0)
            return f"fragment.uniform.2:immutable-le:f32:4:{fnv1a64(data)}:{data.hex()}"

        digest = fnv1a64(bytes(3072))
        storage = f"fragment.storage.3:immutable-upload-le:u32:768:3072:{digest}"
        color = uniform(4109)
        rgba = bytes(160 * 120 * 4)
        (self.work / "nuis.runtime.provider-result.0000.bin").write_bytes(rgba)

        def check(bindings, tick):
            (self.work / "nuis.runtime.provider-result-stream.toml").write_text(
                'frame_count = 1\n[[frame]]\nindex = 0\n'
                f'dispatch_arguments = "{bindings}"\n'
                'completion_wire = "nuis-yir-provider-physical-completion-v1|shader.clock.frame.v1|'
                f'apple.mach-continuous.v1|metal.command-buffer.completed|{tick}"\n'
            )
            return check_provider_frames(self.work, [(rgba, None, digest)], 99, color_bindings=True)

        valid = f"{color}|{storage}"
        self.assertEqual(check(valid, 100), 100)
        for wire, tick in ((valid, 99), (valid, 98), (f"{uniform(69645)}|{storage}", 100),
                           (f"{valid}|{storage}", 100), (f"{valid}|{color}", 100)):
            with self.subTest(wire=wire, tick=tick), self.assertRaises(AssertionError):
                check(wire, tick)

    def test_same_pixels_cannot_substitute_another_dispatch_or_target(self):
        rgba = bytes(range(16))
        header = 'source_yir_fnv1a64 = "0x0123456789abcdef"\n'
        frame = ('index = 2\nmodule = "shader"\ninstruction = "draw_instanced"\n'
                 'node = "draw.a"\nresource = "gpu0"\ndispatch_arguments = "wire.a"\n'
                 f'payload_hash = "{fnv1a64(rgba)}"\n')
        (self.work / "dispatch-2.txt").write_text(
            "0x0123456789abcdef\nshader\ndraw_instanced\ndraw.a\ngpu0\nwire.a\n")
        check_dispatch_receipt(self.work, 2, header, frame, rgba)
        for original, changed in (
            ("index = 2", "index = 1"), ("shader", "kernel"), ("draw_instanced", "draw"),
            ("draw.a", "draw.b"), ("gpu0", "gpu1"), ("wire.a", "wire.b"),
            (fnv1a64(rgba), fnv1a64(rgba[::-1])),
        ):
            with self.subTest(field=original), self.assertRaises(AssertionError):
                check_dispatch_receipt(self.work, 2, header, frame.replace(original, changed), rgba)
        with self.assertRaises(AssertionError):
            check_dispatch_receipt(self.work, 2, header.replace("abcdef", "abcde0"), frame, rgba)

    def held_draw(self, refused=False):
        # Two different uploads producing the very same pixels: the reply must
        # identify the bound input, even when the output hash cannot distinguish it.
        rgba = bytes(16)
        views = [(rgba, None, fnv1a64(bytes([i]) * 3072)) for i in range(2)]
        target = ["0x0123456789abcdef", "shader", "draw_instanced", "draw.a", "gpu0"]
        packet = struct.pack("<4f", 4109, 266, 134, 0)
        uniform = f"fragment.uniform.2:immutable-le:f32:4:{fnv1a64(packet)}:{packet.hex()}"
        rows = [["hello", *target]]
        for i, (_, _, digest) in enumerate(views):
            count = 258 if i and refused else 1
            wire = ("nuis-shader-fragment-uniform-storage-v1|height:u64:120|"
                    f"instance_count:u64:{count}|vertex_count:u64:3|width:u64:160|{uniform}|"
                    f"fragment.storage.3:immutable-upload-le:u32:768:3072:{digest}")
            (self.work / f"dispatch-{i}.txt").write_text("\n".join([*target, wire]))
            if i and refused:
                rows.append(["unprepared", "1"])
                rows.append(["rejected", "1", "Dispatch", "Execution"])
            else:
                rows.append(["released", str(i), "3072", digest])
                fence = ("nuis-yir-provider-physical-completion-v1|shader.clock.frame.v1|"
                         f"apple.mach-continuous.v1|metal.command-buffer.completed|{100+i}")
                rows.append(["frame", str(i), "draw.a", "metal:apple-silicon-gpu", wire, fnv1a64(rgba), fence])
        if not refused:
            rows.append(["closed", "2"])

        def check(replies, outcome):
            (self.work / "provider-replies.tsv").write_text("".join("\t".join(r) + "\n" for r in replies))
            return close["check_held_bindings"](self.work, outcome, views)
        return rows, check

    def test_close_does_not_prove_completion_or_allow_a_different_binding(self):
        rows, check = self.held_draw()
        self.assertEqual(len(check(rows, "complete")[0]), 2)
        first = rows[2]
        for col, replacement in ((1, "0"), (2, "draw.b"), (4, first[4]), (6, first[6])):
            changed = [r.copy() for r in rows]
            changed[4][col] = replacement
            with self.subTest(column=col), self.assertRaises(AssertionError):
                check(changed, "complete")
        for changed in (rows[:-1], rows + [rows[-1]], rows[:4] + rows[4:5] + rows[4:], rows[:4] + rows[-1:]):
            with self.assertRaises(AssertionError):
                check(changed, "complete")
        for fault, record in (("interrupt", ["Truncated", "1"]), ("malformed", ["Malformed"]),
                              ("stale", ["Stale"])):
            injected = rows[:-1] + [["fault", "1", *record]]
            self.assertEqual(len(check(injected, fault)[0]), 2)
            exchange = (["rejected", "1", "Dispatch", "Exchange"] if fault == "interrupt"
                        else ["rejected", "2", "Receive", "Exchange"])
            self.assertEqual(len(check(injected + [exchange], fault)[0]), 2)
            for invalid in (rows, rows[:-1], injected + [injected[-1]], injected + [rows[-1]],
                            injected + [["rejected", "1", "Dispatch", "Execution"]]):
                with self.assertRaises(AssertionError):
                    check(invalid, fault)

    def test_carrier_release_must_precede_its_own_reply_exactly_once(self):
        rows, check = self.held_draw()
        hello, first_release, first_frame, released, frame, closed = rows
        for invalid in ([], [released, released], [first_release], [["unprepared", "1"]],
                        [["released", "1", "3071", released[-1]]],
                        [["released", "1", "3072", first_release[-1]]]):
            with self.subTest(record=invalid), self.assertRaises(AssertionError):
                check([hello, first_release, first_frame, *invalid, frame, closed], "complete")
        with self.assertRaises(AssertionError):
            check([hello, first_release, first_frame, frame, released, closed], "complete")

    def test_adapter_failure_needs_actual_exit_and_released_selection_before_rejection(self):
        rows, check = self.held_draw()
        hello, original, first, release, frame, closed = rows
        exit_row = ["worker-exit", "1", "process-adapter", "-5", "5", "missing-entry"]
        reject = ["rejected", "1", "Dispatch", "Execution"]
        prefix = [hello, original, first]
        tail = [exit_row, release, reject]
        self.assertEqual(check(prefix + tail, "adapter"), ([(first[2], first[-1])], 100))
        for col, value in enumerate(("other", "0", "capsule-metadata", "-2", "0", "not-launched")):
            changed = exit_row.copy()
            changed[col] = value
            with self.subTest(column=col), self.assertRaises(AssertionError):
                check(prefix + [changed, release, reject], "adapter")
        for invalid in ([["unprepared", "1"], reject], [release, reject], [exit_row, reject],
                        [exit_row, ["released", "1", "3072", original[-1]], reject],
                        [exit_row, release, release, reject], [exit_row, reject, release],
                        [exit_row, release, ["rejected", "1", "Receive", "Exchange"]],
                        tail + [closed], tail + [reject], [exit_row, release, frame, reject]):
            with self.subTest(tail=invalid), self.assertRaises(AssertionError):
                check(prefix + invalid, "adapter")

    def test_output_seal_failure_advances_device_clock_but_never_publishes_a_frame(self):
        rows, check = self.held_draw()
        hello, original, first, release, frame, closed = rows
        prefix = [hello, original, first]
        unpublished = ["unpublished", "1", "16", frame[-2], frame[-1]]
        discarded = ["discarded-output", "1", "1"]
        exit_row = ["worker-exit", "1", "process-adapter", "-5", "5", "output-seal"]
        reject = ["rejected", "1", "Dispatch", "Execution"]
        tail = [unpublished, discarded, exit_row, release, reject]
        self.assertEqual(check(prefix + tail, "output"), ([(first[2], first[-1])], 101))
        for i in range(len(tail)):
            for copies in (0, 2):
                with self.subTest(row=i, copies=copies), self.assertRaises(AssertionError):
                    check(prefix + tail[:i] + [tail[i]] * copies + tail[i + 1:], "output")
        for row, column, value in (
            (0, 1, "0"), (0, 2, "15"), (0, 3, release[-1]), (0, 4, first[-1]),
            (0, 4, frame[-1].replace("metal.", "other.")), (1, 2, "0"), (1, 2, "2"),
            (2, 5, "missing-entry"), (2, 4, "0"), (3, 3, original[-1]), (4, 3, "Exchange"),
        ):
            changed = [r.copy() for r in tail]
            changed[row][column] = value
            with self.subTest(row=row, column=column, value=value), self.assertRaises(AssertionError):
                check(prefix + changed, "output")
        for invalid in (tail + [closed], tail + [frame], tail + [first], tail[:-1] + [frame, reject],
                        [unpublished, exit_row, discarded, release, reject]):
            with self.assertRaises(AssertionError):
                check(prefix + invalid, "output")
        with self.assertRaises(AssertionError):
            check(prefix + tail, "adapter")

    def test_sealed_rejection_requires_the_exact_changed_pixel_and_no_publication(self):
        rows, check = self.held_draw()
        hello, original, first, release, frame, closed = rows
        prefix = [hello, original, first]
        expected = frame[-2]
        actual = fnv1a64(bytes(12) + bytes([1, 0, 0, 0]))
        mismatch = ["sealed-mismatch", "1", expected, actual]
        unpublished = ["unpublished", "1", "16", expected, frame[-1]]
        discarded = ["discarded-output", "1", "1"]
        exit_row = ["worker-exit", "1", "process-adapter", "-7", "5", "sealed-pixel"]
        reject = ["rejected", "1", "Dispatch", "Execution"]
        tail = [mismatch, unpublished, discarded, exit_row, release, reject]
        self.assertEqual(check(prefix + tail, "sealed"), ([(first[2], first[-1])], 101))
        for i in range(len(tail)):
            for copies in (0, 2):
                with self.subTest(row=i, copies=copies), self.assertRaises(AssertionError):
                    check(prefix + tail[:i] + [tail[i]] * copies + tail[i + 1:], "sealed")
        for row, column, value in (
            (0, 1, "0"), (0, 2, actual), (0, 3, expected),
            (0, 3, fnv1a64(bytes(15) + b"\x01")),  # Wrong channel.
            (1, 3, actual), (1, 4, first[-1]), (2, 2, "0"), (3, 3, "-5"),
            (3, 5, "output-seal"), (4, 3, original[-1]), (5, 3, "Exchange"),
        ):
            changed = [r.copy() for r in tail]
            changed[row][column] = value
            with self.subTest(row=row, column=column, value=value), self.assertRaises(AssertionError):
                check(prefix + changed, "sealed")
        for invalid in (tail + [closed], tail + [first], tail[:-1] + [frame, reject]):
            with self.assertRaises(AssertionError):
                check(prefix + invalid, "sealed")
        with self.assertRaises(AssertionError):
            check(prefix + tail, "output")

    def test_host_rejection_requires_both_packet_hashes_and_retirement_before_reply(self):
        rows, check = self.held_draw()
        hello, original, first, release, frame, closed = rows
        prefix = [hello, original, first]
        hashes = close["received_hashes"](bytes(16))
        self.assertEqual(hashes[:2], [frame[-2], fnv1a64(bytes(15) + b"\x01")])
        self.assertNotEqual(hashes[2], hashes[3])
        mismatch = ["received-mismatch", "1", *hashes]
        unpublished = ["unpublished", "1", "16", frame[-2], frame[-1]]
        retired = ["host-retired", "1", "packet-hash"]
        reject = ["rejected", "1", "Dispatch", "Execution"]
        tail = [mismatch, unpublished, retired, release, reject]
        self.assertEqual(check(prefix + tail, "host"), ([(first[2], first[-1])], 101))
        for i, row in enumerate(tail):
            for copies in (0, 2):
                with self.subTest(row=i, copies=copies), self.assertRaises(AssertionError):
                    check(prefix + tail[:i] + [row] * copies + tail[i + 1:], "host")
        for i, column, value in (
            (0, 1, "0"), (0, 2, hashes[1]), (0, 3, hashes[0]), (0, 4, hashes[3]), (0, 5, hashes[2]),
            (1, 3, hashes[1]), (1, 4, first[-1]), (2, 1, "0"), (2, 2, "output-seal"),
            (3, 3, original[-1]), (4, 3, "Exchange"),
        ):
            modified = [row.copy() for row in tail]
            modified[i][column] = value
            with self.subTest(row=i, column=column), self.assertRaises(AssertionError):
                check(prefix + modified, "host")
        worker = ["worker-exit", "1", "process-adapter", "-7", "5", "sealed-pixel"]
        for invalid in (tail + [closed], tail + [first], tail + [frame],
                        [mismatch, unpublished, worker, release, reject],
                        [mismatch, unpublished, release, reject, retired]):
            with self.assertRaises(AssertionError):
                check(prefix + invalid, "host")
        with self.assertRaises(AssertionError):
            check(prefix + tail, "sealed")

    def test_lost_worker_close_is_not_a_window_ack_or_a_second_rejection(self):
        rows, check = self.held_draw()
        hello, upload, first, release, frame, closed = rows
        prefix = [hello, upload, first,
                  ["received-mismatch", "1", *close["received_hashes"](bytes(16))],
                  ["unpublished", "1", "16", frame[-2], frame[-1]]]
        lost = ["lost-close", "2", "reaped", "251"]
        retired = ["host-retired", "1", "packet-hash"]
        reject = ["rejected", "1", "Dispatch", "Execution"]
        tail = [retired, release, reject]
        self.assertEqual(check(prefix + [lost] + tail, "lost-close"), ([(first[2], first[-1])], 101))
        for evidence in ([], [closed], [lost, lost], [["lost-close", "1", "reaped", "251"]],
                         [["lost-close", "2", "pending", "251"]], [lost[:-1]],
                         [lost[:-1] + ["3000"]], [lost[:-1] + ["-1"]], [lost[:-1] + ["unknown"]]):
            with self.subTest(evidence=evidence), self.assertRaises(AssertionError):
                check(prefix + evidence + tail, "lost-close")
        for invalid in (tail + [closed], tail + [reject], tail + [first], tail + [frame],
                        tail[:-1] + [["rejected", "2", "Finish", "Finalization"]],
                        tail[:-1] + [["rejected", "1", "Dispatch", "Exchange"]]):
            with self.assertRaises(AssertionError):
                check(prefix + [lost] + invalid, "lost-close")
        with self.assertRaises(AssertionError):
            check(prefix + [lost] + tail, "host")

    def test_held_rejection_requires_original_binding_and_exact_dispatch_without_a_fence(self):
        rows, check = self.held_draw(refused=True)
        self.assertEqual(len(check(rows, "refuse")[0]), 1)
        for tail in ([], [rows[-1], rows[-1]], [rows[2], rows[-1]], [rows[-1], ["closed", "2"]],
                     [["rejected", "0", "Dispatch", "Execution"]],
                     [["rejected", "1", "Dispatch", "Exchange"]],
                     [["rejected", "1", "Receive", "Request"]]):
            with self.subTest(tail=tail), self.assertRaises(AssertionError):
                check(rows[:-1] + tail, "refuse")
        for record in ([], [rows[1]], [rows[-2], rows[-2]]):
            with self.assertRaises(AssertionError):
                check(rows[:-2] + record + rows[-1:], "refuse")
        request = self.work / "dispatch-1.txt"
        original = request.read_text()
        for field in ("draw.a", "gpu0", "258", "vertex_count", "uniform.2", "storage.3"):
            request.write_text(original.replace(field, "wrong"))
            with self.subTest(field=field), self.assertRaises(AssertionError):
                check(rows, "refuse")
