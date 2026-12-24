"""Read-only replay of committed window results, including negative input controls."""
from pathlib import Path
import re
import shutil
import subprocess
from tempfile import TemporaryDirectory

from native_preview_pixels import fnv1a64
from native_slot_history import alternate_keys
from native_slot_records import RESULTS, installation_snapshot


def check_replay_dispatch_rejection(run, *delivered):
    expected = "".join(f"{line}\n" for line in ("opened", *delivered))
    assert run.returncode == 1 and run.stdout == expected, (run.returncode, run.stdout, run.stderr)
    assert "provider runtime result dispatch arguments mismatch" in run.stderr, run.stderr


def replay_stream(program, bundle, document, work, *options, stream_dir=None):
    return subprocess.run([program, bundle / "ns_nova_image_showcase.yir", document,
                           (stream_dir or bundle) / RESULTS[-1], work, *options],
                          capture_output=True, text=True, timeout=180)


def record_responder_keys(run, captures):
    """Keep observed application codes, not platform key positions or the driver script."""
    codes = re.findall(r"^responder-key=([0-9]+)$", run.stdout, re.M)
    assert codes, "no responder keys to replay"
    (captures / "responder-keys.txt").write_text("".join(f"{code}\n" for code in codes), encoding="ascii")


def replay_deliveries(target, ticks, no_frames=()):
    assert ticks and all(a < b for a, b in zip((0, *ticks), ticks)), ticks
    lines = [f"frame {i} {target[3]} {target[4]} {tick}" for i, tick in enumerate(ticks)]
    # The replacement acknowledgement occupies an event, not a draw index.
    for offset, (seq, delivered) in enumerate(no_frames):
        assert 1 <= delivered <= len(ticks)
        lines.insert(delivered + offset, f"replacement-no-frame {seq} {delivered}")
    return lines


def check_replay_success(run, target, ticks, no_frames=()):
    deliveries = replay_deliveries(target, ticks, no_frames)
    assert run.returncode == 0 and not run.stderr, (run.returncode, run.stdout, run.stderr)
    assert run.stdout.splitlines() == ["opened", *deliveries, "finished"], run.stdout
    return deliveries[0]


def check_replayed_pair(program, bundle, original, work, target, ticks, *, prior_input):
    """Reopen the committed stream in the embedded runtime, outside the live process."""
    before = installation_snapshot(bundle)

    def replay_both():
        run = replay_stream(program, bundle, original, work)
        color = check_replay_success(run, target, ticks)
        assert installation_snapshot(bundle) == before, "replay changed the publication"
        return color

    color = replay_both()

    # Keep the installed pair intact. Substitute the equally sized color payload for gray.
    with TemporaryDirectory(dir=work) as tmp:
        changed = Path(tmp)
        for name in RESULTS:
            shutil.copyfile(bundle / (RESULTS[0] if name == RESULTS[1] else name), changed / name)
        failed = replay_stream(program, bundle, original, work, stream_dir=changed)
        assert failed.returncode == 1 and not failed.stdout, (failed.returncode, failed.stdout, failed.stderr)
        assert failed.stderr.splitlines() == [
            f"provider runtime result payload `{RESULTS[1]}` identity mismatch"], failed.stderr
    assert installation_snapshot(bundle) == before, "rejected replay changed the publication"
    # A valid publication admits open. Only the first draw can compare the
    # actual upload with the recorded arguments for this same-sized document.
    old, new = prior_input.read_bytes(), original.read_bytes()
    assert len(old) == len(new) and old != new
    stale = replay_stream(program, bundle, prior_input, work)
    check_replay_dispatch_rejection(stale)
    assert installation_snapshot(bundle) == before, "stale input replay changed the publication"

    # Keep the recovered P6, YIR and stream. Without G the Space redraw
    # requests color again. No second delivery or successful close is valid.
    skipped = replay_stream(program, bundle, original, work, "--skip-grayscale")
    check_replay_dispatch_rejection(skipped, color)
    assert installation_snapshot(bundle) == before, "skipped grayscale changed the publication"
    # The failed session is terminal. A new reader must start at color again.
    replay_both()
    flipped = replay_stream(program, bundle, original, work, "--flip-after-grayscale")
    check_replay_dispatch_rejection(flipped, color)
    assert installation_snapshot(bundle) == before, "mirrored replay changed the publication"
    replay_both()
    # Per-run clocks were checked above. Only the ordered pixels should be
    # identical across independently recovered compiler generations.
    return tuple(fnv1a64((bundle / name).read_bytes()) for name in RESULTS[:2])


def check_missing_undo(program, bundle, original, image, captures, target, ticks):
    """Keep the fourth redraw and all four images. Only the U event is absent."""
    keys = (captures / "responder-keys.txt").read_text(encoding="ascii").splitlines()
    assert keys[-2:] == ["85", "32"] and len(ticks) == 4
    del keys[-2]
    with alternate_keys(captures, len(ticks), ("\n".join(keys) + "\n").encode("ascii")) as changed:
        rejected = replay_stream(program, bundle, original, changed, "--recorded-keys", stream_dir=image)
        check_replay_dispatch_rejection(rejected, *replay_deliveries(target, ticks[:3]))


