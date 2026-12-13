"""Relocate strict reload bindings and exercise the restored bundle in a private Galaxy tree."""
from filecmp import cmp
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

from native_preview_pixels import (DEFAULT_GRID, check_provider_frames, fnv1a64,
                                   pixels, ppm, source_upload, storage_field)
from native_slot_records import (PROTOCOLS, check_records, check_replacement, check_session, file_identity,
                                 installation_snapshot)
from native_slot_window import (RESULTS, check_request, check_window_success, collect_results, open_window,
                                recover_window, window_input)

ROOT = Path(__file__).resolve().parents[1]
SURFACE = Path("stdlib/pixelmagic/lib/image_surface.ns")
DEFAULT_SLOTS = (2, 3)
SLOTS = (11, 7)  # Sparse and in reverse numerical order; not a production layout.
ALT_GRID = (40, 20)  # 4x horizontally, 6x vertically within the strict 1024-word limit.
TRANSPOSED_GRID = (20, 40)  # Same 3200 bytes, different stride and sampling positions.


def stale_bindings(slots, previous):
    return {
        "stale-uniform": (f"fragment.uniform.{slots[0]}:", f"fragment.uniform.{previous[0]}:",
                          "fragment uniform is missing or differs from admitted code capability"),
        "stale-storage": (f"fragment.storage.{slots[1]}:", f"fragment.storage.{previous[1]}:",
                          "fragment storage slot or length differs from admitted code capability"),
    }


STALE = stale_bindings(SLOTS, DEFAULT_SLOTS)


def replace_once(path, pairs):
    source = path.read_text()
    for original, replacement in pairs:
        if source.count(original) != 1:
            raise ValueError(f"expected one {original!r} in {path.name}")
        source = source.replace(original, replacement)
    path.write_text(source)


def copy_project(directory):
    # nuisc resolves the workspace Galaxy tree from its working directory.
    # Build both controls from Nuis source. Only the negative cache test alters a cached copy.
    directory.mkdir()
    project = directory / "project"
    project.mkdir()
    for source in (ROOT / "examples/projects/domains/ns_nova_image_showcase").iterdir():
        if source.suffix in (".ns", ".toml"):
            shutil.copyfile(source, project / source.name)
    shutil.copytree(ROOT / "stdlib", directory / "stdlib", ignore=shutil.ignore_patterns(".nuis"))


def relocate(directory):
    uniform, storage = SLOTS
    shader = directory / SURFACE
    replace_once(shader, [
        ("pub const UNIFORM_SLOT: i64 = 2;", f"pub const UNIFORM_SLOT: i64 = {uniform};"),
        ("pub const STORAGE_SLOT: i64 = 3;", f"pub const STORAGE_SLOT: i64 = {storage};"),
    ])


def prepare(directory, grid=DEFAULT_GRID):
    copy_project(directory)
    relocate(directory)
    if grid != DEFAULT_GRID:
        w, h = grid
        replace_once(directory / SURFACE, [
            ("pub const GRID_WIDTH: i64 = 32;", f"pub const GRID_WIDTH: i64 = {w};"),
            ("pub const GRID_HEIGHT: i64 = 24;", f"pub const GRID_HEIGHT: i64 = {h};"),
        ])


def projection(bundle, grid, slots=SLOTS):
    """Join the bindings used by the draw to its actual projected Metal asset."""
    yir = (bundle / "ns_nova_image_showcase.yir").read_bytes()
    source = fnv1a64(yir)
    table = (bundle / "nuis.domain.shader.render-codegen-table.toml").read_text()
    header, asset_pass = table.split("[[asset]]")
    asset, render = asset_pass.split("[[pass]]")

    def field(block, key):
        value, = re.findall(rf'^{key} = "([^"]+)"$', block, re.M)
        return value

    assert field(header, "source_fnv1a64") == source
    assert field(header, "lowering_target") == "metal.apple-silicon-gpu"
    node = field(render, "result_node")
    resource = field(render, "result_resource")
    scope = resource + "@fn:render_showcase_frame"
    operations = [line.split() for line in yir.decode().splitlines() if line.startswith("shader.")]

    def operation(kind, name):
        args, = [row[3:] for row in operations if row[:3] == ["shader." + kind, name, scope]]
        return args

    begin, packet, _, _, bind_set = operation("draw_instanced", node)
    assert begin == field(render, "pass_node")
    _, uniform, storage = operation("bind_set", bind_set)
    assert operation("uniform_binding", uniform) == [str(slots[0]), packet]
    assert operation("storage_binding", storage)[0] == str(slots[1])
    wgsl, = [line for line in yir.decode().splitlines()
             if line.startswith("shader.inline_wgsl ") and " pixelmagic_image_invert " in line]
    assert rf"@binding({slots[0]})\nvar<uniform> packet:" in wgsl
    assert rf"@binding({slots[1]})\nvar<storage, read> pixels:" in wgsl
    digest = field(asset, "content_hash")
    assert re.fullmatch(r"0x[0-9a-f]{16}", digest)
    assert field(asset, "asset_id") == field(render, "asset_id") == "shader.metal.project." + digest[2:]
    name = field(asset, "file_name")
    assert name == f"nuis.shader.project.{digest[2:]}.metal"
    code = (bundle / name).read_bytes()
    assert fnv1a64(code) == digest
    msl = code.decode()
    w, h = grid
    count = w * h
    assert b"nuis_const(" not in yir and "nuis_const(" not in msl
    assert f"uint index = uint(uv.y * {h}.0) * {w}u + uint(uv.x * {w}.0);" in msl
    assert sorted(re.findall(r"^// nuis-fragment-(.*)$", msl, re.M)) == [
        f"storage-u32 {slots[1]}:{count}", f"uniform-f32x4 {slots[0]}"]
    assert f"uint values[{count}]" in msl
    assert f"index < {count}u ? buffer.values[index] : 0u" in msl
    assert f"constant float4& packet [[buffer({slots[0]})]]" in msl
    assert f"const device NuisFragmentStorage& pixels [[buffer({slots[1]})]]" in msl
    return [source, "shader", "draw_instanced", node, resource], digest


