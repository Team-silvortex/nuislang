"""Run maintenance scripts against disposable, isolated Git workspaces."""

from pathlib import Path
import os
import shutil
import subprocess
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[2]


class DiskCleanup(unittest.TestCase):
    def setUp(self):
        self.scratch = tempfile.TemporaryDirectory(prefix="nuis-cleanup-tests-")
        self.addCleanup(self.scratch.cleanup)
        self.base = Path(self.scratch.name)
        self.root = self.base / "workspace with spaces"
        self.home = self.base / "home"
        self.home.mkdir()
        (self.root / "scripts").mkdir(parents=True)
        for name in ["disk-clean-safe.sh", "disk-audit.sh", "with-test-tmp.sh"]:
            shutil.copyfile(ROOT / "scripts" / name, self.root / "scripts" / name)
        self.write("Cargo.toml", "[workspace]\n")
        self.write(".gitignore", "target/\n**/.nuis/\n__pycache__/\n/examples/bins/*\n!/examples/bins/README.md\n/tools/yir-preview-macos/build/\n")
        self.git("init", "-q")
        self.git("add", "Cargo.toml", ".gitignore", "scripts")

    def git(self, *args):
        return subprocess.run(
            ["git", "-C", str(self.root), *args],
            capture_output=True, text=True, check=True, timeout=30,
        )

    def write(self, relative, text="keep", executable=False):
        path = self.root / relative
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")
        if executable:
            path.chmod(0o700)
        return path

    def run_script(self, *args, name="disk-clean-safe.sh"):
        env = os.environ.copy()
        env.update(HOME=str(self.home), TMPDIR=str(self.base))
        return subprocess.run(
            ["bash", str(self.root / "scripts" / name), *args],
            cwd=self.home, env=env, text=True, capture_output=True,
            check=False, timeout=30,
        )

    def assert_ok(self, result):
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)

    def fixtures(self):
        return [self.write(path) for path in [
            "target/debug/incremental/session/state",
            "target/release/incremental/session/state",
            "tools/nuis/target/nuis-build/old/binary",
            "crates/domain/target/local/cache",
            "examples/projects/nested/demo with spaces/.nuis/cache/object",
            "examples/bins/local-run/binary",
            "tools/yir-preview-macos/build/PreviewFrame",
            "scripts/__pycache__/old.pyc",
            "scripts/tests/__pycache__/old.pyc",
        ]]

    def test_test_tmp_is_private_and_removed_on_success_and_failure(self):
        sibling = self.base / "nuis-test.keep"
        sibling.mkdir()
        for status in (0, 17):
            with self.subTest(status=status):
                result = self.run_script(
                    "bash", "-ec",
                    '[[ "$TMPDIR" == "$TEMP" && "$TEMP" == "$TMP" && "$1" == "two words" ]]; '
                    'touch "$TMPDIR/fixture"; printf "%s" "$TMPDIR"; exit "$2"',
                    "probe", "two words", str(status), name="with-test-tmp.sh",
                )
                self.assertEqual(result.returncode, status, result.stderr)
                run_dir = Path(result.stdout)
                self.assertEqual(run_dir.parent.resolve(), self.base.resolve())
                self.assertFalse(run_dir.exists())
                self.assertTrue(sibling.is_dir())

    def test_default_is_read_only_and_resolves_workspace_from_script(self):
        paths = self.fixtures()
        result = self.run_script("--verbose")
        self.assert_ok(result)
        self.assertIn("Dry-run only", result.stdout)
        self.assertIn("Selected 9 workspace outputs", result.stdout)
        self.assertIn("demo with spaces/.nuis/cache", result.stdout)
        self.assertTrue(all(path.exists() for path in paths))

    def test_apply_preserves_source_project_state_and_external_resources(self):
        paths = self.fixtures()
        keep = [self.write(path) for path in [
            "target/debug/nuis", "target/debug/deps/libnuis.rlib",
            "examples/projects/nested/demo with spaces/main.ns",
            "examples/projects/nested/demo with spaces/.nuis/settings.toml",
            "examples/bins/README.md", "subprojects/future/target/keep",
        ]]
        for path in [
            self.base / "kyuubiki/target/keep", self.base / "sibling/target/keep",
            self.home / ".cargo/registry/cache/keep", self.home / ".npm/_cacache/keep",
            self.base / "nuis_old_shared_temp/keep",
        ]:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text("keep", encoding="utf-8")
            keep.append(path)
        result = self.run_script("--apply")
        self.assert_ok(result)
        self.assertTrue(all(not path.exists() for path in paths))
        self.assertTrue(all(path.exists() for path in keep))
        self.assertTrue((self.root / ".git/index").exists())

    def test_build_binaries_retains_cli_libraries_metadata_and_unknown_files(self):
        remove = [self.write(path, executable=True) for path in [
            "target/debug/deps/check-0123456789abcdef",
            "target/release/deps/check-0123456789abcdef.exe",
            "target/debug/examples/window_wire_probe-0123456789abcdef",
            "target/release/examples/probe-0123456789abcdef.exe",
        ]]
        keep = [self.write(path, executable=True) for path in [
            "target/debug/nuis", "target/debug/deps/libmacro-0123456789abcdef.dylib",
            "target/debug/deps/libnuis-0123456789abcdef.rlib",
            "target/debug/deps/check-0123456789abcdef.d",
            "target/debug/deps/manual-inspection-file",
            "target/debug/examples/window_wire_probe",
            "target/release/examples/probe.exe",
            "target/debug/examples/window_wire_probe-0123456789abcdef.d",
            "target/debug/examples/window_wire_probe-0123456789abcdef.rcgu.o",
        ]]
        keep.append(self.write("target/debug/examples/not_executable-0123456789abcdef"))
        self.assert_ok(self.run_script("--apply"))
        self.assertTrue(all(path.exists() for path in remove))
        self.assert_ok(self.run_script("--build-binaries"))
        self.assertTrue(all(path.exists() for path in remove))
        self.assert_ok(self.run_script("--apply", "--build-binaries"))
        self.assertTrue(all(not path.exists() for path in remove))
        self.assertTrue(all(path.exists() for path in keep))

    def fingerprint(self, suffix, target, profile="debug", package="compiler"):
        base = f"target/{profile}/.fingerprint/{package}-{suffix}/{target}"
        self.write(base, "1234567890abcdef")
        return self.write(base + ".json", "{}")

    def codegen_object(self, suffix, name="nuisc", profile="debug"):
        return self.write(f"target/{profile}/deps/{name}-{suffix}.{name}.f10-cgu.02.rcgu.o")

    def test_codegen_cleanup_is_opt_in_and_requires_a_test_owner(self):
        objects = []
        records = []
        for profile, kind, target in [
            ("debug", "lib", "nuisc"),
            ("debug", "bin", "nuis-host-runner"),
            ("release", "integration-test", "memory_compile"),
        ]:
            suffix = f"{len(objects):016x}"
            records.append(self.fingerprint(suffix, f"test-{kind}-{target}", profile))
            objects.append(self.codegen_object(suffix, target.replace("-", "_"), profile))

        self.assert_ok(self.run_script("--build-binaries", "--apply"))
        options = ["--build-binaries", "--test-objects"]
        dry = self.run_script(*options, "--verbose")
        self.assert_ok(dry)
        for obj in objects:
            self.assertTrue(obj.exists())
            self.assertIn(obj.name, dry.stdout)
        self.assert_ok(self.run_script(*options, "--apply"))
        self.assertTrue(all(not obj.exists() for obj in objects))
        self.assertTrue(all(record.exists() for record in records))
        self.assertIn("Selected 0 workspace outputs", self.run_script(*options).stdout)

    def test_codegen_cleanup_preserves_ambiguous_and_non_test_objects(self):
        suffix = "0123456789abcdef"
        self.fingerprint(suffix, "test-lib-nuisc")
        self.fingerprint(suffix, "lib-nuisc", package="other")
        self.fingerprint("a" * 16, "bin-nuisc")
        self.fingerprint("b" * 16, "test-lib-unrelated")
        self.fingerprint("c" * 16, "test-lib-nuisc", profile="release")
        self.fingerprint("d" * 16, "test-lib-nuisc").with_suffix("").unlink()
        self.fingerprint("e" * 16, "test-lib-nuisc").write_text("", encoding="utf-8")
        self.fingerprint("f" * 16, "test-lib-nuisc")
        keep = [self.codegen_object(value) for value in [suffix] + [c * 16 for c in "abcde0"]]
        keep.extend(self.write("target/debug/" + name) for name in [
            "deps/nuisc-ffffffffffffffff.d",
            "deps/nuisc-ffffffffffffffff.other.123-cgu.1.rcgu.o",
            "deps/nuisc-ffffffffffffffff.nuisc.notes-cgu.1.rcgu.o",
            "deps/nuisc-ffffffffffffffff.nuisc.123-cgu.1.o",
            "examples/nuisc-ffffffffffffffff.nuisc.123-cgu.1.rcgu.o",
        ])
        self.assert_ok(self.run_script("--build-binaries", "--test-objects", "--apply"))
        self.assertTrue(all(path.exists() for path in keep))

    def test_codegen_cleanup_never_trusts_symlinked_fingerprints(self):
        record = self.fingerprint("1" * 16, "test-lib-nuisc")
        external = self.base / "external"
        record.parent.rename(external)
        record.parent.symlink_to(external, target_is_directory=True)
        obj = self.codegen_object("1" * 16)
        self.assert_ok(self.run_script("--build-binaries", "--test-objects", "--apply"))
        self.assertTrue(obj.exists() and record.exists())

    def test_unsafe_object_vetoes_cleanup_before_other_outputs_are_deleted(self):
        binary = self.write("target/debug/deps/nuisc-0123456789abcdef", executable=True)
        self.fingerprint("1" * 16, "test-lib-nuisc")
        obj = self.codegen_object("1" * 16)
        obj.unlink()
        obj.symlink_to(binary)
        options = ["--build-binaries", "--test-objects", "--apply"]
        result = self.run_script(*options)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("refusing symlinked", result.stderr)
        self.assertTrue(binary.exists())
        obj.unlink()
        self.codegen_object("1" * 16)
        self.git("add", "-f", str(obj.relative_to(self.root)))
        result = self.run_script(*options)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("refusing tracked", result.stderr)
        self.assertTrue(binary.exists() and obj.exists())

    def test_test_objects_requires_binary_scope_before_any_removal(self):
        paths = self.fixtures()
        for extra in [[], ["--workspace"]]:
            result = self.run_script("--test-objects", "--apply", *extra)
            self.assertEqual(result.returncode, 2)
            self.assertTrue(all(path.exists() for path in paths))

    def test_workspace_removal_is_explicit(self):
        output = self.write("target/debug/nuis")
        result = self.run_script("--apply", "--build-binaries", "--workspace")
        self.assertEqual(result.returncode, 2)
        self.assertTrue(output.exists())
        self.assert_ok(self.run_script("--workspace"))
        self.assertTrue(output.exists())
        self.assert_ok(self.run_script("--workspace", "--apply"))
        self.assertFalse((self.root / "target").exists())
        self.assertTrue((self.root / "Cargo.toml").exists())

    def test_tracked_candidate_vetoes_every_deletion(self):
        paths = self.fixtures()
        self.git("add", "-f", "tools/nuis/target/nuis-build/old/binary")
        result = self.run_script("--apply")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("refusing tracked cleanup path", result.stderr)
        self.assertTrue(all(path.exists() for path in paths))

    def test_non_ignored_candidate_is_not_assumed_disposable(self):
        paths = self.fixtures()
        self.write(".gitignore", "target/\n")
        result = self.run_script("--apply")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("refusing non-ignored cleanup path", result.stderr)
        self.assertTrue(all(path.exists() for path in paths))

    def test_symlinked_candidate_and_parent_veto_every_deletion(self):
        for parent in [False, True]:
            with self.subTest(parent=parent):
                incremental = self.write("target/debug/incremental/session/state")
                external = self.base / f"external-{parent}"
                (external / "target").mkdir(parents=True)
                sentinel = external / "target/keep"
                sentinel.write_text("keep", encoding="utf-8")
                link = self.root / ("tools/linked" if parent else "tools/linked/target")
                link.parent.mkdir(parents=True, exist_ok=True)
                link.symlink_to(external if parent else external / "target", target_is_directory=True)
                try:
                    result = self.run_script("--apply")
                    self.assertNotEqual(result.returncode, 0)
                    self.assertIn("refusing symlinked cleanup path", result.stderr)
                    self.assertTrue(incremental.exists() and sentinel.exists())
                finally:
                    link.unlink()
                    if not parent:
                        link.parent.rmdir()

    def test_empty_workspace_is_a_successful_noop(self):
        result = self.run_script("--apply", "--build-binaries")
        self.assert_ok(result)
        self.assertIn("Selected 0 workspace outputs", result.stdout)

    def test_maintenance_cache_is_not_exempt_from_safety_checks(self):
        for unsafe in ["tracked", "symlink"]:
            with self.subTest(unsafe=unsafe):
                incremental = self.write("target/debug/incremental/keep")
                cache = self.root / "scripts/__pycache__"
                external = self.base / "external-python-cache"
                external.mkdir(exist_ok=True)
                sentinel = external / "keep.pyc"
                sentinel.write_text("keep", encoding="utf-8")
                if unsafe == "tracked":
                    cached = self.write("scripts/__pycache__/keep.pyc")
                    self.git("add", "-f", str(cached.relative_to(self.root)))
                else:
                    cache.symlink_to(external, target_is_directory=True)
                try:
                    result = self.run_script("--apply")
                    self.assertNotEqual(result.returncode, 0)
                    self.assertIn(f"refusing {unsafe}", result.stderr)
                    self.assertTrue(incremental.exists() and sentinel.exists())
                finally:
                    if unsafe == "tracked":
                        self.git("rm", "--cached", "-f", "scripts/__pycache__/keep.pyc")
                        shutil.rmtree(cache)
                    else:
                        cache.unlink()

    def test_removed_global_options_fail_without_cleanup(self):
        paths = self.fixtures()
        for option in ["--cargo-cache", "--docker", "--unknown"]:
            result = self.run_script("--apply", option)
            self.assertEqual(result.returncode, 2)
            self.assertTrue(all(path.exists() for path in paths))

    def test_audit_is_read_only_and_refuses_apply(self):
        paths = self.fixtures()
        self.assert_ok(self.run_script(name="disk-audit.sh"))
        result = self.run_script("--apply", name="disk-audit.sh")
        self.assertEqual(result.returncode, 2)
        self.assertTrue(all(path.exists() for path in paths))

    def test_audit_accounts_for_retained_dependency_storage_without_selecting_it(self):
        files = [self.write("target/debug/deps/" + name, "data" * 4096) for name in (
            "libexample-1234.rlib", "example-1234.rcgu.o", "libexample-1234.rmeta", "data with spaces",
        )]
        os.link(files[0], files[0].with_suffix(".a"))
        self.write("target/release/deps/metadata.d", "test" * 1024)
        result = self.run_script(name="disk-audit.sh")
        self.assert_ok(result)
        row = next(line for line in result.stdout.splitlines() if line.startswith("target/debug/deps:"))
        sizes = dict(field.split("=") for field in row.split()[1:])
        for key, path in zip(("libraries", "objects", "metadata", "other"), files):
            self.assertEqual(int(sizes[key]), (path.stat().st_blocks + 1) // 2)
        self.assertIn("target/release/deps: libraries=0 objects=0", result.stdout)
        self.assertIn("Selected 0 workspace outputs", result.stdout)

    def test_audit_does_not_descend_into_a_linked_build_profile(self):
        external = self.base / "other"
        (external / "deps").mkdir(parents=True)
        (self.root / "target").mkdir()
        (self.root / "target/debug").symlink_to(external, target_is_directory=True)
        result = self.run_script(name="disk-audit.sh")
        self.assert_ok(result)
        self.assertNotIn("target/debug/deps:", result.stdout)


if __name__ == "__main__":
    unittest.main()
