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

from native_preview_pixels import (DEFAULT_GRID, check_preview_bindings, check_provider_frames, fnv1a64,
                                   pixels, ppm, preview_result, source_upload, storage_field)

ROOT = Path(__file__).resolve().parents[1]
SURFACE = Path("stdlib/pixelmagic/lib/image_surface.ns")
DEFAULT_SLOTS = (2, 3)
SLOTS = (11, 7)  # Sparse and in reverse numerical order; not a production layout.
ALT_GRID = (40, 20)  # 4x horizontally, 6x vertically within the strict 1024-word limit.
TRANSPOSED_GRID = (20, 40)  # Same 3200 bytes, different stride and sampling positions.
STALE = {
    "stale-uniform": (f"fragment.uniform.{SLOTS[0]}:", "fragment.uniform.2:",
                      "fragment uniform is missing or differs from admitted code capability"),
    "stale-storage": (f"fragment.storage.{SLOTS[1]}:", "fragment.storage.3:",
                      "fragment storage slot or length differs from admitted code capability"),
}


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


def check_request(work, target, upload, index, grid):
    *actual, wire = (work / f"dispatch-{index}.txt").read_text().splitlines()
    assert actual == target, actual
    assert (work / f"slot{SLOTS[1]}-{index}.rgba").read_bytes() == upload
    storage, uniform = check_preview_bindings(wire, fnv1a64(upload), grayscale=index == 1, slots=SLOTS, grid=grid)
    assert wire.split("|") == [
        "nuis-shader-fragment-uniform-storage-v1", "height:u64:120", "instance_count:u64:1",
        "vertex_count:u64:3", "width:u64:160", uniform, storage], wire
    return wire


def check_publication(out, report, user_files):
    files = {Path(name) for name in report["written_files"]}
    assert len(files) == report["written_files_count"] == len(report["written_files"])
    actual = {p for p in out.rglob("*") if not p.is_dir()}
    expected = actual - {out / name for name in user_files}
    assert files == expected, files.symmetric_difference(expected)
    return len(files)


def restore_image(nuis, compiler, artifact, *, out=None, slots=SLOTS, users=None):
    delivery = artifact.parent
    if out is None:
        out = delivery / "image"
    if users is None:
        users = {}
    isolated = dict(os.environ, PATH="")
    for key in ("NUISC_TOKEN_HEX_STAGE0", "NUIS_YIR_PROVIDER_DISPATCH_SOCKET", "NUIS_YIR_PROVIDER_RESULT_STREAM"):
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
    count = check_publication(out, report, users)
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


def switch_images(nuis, compiler, artifact, previous, expected):
    out = artifact.parent / "image"
    older = previous / "nuis.compiled.artifact"
    assert list(previous.iterdir()) == [older] and older.is_file() and not older.is_symlink()
    old_digest = sha256(older.read_bytes()).digest()
    # Even a correctly content-addressed lookalike is not owned by the application.
    handwritten = b"// handwritten Metal\n"
    users = {f"nuis.shader.project.{fnv1a64(handwritten)[2:]}.metal": handwritten,
             "notes/local.txt": b"before rollback"}
    (out / "notes").mkdir()
    for name, contents in users.items():
        with (out / name).open("xb") as file:
            file.write(contents)
    old, _ = restore_image(nuis, compiler, older, out=out, slots=DEFAULT_SLOTS, users=users)
    assert old != expected[0]
    users["notes/local.txt"] = b"edited after rollback"
    (out / "notes/local.txt").write_bytes(users["notes/local.txt"])
    upgraded = restore_image(nuis, compiler, artifact, out=out, users=users)
    assert upgraded == expected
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


def delivery_digest(bundle, work, asset):
    """Compare stable output bytes and real captures, not timestamps or request IDs."""
    app = "ns_nova_image_showcase"
    outputs = [app, app + ".yir", app + ".ll", "nuis.compiler-stage-handoff.toml",
               "nuis.domain.shader.render-codegen-table.toml", "nuis.domain.code-asset-contributions.toml",
               f"nuis.shader.project.{asset[2:]}.metal", "nuis.clock-protocol.toml",
               "nuis.hetero-calculate.plan.toml"]
    captures = [f"slot{SLOTS[1]}-{i}.rgba" for i in range(2)]
    captures += ["dispatch-0.txt", "dispatch-1.txt", "installed-0.rgba", "installed-1.rgba", "saved.ppm"]
    digest = sha256()
    for root, names in ((bundle, outputs), (work, captures)):
        for name in names:
            digest.update(sha256((root / name).read_bytes()).digest())
    return digest.hexdigest()


def check_rejection(work, bundle, case, wire, replies, run, *, old_upload=None):
    if case == "stale-length":
        assert len(old_upload) == 4 * DEFAULT_GRID[0] * DEFAULT_GRID[1]
        old = wire.split("|")[-1]
        new = storage_field(SLOTS[1], fnv1a64(old_upload), DEFAULT_GRID)
        assert old != new and old.startswith(f"fragment.storage.{SLOTS[1]}:")
        reason = STALE["stale-storage"][2]
    else:
        old, new, reason = STALE[case]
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