def cache_receipt(log, manifest, workspace, expected):
    """Require the CLI and verified manifest to identify the same project-local entry."""
    receipt, = re.findall(r"^compile_cache: (hit|miss) \(([0-9a-f]{16})\)$", log, re.M)
    status, key = receipt
    assert status == expected, f"expected {expected}, got {status} ({key})"
    inputs = re.findall(r"^  compile_cache_input: project\.module:(.+)$", log, re.M)
    assert any(Path(path).name == SURFACE.name for path in inputs), inputs
    for field, value in (("status", status), ("key", key)):
        assert f'compile_cache_{field} = "{value}"' in manifest.splitlines(), field
    root, = re.findall(r'^compile_cache_root = "([^"]+)"$', manifest, re.M)
    cache = workspace / "project/.nuis/cache/compile"
    assert (workspace / root).samefile(cache), root
    assert (cache / key).is_dir(), key
    return key


def compare_artifacts(left, right, asset, *, restored=False):
    # The manifest records the cache state and paths, so verify it separately.
    app = "ns_nova_image_showcase"
    names = [f"{app}.{suffix}" for suffix in ("source.ns", "tokens.txt", "ast.txt", "nir.txt", "yir", "ll")]
    names += ["nuis.compiler-stage-handoff.toml", "nuis.domain.shader.render-codegen-table.toml",
              f"nuis.shader.project.{asset[2:]}.metal"]
    if restored:
        names.append(app)
    for name in names:
        assert cmp(left / name, right / name, shallow=False), f"{name} differs: {left} vs {right}"


def check_output_files(directory, asset, user_files):
    """A lookalike filename is not evidence of compiler ownership."""
    selected = f"nuis.shader.project.{asset[2:]}.metal"
    projects = {path.name for path in directory.glob("nuis.shader.project.*.metal")}
    expected = {selected} | {name for name in user_files if name.endswith(".metal")}
    assert projects == expected, (directory, projects, expected)
    for name, contents in user_files.items():
        assert (directory / name).read_bytes() == contents, name
    manifest = (directory / "nuis.build.manifest.toml").read_text()
    assert set(re.findall(r"nuis\.shader\.project\.[0-9a-f]{16}\.metal", manifest)) == {selected}


def check_detached_cache(build, cache, restored, control, identity, tmp):
    key, _, asset = identity
    original = restored.rename(tmp / "original")
    detached = tmp / "detached"
    assert build(detached, "hit", SLOTS) == identity
    assert not restored.exists(), "a cache hit recreated the original output directory"
    compare_artifacts(control, detached, asset, restored=True)

    # A valid copy elsewhere cannot make up for damaged bytes inside the entry.
    name = f"nuis.shader.project.{asset[2:]}.metal"
    cached = cache / key / name
    good = (control / name).read_bytes()
    assert cached.read_bytes() == good
    cached.write_bytes(bytes([good[0] ^ 1]) + good[1:])
    repaired = tmp / "repaired"
    assert build(repaired, "miss", SLOTS) == identity
    assert not restored.exists()
    assert cached.read_bytes() == good, "rebuild did not repair the cache"
    compare_artifacts(control, repaired, asset)

    # The final window uses an actual hit on the repaired entry, not the rebuild.
    moved = repaired.rename(tmp / "rebuilt")
    original.rename(restored)
    assert build(restored, "hit", SLOTS) == identity
    assert not repaired.exists(), "cache repair left a dependency on the rebuild directory"
    compare_artifacts(moved, restored, asset, restored=True)


