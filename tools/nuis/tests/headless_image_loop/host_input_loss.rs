use super::*;
use std::{
    io::{ErrorKind, Read},
    os::unix::net::UnixListener,
};
use yir_core::{
    native_scalar_session::{NativeProviderTerminal, NativeSessionTerminal},
    provider_runtime_ipc::Message,
};

fn interrupted(result: (ExitStatus, Option<usize>), err: &Path) {
    let (status, count) = result;
    assert_eq!(
        status
            .code()
            .and_then(NativeSessionTerminal::from_exit_code),
        Some(NativeSessionTerminal::HostInputInterrupted),
        "{}",
        fs::read_to_string(err).unwrap()
    );
    assert_eq!(
        status
            .code()
            .and_then(NativeProviderTerminal::from_exit_code),
        None
    );
    assert_eq!(
        count, None,
        "a failed run cannot report a successful Finish"
    );
    assert!(!fs::read_to_string(err)
        .unwrap()
        .contains("native_session_completed=1"));
}

#[test]
fn losing_host_input_after_first_frame_never_closes_retries_or_persists() {
    let (dir, out) = build("eof");
    let err = dir.0.join("process.stderr");
    let (ok, count) = drive(launcher(&out), &err, None);
    assert!(ok.success(), "{}", fs::read_to_string(&err).unwrap());
    assert_eq!(count, Some(2));
    let stream = nsdb::provider_runtime_result_stream_path(&out);
    let manifest = fs::read_to_string(&stream).unwrap();
    let payloads: Vec<_> = manifest
        .lines()
        .filter_map(|l| l.strip_prefix("payload_path = \"")?.strip_suffix('"'))
        .map(|p| out.join(p))
        .collect();
    assert_eq!(payloads.len(), 2);
    let unchanged = || {
        assert_eq!(fs::read_to_string(&stream).unwrap(), manifest);
        for (phase, path) in payloads.iter().enumerate() {
            assert_eq!(fs::read(path).unwrap(), expected_frame(phase));
        }
    };
    unchanged();
    let build = nuisc::aot::verify_build_manifest(&out.join("nuis.build.manifest.toml")).unwrap();
    let socket = dir.0.join("peer");
    let listener = UnixListener::bind(&socket).unwrap();
    listener.set_nonblocking(true).unwrap();
    for tail in [b"".as_slice(), b"event 1,32"] {
        let result = thread::scope(|scope| {
            let server = scope.spawn(|| {
                let mut conn = super::super::terminal_probe::accept_peer(&listener);
                let mut dispatches = 0;
                let result = nsdb::serve_runtime_provider_session_with_request_reader(
                    &out,
                    &mut conn,
                    |s| {
                        if dispatches == 1 {
                            // The second read is after the real provider wrote its first Frame.
                            // Even one byte would be an unauthorized retry, Finish or Drain.
                            assert_eq!(s.read(&mut [0]).unwrap(), 0);
                            return Err("observed EOF after host input loss".into());
                        }
                        let msg = Message::read_from(s)?;
                        assert!(
                            matches!(&msg, Message::Dispatch { sequence: 0, arguments, .. }
                        if arguments.scalars["instance_count"] == 1)
                        );
                        dispatches += 1;
                        Ok(msg)
                    },
                );
                assert!(result
                    .unwrap_err()
                    .contains("observed EOF after host input loss"));
                assert_eq!(dispatches, 1);
            });
            let mut cmd = Command::new(out.join(&build.artifact_binary_name));
            cmd.arg("--application-session")
                .env(yir_runtime_host::PROVIDER_DISPATCH_SOCKET_ENV, &socket)
                .env_remove(yir_runtime_host::PROVIDER_RESULT_STREAM_ENV);
            let result = drive(cmd, &err, Some(tail));
            server.join().unwrap();
            result
        });
        interrupted(result, &err);
        assert_eq!(listener.accept().unwrap_err().kind(), ErrorKind::WouldBlock);
        unchanged();
    }
    // The actual supervisor sees a provider-side EOF too; it must preserve
    // the child's host terminal identity, not surface that secondary failure.
    interrupted(drive(launcher(&out), &err, Some(b"close 1,0")), &err);
    unchanged();
}
