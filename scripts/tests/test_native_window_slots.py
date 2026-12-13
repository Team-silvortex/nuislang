"""Check the paired slot gate without requiring a window or a Metal device."""
from pathlib import Path
import runpy
import struct
import sys
import tempfile
from types import SimpleNamespace
import unittest

SCRIPTS = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(SCRIPTS))
try:
    from native_preview_pixels import (check_preview_bindings, fnv1a64, pixels, preview_result,
                                       source_upload)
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