def warm_bundle(stage0, compiler, lane):
    """Switch and roll back in place; the last restored layout goes to the window."""
    clean = lane / "out"
    restored = lane / "restored"
    manifest = "nuis.build.manifest.toml"
    with TemporaryDirectory(prefix="slot-cache-", dir=lane) as tmp:
        workspace = Path(tmp) / "tree"
        copy_project(workspace)
        host = workspace / "project/main.ns"
        cache = workspace / "project/.nuis/cache/compile"
        assert not cache.exists()
        original = (workspace / SURFACE).read_bytes()
        user_files = {"nuis.shader.project.0123456789abcdef.metal": b"handwritten",
                      "notes/local.txt": b"before"}
        (restored / "notes").mkdir(parents=True)
        for name, contents in user_files.items():
            (restored / name).write_bytes(contents)

        def build(out, expected, slots):
            assert out == restored or not out.exists(), out
            assert cmp(host, lane / "project/main.ns", shallow=False)
            run = subprocess.run([
                compiler, "compile", "--verbose-cache", workspace / "project", out,
                "--packaging-mode", "native-session-aot-bundle:reload",
            ], cwd=workspace, text=True, capture_output=True, timeout=360)
            assert run.returncode == 0, (run.stdout[-2000:], run.stderr[-2000:])
            subprocess.run([stage0, "verify-build-manifest", out / manifest],
                           check=True, stdout=subprocess.DEVNULL, timeout=90)
            record = (out / manifest).read_text()
            assert f'output_dir = "{out}"' in record.splitlines(), out
            assert not (out / "nuis.compile-cache.v1.fnv1a64").exists()
            key = cache_receipt(run.stdout, record, workspace, expected)
            target, asset = projection(out, DEFAULT_GRID, slots)
            check_output_files(out, asset, user_files if out == restored else {})
            check_output_files(cache / key, asset, {})
            for directory in (cache / key, out):
                if directory != restored:
                    assert not (directory / "notes").exists(), directory
            print(f"{lane.name}/{out.name} slots {slots}: {expected} {key}, Metal {asset}", flush=True)
            return key, target[0], asset

        def build_twice(slots, hit):
            identity = build(restored, "miss", slots)
            fresh = build(hit, "hit", slots)
            assert fresh == identity, "cache hit changed key, YIR or Metal asset"
            compare_artifacts(restored, hit, identity[2], restored=True)
            return identity

        default_hit = Path(tmp) / "default-hit"
        moved_hit = Path(tmp) / "moved-hit"
        old = build_twice(DEFAULT_SLOTS, default_hit)
        relocate(workspace)
        assert cmp(workspace / SURFACE, lane / SURFACE, shallow=False)
        new = build_twice(SLOTS, moved_hit)
        assert old[0] != new[0] and old[1] != new[1] and old[2] != new[2], (old, new)
        assert (cache / old[0]).is_dir(), "relocation discarded the old cache entry"
        assert projection(clean, DEFAULT_GRID)[1] == new[2]
        user_files["notes/local.txt"] = b"edited after both cache entries were written"
        (restored / "notes/local.txt").write_bytes(user_files["notes/local.txt"])
        (workspace / SURFACE).write_bytes(original)
        rollback = build(restored, "hit", DEFAULT_SLOTS)
        assert rollback == old, "rollback did not recover the original key, YIR and Metal"
        compare_artifacts(default_hit, restored, old[2], restored=True)
        relocate(workspace)
        reapplied = build(restored, "hit", SLOTS)
        assert reapplied == new, "relocation did not recover its previous cache entry"
        compare_artifacts(moved_hit, restored, new[2], restored=True)
        compare_artifacts(clean, restored, new[2])
        check_detached_cache(build, cache, restored, moved_hit, new, Path(tmp))
        compare_artifacts(clean, restored, new[2])
        # Save the other revision before the private cache and build controls disappear.
        (lane / "previous").mkdir()
        shutil.copyfile(default_hit / "nuis.compiled.artifact", lane / "previous/nuis.compiled.artifact")
    print(f"{lane.name}: cache hit matches independent clean build; private cache removed", flush=True)


def check_publication(out, report, user_files, *, launched=False):
    files = {Path(name) for name in report["written_files"]}
    assert len(files) == report["written_files_count"] == len(report["written_files"])
    actual = {p for p in out.rglob("*") if not p.is_dir()}
    expected = actual - {out / name for name in user_files}
    if launched:
        runtime = {out / name for name in PROTOCOLS}
        assert runtime <= expected, runtime - expected
        expected -= runtime
    assert files == expected, files.symmetric_difference(expected)
    return len(files)


def restore_image(nuis, compiler, artifact, *, out=None, slots=SLOTS, users=None, launched=False):
    delivery = artifact.parent
    if out is None:
        out = delivery / "image"
    if users is None:
        users = {}
    isolated = dict(os.environ, PATH="")
    for key in ("NUISC_TOKEN_HEX_STAGE0", "NUIS_YIR_PROVIDER_DISPATCH_SOCKET", "NUIS_YIR_PROVIDER_RESULT_STREAM",
                "NUIS_TEST_FAIL_AFTER_RETIRE", "NUIS_TEST_PARTIAL_UPGRADE_MANIFEST"):
        isolated.pop(key, None)
    run = subprocess.run([nuis, "materialize-artifact", artifact, out, "--json"],
                         cwd=delivery, env=isolated, text=True, stdout=subprocess.PIPE,
                         check=True, timeout=180)
    report = json.loads(run.stdout)
    assert report["kind"] == "materialize_artifact"
    manifest = out / "nuis.build.manifest.toml"
    subprocess.run([compiler, "verify-build-manifest", manifest], cwd=delivery, env=isolated,
                   stdout=subprocess.DEVNULL, check=True, timeout=120)
    _, asset = projection(out, DEFAULT_GRID, slots)
    check_output_files(out, asset, users)
    assert not (out / "nuis.compile-cache.v1.fnv1a64").exists()
    assert not list(out.glob("nuis.runtime.provider-result*"))
    count = check_publication(out, report, users, launched=launched)
    fields = manifest.read_text().splitlines()
    for key, path in (("output_dir", out),
                      ("clock_protocol_path", out / "nuis.clock-protocol.toml"),
                      ("hetero_calculate_plan_path", out / "nuis.hetero-calculate.plan.toml")):
        assert f'{key} = "{path}"' in fields, key
    return asset, count


def drift_bytes(contents, asset, kind):
    """Keep the length and syntax valid so only checking the contents catches the edit."""
    if kind == "domain_code_asset_shader_render_0":
        old, new = b"[[buffer(11)]]", b"[[buffer(10)]]"
    else:
        assert kind == "domain_codegen_table_shader_render"
        old = f'content_hash = "{asset}"'.encode()
        new = old[:-2] + (b'0"' if old[-2:] != b'0"' else b'1"')
    assert contents.count(old) == 1
    return contents.replace(old, new)


