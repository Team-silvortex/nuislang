"""Check the paired slot gate without requiring a window or a Metal device."""
from hashlib import sha256
from pathlib import Path
import runpy
import struct
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

SCRIPTS = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(SCRIPTS))
try:
    from native_preview_pixels import (check_preview_bindings, fnv1a64, pixels, preview_result,
                                       source_upload)
    from native_slot_records import (OUTPUT, PROTOCOLS, SAMPLES, check_interrupted_refresh, check_replacement,
                                     check_session, installation_snapshot, receipt_completion, registration_hash,
                                     withheld_output)
    from native_slot_window import (RESULTS, check_finish_loss, check_first_disconnect, check_gray_checkpoints,
                                    check_lost_frame, check_partial_receipt, check_preserved_publication, check_published_pair,
                                    check_receipt_refusal, check_restart_clock, check_stream_install,
                                    check_write_failure, window_input)
    gate = runpy.run_path(str(SCRIPTS / "check-native-window-slots.py"))
finally:
    sys.path.pop(0)


class WindowSlotsTests(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory(prefix="nuis slots ")
        self.addCleanup(scratch.cleanup)
        self.work = Path(scratch.name)
        self.digest = fnv1a64(bytes(3072))
        packet = struct.pack("<4f", 4109, 266, 134, 0)
        self.uniform = f"fragment.uniform.11:immutable-le:f32:4:{fnv1a64(packet)}:{packet.hex()}"
        self.storage = f"fragment.storage.7:immutable-upload-le:u32:768:3072:{self.digest}"
        self.wire = self.uniform + "|" + self.storage

    def test_relocation_changes_only_the_private_source_tree(self):
        root = gate["ROOT"]
        app = Path("examples/projects/domains/ns_nova_image_showcase/main.ns")
        shader = Path("stdlib/pixelmagic/lib/image_surface.ns")
        host = (root / app).read_bytes()
        before = (root / shader).read_text()
        lane = self.work / "independent lane"
        gate["prepare"](lane)
        self.assertEqual((root / app).read_bytes(), host)
        self.assertEqual((lane / "project/main.ns").read_bytes(), host)
        self.assertEqual((root / shader).read_text(), before)
        expected = before.replace("UNIFORM_SLOT: i64 = 2;", "UNIFORM_SLOT: i64 = 11;").replace(
            "STORAGE_SLOT: i64 = 3;", "STORAGE_SLOT: i64 = 7;")
        self.assertNotEqual(expected, before)
        self.assertEqual((lane / shader).read_text(), expected)
        with self.assertRaises(FileExistsError):
            gate["prepare"](lane)

    def test_only_two_shader_declarations_select_both_axes(self):
        shader = Path("stdlib/pixelmagic/lib/image_surface.ns")
        original = self.work / "default"
        gate["prepare"](original)
        for name in ("ALT_GRID", "TRANSPOSED_GRID"):
            w, h = grid = gate[name]
            lane = self.work / name
            gate["prepare"](lane, grid)
            self.assertEqual((lane / "project/main.ns").read_bytes(), (original / "project/main.ns").read_bytes())
            expected = (original / shader).read_text().replace(
                "GRID_WIDTH: i64 = 32;", f"GRID_WIDTH: i64 = {w};").replace(
                "GRID_HEIGHT: i64 = 24;", f"GRID_HEIGHT: i64 = {h};")
            self.assertEqual((lane / shader).read_text(), expected)

    def test_cache_receipt_needs_the_import_and_same_project_entry(self):
        receipt = gate["cache_receipt"]
        key = "1234567890abcdef"
        cache = self.work / "project/.nuis/cache/compile"
        (cache / key).mkdir(parents=True)
        other = self.work / "another project"
        (other / key).mkdir(parents=True)
        log = (f"compile_cache: hit ({key})\n"
               "  compile_cache_input: project.module:stdlib/pixelmagic/lib/image_surface.ns\n")
        manifest = (f'compile_cache_status = "hit"\ncompile_cache_key = "{key}"\n'
                    f'compile_cache_root = "{cache}"\n')
        self.assertEqual(receipt(log, manifest, self.work, "hit"), key)
        for output, record, expected in [
            (log, manifest, "miss"),
            (log.replace("image_surface.ns", "main.ns"), manifest, "hit"),
            (log, manifest.replace("hit", "miss"), "hit"),
            (log, manifest.replace(key, "0" * 16), "hit"),
            (log, manifest.replace(str(cache), str(other)), "hit"),
            (log.replace(key, "0" * 16), manifest.replace(key, "0" * 16), "hit"),
        ]:
            with self.subTest(log=output, manifest=record), self.assertRaises(AssertionError):
                receipt(output, record, self.work, expected)

    def test_in_place_check_requires_current_asset_and_exact_user_contents(self):
        check = gate["check_output_files"]
        asset = "0x1234567890abcdef"
        selected = f"nuis.shader.project.{asset[2:]}.metal"
        stale = "nuis.shader.project.1234567890abcdee.metal"
        note = self.work / "notes/local.txt"
        note.parent.mkdir()
        lookalike = "nuis.shader.project.0123456789abcdef.metal"
        users = {lookalike: b"handwritten", "notes/local.txt": b"new"}
        for name, contents in users.items():
            (self.work / name).write_bytes(contents)
        (self.work / selected).write_bytes(b"current")
        manifest = self.work / "nuis.build.manifest.toml"
        manifest.write_text(selected)
        check(self.work, asset, users)
        with self.assertRaises(AssertionError):
            check(self.work, asset, {})
        (self.work / stale).touch()
        with self.assertRaises(AssertionError):
            check(self.work, asset, users)
        (self.work / stale).unlink()
        for invalid in ("", stale, selected + "\n" + stale, selected + "\n" + lookalike):
            manifest.write_text(invalid)
            with self.subTest(manifest=invalid), self.assertRaises(AssertionError):
                check(self.work, asset, users)
        manifest.write_text(selected)
        note.write_bytes(b"old")
        with self.assertRaises(AssertionError):
            check(self.work, asset, users)

    def test_cache_comparison_checks_bytes_not_only_filenames_or_sizes(self):
        compare = gate["compare_artifacts"]
        left, right = self.work / "before", self.work / "after"
        asset = "0x1234567890abcdef"
        app = "ns_nova_image_showcase"
        metal = f"nuis.shader.project.{asset[2:]}.metal"
        for directory in (left, right):
            directory.mkdir()
            for suffix in ("source.ns", "tokens.txt", "ast.txt", "nir.txt", "yir", "ll"):
                (directory / f"{app}.{suffix}").write_bytes(b"new")
            for name in ("nuis.compiler-stage-handoff.toml", "nuis.domain.shader.render-codegen-table.toml",
                         metal, app):
                (directory / name).write_bytes(b"new")
        compare(left, right, asset, restored=True)
        for name in (app, f"{app}.yir", f"{app}.ll", metal):
            file = right / name
            file.write_bytes(b"old")
            with self.subTest(name=name), self.assertRaises(AssertionError):
                compare(left, right, asset, restored=True)
            file.write_bytes(b"new")

    def test_inconsistent_upgrade_only_changes_one_render_table_hash_digit(self):
        change = gate["inconsistent_render_inventory"]
        row = (b'[[artifact_hash]]\nkind = "domain_codegen_table_shader_render"\n'
               b'path = "app/render.toml"\nbytes = 123\nfnv1a64 = "0x0123456789abcdef"\n')
        other = row.replace(b"domain_codegen_table_shader_render", b"binary")
        for last in (b"0", b"f"):
            table = row.replace(b'f"\n', last + b'"\n')
            original = b"NART\xff" + other + table + b"\0host binary"
            changed = change(original)
            self.assertEqual(len(original), len(changed))
            self.assertEqual(sum(a != b for a, b in zip(original, changed)), 1)
            self.assertEqual(changed, b"NART\xff" + other + change(table) + b"\0host binary")
        for invalid in (other, row + row):
            with self.assertRaises(AssertionError):
                change(invalid)

    @unittest.skipIf(sys.platform == "win32", "requires Unix executable permissions")
    def test_install_snapshot_detects_equal_byte_replacement_and_permission_loss(self):
        snapshot = gate["installation_snapshot"]
        binary = self.work / "app"
        binary.write_bytes(b"same")
        binary.chmod(0o755)
        before = snapshot(self.work)
        binary.chmod(0o644)
        self.assertNotEqual(before, snapshot(self.work))
        replacement = self.work / "next"
        replacement.write_bytes(b"same")
        replacement.chmod(0o755)
        replacement.replace(binary)
        self.assertNotEqual(before, snapshot(self.work))

    @unittest.skipIf(sys.platform == "win32", "requires Unix executable permissions")
    def test_retirement_probe_requires_the_selected_asset_and_only_materializes(self):
        check = gate["check_refused_install"]
        out = self.work / "installed"
        out.mkdir()
        binary = out / "ns_nova_image_showcase"
        binary.touch()
        binary.chmod(0o755)
        old = out / "old.metal"
        old.write_bytes(b"old")
        incoming = self.work / "nuis.compiled.artifact"
        expected = f"injected upgrade failure after retiring `{old}`"
        for other in ("injected upgrade failure after partial manifest write",
                      "injected upgrade failure after retiring `other.metal`",
                      "restored Shader render assets do not match the embedded application manifest"):
            with self.subTest(other=other), patch("subprocess.run") as run:
                run.return_value = SimpleNamespace(returncode=1, stdout="", stderr=other)
                with self.assertRaises(AssertionError):
                    check("nuis", "nuisc", incoming, out, expected, retire=old)
        with patch("subprocess.run") as run, patch("builtins.print"):
            run.side_effect = [SimpleNamespace(returncode=1, stdout="", stderr=expected),
                               SimpleNamespace(returncode=0)]
            check("nuis", "nuisc", incoming, out, expected, retire=old)
            self.assertEqual([call.args[0][1] for call in run.call_args_list],
                             ["materialize-artifact", "verify-build-manifest"])
            env = run.call_args_list[0].kwargs["env"]
            self.assertEqual(env["NUIS_TEST_FAIL_AFTER_RETIRE"], str(old))
            self.assertNotIn("NUIS_TEST_PARTIAL_UPGRADE_MANIFEST", env)
            self.assertNotIn("NUIS_TEST_FAIL_AFTER_RETIRE", run.call_args_list[1].kwargs["env"])

    def test_upgrade_report_excludes_user_files_and_detects_unreported_leftovers(self):
        check = gate["check_publication"]
        note = self.work / "notes/local.txt"
        note.parent.mkdir()
        note.write_text("edited")
        users = {"notes/local.txt": b"edited"}
        current = self.work / "current.metal"
        current.touch()

        def report(*paths):
            return {"written_files": list(map(str, paths)), "written_files_count": len(paths)}

        self.assertEqual(check(self.work, report(current), users), 1)
        for bad in (report(), report(current, current), report(current, note)):
            with self.subTest(report=bad), self.assertRaises(AssertionError):
                check(self.work, bad, users)
        (self.work / "obsolete.metal").touch()
        with self.assertRaises(AssertionError):
            check(self.work, report(current), users)

    def test_launched_report_excludes_only_the_four_prior_nsdb_paths(self):
        app = self.work / "app"
        app.touch()
        report = {"written_files": [str(app)], "written_files_count": 1}

        def check():
            return gate["check_publication"](self.work, report, {}, launched=True)

        for name in PROTOCOLS:
            (self.work / name).touch()
        self.assertEqual(check(), 1)
        with self.assertRaises(AssertionError):
            gate["check_publication"](self.work, report, {})
        extra = self.work / "nuis.nsdb.user.toml"
        extra.touch()
        with self.assertRaises(AssertionError):
            check()
        extra.unlink()
        report["written_files"].append(str(self.work / SAMPLES))
        report["written_files_count"] = 2
        with self.assertRaises(AssertionError):
            check()
        (self.work / SAMPLES).unlink()
        with self.assertRaises(AssertionError):
            check()

    def test_install_and_session_have_disjoint_write_sets(self):
        app, note = Path("app"), Path("notes/local.txt")
        old, new = Path("nuis.shader.project.01.metal"), Path("nuis.shader.project.02.metal")
        clean = {app: (1,), old: (2,), note: (3,)}
        launched = {**clean, **{name: (4,) for name in PROTOCOLS}}
        check_session(clean, launched, first=True)
        upgraded = dict(launched)
        del upgraded[old]
        upgraded.update({app: (5,), new: (6,)})
        check_replacement(launched, upgraded, [note], "0x01", "0x02")
        for name in [note, *PROTOCOLS]:
            with self.subTest(install=name), self.assertRaises(AssertionError):
                check_replacement(launched, {**upgraded, name: (7,)}, [note], "0x01", "0x02")
        with self.assertRaises(AssertionError):
            check_replacement(launched, {**upgraded, old: (2,)}, [note], "0x01", "0x02")
        fresh = {**upgraded, SAMPLES: (8,), OUTPUT: (9,)}
        check_session(upgraded, fresh, first=False)
        for name in fresh:
            wrong = upgraded[name] if name in (SAMPLES, OUTPUT) else (10,)
            with self.subTest(runtime=name), self.assertRaises(AssertionError):
                check_session(upgraded, {**fresh, name: wrong}, first=False)

    def test_withheld_output_restores_original_even_after_a_failed_assertion(self):
        receipt = self.work / OUTPUT
        receipt.write_bytes(b"previous")
        (self.work / SAMPLES).write_bytes(b"registration")
        before = installation_snapshot(self.work)
        with withheld_output(self.work):
            self.assertFalse(receipt.exists())
            self.assertEqual(set(installation_snapshot(self.work)), {SAMPLES})
        self.assertEqual(installation_snapshot(self.work), before)
        with self.assertRaisesRegex(AssertionError, "was recreated"):
            with withheld_output(self.work):
                receipt.write_bytes(b"previous")
        self.assertEqual(installation_snapshot(self.work), before)
        with self.assertRaises(TimeoutError):
            with withheld_output(self.work):
                raise TimeoutError()
        self.assertEqual(installation_snapshot(self.work), before)
        with self.assertRaisesRegex(AssertionError, "changed the installation"):
            with withheld_output(self.work):
                (self.work / SAMPLES).write_bytes(b"silently refreshed")
        self.assertEqual(gate["file_identity"](receipt), before[OUTPUT])

    def test_substitution_holds_both_receipts_and_catches_silent_replacement(self):
        app, control = self.work / "retry", self.work / "image"
        app.mkdir()
        control.mkdir()
        receipt, donor = app / OUTPUT, control / OUTPUT
        receipt.write_bytes(b"prior")
        donor.write_bytes(b"other")
        before = installation_snapshot(self.work)
        with withheld_output(app, donor):
            self.assertEqual(receipt.read_bytes(), donor.read_bytes())
            self.assertFalse(receipt.samefile(donor))
        self.assertEqual(installation_snapshot(self.work), before)
        with self.assertRaisesRegex(AssertionError, "changed the installation"):
            with withheld_output(app, donor):
                replacement = app / "replacement"
                replacement.write_bytes(donor.read_bytes())
                replacement.replace(receipt)
        self.assertEqual(installation_snapshot(self.work), before)
        with self.assertRaisesRegex(AssertionError, "original receipt"):
            with withheld_output(app, receipt):
                self.fail("identical receipts must not reach launch")

    def test_donor_requires_both_the_registration_and_its_matching_hash(self):
        row = 'input_evidence = "registered"\n'
        digest = fnv1a64(b"registered")
        sample, receipt = self.work / SAMPLES, self.work / OUTPUT
        sample.write_text(row)
        good = row + f'input_evidence_hash = "{digest}"\n'
        receipt.write_text(good)
        self.assertEqual(registration_hash(self.work), digest)
        for bad in (good.replace("registered", "edited"), good.replace(digest, "other"), good + row):
            receipt.write_text(bad)
            with self.subTest(bad=bad), self.assertRaises((AssertionError, ValueError)):
                registration_hash(self.work)

    def test_missing_receipt_requires_specific_refusal_before_provider_contact(self):
        reason = f"registration refresh requires prior provider output: missing `{OUTPUT}`"
        failed = "native-window-failed missing-ack child-status=1 assignments=0"

        def check(error=reason, code=1, stdout=failed, mismatch=False):
            run = SimpleNamespace(returncode=code, stdout=stdout, stderr=error)
            return check_receipt_refusal(run, self.work, mismatch=mismatch)

        self.assertEqual(check(), reason)
        other = "registration refresh rejected prior output: mismatched-input_evidence_hash"
        self.assertEqual(check(other, mismatch=True), other)
        with self.assertRaises(AssertionError):
            check(other)
        for bad in (reason, other.replace("mismatched", "missing"),
                    other + "\nnuis: provider_request=dispatch:0", other + "\n" + reason):
            with self.subTest(bad=bad), self.assertRaises(AssertionError):
                check(bad, mismatch=True)
        for error in ("missing file", reason.replace(str(OUTPUT), "another.toml"),
                      reason + "\n" + reason, reason + "\nnuis: provider_request=connect",
                      reason + "\nnuis: native_session_completed=1"):
            with self.subTest(error=error), self.assertRaises(AssertionError):
                check(error)
        with self.assertRaises(AssertionError):
            check(code=83)
        with self.assertRaises(AssertionError):
            check(stdout=failed.replace("assignments=0", "assignments=1"))
        (self.work / "installed-0.rgba").touch()
        with self.assertRaises(AssertionError):
            check()

    def test_refresh_interruption_permits_only_a_new_matching_sample(self):
        sample = self.work / SAMPLES
        sample.write_text("before")
        for name in (OUTPUT, "user.txt", "application"):
            (self.work / name).write_text("preserve")
        before = installation_snapshot(self.work)

        def check():
            return check_interrupted_refresh(self.work, before, "shader", "verified")

        with self.assertRaisesRegex(AssertionError, "did not refresh"):
            check()
        row = ('input_evidence = "row;provider_request_0_runtime_result_source_yir_fnv1a64=verified;'
               'provider_request_0_code_asset_content_hash=shader;end"\n')
        for bad in (row.replace("verified", "old"), row.replace("shader", "other")):
            sample.write_text(bad)
            with self.assertRaises(AssertionError):
                check()
        sample.write_text(row)
        self.assertEqual(check(), gate["file_identity"](sample))
        extra = self.work / "nuis.runtime.provider-result.0000.bin"
        extra.touch()
        with self.assertRaises(AssertionError):
            check()
        extra.unlink()
        for name in ("user.txt", "application", OUTPUT):
            path = self.work / name
            replacement = self.work / "same-bytes"
            replacement.write_bytes(path.read_bytes())
            replacement.replace(path)
            with self.assertRaisesRegex(AssertionError, "touched"):
                check()
            before[Path(name)] = gate["file_identity"](path)

    def test_first_disconnect_must_not_reach_worker_retry_or_display(self):
        requests = ("nuis: provider_request=connect\nnuis: provider_request=dispatch:0\n"
                    "native draw provider: window probe disconnected before dispatch 0 reply\n")
        acks = "ack=0 no-frame assignments=0\nnative-window-failed missing-ack child-status=87 assignments=0"
        hello = "hello\tyir\n"
        files = {"worker-sends": "0\n", "provider-replies.tsv": hello + "rejected\t0\tReceive\tExchange\n",
                 "dispatch-0.txt": "wire", "slot7-0.rgba": "upload"}
        for name, contents in files.items():
            (self.work / name).write_text(contents)

        def check(code=87, errors=requests, stdout=acks):
            run = SimpleNamespace(returncode=code, stderr=errors, stdout=stdout)
            check_first_disconnect(run, self.work, ["yir"])

        check()
        for change in (dict(code=83), dict(errors=requests.replace("dispatch 0", "dispatch 1")),
                       dict(errors=requests + "nuis: provider_request=dispatch:0"),
                       dict(errors=requests + "nuis: native_session_completed=1"),
                       dict(stdout=acks.replace("assignments=0", "assignments=1"))):
            with self.subTest(change=change), self.assertRaises(AssertionError):
                check(**change)
        for name, bad in (("worker-sends", "1\n"), ("provider-replies.tsv", hello + "frame\t0\n"),
                          ("provider-replies.tsv", hello + "rejected\t0\tDispatch\tExecution\n"),
                          ("installed-0.rgba", "old"), ("saved.ppm", "old"), ("dispatch-1.txt", "retry")):
            path = self.work / name
            path.write_text(bad)
            with self.subTest(name=name), self.assertRaises(AssertionError):
                check()
            if name in files:
                path.write_text(files[name])
            else:
                path.unlink()

    def test_lost_frame_requires_one_completed_but_undelivered_draw(self):
        upload, rgba = b"upload", b"pixels"
        run = SimpleNamespace(
            returncode=87,
            stdout="ack=0 no-frame assignments=0\nnative-window-failed missing-ack child-status=87 assignments=0",
            stderr=("nuis: provider_request=connect\nnuis: provider_request=dispatch:0\n"
                    "native draw provider: runtime IPC flush failed: lost first completed frame\n"))
        fence = ("nuis-yir-provider-physical-completion-v1|shader.clock.frame.v1|"
                 "apple.mach-continuous.v1|metal.command-buffer.completed|42")
        replies = ("hello\tyir\n"
                   f"released\t0\t6\t{fnv1a64(upload)}\n"
                   f"frame\t0\treq\tmetal:apple-silicon-gpu\twire\t{fnv1a64(rgba)}\t{fence}\n"
                   "fault\t0\tLostFirstFrame\nrejected\t0\tDispatch\tExchange\n")
        (self.work / "dispatch-0.txt").write_text("wire")
        (self.work / "slot7-0.rgba").write_bytes(upload)

        def check(encoded=replies, sends=1, pixels=rgba, prior=41):
            (self.work / "provider-replies.tsv").write_text(encoded)
            (self.work / "worker-sends").write_text(f"{sends}\n")
            (self.work / "completed-0.rgba").write_bytes(pixels)
            return check_lost_frame(run, self.work, ["yir"], ["wire"], upload, [rgba], prior)

        self.assertEqual(check(), [42])
        for bad in (dict(sends=0), dict(sends=2), dict(pixels=b"stale"), dict(prior=42)):
            with self.subTest(bad=bad), self.assertRaises(AssertionError):
                check(**bad)
        for key in ("released", fnv1a64(upload), "wire", fnv1a64(rgba), "metal.command-buffer.completed",
                    "LostFirstFrame", "Dispatch", "Exchange"):
            with self.subTest(key=key), self.assertRaises(AssertionError):
                check(replies.replace(key, "wrong"))
        for name in ("installed-0.rgba", "completed-1.rgba"):
            path = self.work / name
            path.write_bytes(rgba)
            with self.subTest(name=name), self.assertRaises(AssertionError):
                check()
            path.unlink()
        run.stderr += "nuis: provider_request=dispatch:0\n"
        with self.assertRaises(AssertionError):
            check()

    def test_lost_gray_keeps_only_the_color_assignment_and_filter_ack(self):
        upload, color, gray = b"source", b"color", b"gray"
        pixels, wires = [color, gray], ["rgb-wire", "gray-wire"]
        acks = ("ack=0 no-frame assignments=0\n"
                f"ack=1 frame=160x120 rgba8={int(fnv1a64(color), 16):x} assignments=1\n"
                "responder-key=71\nack=2 no-frame assignments=1\nresponder-key=32\n"
                "native-window-failed missing-ack child-status=87 assignments=1")
        errors = ("nuis: provider_request=connect\nnuis: provider_request=dispatch:0\n"
                  "nuis: provider_request=dispatch:1\n"
                  "native draw provider: runtime IPC flush failed: lost second completed frame\n")
        replies = "hello\tyir\n"
        for i, (wire, rgba) in enumerate(zip(wires, pixels)):
            (self.work / f"dispatch-{i}.txt").write_text(wire)
            (self.work / f"slot7-{i}.rgba").write_bytes(upload)
            (self.work / f"completed-{i}.rgba").write_bytes(rgba)
            replies += (f"released\t{i}\t6\t{fnv1a64(upload)}\n"
                        f"frame\t{i}\treq\tmetal:apple-silicon-gpu\t{wire}\t{fnv1a64(rgba)}\t"
                        "nuis-yir-provider-physical-completion-v1|shader.clock.frame.v1|"
                        f"apple.mach-continuous.v1|metal.command-buffer.completed|{42+i}\n")
        replies += "fault\t1\tLostSecondFrame\nrejected\t1\tDispatch\tExchange\n"
        (self.work / "installed-0.rgba").write_bytes(color)

        def check(encoded=replies, stdout=acks, stderr=errors, sends=2):
            (self.work / "provider-replies.tsv").write_text(encoded)
            (self.work / "worker-sends").write_text(f"{sends}\n")
            run = SimpleNamespace(returncode=87, stdout=stdout, stderr=stderr)
            return check_lost_frame(run, self.work, ["yir"], wires, upload, pixels, 41)

        self.assertEqual(check(), [42, 43])
        for change in (dict(sends=3), dict(encoded=replies.replace("|43", "|42")),
                       dict(encoded=replies.replace("gray-wire", "rgb-wire")),
                       dict(encoded=replies.replace("fault\t1", "fault\t0")),
                       dict(stdout=acks.replace("ack=2", "ack=3")),
                       dict(stdout=acks + "\nack=3 no-frame assignments=1"),
                       dict(stderr=errors + "nuis: provider_request=dispatch:1\n"),
                       dict(stderr=errors + "nuis: provider_request=finish:2\n")):
            with self.subTest(change=change), self.assertRaises(AssertionError):
                check(**change)
        for name, data in (("installed-1.rgba", color), ("installed-1.rgba", gray), ("saved.ppm", gray)):
            path = self.work / name
            path.write_bytes(data)
            with self.subTest(name=name), self.assertRaises(AssertionError):
                check()
            path.unlink()
        (self.work / "installed-0.rgba").write_bytes(b"old color")
        with self.assertRaises(AssertionError):
            check()
        (self.work / "installed-0.rgba").write_bytes(color)
        (self.work / "completed-1.rgba").write_bytes(color)
        with self.assertRaises(AssertionError):
            check()

    def test_lost_finish_is_not_a_success_or_a_missing_window_ack(self):
        views = [(b"color", b"rgb", None), (b"gray", b"mono", None)]
        for i, (rgba, _, _) in enumerate(views):
            (self.work / f"installed-{i}.rgba").write_bytes(rgba)
        (self.work / "saved.ppm").write_bytes(b"mono")
        terminal = "native-window-failed after-close-ack child-status=87 assignments=2"
        acks = ("ack=0 no-frame assignments=0\n"
                f"ack=1 frame=160x120 rgba8={int(fnv1a64(b'color'), 16):x} assignments=1\n"
                "responder-key=71\nack=2 no-frame assignments=1\nresponder-key=32\n"
                f"ack=3 frame=160x120 rgba8={int(fnv1a64(b'gray'), 16):x} assignments=2\n"
                f"saved-presented assignment=2\nack=4 no-frame assignments=2\n{terminal}")
        requests = ("nuis: provider_request=connect\nnuis: provider_request=dispatch:0\n"
                    "nuis: provider_request=dispatch:1\nnuis: provider_request=finish:2\n"
                    "native draw provider: runtime IPC flush failed: lost Finish receipt\n")

        def check(status=87, stdout=acks, stderr=requests):
            check_finish_loss(SimpleNamespace(returncode=status, stdout=stdout, stderr=stderr), self.work, views)

        check()
        rejected = SimpleNamespace(returncode=85, stdout=acks.replace("status=87", "status=85"),
                                   stderr=requests.replace("runtime IPC flush failed: lost Finish receipt",
                                                           "injected partial provider receipt write"))
        check_write_failure(rejected, self.work, views)
        with self.assertRaises(AssertionError):
            check_write_failure(rejected, self.work, views, stream_install=True)
        late = SimpleNamespace(returncode=85, stdout=rejected.stdout,
                               stderr=requests.replace("runtime IPC flush failed: lost Finish receipt",
                                                       f"failed to install provider result `{RESULTS[-1]}`"))
        check_write_failure(late, self.work, views, stream_install=True)
        late.stderr += "; rollback incomplete"
        with self.assertRaises(AssertionError):
            check_write_failure(late, self.work, views, stream_install=True)
        with self.assertRaises(AssertionError):
            check_finish_loss(rejected, self.work, views)
        for change in (dict(returncode=0), dict(returncode=87), dict(stdout=acks), dict(stderr=requests),
                       dict(stderr=rejected.stderr + "nuis: provider_request=finish:2\n")):
            with self.subTest(rejected=change), self.assertRaises(AssertionError):
                check_write_failure(SimpleNamespace(**{**vars(rejected), **change}), self.work, views)
        for change in (dict(status=0), dict(status=1), dict(status=88),
                       dict(stdout=acks.replace(terminal, "native-window-finished assignments=2")),
                       dict(stdout=acks.replace("after-close-ack", "missing-ack")),
                       dict(stdout=acks.replace("ack=4 no-frame assignments=2\n", "")),
                       dict(stdout=acks.replace(terminal, acks.splitlines()[5] + "\n" + terminal)),
                       dict(stderr=requests + "nuis: native_session_completed=1\n"),
                       dict(stderr=requests + "nuis: provider_request=finish:2\n"),
                       dict(stderr=requests + "nuis: provider_request=dispatch:1\n")):
            with self.subTest(change=change), self.assertRaises(AssertionError):
                check(**change)
        (self.work / "installed-1.rgba").write_bytes(b"color")
        with self.assertRaises(AssertionError):
            check()

    def test_lost_finish_requires_both_published_results_from_this_session(self):
        for name in (SAMPLES, OUTPUT, "notes"):
            (self.work / name).write_bytes(b"old")
        before = installation_snapshot(self.work)
        for name in (SAMPLES, OUTPUT, *RESULTS):
            (self.work / name).write_bytes(b"new")
        frames = [f'request_id = "req{i}"\ncompletion_wire = "tick{i}"' for i in range(2)]
        replies = []
        for i in range(2):
            replies.extend([["released"], ["frame", str(i), f"req{i}", "", "", "", f"tick{i}"]])
        replies.extend([["closed", "2"], ["fault", "2", "LostFinish"], ["rejected", "2", "Finish", "Exchange"]])

        def check(stream=frames, encoded=replies):
            return check_published_pair(self.work, before, stream, encoded)

        self.assertEqual(check(), installation_snapshot(self.work))
        for change in (dict(stream=frames[::-1]), dict(stream=frames[:1]),
                       dict(stream=[frames[0], frames[1].replace("tick1", "tick0")]),
                       dict(encoded=replies[:4] + replies[5:]), dict(encoded=replies + [replies[4]]),
                       dict(encoded=replies[:-1] + [["rejected", "2", "Finish", "Finalization"]])):
            with self.subTest(change=change), self.assertRaises(AssertionError):
                check(**change)
        for name in RESULTS:
            (self.work / name).unlink()
            with self.subTest(missing=name), self.assertRaises(AssertionError):
                check()
            (self.work / name).write_bytes(b"new")
        (self.work / "notes").write_bytes(b"unexpected")
        with self.assertRaises(AssertionError):
            check()

    def test_interrupted_restart_preserves_the_exact_published_pair(self):
        bundle = self.work / "image"
        bundle.mkdir()
        (bundle / OUTPUT).write_bytes(b"receipt")
        stream = 'source_yir_fnv1a64 = "yir"\nframe_count = 2\n'
        views = [(b"color", None, self.digest), (b"gray", None, self.digest)]
        for i, (rgba, _, _) in enumerate(views):
            (bundle / RESULTS[i]).write_bytes(rgba)
            wire = f"view-{i}|{self.storage}"
            (self.work / f"dispatch-{i}.txt").write_text(f"yir\nshader\ndraw\nnode\ngpu\n{wire}\n")
            stream += (f'[[frame]]\nindex = {i}\nmodule = "shader"\ninstruction = "draw"\n'
                       f'node = "node"\nresource = "gpu"\ndispatch_arguments = "{wire}"\n'
                       f'payload_hash = "{fnv1a64(rgba)}"\n'
                       'completion_wire = "nuis-yir-provider-physical-completion-v1|shader.clock.frame.v1|'
                       f'apple.mach-continuous.v1|metal.command-buffer.completed|{42+i}"\n')
        (bundle / RESULTS[-1]).write_text(stream)
        published = installation_snapshot(bundle)

        def check(tick=43, expected=views):
            check_preserved_publication(bundle, published, expected, self.work, gate["DEFAULT_GRID"], gate["SLOTS"], tick)

        check()
        with self.assertRaises(AssertionError):
            check(tick=44)
        with self.assertRaises(AssertionError):
            check(expected=views[::-1])
        for name in (*RESULTS, OUTPUT):
            path = bundle / name
            held = path.rename(self.work / name)
            with self.subTest(missing=name), self.assertRaises(AssertionError):
                check()
            for replacement in (held.read_bytes(), b"changed"):
                path.write_bytes(replacement)
                with self.subTest(replaced=name), self.assertRaises(AssertionError):
                    check()
            held.replace(path)
        check()
        (bundle / "nuis.runtime.provider-result.0002.bin").write_bytes(b"new")
        with self.assertRaises(AssertionError):
            check()

    def test_restarted_gray_detects_a_transient_mixed_pair_even_after_restoration(self):
        bundle = self.work / "published"
        bundle.mkdir()
        for name, content in zip(RESULTS, (b"old color", b"old gray", b"old stream")):
            (bundle / name).write_bytes(content)
        published = installation_snapshot(bundle)
        rows = [f"{sha256((bundle / name).read_bytes()).hexdigest()}  {name}\n" for name in RESULTS]
        checkpoints = [self.work / f"{label}.sha256" for label in ("after-color", "before-gray-drop")]
        for path in checkpoints:
            path.write_text("".join(rows))
        check_gray_checkpoints(self.work, published)
        for path in checkpoints:
            for index, name in enumerate(RESULTS):
                mixed = rows.copy()
                mixed[index] = f"{sha256(b'new').hexdigest()}  {name}\n"
                path.write_text("".join(mixed))
                with self.subTest(checkpoint=path.name, mixed=name), self.assertRaises(AssertionError):
                    check_gray_checkpoints(self.work, published)
            path.unlink()
            with self.subTest(missing=path.name), self.assertRaises(FileNotFoundError):
                check_gray_checkpoints(self.work, published)
            path.write_text("".join(rows))
        self.assertEqual(installation_snapshot(bundle), published)

    def test_partial_receipt_requires_new_staged_frames_and_unchanged_live_files(self):
        live, stage = self.work / "live", self.work / "partial"
        live.mkdir()
        stage.mkdir()
        rows = []
        for name in RESULTS:
            (live / name).write_bytes(b"previous")
            (stage / name).write_bytes(b"new")
            rows.append(f"{sha256(b'previous').hexdigest()}  {name}\n")
        (live / OUTPUT).write_bytes(b"old receipt")
        (self.work / "live-receipt").write_bytes(b"old receipt")
        (self.work / "during-write.sha256").write_text("".join(rows))
        (self.work / "receipt-size").write_text("10")
        (stage / OUTPUT).write_bytes(b"fresh")
        published = installation_snapshot(live)
        self.assertEqual(check_partial_receipt(self.work, published), stage)
        changes = [(stage / name, b"previous") for name in RESULTS]
        changes += [(stage / OUTPUT, b""), (stage / OUTPUT, b"fresh-data"),
                    (self.work / "live-receipt", b"new receipt"),
                    (self.work / "during-write.sha256", b"mixed")]
        for path, data in changes:
            original = path.read_bytes()
            path.write_bytes(data)
            with self.subTest(file=path.name), self.assertRaises(AssertionError):
                check_partial_receipt(self.work, published)
            path.write_bytes(original)

    def test_stream_install_requires_both_generations_and_matching_new_receipt(self):
        old, new = self.work / "journal", self.work / "replacement"
        old.mkdir()
        new.mkdir()
        for name in (*RESULTS, OUTPUT):
            (old / name).write_bytes(b"old:" + name.name.encode())
            (new / name).write_bytes(b"new:" + name.name.encode())
        published = installation_snapshot(old)
        wire = ("nuis-yir-provider-physical-completion-v1|shader.clock.frame.v1|"
                "apple.mach-continuous.v1|metal.command-buffer.completed|42")
        digest = fnv1a64((new / RESULTS[0]).read_bytes())
        receipt = (f'native_output_completion_clock_evidence = "session:physical={wire}"\n'
                   f'native_output_hash = "{digest}"\n').encode()
        (new / OUTPUT).write_bytes(receipt)
        reply = ["frame", "0", "draw", "device", "args", digest, wire]
        self.assertEqual(check_stream_install(self.work, published, reply), new)
        changes = [(new / OUTPUT, receipt.replace(b"|42", b"|41")),
                   (new / OUTPUT, receipt.replace(digest.encode(), b"different"))]
        for name in (*RESULTS, OUTPUT):
            changes.extend([(new / name, (old / name).read_bytes()), (old / name, (new / name).read_bytes())])
        for path, data in changes:
            original = path.read_bytes()
            path.write_bytes(data)
            with self.subTest(path=path), self.assertRaises(AssertionError):
                check_stream_install(self.work, published, reply)
            path.write_bytes(original)

    def test_restart_input_cannot_match_either_previous_view(self):
        documents = [window_input(self.work, str(mask), gate["DEFAULT_GRID"], xor_mask=mask)
                     for mask in (0, 255, 0x5A)]
        self.assertEqual(len({bytes(upload) for _, upload, _ in documents}), 3)
        self.assertEqual(len({bytes(view[0]) for _, _, views in documents for view in views}), 6)

    def test_receipt_requires_one_physical_metal_completion(self):
        wire = ("nuis-yir-provider-physical-completion-v1|shader.clock.frame.v1|"
                "apple.mach-continuous.v1|metal.command-buffer.completed|42")
        row = f'native_output_completion_clock_evidence = "session:physical={wire}"\n'
        path = self.work / OUTPUT
        path.write_text(row)
        self.assertEqual(receipt_completion(self.work), (wire, 42))
        frame = f'completion_wire = "{wire}"'
        self.assertEqual(check_restart_clock(self.work, frame, 41, 44), 42)
        for received, previous, last in ((frame, 42, 44), (frame, 41, 42),
                                         (frame.replace("|42", "|43"), 41, 44)):
            with self.subTest(received=received, previous=previous, last=last), self.assertRaises(AssertionError):
                check_restart_clock(self.work, received, previous, last)
        for bad in ("", row + row, row.replace("completed", "queued"), row.replace("|42", "|0")):
            path.write_text(bad)
            with self.subTest(bad=bad), self.assertRaises((AssertionError, ValueError)):
                receipt_completion(self.work)

    def test_materialization_requires_the_artifact_alone(self):
        artifact = self.work / "nuis.compiled.artifact"
        artifact.touch()
        (self.work / "build").mkdir()
        with self.assertRaises(AssertionError):
            gate["materialize"](None, None, self.work)

    def test_post_restore_edits_are_single_byte_and_specific_to_the_target(self):
        change = gate["drift_bytes"]
        metal = "domain_code_asset_shader_render_0"
        table = "domain_codegen_table_shader_render"
        for digit in ("0", "e"):
            asset = "0x123456789abcdef" + digit
            source = (f'[[buffer(11)]] [[buffer(7)]]\ncontent_hash = "{asset}"\n'
                      f'source_fnv1a64 = "{asset}"\n').encode()
            for kind in (metal, table):
                changed = change(source, asset, kind)
                self.assertEqual(len(source), len(changed))
                self.assertEqual(sum(a != b for a, b in zip(changed, source)), 1)
                self.assertIn(b"[[buffer(10)]]" if kind == metal else b"[[buffer(11)]]", changed)
                self.assertIn(f'source_fnv1a64 = "{asset}"'.encode(), changed)
                with self.assertRaises(AssertionError):
                    change(source * 2, asset, kind)
                with self.assertRaises(AssertionError):
                    change(changed, asset, kind)

    def test_drift_requires_a_specific_hash_rejection_before_provider_contact(self):
        check = gate["check_drift_rejection"]
        path = self.work / "project.metal"
        kind = "domain_code_asset_shader_render_0"
        good, damaged = b"good", b"Good"
        path.write_bytes(damaged)
        reason = (f"artifact `{path}` hash mismatch for kind `{kind}`: "
                  f"manifest={fnv1a64(good)}, actual={fnv1a64(damaged)}\n")

        def verify(error=reason, code=1, output=""):
            result = SimpleNamespace(returncode=code, stdout=output, stderr=error)
            check(result, path, kind, good, damaged)

        verify()
        for error in ("launch failed", reason.replace(kind, "binary"),
                      reason.replace(fnv1a64(damaged), fnv1a64(good)),
                      "nuis: provider_request=connect\n" + reason):
            with self.subTest(error=error), self.assertRaises(AssertionError):
                verify(error)
        with self.assertRaises(AssertionError):
            verify(code=83)
        with self.assertRaises(AssertionError):
            verify(output="ack=0 no-frame assignments=0\n")
        path.write_bytes(good)
        with self.assertRaises(AssertionError):
            verify()
        path.write_bytes(damaged)
        (self.work / "nuis.runtime.provider-result.0000.bin").touch()
        with self.assertRaises(AssertionError):
            verify()

    def test_standalone_comparison_covers_both_draws_and_the_project_assets(self):
        bundle, captures = self.work / "image", self.work / "captures"
        bundle.mkdir()
        captures.mkdir()
        asset = "0x1234567890abcdef"
        app = "ns_nova_image_showcase"
        files = [bundle / name for name in (
            app, app + ".yir", app + ".ll", "nuis.compiler-stage-handoff.toml",
            "nuis.domain.shader.render-codegen-table.toml", "nuis.domain.code-asset-contributions.toml",
            "nuis.shader.project.1234567890abcdef.metal", "nuis.clock-protocol.toml",
            "nuis.hetero-calculate.plan.toml")]
        files += [captures / name for name in (
            "slot7-0.rgba", "slot7-1.rgba", "dispatch-0.txt", "dispatch-1.txt",
            "installed-0.rgba", "installed-1.rgba", "saved.ppm")]
        for file in files:
            file.write_bytes(b"new")
        digest = gate["delivery_digest"]
        expected = digest(bundle, captures, asset)
        (captures / "timing.log").write_text("other session")
        self.assertEqual(digest(bundle, captures, asset), expected)
        for file in files:
            with self.subTest(file=file):
                file.write_bytes(b"old")
                self.assertNotEqual(digest(bundle, captures, asset), expected)
                file.write_bytes(b"new")

    def test_equal_length_comparison_requires_distinct_pixels_and_matching_bindings(self):
        compare = gate["compare_axes"]
        prefix = self.uniform + "|fragment.storage.7:immutable-upload-le:u32:800:3200:"
        wide = (["wide"], "a", [prefix + "1"] * 2, ["color1", "gray1"])
        tall = (["tall"], "b", [prefix + "2"] * 2, ["color2", "gray2"])
        compare(wide, tall)
        for i in range(4):
            bad = list(tall)
            bad[i] = wide[i]
            with self.subTest(index=i), self.assertRaises(AssertionError):
                compare(wide, bad)
        for old, new in (("uniform.11:", "uniform.2:"), ("3200:", "3072:")):
            with self.assertRaises(AssertionError):
                compare(wide, (tall[0], tall[1], [tall[2][0].replace(old, new), tall[2][1]], tall[3]))

    def test_retry_requires_slot_three_capture_and_slot_two_uniform(self):
        upload = bytes(3072)
        target = ["hash", "shader", "draw_instanced", "node", "packet"]
        dispatch = self.work / "dispatch-0.txt"
        prefix = ("nuis-shader-fragment-uniform-storage-v1|height:u64:120|instance_count:u64:1|"
                  "vertex_count:u64:3|width:u64:160|")
        expected = prefix + self.wire.replace("uniform.11:", "uniform.2:").replace("storage.7:", "storage.3:")
        dispatch.write_text("\n".join([*target, expected]))

        def check():
            return gate["check_request"](self.work, target, upload, 0, gate["DEFAULT_GRID"], gate["DEFAULT_SLOTS"])

        (self.work / "slot7-0.rgba").write_bytes(upload)
        with self.assertRaises(FileNotFoundError):
            check()
        (self.work / "slot3-0.rgba").write_bytes(upload)
        self.assertEqual(check(), expected)
        for stale in (expected.replace("uniform.2:", "uniform.11:"), expected.replace("storage.3:", "storage.7:")):
            dispatch.write_text("\n".join([*target, stale]))
            with self.assertRaises(AssertionError):
                check()

    def test_retry_stale_probes_reverse_one_binding_at_a_time(self):
        current, prior = gate["DEFAULT_SLOTS"], gate["SLOTS"]
        normal = self.wire.replace("uniform.11:", "uniform.2:").replace("storage.7:", "storage.3:")
        (self.work / "worker-sends").write_text("0\n")
        for case, (old, new, reason) in gate["STALE"].items():
            run = SimpleNamespace(stderr=reason, stdout="ack=0 no-frame assignments=0\n"
                                  "native-window-failed missing-ack child-status=83 assignments=0\n")
            replies = [["unprepared", "0"], ["rejected", "0", "Dispatch", "Execution"]]
            check = gate["check_rejection"]
            preflight = self.work / "preflight.txt"
            preflight.write_text(normal.replace(new, old) + "\n")
            check(self.work, self.work, case, normal, replies, run, slots=current, previous=prior)
            for bad in (normal, self.wire):
                preflight.write_text(bad + "\n")
                with self.assertRaises(AssertionError):
                    check(self.work, self.work, case, normal, replies, run, slots=current, previous=prior)

    def test_resized_grid_samples_and_displays_each_axis_independently(self):
        for name in ("ALT_GRID", "TRANSPOSED_GRID"):
            with self.subTest(grid=gate[name]):
                self.check_axes(gate[name])

    def check_axes(self, grid):
        width, height = grid
        dx, dy = 160 // width, 120 // height
        source = pixels(197, 93)
        upload = source_upload(source, 197, 0, 0, 197, 93, grid=grid)
        self.assertEqual(len(upload), 3200)
        rgba, saved, digest = preview_result(upload, threshold=False, grid=grid)
        self.assertEqual(digest, fnv1a64(upload))
        expected = bytearray()
        rgb = bytearray()
        for y in range(120):
            for x in range(160):
                sx, sy = (x // dx) * 197 // width, (y // dy) * 93 // height
                pos = (sy * 197 + sx) * 3
                pixel = bytes(255 - c for c in source[pos:pos + 3])
                rgb.extend(pixel)
                expected.extend(pixel)
                expected.append(213 if x < dx and y < dy else 255)
        self.assertEqual(rgba, expected)
        self.assertEqual(saved, b"P6\n160 120\n255\n" + rgb)
        with self.assertRaises(AssertionError):
            preview_result(upload, threshold=False)
        with self.assertRaises(AssertionError):
            preview_result(upload[:-4], threshold=False, grid=grid)

    def test_old_length_requires_a_valid_old_upload_not_a_stale_slot_or_hash(self):
        grid = gate["ALT_GRID"]
        digest = fnv1a64(bytes(3200))
        wire = self.uniform + f"|fragment.storage.7:immutable-upload-le:u32:800:3200:{digest}"
        check_preview_bindings(wire, digest, slots=gate["SLOTS"], grid=grid)
        with self.assertRaises(AssertionError):
            check_preview_bindings(self.wire, self.digest, slots=gate["SLOTS"], grid=grid)
        run = SimpleNamespace(stderr=gate["STALE"]["stale-storage"][2],
                              stdout="ack=0 no-frame assignments=0\n"
                                     "native-window-failed missing-ack child-status=83 assignments=0\n")
        (self.work / "worker-sends").write_text("0\n")

        def verify(preflight):
            (self.work / "preflight.txt").write_text(preflight + "\n")
            gate["check_rejection"](self.work, self.work, "stale-length", wire,
                                    [["unprepared", "0"], ["rejected", "0", "Dispatch", "Execution"]],
                                    run, old_upload=bytes(3072))

        verify(self.wire)
        for bad in (wire, self.wire.replace("storage.7", "storage.3"), self.wire.replace(self.digest, digest),
                    self.wire.replace("uniform.11", "uniform.2"), self.wire.replace("3072", "3200")):
            with self.subTest(wire=bad), self.assertRaises(AssertionError):
                verify(bad)

    def test_relocated_pair_does_not_weaken_defaults_or_allow_extra_bindings(self):
        check = lambda wire, slots: check_preview_bindings(wire, self.digest, slots=slots)
        slots = gate["SLOTS"]
        self.assertEqual(check(self.wire, slots), (self.storage, self.uniform))
        with self.assertRaises(AssertionError):
            check_preview_bindings(self.wire, self.digest)
        for old, new, _ in gate["STALE"].values():
            stale = self.wire.replace(old, new)
            extra = next(field for field in stale.split("|") if field.startswith(new))
            for bad in (stale, self.wire + "|" + extra, self.wire + "|" + self.storage):
                with self.subTest(bad=bad), self.assertRaises(AssertionError):
                    check(bad, slots)
        for pair in ((7, 7), (31, 7), (11, -1)):
            wire = self.wire.replace("uniform.11:", f"uniform.{pair[0]}:").replace(
                "storage.7:", f"storage.{pair[1]}:")
            with self.subTest(pair=pair), self.assertRaises(AssertionError):
                check(wire, pair)

    def test_preflight_rejection_is_not_a_failed_worker_or_a_published_frame(self):
        replies = [["unprepared", "0"], ["rejected", "0", "Dispatch", "Execution"]]
        for case, (old, new, reason) in gate["STALE"].items():
            run = SimpleNamespace(stderr=reason, stdout="ack=0 no-frame assignments=0\n"
                                  "native-window-failed missing-ack child-status=83 assignments=0\n")
            work = self.work / case
            work.mkdir()
            sent = work / "worker-sends"
            sent.write_text("0\n")
            preflight = work / "preflight.txt"
            preflight.write_text(self.wire.replace(old, new) + "\n")

            def verify(rows):
                gate["check_rejection"](work, work, case, self.wire, rows, run)

            verify(replies)
            with self.assertRaises(AssertionError):
                verify([replies[0], ["rejected", "0", "Dispatch", "Exchange"]])
            for name in ("installed-0.rgba", "saved.ppm", "nuis.runtime.provider-result-stream.toml"):
                path = work / name
                path.touch()
                with self.subTest(name=name), self.assertRaises(AssertionError):
                    verify(replies)
                path.unlink()
            sent.write_text("1\n")
            with self.assertRaises(AssertionError):
                verify(replies)
            sent.write_text("0\n")
            preflight.write_text(self.wire.replace(old, new).replace("768:", "767:") + "\n")
            with self.assertRaises(AssertionError):
                verify(replies)
