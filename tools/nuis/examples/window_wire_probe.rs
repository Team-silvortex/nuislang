// The ordinary nuis target never builds this adapter.
include!("../src/main.rs");

#[cfg(nuis_window_wire_probe)]
#[path = "../tests/support/completion_tap.rs"]
mod completion_tap;

#[cfg(nuis_window_wire_probe)]
fn capture_published_pair(
    output: &std::path::Path,
    capture: &std::path::Path,
    checkpoint: &str,
) -> std::io::Result<()> {
    use sha2::{Digest, Sha256};
    use std::io::Write;

    let mut record = std::fs::File::create_new(capture.join(format!("{checkpoint}.sha256")))?;
    for name in [
        "nuis.runtime.provider-result.0000.bin",
        "nuis.runtime.provider-result.0001.bin",
        nsdb::PROVIDER_RUNTIME_RESULT_STREAM_FILE_NAME,
    ] {
        let digest = Sha256::digest(std::fs::read(output.join(name))?);
        writeln!(record, "{digest:x}  {name}")?;
    }
    Ok(())
}

#[cfg(nuis_window_wire_probe)]
fn inspect_partial_receipt(path: &std::path::Path, total: usize) -> std::io::Result<()> {
    use std::{fs, io::Write};
    let controls = std::env::var_os("NUIS_TEST_WINDOW_CONTROLS")
        .map(std::path::PathBuf::from)
        .ok_or_else(|| std::io::Error::other("missing capture directory"))?;
    let stage = path.parent().unwrap();
    let live = stage.parent().unwrap();
    let name = path.file_name().unwrap();
    capture_published_pair(live, &controls, "during-write")?;
    fs::copy(live.join(name), controls.join("live-receipt"))?;
    let copy = controls.join("partial");
    fs::create_dir(&copy)?;
    for entry in fs::read_dir(stage)? {
        let entry = entry?;
        fs::copy(entry.path(), copy.join(entry.file_name()))?;
    }
    writeln!(
        fs::File::create_new(controls.join("receipt-size"))?,
        "{total}"
    )
}

#[cfg(nuis_window_wire_probe)]
fn inspect_pending_stream(stream: &std::path::Path) -> std::io::Result<()> {
    use std::{fs, io};
    let controls = std::env::var_os("NUIS_TEST_WINDOW_CONTROLS")
        .map(std::path::PathBuf::from)
        .ok_or_else(|| io::Error::other("missing capture directory"))?;
    let stage = stream.parent().unwrap();
    let live = stage.parent().unwrap();
    let manifest = nsdb::PROVIDER_RUNTIME_RESULT_STREAM_FILE_NAME;
    // The journal has already reserved the old stream. No stream may reference
    // the new files until the final rename, and nothing else remains staged.
    if stream != stage.join(manifest)
        || fs::read_dir(stage)?.count() != 1
        || !matches!(live.join(manifest).symlink_metadata(), Err(e) if e.kind() == io::ErrorKind::NotFound)
    {
        return Err(io::Error::other(
            "not at the provider stream commit boundary",
        ));
    }
    let previous = controls.join("journal");
    let replacement = controls.join("replacement");
    fs::create_dir(&previous)?;
    fs::create_dir(&replacement)?;
    for entry in fs::read_dir(live.join(".nuis-rollback"))? {
        let entry = entry?;
        fs::copy(entry.path(), previous.join(entry.file_name()))?;
    }
    // Enumerate independently: a new tail has no journal file, while a retired
    // one exists only in the journal. Never infer either set from the other.
    for entry in fs::read_dir(live)? {
        let entry = entry?;
        let file = entry.file_name();
        let Some(name) = file.to_str() else { continue };
        let payload = name
            .strip_prefix("nuis.runtime.provider-result.")
            .and_then(|s| s.strip_suffix(".bin"))
            .is_some_and(|s| s.len() == 4 && s.bytes().all(|b| b.is_ascii_digit()));
        if payload || (name.starts_with("nuis.nsdb.provider-output.") && name.ends_with(".toml")) {
            if !entry.file_type()?.is_file() {
                return Err(io::Error::other("non-file provider result"));
            }
            fs::copy(entry.path(), replacement.join(name))?;
        }
    }
    fs::copy(stream, replacement.join(manifest))?;
    Ok(())
}