def check_drift_rejection(run, path, kind, good, damaged):
    assert run.returncode == 1 and not run.stdout, (run.returncode, run.stdout, run.stderr)
    assert "nuis: provider_request=" not in run.stderr, run.stderr
    reason = (f"artifact `{path}` hash mismatch for kind `{kind}`: "
              f"manifest={fnv1a64(good)}, actual={fnv1a64(damaged)}")
    assert run.stderr.splitlines() == [reason], run.stderr
    assert path.read_bytes() == damaged, "launch repaired a changed input instead of rejecting it"
    assert not list(path.parent.glob("nuis.runtime.provider-result*"))


def inconsistent_render_inventory(image):
    """Alter only the embedded render-table receipt, not its YIR or the container lengths."""
    row = re.compile(rb'\[\[artifact_hash\]\]\nkind = "domain_codegen_table_shader_render"\n'
                     rb'path = "[^"\n]+"\nbytes = [0-9]+\nfnv1a64 = "0x[0-9a-f]{15}([0-9a-f])"')
    matches = list(row.finditer(image))
    assert len(matches) == 1, "expected one render table in the application manifest"
    index = matches[0].start(1)
    digit = b"1" if image[index:index + 1] == b"0" else b"0"
    return image[:index] + digit + image[index + 1:]


def check_refused_install(nuis, compiler, incoming, out, reason, *, partial_manifest=False, retire=None):
    assert os.access(out / "ns_nova_image_showcase", os.X_OK)
    before = installation_snapshot(out)
    env = dict(os.environ, PATH="")
    env.pop("NUISC_TOKEN_HEX_STAGE0", None)
    env.pop("NUIS_TEST_PARTIAL_UPGRADE_MANIFEST", None)
    env.pop("NUIS_TEST_FAIL_AFTER_RETIRE", None)
    install_env = env.copy()
    commands = [[nuis, "materialize-artifact", incoming, out, "--json"]]
    if retire is None:
        commands.append([compiler, "unpack-artifact", incoming, out])
    else:
        # Only the materializer retires superseded project assets.
        assert not partial_manifest and retire.is_file()
        install_env["NUIS_TEST_FAIL_AFTER_RETIRE"] = str(retire)
    if partial_manifest:
        install_env["NUIS_TEST_PARTIAL_UPGRADE_MANIFEST"] = str(out / "nuis.build.manifest.toml")
    for command in commands:
        run = subprocess.run(command, cwd=incoming.parent, env=install_env, capture_output=True, text=True, timeout=180)
        assert run.returncode == 1 and not run.stdout, (run.returncode, run.stdout, run.stderr)
        assert run.stderr.splitlines() == [reason], run.stderr
        after = installation_snapshot(out)
        changed = [str(name) for name in before.keys() | after.keys() if before.get(name) != after.get(name)]
        assert not changed, f"{command[1]} changed installed files on rejection: {sorted(changed)}"
        assert not (out / ".nuis-rollback").exists()
        result = "rolled back partial manifest" if partial_manifest else "rejected 2/3"
        if retire is not None:
            result = f"rolled back retirement of {retire.name}"
        print(f"{out.parent.name}: {command[1]} {result}; {len(before)} files unchanged", flush=True)
    subprocess.run([compiler, "verify-build-manifest", out / "nuis.build.manifest.toml"],
                   cwd=out, env=env, stdout=subprocess.DEVNULL, check=True, timeout=120)


def reject_upgrade(nuis, compiler, older, out):
    with TemporaryDirectory(prefix="slot-upgrade-", dir=older.parent) as tmp:
        bad = Path(tmp) / "nuis.compiled.artifact"
        bad.write_bytes(inconsistent_render_inventory(older.read_bytes()))
        check_refused_install(nuis, compiler, bad, out,
                              "restored Shader render assets do not match the embedded application manifest")


def rollback_upgrade(nuis, compiler, older, out, old):
    incoming = out / f"nuis.shader.project.{old[2:]}.metal"
    assert not incoming.exists() and not incoming.is_symlink()
    digest = sha256(older.read_bytes()).digest()
    check_refused_install(nuis, compiler, older, out,
                          "injected upgrade failure after partial manifest write", partial_manifest=True)
    assert not incoming.exists() and not incoming.is_symlink()
    assert sha256(older.read_bytes()).digest() == digest
    projection(out, DEFAULT_GRID, SLOTS)


def rollback_retirement(nuis, compiler, older, out, old, users):
    target, current = projection(out, DEFAULT_GRID, SLOTS)
    assert old != current
    check_output_files(out, current, users)
    retired = (out / f"nuis.shader.project.{current[2:]}.metal").resolve(strict=True)
    incoming = out / f"nuis.shader.project.{old[2:]}.metal"
    assert not incoming.exists() and not incoming.is_symlink()
    digest = sha256(older.read_bytes()).digest()
    check_refused_install(nuis, compiler, older, out,
                          f"injected upgrade failure after retiring `{retired}`", retire=retired)
    assert not incoming.exists() and not incoming.is_symlink()
    assert sha256(older.read_bytes()).digest() == digest
    assert projection(out, DEFAULT_GRID, SLOTS) == (target, current)
    check_output_files(out, current, users)


def reject_occupied_upgrade(nuis, compiler, older, out, old):
    # Use the verified 2/3 projection, not a guessed filename or a modified artifact.
    blocked = out / f"nuis.shader.project.{old[2:]}.metal"
    blocked.mkdir()
    (blocked / "marker").write_bytes(b"keep")
    original = blocked.stat()
    check_refused_install(nuis, compiler, older, out,
                          f"artifact publication refuses a non-regular destination: `{blocked}`")
    assert blocked.is_dir() and original.st_ino == blocked.stat().st_ino
    print(f"{out.parent.name}: valid upgrade blocked at {blocked.name}; marker retained", flush=True)


