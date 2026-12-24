"""Window input and evidence for identical draws with different edit histories."""
from contextlib import contextmanager
from pathlib import Path
import shutil
from tempfile import TemporaryDirectory
from typing import NamedTuple

from native_preview_pixels import fnv1a64, mirror_rows, storage_field


class Replacement(NamedTuple):
    source: Path
    rejected: bool = False


def redraw_edits(count, edits):
    """Each group ends with Space; a refused attachment consumes no draw."""
    if edits is None:
        assert 1 <= count <= 4, "longer recordings require an explicit key sequence"
        edits = tuple("GFU"[:count - 1])
    expected = sum(not isinstance(group, Replacement) or not group.rejected for group in edits)
    assert expected == count - 1, "expected presentation count does not match the script"
    return edits


def appkit_keys(count, edits):
    positions = {"G": "G:5", "F": "F:3", "U": "U:32"}
    keys = []
    for group in redraw_edits(count, edits):
        if isinstance(group, Replacement):
            keys.append(f"open:{group.source}")
        else:
            keys.extend(positions[key] for key in group)
        keys.append(" :49")
        if isinstance(group, Replacement) and group.rejected:
            keys.append("save")
    return keys


def record_replacements(captures, edits, no_frames=()):
    """Bind actual outbound bytes to the Space that consumed them, not the file name."""
    sequence = 1  # Initial render precedes the first responder key.
    expected = {}
    delivered, refusals = 1, []
    for group in edits:
        if isinstance(group, Replacement):
            expected[sequence + 1] = group
        else:
            sequence += len(group)
        sequence += 1
        if isinstance(group, Replacement) and group.rejected:
            refusals.append((sequence, delivered))
        else:
            delivered += 1
    files = {p.name for p in captures.glob("replacement-*.bin")}
    assert expected and files == {f"replacement-{seq}.bin" for seq in expected}, files
    keys = (captures / "responder-keys.txt").read_bytes().splitlines()
    assert len(keys) == sequence - 1, "unexpected responder event count"
    rows = []
    assert tuple(refusals) == no_frames, "refusal did not retain the preceding assignment"
    for seq, (source, rejected) in expected.items():
        assert keys[seq - 2] == b"32", "replacement without a Space"
        data = (captures / f"replacement-{seq}.bin").read_bytes()
        assert data == source.read_bytes(), f"unexpected attachment on event {seq}"
        outcome = "\tno-frame" if rejected else ""
        rows.append(f"{seq}\t{len(data)}\t{fnv1a64(data)}{outcome}\n")
    (captures / "replacements.tsv").write_text("".join(rows), encoding="ascii")


class History(NamedTuple):
    captures: Path
    wires: list
    ticks: tuple
    digests: tuple
    no_frames: tuple = ()

    def keys(self):
        return (self.captures / "responder-keys.txt").read_bytes()

    def draw(self, index, storage_slot):
        upload = (self.captures / f"slot{storage_slot}-{index}.rgba").read_bytes()
        pixels = (self.captures / f"installed-{index}.rgba").read_bytes()
        return self.wires[index], upload, pixels

    def retain_stream(self, image):
        # The next live session replaces the result stream in the same installation.
        # Keep only the committed stream and payloads, never the application manifest.
        names = [f"nuis.runtime.provider-result.{i:04}.bin" for i in range(len(self.wires))]
        for name in (*names, "nuis.runtime.provider-result-stream.toml"):
            shutil.copyfile(image / name, self.captures / name)


def check_history_prefix(undo, reflip, storage_slot, count):
    """Both edit histories must agree until the final U, even on repeated pixels."""
    for history in (undo, reflip):
        assert len(history.wires) == len(history.ticks) == len(history.digests) == count
        assert all(a < b for a, b in zip((0, *history.ticks), history.ticks)), history.ticks
    for i in range(count - 1):
        assert undo.draw(i, storage_slot) == reflip.draw(i, storage_slot), f"history diverged at draw {i}"
    gray = undo.draw(1, storage_slot)
    mirror = undo.draw(2, storage_slot)
    assert gray[1] != mirror[1], "a symmetric upload cannot distinguish the histories"
    assert undo.draw(3, storage_slot) == gray, "fourth draw did not restore gray"
    return gray, mirror


def check_history_pair(undo, reflip, storage_slot):
    assert undo.keys().splitlines() == b"71 32 70 32 85 32 85 32".split(), "expected G F U U"
    assert reflip.keys().splitlines() == b"71 32 70 32 70 32 85 32".split(), "expected G F F U"
    gray, mirror = check_history_prefix(undo, reflip, storage_slot, 5)
    assert undo.draw(4, storage_slot) == gray, "U recreated an already consumed undo entry"
    assert reflip.draw(4, storage_slot) == mirror, "U did not restore the previous mirror"


def check_document_pair(undo, reflip, storage_slot, grid, *, after_refusal=False):
    assert undo.no_frames == reflip.no_frames
    assert undo.no_frames in ((), ((9, 5),))
    if after_refusal:
        assert undo.no_frames, "third document requires the refused Space"
    count = 7 if after_refusal else 6
    # Each attachment consumes Space, even when no frame is delivered.
    attachments = count - 5 + len(undo.no_frames)
    tail = [b"32"] * attachments + [b"85", b"32"]
    assert undo.keys().splitlines() == b"71 32 70 32 85 32".split() + tail
    assert reflip.keys().splitlines() == b"71 32 70 32 70 32".split() + tail
    old, old_mirror = check_history_prefix(undo, reflip, storage_slot, count)
    fresh = undo.draw(count - 2, storage_slot)
    mirror = reflip.draw(count - 1, storage_slot)
    assert undo.draw(count - 1, storage_slot) == fresh, "empty undo changed the new document"
    assert mirror[1] == mirror_rows(fresh[1], grid=grid)
    # Only the storage identity may change. Equal-luma fixtures need not change the readback.
    before = storage_field(storage_slot, fnv1a64(old[1]), grid)
    assert old[0].split("|").count(before) == 1
    previous = {old[1], old_mirror[1]}
    for i in range(4, count - 1):
        wire, upload, _ = undo.draw(i, storage_slot)
        flipped = mirror_rows(upload, grid=grid)
        assert upload != flipped, "a symmetric replacement cannot distinguish the histories"
        assert previous.isdisjoint((upload, flipped)), "old upload reused"
        previous.update((upload, flipped))
        after = storage_field(storage_slot, fnv1a64(upload), grid)
        assert wire == old[0].replace(before, after), "unexpected binding change"
    mirrored = storage_field(storage_slot, fnv1a64(mirror[1]), grid)
    assert mirror[0] == old[0].replace(before, mirrored), "unexpected mirror binding change"


@contextmanager
def alternate_keys(captures, count, keys):
    """Give a negative replay the same installed frames but a different input log."""
    with TemporaryDirectory(dir=captures.parent) as tmp:
        changed = Path(tmp)
        for index in range(count):
            name = f"installed-{index}.rgba"
            shutil.copyfile(captures / name, changed / name)
        if (captures / "replacements.tsv").is_file():
            for file in (captures / "replacements.tsv", *captures.glob("replacement-*.bin")):
                shutil.copyfile(file, changed / file.name)
        (changed / "responder-keys.txt").write_bytes(keys)
        yield changed
