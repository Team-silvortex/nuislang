// The ordinary nuis target never builds this adapter.
include!("../src/main.rs");

#[cfg(nuis_window_wire_probe)]
#[path = "../tests/support/completion_tap.rs"]
mod completion_tap;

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
    let mut read = |stream: &mut std::os::unix::net::UnixStream| {
        let request = read(stream)?;
        if let Some(dir) = &barrier {
            hold_replacement(&request, dir)?;
        }
        Ok(request)
    };
    let fault = match delivery {
        "dispatch" if barrier.is_some() => return serve(output, socket, read),
        "capture-upload" if barrier.is_none() => {
            use std::io::Write;
            let directory = std::env::var_os("NUIS_TEST_BATCH_UPLOAD_DIR")
                .map(std::path::PathBuf::from)
                .ok_or("missing upload capture directory")?;
            let mut next = 0;
            return serve(output, socket, |stream| {
                let request = read(stream)?;
                if let Message::Dispatch {
                    sequence,
                    arguments,
                    ..
                } = &request
                {
                    let upload = arguments
                        .uploads
                        .get("fragment.storage.3")
                        .ok_or("missing slot 3")?;
                    if *sequence != next || upload.element_type != "u32" || upload.shape != [768] {
                        return Err("unexpected batch dispatch or upload layout".into());
                    }
                    let bytes = upload.payload()?;
                    std::fs::File::create_new(directory.join(format!("slot3-{sequence}.rgba")))
                        .and_then(|mut file| file.write_all(bytes))
                        .map_err(|e| e.to_string())?;
                    next += 1;
                }
                Ok(request)
            });
        }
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
        "drop-finish" if barrier.is_none() => Fault::LostFinish,
        _ => return Err("expected an explicit window probe case".into()),
    };
    let controls = std::env::var_os("NUIS_TEST_WINDOW_CONTROLS")
        .map(std::path::PathBuf::from)
        .ok_or("missing window controls")?;
    let mut tap = ReplyTap::new(
        socket.try_clone().map_err(|e| e.to_string())?,
        fault,
        |sequence, pixels| {
            let name = ["installed.rgba", "drained.rgba"][sequence];
            if std::fs::read(controls.join(name))? != pixels {
                return Err(std::io::Error::other(
                    "device pixels differ from successful control",
                ));
            }
            Ok(())
        },
    );
    serve(output, &mut tap, |stream| {
        let request = read(&mut stream.socket)?;
        if matches!(fault, Fault::LostFinish) && matches!(request, Message::Finish(1)) {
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