def user_files():
    # Even a correctly content-addressed lookalike is not owned by the application.
    handwritten = b"// handwritten Metal\n"
    return {f"nuis.shader.project.{fnv1a64(handwritten)[2:]}.metal": handwritten,
            "notes/local.txt": b"edited after rollback"}


def seed_user_files(out):
    users = user_files()
    users["notes/local.txt"] = b"before rollback"
    (out / "notes").mkdir()
    for name, contents in users.items():
        with (out / name).open("xb") as file:
            file.write(contents)
    return users


def retry_upgrade(nuis, compiler, delivery, previous):
    incoming = previous / "nuis.compiled.artifact"
    original = file_identity(incoming)
    control, out = delivery / "control", delivery / "retry"
    assert not control.exists() and not out.exists()
    expected = restore_image(nuis, compiler, incoming, out=control, slots=DEFAULT_SLOTS)
    current, _ = restore_image(nuis, compiler, delivery / "nuis.compiled.artifact", out=out)
    seed_user_files(out)
    users = user_files()
    (out / "notes/local.txt").write_bytes(users["notes/local.txt"])
    retained = {name: file_identity(out / name) for name in users}
    directory = out.stat()
    rollback_retirement(nuis, compiler, incoming, out, expected[0], users)
    assert file_identity(incoming) == original and os.path.samestat(directory, out.stat())
    # Retry the very same image and directory, without repairing or clearing either.
    result = restore_image(nuis, compiler, incoming, out=out, slots=DEFAULT_SLOTS, users=users)
    assert result == expected and file_identity(incoming) == original
    assert os.path.samestat(directory, out.stat()) and not out.is_symlink()
    assert retained == {name: file_identity(out / name) for name in users}
    retired = out / f"nuis.shader.project.{current[2:]}.metal"
    assert not retired.exists() and not retired.is_symlink()
    assert not (out / ".nuis-rollback").exists()
    compare_artifacts(control, out, expected[0], restored=True)
    print(f"{delivery.name}: same-directory retry {current} -> {expected[0]}, "
          f"{result[1]} files, user identities retained", flush=True)


def upgrade_launched(nuis, compiler, delivery):
    out, artifact = delivery / "retry", delivery / "nuis.compiled.artifact"
    directory, original = out.stat(), file_identity(artifact)
    users = user_files()
    target, old = projection(out, DEFAULT_GRID, DEFAULT_SLOTS)
    check_output_files(out, old, users)
    check_records(out, old, target[0])
    before = installation_snapshot(out)
    new, count = restore_image(nuis, compiler, artifact, out=out, users=users, launched=True)
    assert os.path.samestat(directory, out.stat()) and not out.is_symlink()
    assert file_identity(artifact) == original and not (out / ".nuis-rollback").exists()
    check_replacement(before, installation_snapshot(out), users, old, new)
    compare_artifacts(delivery / "image", out, new, restored=True)
    print(f"{delivery.name}: launched {old} -> {new}, {count} installed files; "
          f"{len(PROTOCOLS)} nsdb and {len(users)} user files untouched", flush=True)


def switch_images(nuis, compiler, artifact, previous, expected):
    out = artifact.parent / "image"
    older = previous / "nuis.compiled.artifact"
    assert list(previous.iterdir()) == [older] and older.is_file() and not older.is_symlink()
    old_digest = sha256(older.read_bytes()).digest()
    users = seed_user_files(out)
    old, _ = restore_image(nuis, compiler, older, out=out, slots=DEFAULT_SLOTS, users=users)
    assert old != expected[0]
    users = user_files()
    (out / "notes/local.txt").write_bytes(users["notes/local.txt"])
    upgraded = restore_image(nuis, compiler, artifact, out=out, users=users)
    assert upgraded == expected
    reject_upgrade(nuis, compiler, older, out)
    # Release compilers have no fault injector. Opt in with two debug compilers.
    if os.environ.get("NUIS_TEST_UPGRADE_ROLLBACK") == "1":
        rollback_upgrade(nuis, compiler, older, out, old)
        rollback_retirement(nuis, compiler, older, out, old, users)
    # Leave the occupied path in place through the window launch. No repair.
    reject_occupied_upgrade(nuis, compiler, older, out, old)
    assert sha256(older.read_bytes()).digest() == old_digest
    print(f"{artifact.parent.name}: 11/7 -> 2/3 -> 11/7 in place; old shaders retired, user files intact",
          flush=True)