#[cfg(nuis_window_wire_probe)]
fn serve_window_probe(
    output: &std::path::Path,
    socket: &mut std::os::unix::net::UnixStream,
    mut read: impl FnMut(
        &mut std::os::unix::net::UnixStream,
    ) -> Result<yir_core::provider_runtime_ipc::Message, String>,
) -> Result<nsdb::ProviderRuntimeSessionOutcome, String> {
    use completion_tap::{Fault, ReplyTap};
    use nsdb::serve_runtime_provider_session_with_request_reader as serve;
    use yir_core::provider_runtime_ipc::Message;

    let mode = std::env::var("NUIS_TEST_WINDOW_WIRE").map_err(|_| "missing window probe case")?;
    let (delivery, barrier) = match mode.strip_prefix("hold-") {
        Some(delivery) => {
            let dir = std::env::var_os("NUIS_TEST_WINDOW_BARRIER")
                .map(std::path::PathBuf::from)
                .ok_or("missing close barrier directory")?;
            (delivery, Some(dir))
        }
        None => (mode.as_str(), None),
    };
    // Capture the decoded request independently of how its reply is delivered.
    let (delivery, uploads) = match delivery.strip_prefix("capture-") {
        Some(delivery) => {
            let dir = barrier
                .clone()
                .or_else(|| std::env::var_os("NUIS_TEST_BATCH_UPLOAD_DIR").map(Into::into))
                .ok_or("missing upload capture directory")?;
            (delivery, Some(dir))
        }
        None => (delivery, None),
    };
    let stale = matches!(delivery, "stale-uniform" | "stale-storage" | "stale-length");
    let interrupt = delivery == "disconnect-first" && uploads.is_some() && barrier.is_none();
    let reply_loss = match delivery {
        "drop-first-frame" => Some(Fault::LostFirstFrame),
        "drop-second-frame" | "drop-restart-gray" => Some(Fault::LostSecondFrame),
        "drop-window-finish" => Some(Fault::LostFinish(2)),
        _ => None,
    };
    let write_fault = matches!(delivery, "partial-receipt" | "stream-install")
        && uploads.is_some()
        && barrier.is_none();
    let slots = delivery == "slots" || stale || interrupt || reply_loss.is_some() || write_fault;
    let capture = if slots {
        uploads.as_ref()
    } else {
        barrier.as_ref()
    };
    let mut next = 0;
    let mut read = |stream: &mut std::os::unix::net::UnixStream| {
        let mut request = read(stream)?;
        if let (
            Some(dir),
            Message::Dispatch {
                sequence,
                arguments,
                target,
            },
        ) = (&uploads, &mut request)
        {
            use std::io::Write;
            if *sequence != next {
                return Err("unexpected upload sequence".into());
            }
            let (_, storage) = yir_domain_shader::decode_fragment_resources(arguments)?;
            let storage = storage.ok_or("missing fragment storage")?;
            let slot = storage.capability.slot;
            let bytes = storage.upload.payload()?;
            std::fs::File::create_new(dir.join(format!("slot{slot}-{sequence}.rgba")))
                .and_then(|mut file| file.write_all(bytes))
                .map_err(|e| e.to_string())?;
            // Record the incoming descriptor, not a copy of the eventual provider result.
            let wire = arguments.to_wire()?;
            std::fs::File::create_new(dir.join(format!("dispatch-{sequence}.txt")))
                .and_then(|mut file| {
                    writeln!(
                        file,
                        "{}\n{}\n{}\n{}\n{}\n{wire}",
                        target.source_yir_fnv1a64,
                        target.module,
                        target.instruction,
                        target.node,
                        target.resource
                    )
                })
                .map_err(|e| e.to_string())?;
            // Preserve the refreshed registration but stop before the worker can
            // replace the previous session's receipt.
            if interrupt && *sequence == 0 {
                stream
                    .shutdown(std::net::Shutdown::Write)
                    .map_err(|e| e.to_string())?;
                return Err("window probe disconnected before dispatch 0 reply".into());
            }
            // Retain the inbound wire. Mutate one binding before real preflight.
            if stale {
                if *sequence != 0 {
                    return Err("unexpected draw after stale binding".into());
                }
                if delivery == "stale-length" {
                    // Rebuild a valid older upload (including its own hash), not
                    // a malformed transport packet or a missing payload.
                    let old =
                        std::fs::read(dir.join("old-grid.rgba")).map_err(|e| e.to_string())?;
                    if old.len() == bytes.len() || old.len() % 4 != 0 {
                        return Err("expected a different u32 storage extent".into());
                    }
                    let upload = yir_core::provider_runtime_ipc::DispatchUpload::new(
                        "u32",
                        vec![old.len() / 4],
                        old,
                    )?;
                    *arguments
                        .uploads
                        .values_mut()
                        .next()
                        .ok_or("missing upload")? = upload;
                } else {
                    let previous = std::env::var("NUIS_TEST_STALE_SLOT")
                        .ok()
                        .and_then(|slot| slot.parse::<u32>().ok())
                        .ok_or("missing or invalid previous slot")?;
                    if delivery == "stale-uniform" {
                        let (_, value) =
                            arguments.resources.pop_first().ok_or("missing uniform")?;
                        arguments
                            .resources
                            .insert(format!("fragment.uniform.{previous}"), value);
                    } else {
                        let (_, value) = arguments.uploads.pop_first().ok_or("missing upload")?;
                        arguments
                            .uploads
                            .insert(format!("fragment.storage.{previous}"), value);
                    }
                }
                let admitted = arguments.to_wire()?;
                if admitted == wire {
                    return Err("stale binding probe did not change a binding".into());
                }
                std::fs::File::create_new(dir.join("preflight.txt"))
                    .and_then(|mut file| writeln!(file, "{admitted}"))
                    .map_err(|e| e.to_string())?;
            }
            next += 1;
        }
        // Publish the barrier only after the original dispatch and upload are on disk.
        if let Some(dir) = &barrier {
            hold_replacement(&request, dir)?;
            if matches!(request, Message::Dispatch { sequence: 1, .. }) {
                match delivery {
                    "adapter" => nsdb::fail_next_metal_entry()?,
                    "output" => nsdb::fail_next_metal_output_seal()?,
                    "sealed" => nsdb::change_next_metal_sealed_pixel()?,
                    "host" => nsdb::change_next_received_output(0)?,
                    "lost-close" => nsdb::change_next_received_output_and_lose_close(0)?,
                    _ => {}
                }
            }
        }
        Ok(request)
    };
    let fault = match delivery {
        _ if slots && uploads.is_some() && barrier.is_none() => {
            reply_loss.unwrap_or(Fault::Observe)
        }
        "dispatch" if barrier.is_some() => return serve(output, socket, read),
        "upload" | "adapter" | "output" | "sealed" | "host" | "lost-close"
            if uploads.is_some() && barrier.is_some() =>
        {
            Fault::Observe
        }
        "upload" if uploads.is_some() => return serve(output, socket, read),
        "truncated" if barrier.is_some() => Fault::Truncated,
        "disconnect" if barrier.is_none() => {
            return serve(output, socket, |stream| {
                let request = read(stream)?;
                if matches!(request, Message::Dispatch { sequence: 1, .. }) {
                    stream
                        .shutdown(std::net::Shutdown::Write)
                        .map_err(|e| e.to_string())?;
                    return Err("window probe disconnected before dispatch 1 reply".into());
                }
                Ok(request)
            })
        }
        "malformed" => Fault::Malformed,
        "stale" => Fault::Stale,
        "drop-finish" if barrier.is_none() => Fault::LostFinish(1),
        _ => return Err("expected an explicit window probe case".into()),
    };
    let controls = std::env::var_os("NUIS_TEST_WINDOW_CONTROLS")
        .map(std::path::PathBuf::from)
        .ok_or("missing window controls")?;
    let mut tap = ReplyTap::new(
        socket.try_clone().map_err(|e| e.to_string())?,
        fault,
        |sequence, pixels| {
            if delivery == "drop-restart-gray" && sequence == 1 {
                capture_published_pair(output, &controls, "before-gray-drop")?;
            }
            if write_fault
                || matches!(
                    fault,
                    Fault::LostFirstFrame | Fault::LostSecondFrame | Fault::LostFinish(2)
                )
            {
                use std::io::Write;
                return std::fs::File::create_new(
                    controls.join(format!("completed-{sequence}.rgba")),
                )?
                .write_all(pixels);
            }
            if matches!(fault, Fault::Observe) {
                return Ok(());
            }
            let name = ["installed.rgba", "drained.rgba"][sequence];
            if std::fs::read(controls.join(name))? != pixels {
                return Err(std::io::Error::other(
                    "device pixels differ from successful control",
                ));
            }
            Ok(())
        },
    );
    if let Some(dir) = capture {
        tap.replies = Some(
            std::fs::File::create_new(dir.join("provider-replies.tsv"))
                .map_err(|e| e.to_string())?,
        );
    }
    let mut run = || {
        serve(output, &mut tap, |stream| {
            let request = read(&mut stream.socket)?;
            // The scripted window only requests gray after installing color.
            if delivery == "drop-restart-gray"
                && matches!(request, Message::Dispatch { sequence: 1, .. })
            {
                capture_published_pair(output, &controls, "after-color")
                    .map_err(|e| e.to_string())?;
            }
            if matches!(fault, Fault::LostFinish(1)) && matches!(request, Message::Finish(1)) {
                for name in ["source.ppm", "preview.ppm"] {
                    if controls
                        .join(name)
                        .try_exists()
                        .map_err(|e| e.to_string())?
                    {
                        return Err(format!("{name} was already published before Finish"));
                    }
                }
            }
            Ok(request)
        })
    };
    if slots {
        let dir = capture.ok_or("missing slot capture directory")?;
        nsdb::with_carrier_probe(|| {
            use std::io::Write;
            let outcome = match delivery {
                "partial-receipt" => {
                    nsdb::with_partial_provider_receipt(inspect_partial_receipt, run)
                }
                "stream-install" => {
                    nsdb::with_provider_stream_install_failure(inspect_pending_stream, run)
                }
                _ => run(),
            };
            let sent = nsdb::worker_dispatch_count().ok_or("missing worker dispatch probe")?;
            std::fs::File::create_new(dir.join("worker-sends"))
                .and_then(|mut file| writeln!(file, "{sent}"))
                .map_err(|e| e.to_string())?;
            outcome
        })
    } else if uploads.is_some() && barrier.is_some() {
        nsdb::with_carrier_probe(run)
    } else {
        run()
    }
}

#[cfg(nuis_window_wire_probe)]
fn hold_replacement(
    request: &yir_core::provider_runtime_ipc::Message,
    dir: &std::path::Path,
) -> Result<(), String> {
    use yir_core::provider_runtime_ipc::Message;
    if let Message::Dispatch {
        sequence: 1,
        arguments,
        ..
    } = request
    {
        let closing = dir.join("closing");
        if closing.try_exists().map_err(|e| e.to_string())? {
            return Err("close barrier was released before dispatch 1".into());
        }
        std::fs::File::create_new(dir.join("received")).map_err(|e| e.to_string())?;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        while !closing.try_exists().map_err(|e| e.to_string())? {
            if std::time::Instant::now() >= deadline {
                return Err("timed out waiting for the window close request".into());
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let instances = arguments
            .scalars
            .get("instance_count")
            .ok_or("held draw is missing its instance count")?;
        eprintln!("window probe: released dispatch 1 instance_count={instances}");
    }
    Ok(())
}