def check_refusal_markers(program, bundle, original, target, history):
    """Neither dropping a refusal nor labelling a valid redraw as refused can pass."""
    captures = history.captures
    with alternate_keys(captures, len(history.ticks), history.keys()) as changed:
        manifest = changed / "replacements.tsv"
        accepted, refused, *later = manifest.read_text(encoding="ascii").splitlines()
        (seq, delivered), = history.no_frames
        assert refused.startswith(f"{seq}\t") and refused.endswith("\tno-frame")
        prior = accepted.split("\t")[0]
        # End the first control on the bad Space. Its predicted draw count
        # now fits the capture, so only executing the callback can reject it.
        keys = history.keys().splitlines()
        for rows, codes, count, reason in [
            ([accepted, refused.removesuffix("\tno-frame")], keys[:seq - 1], delivered,
             f"expected exactly one frame at index {delivered}"),
            ([accepted + "\tno-frame", refused, *later], keys, delivered - 1,
             f"replacement event {prior} did not preserve the session"),
        ]:
            (changed / "responder-keys.txt").write_bytes(b"\n".join(codes) + b"\n")
            manifest.write_text("\n".join(rows) + "\n", encoding="ascii")
            failed = replay_stream(program, bundle, original, changed, "--recorded-inputs", stream_dir=captures)
            prefix = replay_deliveries(target, history.ticks[:count])
            assert failed.returncode == 1 and failed.stdout.splitlines() == ["opened", *prefix], failed
            assert failed.stderr.strip() == reason, failed.stderr


def check_lost_refusal(program, bundle, original, history):
    """Omitting the bad Space's attachment must not spend the sixth result early."""
    captures = history.captures
    with alternate_keys(captures, len(history.ticks), history.keys()) as changed:
        manifest = changed / "replacements.tsv"
        accepted, refused, *later = manifest.read_bytes().splitlines(keepends=True)
        for row in (b"", refused.replace(b"\tno-frame", b"")):
            manifest.write_bytes(accepted + row + b"".join(later))
            failed = replay_stream(program, bundle, original, changed, "--recorded-inputs", stream_dir=captures)
            assert failed.returncode == 1 and not failed.stdout, failed
            assert failed.stderr.strip() == f"missing installed frame {len(history.ticks)} for recorded inputs"


def check_stale_replacement(program, bundle, original, target, history):
    """The next Space must use the third image, not the last good one in either form."""
    captures = history.captures
    (seq, delivered), = history.no_frames
    prefix = replay_deliveries(target, history.ticks[:delivered], history.no_frames)
    with alternate_keys(captures, len(history.ticks), history.keys()) as changed:
        manifest = changed / "replacements.tsv"
        accepted, refused, latest = manifest.read_text(encoding="ascii").splitlines()
        first, identity = accepted.split("\t", 1)
        event = latest.split("\t", 1)[0]
        assert int(event) == seq + 1
        # First leave Space unattached; then explicitly send the earlier portrait
        # with its own correct length and digest. Both must reach dispatch and fail.
        attachment = changed / f"replacement-{event}.bin"
        attachment.unlink()
        manifest.write_text(f"{accepted}\n{refused}\n", encoding="ascii")
        stale = replay_stream(program, bundle, original, changed, "--recorded-inputs", stream_dir=captures)
        check_replay_dispatch_rejection(stale, *prefix)
        shutil.copyfile(changed / f"replacement-{first}.bin", attachment)
        manifest.write_text(f"{accepted}\n{refused}\n{event}\t{identity}\n", encoding="ascii")
        stale = replay_stream(program, bundle, original, changed, "--recorded-inputs", stream_dir=captures)
        check_replay_dispatch_rejection(stale, *prefix)


def check_crossed_histories(program, bundle, original, target, undo, reflip, *, replace=False):
    """Swapping only the keys must become visible at the final redraw."""
    option = "--recorded-inputs" if replace else "--recorded-keys"
    for history, other in ((undo, reflip), (reflip, undo)):
        captures = history.captures
        before = installation_snapshot(captures)
        if replace:
            stale = replay_stream(program, bundle, original, captures, "--recorded-keys", stream_dir=captures)
            check_replay_dispatch_rejection(stale, *replay_deliveries(target, history.ticks[:4]))
            assert installation_snapshot(captures) == before, "stale replay changed the recording"
        if history.no_frames:
            check_lost_refusal(program, bundle, original, history)
            check_refusal_markers(program, bundle, original, target, history)
            if len(history.ticks) == 7:
                check_stale_replacement(program, bundle, original, target, history)
            assert installation_snapshot(captures) == before, "wrong refusal markers changed the recording"
        with alternate_keys(captures, len(history.ticks), other.keys()) as changed:
            rejected = replay_stream(program, bundle, original, changed, option, stream_dir=captures)
            check_replay_dispatch_rejection(rejected, *replay_deliveries(target, history.ticks[:-1], history.no_frames))
        assert installation_snapshot(captures) == before, "crossed replay changed the recording"
        restored = replay_stream(program, bundle, original, captures, option, stream_dir=captures)
        check_replay_success(restored, target, history.ticks, history.no_frames)
        assert installation_snapshot(captures) == before, "reopened replay changed the recording"