def materialize(nuis, compiler, delivery, previous=None):
    artifact = delivery / "nuis.compiled.artifact"
    assert list(delivery.iterdir()) == [artifact] and not artifact.is_symlink()
    assert artifact.is_file()
    original = sha256(artifact.read_bytes()).digest()
    asset, count = restore_image(nuis, compiler, artifact)
    print(f"{delivery.name}: standalone artifact verified, Metal {asset}, {count} files", flush=True)
    out = delivery / "image"
    targets = [
        ("domain_code_asset_shader_render_0", f"nuis.shader.project.{asset[2:]}.metal"),
        ("domain_codegen_table_shader_render", "nuis.domain.shader.render-codegen-table.toml"),
    ]
    env = dict(os.environ, NUIS_TRACE_PROVIDER_REQUESTS="1")
    for key in ("NUISC_TOKEN_HEX_STAGE0", "NUIS_YIR_PROVIDER_DISPATCH_SOCKET", "NUIS_YIR_PROVIDER_RESULT_STREAM"):
        env.pop(key, None)
    with TemporaryDirectory(prefix="slot-launch-", dir=delivery) as tmp:
        source = Path(tmp) / "input.ppm"
        source.write_bytes(ppm(197, 93, pixels(197, 93)))
        for kind, name in targets:
            path = out / name
            assert not path.is_symlink()
            good = path.read_bytes()
            damaged = drift_bytes(good, asset, kind)
            path.write_bytes(damaged)
            run = subprocess.run([
                nuis, "run-artifact", out, "--native-session", "reload", "--open-args", "160,120",
                "--event-input", "stdin", "--input-file", source,
            ], cwd=tmp, env=env, input="close 0,0\n", capture_output=True, text=True, timeout=120)
            check_drift_rejection(run, path, kind, good, damaged)
            # Repair in place using only the original file, never the saved comparison bytes.
            assert restore_image(nuis, compiler, artifact) == (asset, count)
            assert path.read_bytes() == good
            assert sha256(artifact.read_bytes()).digest() == original
            print(f"{delivery.name}: {kind} drift rejected before connect; restored in place", flush=True)
    if previous is not None:
        switch_images(nuis, compiler, artifact, previous, (asset, count))
        assert sha256(artifact.read_bytes()).digest() == original


def delivery_digest(bundle, work, asset, slots=SLOTS):
    """Compare stable output bytes and real captures, not timestamps or request IDs."""
    app = "ns_nova_image_showcase"
    outputs = [app, app + ".yir", app + ".ll", "nuis.compiler-stage-handoff.toml",
               "nuis.domain.shader.render-codegen-table.toml", "nuis.domain.code-asset-contributions.toml",
               f"nuis.shader.project.{asset[2:]}.metal", "nuis.clock-protocol.toml",
               "nuis.hetero-calculate.plan.toml"]
    captures = [f"slot{slots[1]}-{i}.rgba" for i in range(2)]
    captures += ["dispatch-0.txt", "dispatch-1.txt", "installed-0.rgba", "installed-1.rgba", "saved.ppm"]
    digest = sha256()
    for root, names in ((bundle, outputs), (work, captures)):
        for name in names:
            digest.update(sha256((root / name).read_bytes()).digest())
    return digest.hexdigest()


def check_rejection(work, bundle, case, wire, replies, run, *, old_upload=None, slots=SLOTS, previous=DEFAULT_SLOTS):
    if case == "stale-length":
        assert len(old_upload) == 4 * DEFAULT_GRID[0] * DEFAULT_GRID[1]
        old = wire.split("|")[-1]
        new = storage_field(slots[1], fnv1a64(old_upload), DEFAULT_GRID)
        assert old != new and old.startswith(f"fragment.storage.{slots[1]}:")
        reason = STALE["stale-storage"][2]
    else:
        old, new, reason = stale_bindings(slots, previous)[case]
        assert old != new
    assert wire.count(old) == 1
    assert (work / "preflight.txt").read_text() == wire.replace(old, new) + "\n"
    assert reason in run.stderr and "provider cleanup failed" not in run.stderr, run.stderr
    assert "nuis: native_session_completed=" not in run.stderr
    assert (work / "worker-sends").read_text() == "0\n"
    assert replies == [["unprepared", "0"], ["rejected", "0", "Dispatch", "Execution"]], replies
    assert run.stdout.splitlines() == [
        "ack=0 no-frame assignments=0", "native-window-failed missing-ack child-status=83 assignments=0"
    ], run.stdout
    assert not list(bundle.glob("nuis.runtime.provider-result*"))
    assert not list(work.glob("installed-*")) and not (work / "saved.ppm").exists()


def check_success(work, bundle, wires, replies, run, views, grid, slots):
    assert (work / "worker-sends").read_text() == "2\n"
    check_window_success(run, work, views)
    tick = check_provider_frames(bundle, views, capture_dir=work, slots=slots, grid=grid)
    stream = (bundle / "nuis.runtime.provider-result-stream.toml").read_text().split("[[frame]]\n")[1:]
    for i, (rgba, _, digest) in enumerate(views):
        assert replies.pop(0) == ["released", str(i), str(grid[0] * grid[1] * 4), digest]
        kind, seq, request, provider, echo, payload, fence = replies.pop(0)
        assert [kind, seq, provider] == ["frame", str(i), "metal:apple-silicon-gpu"]
        assert request and echo == wires[i] and payload == fnv1a64(rgba)
        assert f'request_id = "{request}"' in stream[i].splitlines()
        assert f'completion_wire = "{fence}"' in stream[i].splitlines()
    assert replies == [["closed", "2"]], replies
    collect_results(bundle, work)
    return tick


