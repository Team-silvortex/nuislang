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

    let fault = match std::env::var("NUIS_TEST_WINDOW_WIRE").as_deref() {
        Ok("disconnect") => {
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
        Ok("malformed") => Fault::Malformed,
        Ok("stale") => Fault::Stale,
        _ => return Err("expected an explicit window probe case".into()),
    };
    let controls = std::env::var_os("NUIS_TEST_WINDOW_CONTROLS")
        .map(std::path::PathBuf::from)
        .ok_or("missing window controls")?;
    let mut tap = ReplyTap::new(socket, fault, |sequence, pixels| {
        let name = ["installed.rgba", "drained.rgba"][sequence];
        if std::fs::read(controls.join(name))? != pixels {
            return Err(std::io::Error::other(
                "device pixels differ from successful control",
            ));
        }
        Ok(())
    });
    serve(output, &mut tap, |stream| read(stream.socket))
}
