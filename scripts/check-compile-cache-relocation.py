"""Exercise detached output restoration and repair with two built compilers, no GPU."""
from filecmp import cmp
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[1]
APP = "argv_runtime_demo"
MANIFEST = "nuis.build.manifest.toml"


def check_lane(stage0, compiler, lane):
    project = lane / "project"
    project.mkdir(parents=True)
    for name in ("main.ns", "nuis.toml"):
        shutil.copyfile(ROOT / "examples/projects/tooling" / APP / name, project / name)

    def build(out, expected):
        assert not out.exists(), out
        run = subprocess.run(
            [compiler, "compile", project, out, "--packaging-mode", "native-cpu-llvm"],
            cwd=ROOT, text=True, stdout=subprocess.PIPE, check=True, timeout=180)
        (status, key), = re.findall(r"^compile_cache: (hit|miss) \(([0-9a-f]{16})\)$", run.stdout, re.M)
        assert status == expected, (out, status, expected)
        manifest = out / MANIFEST
        subprocess.run([stage0, "verify-build-manifest", manifest], cwd=ROOT, check=True,
                       stdout=subprocess.DEVNULL, timeout=90)
        fields = manifest.read_text().splitlines()
        assert f'compile_cache_key = "{key}"' in fields
        assert f'compile_cache_status = "{status}"' in fields
        assert f'output_dir = "{out}"' in fields
        assert not (out / "nuis.compile-cache.v1.fnv1a64").exists()
        subprocess.run([out / APP, "cache-smoke"], cwd=out, check=True, timeout=15)
        print(f"{lane.name}/{out.name}: {status} {key}, manifest verified, CLI exited 0", flush=True)
        return key

    def restore(original, target):
        moved = original.rename(lane / f"{original.name}-moved")
        assert build(target, "hit") == key
        assert not original.exists()
        for suffix in ("", ".ll", ".yir", ".host-program.o", ".host-runtime.o"):
            assert cmp(moved / (APP + suffix), target / (APP + suffix), shallow=False), suffix
        return moved

    first = lane / "first"
    key = build(first, "miss")
    saved = restore(first, lane / "detached")
    # Put the valid original back: checking its files would hide this equal-size edit.
    saved.rename(first)
    llvm = APP + ".ll"
    cached = project / ".nuis/cache/compile" / key / llvm
    good = (first / llvm).read_bytes()
    assert cached.read_bytes() == good
    cached.write_bytes(bytes([good[0] ^ 1]) + good[1:])
    repair = lane / "repair"
    assert build(repair, "miss") == key
    assert (first / llvm).read_bytes() == good
    assert cached.read_bytes() == (repair / llvm).read_bytes() == good
    restore(repair, lane / "recovered")


if __name__ == "__main__":
    if not __debug__ or len(sys.argv) != 3:
        sys.exit("usage: python3 -B scripts/check-compile-cache-relocation.py STAGE0 CANDIDATE (assertions required)")
    stage0, candidate = (Path(shutil.which(arg) or arg).resolve(strict=True) for arg in sys.argv[1:])
    assert not stage0.samefile(candidate), "expected separate compiler images"
    if llvm := os.environ.get("NUISC_LLVM_BIN"):
        clang = Path(llvm).resolve() / "clang"
        if not clang.is_file() or not os.access(clang, os.X_OK):
            sys.exit(f"expected executable {clang}")
        os.environ["PATH"] = str(clang.parent) + os.pathsep + os.environ["PATH"]
    with TemporaryDirectory(prefix="nuis cache relocation ") as tmp:
        check_lane(stage0, stage0, Path(tmp) / "stage0")
        check_lane(stage0, candidate, Path(tmp) / "candidate")
