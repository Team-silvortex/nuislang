"""Run a strict native batch client and verify every draw and delivery against source samples."""
import re
import subprocess

from native_preview_pixels import check_provider_frames, fnv1a64, preview_result


def preview_documents(probe, batch, directory, documents, env, *, after_tick=0):
    count = len(documents)
    args = []
    previews = [directory / f"presented-{i}.ppm" for i in range(count)]
    if count == 1:
        args += ["--input-file", documents[0][0], "--event-command", "render",
                 "--presented-frame-output", previews[0]]
    else:
        for (document, _), output in zip(documents, previews):
            args += ["--event-file", document, "--event-frame-output", output, "--event-command", "render"]
    return check_preview_events(probe, batch, directory, args, [u for _, u in documents], env, after_tick)


def check_preview_events(probe, batch, directory, args, event_uploads, env, after_tick):
    """One entry per callback: None means no draw or delivery; source queries are not callbacks."""
    directory.mkdir()
    command = [probe, "run-artifact", batch, "--native-session", "batch", "--open-args", "1,0,0",
               *args, "--close-args", "0,0"]
    count = sum(upload is not None for upload in event_uploads)
    run = subprocess.run(command, cwd=directory, capture_output=True, text=True,
                         timeout=240, env=dict(env, NUIS_TEST_WINDOW_WIRE="capture-upload", NUIS_TEST_BATCH_UPLOAD_DIR=str(directory)))
    assert run.returncode == 0, run.stderr
    assert re.findall(r"^nuis: provider_request=(.*)$", run.stderr, re.M) == [
        "connect", *(f"dispatch:{i}" for i in range(count)), f"finish:{count}"], run.stderr
    assert re.findall(r"^\s*native_draw_provider_invocations: (\d+)$", run.stdout, re.M) == [str(count)], run.stdout
    assert run.stderr.splitlines().count("nuis: native_session_completed=1") == 1, run.stderr

    # Bind each upload, device result and delivered image to its own event.
    views = []
    digests, timeline = [], ["state=open"]
    for upload in event_uploads:
        if upload is None:
            timeline.append("state=event")
            continue
        i = len(digests)
        rgba, p6, digest = preview_result(upload, threshold=False)
        assert (directory / f"slot3-{i}.rgba").read_bytes() == upload, (i, "slot 3")
        views.append((rgba, p6, digest))
        assert (directory / f"presented-{i}.ppm").read_bytes() == p6, (i, "presented P6")
        digests.append(digest)
        timeline.extend(["draw_event", "present_event",
                         f"frame=160x120;rgba8_fnv1a64={fnv1a64(rgba)};bytes={len(rgba)}", "state=event"])
    assert re.findall(r"^nuis: native_session_(draw_event|present_event|frame=.*|state=\w+)",
                      run.stderr, re.M) == timeline + ["state=close"], run.stderr
    return digests, check_provider_frames(batch, views, after_tick, color_bindings=True, capture_dir=directory)