def exercise(scratch, probe, lane, bundle, grid, *, slots=SLOTS, previous=DEFAULT_SLOTS, recovery=None,
             interrupt_probe=None):
    target, asset = projection(bundle, grid, slots)
    if recovery or interrupt_probe:
        assert bundle.name == "retry" and previous is None
        check_output_files(bundle, asset, user_files())
        prior, old = projection(bundle.parent / "control", grid, DEFAULT_SLOTS)
        assert prior[0] != target[0] and old != asset
        check_records(bundle, old, prior[0])
        donor = None
        if recovery == "mismatch":
            # The control rendered this exact new shader, not the prior registration.
            donor = bundle.parent / "image"
            assert not donor.samefile(bundle)
            assert projection(donor, grid, slots) == (target, asset)
            check_records(donor, asset, target[0])
        wires, frames = recover_window(scratch, probe, lane, bundle, grid, slots, target, asset,
                                       donor=donor, interrupt_probe=interrupt_probe, recovery=recovery)
        return target, asset, wires, frames
    original, upload, views = window_input(scratch, lane, grid)
    first = None
    refusals = tuple(STALE) if grid == DEFAULT_GRID else ("stale-length",)
    if previous is None:
        refusals = ()
    for case in (*refusals, "slots"):
        assert not list(bundle.glob("nuis.runtime.provider-result*")), "expected a fresh output directory"
        work = scratch / f"{lane}-{case}"
        work.mkdir()
        old_upload = None
        if case == "stale-length":
            old_upload = source_upload(pixels(197, 93), 197, 0, 0, 197, 93)
            (work / "old-grid.rgba").write_bytes(old_upload)
        env = dict(os.environ, NUIS_TEST_WINDOW_WIRE=f"capture-{case}", NUIS_TEST_BATCH_UPLOAD_DIR=str(work),
                   NUIS_TEST_WINDOW_CONTROLS=str(work), NUIS_TRACE_PROVIDER_REQUESTS="1")
        if case in STALE:
            env["NUIS_TEST_STALE_SLOT"] = str(previous[0 if case == "stale-uniform" else 1])
        run = open_window(scratch, probe, bundle, original, work, env)
        rejected = case in refusals
        assert run.returncode == (83 if rejected else 0), (case, run.returncode, run.stdout, run.stderr)
        requests = ["connect", "dispatch:0"] + ([] if rejected else ["dispatch:1", "finish:2"])
        assert re.findall(r"^nuis: provider_request=(.*)$", run.stderr, re.M) == requests, run.stderr
        hello, *replies = [row.split("\t") for row in (work / "provider-replies.tsv").read_text().splitlines()]
        assert hello == ["hello", *target], hello
        count = 1 if rejected else 2
        assert len(list(work.glob("dispatch-*.txt"))) == len(list(work.glob("slot*.rgba"))) == count
        wires = [check_request(work, target, upload, i, grid, slots) for i in range(count)]
        if first is None:
            first = wires[0]
        assert first == wires[0]
        if rejected:
            check_rejection(work, bundle, case, first, replies, run, old_upload=old_upload,
                            slots=slots, previous=previous)
            print(f"{lane} {case}: 0 worker sends, exit 83, no frame", flush=True)
        else:
            tick = check_success(work, bundle, wires, replies, run, views, grid, slots)
            if grid == DEFAULT_GRID:
                print(f"slot-delivery {lane} {delivery_digest(bundle, work, asset, slots)}", flush=True)
            print(f"{lane} slots {slots}, grid {grid}: {asset}, {len(upload)} bytes {fnv1a64(upload)}, color + gray, "
                  f"2 Metal draws, Finish(2), last tick {tick}", flush=True)
    return target, asset, wires, [fnv1a64(rgba) for rgba, _, _ in views]


def run_pair(scratch, probe, stage0, candidate, grid, *, relaunched=False, recovery=None, interrupt_probe=None):
    assert not stage0.samefile(candidate)
    if relaunched:
        snapshots = {out: installation_snapshot(out) for out in (stage0, candidate)}
    tag = f"{grid[0]}x{grid[1]}"
    # No negative probe may prime the registration before the first upgraded launch.
    previous = None if relaunched else DEFAULT_SLOTS
    options = dict(previous=previous, recovery=recovery, interrupt_probe=interrupt_probe)
    baseline = exercise(scratch, probe, f"stage0-{tag}", stage0, grid, **options)
    result = exercise(scratch, probe, f"candidate-{tag}", candidate, grid, **options)
    assert result == baseline, "different projection or dispatch across compiler lanes"
    if relaunched:
        for out, before in snapshots.items():
            after = installation_snapshot(out)
            if recovery in ("short-stream-install", "grow-stream-install"):
                # Keep the committed results in the application for independent readback.
                retained = set(RESULTS) if recovery == "grow-stream-install" else {RESULTS[0], RESULTS[-1]}
                assert after.keys() - before.keys() == retained
                for name in retained:
                    del after[name]
            check_session(before, after, first=False)
            check_output_files(out, result[1], user_files())
            check_records(out, result[1], result[0][0], result[3][0])
        print("both relaunches: new nsdb Metal asset and first frame, installation and users unchanged")
    return result


def run_retry_pair(scratch, probe, stage0, candidate):
    assert not stage0.samefile(candidate)
    users = user_files()
    results = []
    for lane, delivery in (("stage0", stage0), ("candidate", candidate)):
        control, retry = delivery / "control", delivery / "retry"
        assert not control.samefile(retry)
        before = installation_snapshot(retry)
        clean = exercise(scratch, probe, lane + "-clean", control, DEFAULT_GRID,
                         slots=DEFAULT_SLOTS, previous=None)
        actual = exercise(scratch, probe, lane + "-retry", retry, DEFAULT_GRID,
                          slots=DEFAULT_SLOTS, previous=SLOTS)
        assert actual == clean, f"{lane}: retry changed the projection, dispatch or pixels"
        clean_receipt = delivery_digest(control, scratch / (lane + "-clean-slots"), clean[1], DEFAULT_SLOTS)
        retry_receipt = delivery_digest(retry, scratch / (lane + "-retry-slots"), actual[1], DEFAULT_SLOTS)
        assert clean_receipt == retry_receipt, f"{lane}: retry differs from the clean 2/3 delivery"
        check_output_files(retry, actual[1], users)
        check_session(before, installation_snapshot(retry), first=True)
        check_records(retry, actual[1], actual[0][0], actual[3][0])
        results.append(actual)
    assert results[0] == results[1], "different retry projections or dispatches across compilers"