def check_success(work, bundle, wires, replies, run, views, grid):
    assert (work / "worker-sends").read_text() == "2\n"
    assert run.stderr.splitlines().count("nuis: native_session_completed=1") == 1, run.stderr
    assert run.stdout.splitlines() == [
        "ack=0 no-frame assignments=0",
        f"ack=1 frame=160x120 rgba8={int(fnv1a64(views[0][0]), 16):x} assignments=1",
        "responder-key=71", "ack=2 no-frame assignments=1", "responder-key=32",
        f"ack=3 frame=160x120 rgba8={int(fnv1a64(views[1][0]), 16):x} assignments=2",
        "saved-presented assignment=2", "ack=4 no-frame assignments=2",
        "native-window-finished assignments=2",
    ], run.stdout
    assert (work / "saved.ppm").read_bytes() == views[1][1]
    tick = check_provider_frames(bundle, views, capture_dir=work, slots=SLOTS, grid=grid)
    stream = (bundle / "nuis.runtime.provider-result-stream.toml").read_text().split("[[frame]]\n")[1:]
    for i, (rgba, _, digest) in enumerate(views):
        assert (work / f"installed-{i}.rgba").read_bytes() == rgba
        assert replies.pop(0) == ["released", str(i), str(grid[0] * grid[1] * 4), digest]
        kind, seq, request, provider, echo, payload, fence = replies.pop(0)
        assert [kind, seq, provider] == ["frame", str(i), "metal:apple-silicon-gpu"]
        assert request and echo == wires[i] and payload == fnv1a64(rgba)
        assert f'request_id = "{request}"' in stream[i].splitlines()
        assert f'completion_wire = "{fence}"' in stream[i].splitlines()
    assert replies == [["closed", "2"]], replies
    for name in ("nuis.runtime.provider-result.0000.bin", "nuis.runtime.provider-result.0001.bin",
                 "nuis.runtime.provider-result-stream.toml"):
        shutil.move(bundle / name, work / name)
    return tick


def exercise(scratch, probe, lane, bundle, grid):
    target, asset = projection(bundle, grid)
    width, height = 197, 93
    source = pixels(width, height)
    upload = source_upload(source, width, 0, 0, width, height, grid=grid)
    views = [preview_result(upload, threshold=False, grayscale=g, grid=grid) for g in (False, True)]
    original = scratch / f"{lane}.ppm"
    original.write_bytes(ppm(width, height, source))
    first = None
    refusals = tuple(STALE) if grid == DEFAULT_GRID else ("stale-length",)
    for case in (*refusals, "slots"):
        assert not list(bundle.glob("nuis.runtime.provider-result*")), "expected a fresh output directory"
        work = scratch / f"{lane}-{case}"
        work.mkdir()
        old_upload = None
        if case == "stale-length":
            old_upload = source_upload(source, width, 0, 0, width, height)
            (work / "old-grid.rgba").write_bytes(old_upload)
        run = subprocess.run([
            scratch / "NativeWindow", probe, bundle, "160,120", "--registration", "reload",
            "--input-file", original, "--require-initial-frame", "--capture-installed", work / "installed-0.rgba",
            "--capture-installed", work / "installed-1.rgba", "--save-to", work / "saved.ppm",
            "--check-keys", "G:5", " :49", "save",
        ], cwd=work, capture_output=True, text=True, timeout=240,
            env=dict(os.environ, NUIS_TEST_WINDOW_WIRE=f"capture-{case}", NUIS_TEST_BATCH_UPLOAD_DIR=str(work),
                     NUIS_TEST_WINDOW_CONTROLS=str(work), NUIS_TRACE_PROVIDER_REQUESTS="1"))
        rejected = case in refusals
        assert run.returncode == (83 if rejected else 0), (case, run.returncode, run.stdout, run.stderr)
        requests = ["connect", "dispatch:0"] + ([] if rejected else ["dispatch:1", "finish:2"])
        assert re.findall(r"^nuis: provider_request=(.*)$", run.stderr, re.M) == requests, run.stderr
        hello, *replies = [row.split("\t") for row in (work / "provider-replies.tsv").read_text().splitlines()]
        assert hello == ["hello", *target], hello
        count = 1 if rejected else 2
        assert len(list(work.glob("dispatch-*.txt"))) == len(list(work.glob("slot*.rgba"))) == count
        wires = [check_request(work, target, upload, i, grid) for i in range(count)]
        if first is None:
            first = wires[0]
        assert first == wires[0]
        if rejected:
            check_rejection(work, bundle, case, first, replies, run, old_upload=old_upload)
            print(f"{lane} {case}: 0 worker sends, exit 83, no frame", flush=True)
        else:
            tick = check_success(work, bundle, wires, replies, run, views, grid)
            if grid == DEFAULT_GRID:
                print(f"slot-delivery {lane} {delivery_digest(bundle, work, asset)}", flush=True)
            print(f"{lane} slots {SLOTS}, grid {grid}: {asset}, {len(upload)} bytes {fnv1a64(upload)}, color + gray, "
                  f"2 Metal draws, Finish(2), last tick {tick}", flush=True)
    return target, asset, wires, [fnv1a64(rgba) for rgba, _, _ in views]


def run_pair(scratch, probe, stage0, candidate, grid):
    assert not stage0.samefile(candidate)
    tag = f"{grid[0]}x{grid[1]}"
    baseline = exercise(scratch, probe, f"stage0-{tag}", stage0, grid)
    result = exercise(scratch, probe, f"candidate-{tag}", candidate, grid)
    assert result == baseline, "different projection or dispatch across compiler lanes"
    return result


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
                 "--materialize NUIS COMPILER DELIVERY [PREVIOUS_DELIVERY] or [--grid|--grids] SCRATCH PROBE "
                 "STAGE0_OUT CANDIDATE_OUT [TRANSPOSED_STAGE0 TRANSPOSED_CANDIDATE]")
