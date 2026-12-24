"""Keep installation, user and live nsdb evidence separate in the Metal slot gate."""
from contextlib import contextmanager
from hashlib import sha256
import json
import os
from pathlib import Path
import re
from tempfile import TemporaryDirectory

from native_preview_pixels import fnv1a64


OUTPUT = Path("nuis.nsdb.provider-output.metal-apple-silicon-gpu.toml")
RESULTS = (Path("nuis.runtime.provider-result.0000.bin"), Path("nuis.runtime.provider-result.0001.bin"),
           Path("nuis.runtime.provider-result-stream.toml"))
SAMPLES = Path("nuis.nsdb.device-provider-samples.toml")
PROTOCOLS = {
    Path("nuis.nsdb.hetero-runtime-trace.toml"): "nuis-nsdb-hetero-runtime-trace-v1",
    Path("nuis.nsdb.payload-decoders.toml"): "nuis-nsdb-payload-decoders-v1",
    SAMPLES: "nuis-device-provider-samples-v1",
    OUTPUT: "nuis-provider-output-payload-v1",
}


def file_identity(path):
    assert path.is_file() and not path.is_symlink()
    stat = path.stat()
    return stat.st_dev, stat.st_ino, stat.st_mode, stat.st_mtime_ns, sha256(path.read_bytes()).digest()


def installation_snapshot(out):
    snapshot = {}
    for path in out.rglob("*"):
        assert not path.is_symlink()
        if path.is_file():
            snapshot[path.relative_to(out)] = file_identity(path)
    return snapshot


@contextmanager
def withheld_output(out, substitute=None):
    """Hold the original inode outside the fixture until the rejected launch is checked."""
    assert not out.is_symlink()
    directory = out.stat()
    original = installation_snapshot(out)
    expected = original.copy()
    previous = expected.pop(OUTPUT)
    if substitute is not None:
        donor = file_identity(substitute)
        assert donor[-1] != previous[-1], "substitute is the original receipt"
    path = out / OUTPUT
    with TemporaryDirectory(dir=out.parent, prefix="held-receipt-") as tmp:
        held = Path(tmp) / OUTPUT
        path.rename(held)
        try:
            if substitute is not None:
                with path.open("xb") as file:
                    file.write(substitute.read_bytes())
                expected[OUTPUT] = file_identity(path)
                assert expected[OUTPUT][-1] == donor[-1]
            yield
            if substitute is None:
                assert not path.exists() and not path.is_symlink(), "missing provider output was recreated"
            else:
                assert file_identity(substitute) == donor, "donor receipt changed"
            assert installation_snapshot(out) == expected, "rejected launch changed the installation"
        finally:
            held.replace(path)
    assert os.path.samestat(directory, out.stat()) and not out.is_symlink()
    assert installation_snapshot(out) == original, "restoring the receipt did not restore file identities"


def registration_hash(directory):
    """Require a complete output from this sample, not a patched digest or an unrelated file."""
    def field(path, key):
        prefix = key + " = "
        row, = [line for line in path.read_text().splitlines() if line.startswith(prefix)]
        return json.loads(row[len(prefix):])

    evidence = field(directory / SAMPLES, "input_evidence")
    assert field(directory / OUTPUT, "input_evidence") == evidence
    digest = fnv1a64(evidence.encode())
    assert field(directory / OUTPUT, "input_evidence_hash") == digest
    return digest


def receipt_completion(directory):
    """Read the first physical Metal completion, not the session's logical clock."""
    row, = [line for line in (directory / OUTPUT).read_text().splitlines()
            if line.startswith("native_output_completion_clock_evidence = ")]
    clock = json.loads(row.split(" = ", 1)[1])
    _, wire = clock.split(":physical=")
    return wire, metal_tick(wire)


def metal_tick(wire):
    domain, tick = wire.rsplit("|", 1)
    assert domain == ("nuis-yir-provider-physical-completion-v1|shader.clock.frame.v1|"
                      "apple.mach-continuous.v1|metal.command-buffer.completed")
    assert re.fullmatch("[1-9][0-9]*", tick)
    return int(tick)


def check_sample(contents, asset, source):
    evidence, = [row for row in contents.splitlines() if row.startswith("input_evidence = ")]
    for key, value in (("runtime_result_source_yir_fnv1a64", source),
                       ("code_asset_content_hash", asset)):
        prefix = f";provider_request_0_{key}="
        assert evidence.count(prefix) == 1 and f"{prefix}{value};" in evidence, key


def check_interrupted_refresh(directory, before, asset, source):
    """The new sample is durable, but the last completed output is still the old one."""
    after = installation_snapshot(directory)
    assert after.keys() == before.keys(), after.keys() ^ before.keys()
    assert after[SAMPLES][-1] != before[SAMPLES][-1], "registration did not refresh"
    for name in before.keys() - {SAMPLES}:
        assert after[name] == before[name], f"interrupted dispatch touched {name}"
    check_sample((directory / SAMPLES).read_text(), asset, source)
    return after[SAMPLES]


def check_records(directory, asset, source, frame_hash=None):
    """The trace can still say pending. Identify the actual provider output instead."""
    shader = f"nuis.shader.project.{asset[2:]}.metal"
    fields = {
        "provider_input_binding_0_content_hash": asset,
        "provider_input_binding_0_payload_path": shader,
        "provider_code_asset_content_hash": asset,
        "provider_code_asset_path": shader,
        "native_output_execution_status": "metal-command-buffer-completed",
    }
    if frame_hash is not None:
        fields["native_output_hash"] = frame_hash
    for name, protocol in PROTOCOLS.items():
        path = directory / name
        assert path.is_file() and not path.is_symlink(), path
        # The trace also has a separate protocol under [[device_sample_handoffs]].
        contents = path.read_text()
        if name == SAMPLES:
            check_sample(contents, asset, source)
        rows = contents.partition("\n[")[0].splitlines()
        expected = {"protocol": protocol}
        if name == OUTPUT:
            expected.update(fields)
        for key, value in expected.items():
            matches = [row for row in rows if row.startswith(key + " = ")]
            assert matches == [f'{key} = "{value}"'], (name, key, value, matches)


def check_replacement(before, after, users, old, new):
    old_shader = Path(f"nuis.shader.project.{old[2:]}.metal")
    new_shader = Path(f"nuis.shader.project.{new[2:]}.metal")
    assert before.keys() - after.keys() == {old_shader}
    assert after.keys() - before.keys() == {new_shader}
    for name in PROTOCOLS.keys() | set(map(Path, users)):
        assert before[name] == after[name], f"installer touched {name}"


def check_session(before, after, *, first):
    if first:
        assert after.keys() - before.keys() == PROTOCOLS.keys()
    else:
        assert before.keys() == after.keys(), before.keys() ^ after.keys()
        for name in (SAMPLES, OUTPUT):
            assert before[name][-1] != after[name][-1], f"stale runtime record: {name}"
    for name in before.keys() - {SAMPLES, OUTPUT}:
        assert before[name] == after[name], f"runtime touched {name}"