def compare_axes(wide, tall):
    left, left_asset, left_wires, left_frames = wide
    right, right_asset, right_wires, right_frames = tall
    assert left[0] != right[0] and left_asset != right_asset
    assert len(left_wires) == len(right_wires) == len(left_frames) == len(right_frames) == 2
    for a, b, frame_a, frame_b in zip(left_wires, right_wires, left_frames, right_frames):
        desc_a, upload_a = a.rsplit(":", 1)
        desc_b, upload_b = b.rsplit(":", 1)
        assert desc_a == desc_b and desc_a.endswith(":u32:800:3200")
        assert upload_a != upload_b and frame_a != frame_b, "equal-length grids reused pixels"


if __name__ == "__main__":
    if not __debug__:
        sys.exit("the live evidence check requires Python assertions")
    grids = {"--prepare": DEFAULT_GRID, "--prepare-grid": ALT_GRID, "--prepare-transposed": TRANSPOSED_GRID}
    if len(sys.argv) == 3 and sys.argv[1] in grids:
        prepare(Path(sys.argv[2]), grids[sys.argv[1]])
    elif len(sys.argv) in (5, 6) and sys.argv[1] == "--materialize":
        materialize(*(Path(arg).resolve(strict=True) for arg in sys.argv[2:]))
    elif len(sys.argv) == 6 and sys.argv[1] == "--retry":
        retry_upgrade(*(Path(arg).resolve(strict=True) for arg in sys.argv[2:]))
    elif len(sys.argv) == 5 and sys.argv[1] == "--upgrade-launched":
        upgrade_launched(*(Path(arg).resolve(strict=True) for arg in sys.argv[2:]))
    elif len(sys.argv) == 6 and sys.argv[1] in ("--return-pair", "--recovery-pair", "--mismatch-pair"):
        paths = (Path(arg).resolve(strict=True) for arg in sys.argv[2:])
        fault = {"--recovery-pair": "missing", "--mismatch-pair": "mismatch"}.get(sys.argv[1])
        run_pair(*paths, DEFAULT_GRID, relaunched=True, recovery=fault)
    elif len(sys.argv) == 7 and sys.argv[1] in ("--interrupt-pair", "--lost-frame-pair", "--lost-gray-pair",
                                               "--lost-finish-pair", "--lost-finish-restart-pair",
                                               "--lost-finish-restart-gray-pair", "--partial-receipt-pair",
                                               "--stream-install-pair", "--short-stream-install-pair",
                                               "--grow-stream-install-pair"):
        nuis, scratch, probe, stage0, candidate = (Path(arg).resolve(strict=True) for arg in sys.argv[2:])
        fault = sys.argv[1].removeprefix("--").removesuffix("-pair")
        run_pair(scratch, nuis, stage0, candidate, DEFAULT_GRID, relaunched=True, recovery=fault, interrupt_probe=probe)
    elif len(sys.argv) == 6 and sys.argv[1] == "--retry-pair":
        run_retry_pair(*(Path(arg).resolve(strict=True) for arg in sys.argv[2:]))
    elif len(sys.argv) == 6 and sys.argv[1] == "--warm-pair":
        stage0, candidate = (Path(shutil.which(arg)).resolve() for arg in sys.argv[2:4])
        for compiler, lane in zip((stage0, candidate), sys.argv[4:]):
            warm_bundle(stage0, compiler, Path(lane).resolve())
    elif len(sys.argv) == 8 and sys.argv[1] == "--grids":
        scratch, probe, wide0, wide1, tall0, tall1 = (Path(arg).resolve() for arg in sys.argv[2:])
        compare_axes(run_pair(scratch, probe, wide0, wide1, ALT_GRID),
                     run_pair(scratch, probe, tall0, tall1, TRANSPOSED_GRID))
        print("40x20 vs 20x40: identical bindings and length; distinct assets, uploads and frames")
    elif len(sys.argv) == 5 or (len(sys.argv) == 6 and sys.argv[1] == "--grid"):
        grid = ALT_GRID if len(sys.argv) == 6 else DEFAULT_GRID
        scratch, probe, stage0, candidate = (Path(arg).resolve() for arg in sys.argv[-4:])
        run_pair(scratch, probe, stage0, candidate, grid)
    else:
        sys.exit("expected --prepare[-grid|-transposed] NEW_WORKSPACE, --warm-pair STAGE0 CANDIDATE DIR0 DIR1 "
                 "--materialize NUIS COMPILER DELIVERY [PREVIOUS_DELIVERY], --retry NUIS COMPILER DELIVERY "
                 "PREVIOUS_DELIVERY, --upgrade-launched NUIS COMPILER DELIVERY, "
                 "{--interrupt-pair|--lost-frame-pair|--lost-gray-pair|--lost-finish-pair|"
                 "--lost-finish-restart-pair|--lost-finish-restart-gray-pair|--partial-receipt-pair|"
                 "--stream-install-pair|--short-stream-install-pair|--grow-stream-install-pair} "
                 "NUIS SCRATCH PROBE STAGE0_OUT CANDIDATE_OUT or "
                 "[--grid|--grids|--retry-pair|--return-pair|--recovery-pair|--mismatch-pair] SCRATCH PROBE_OR_NUIS "
                 "STAGE0_OUT CANDIDATE_OUT [TRANSPOSED_STAGE0 TRANSPOSED_CANDIDATE]")
