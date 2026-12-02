use super::terminal_probe::{accept_peer, accepted_states, assert_only_first_frame};
use super::*;
use std::{
    io::{ErrorKind, Read},
    os::unix::{fs::DirBuilderExt, net::UnixListener},
};
use yir_core::{
    native_scalar_session::NativeProviderTerminal,
    provider_runtime_ipc::{Message, RejectionCode},
};

const REJECTED: &str = "Metal unbound draw count exceeds admitted vertex/instance budget";

// Observe the real server without changing requests or synthesizing replies.
fn with_observed_provider<T>(
    out: &Path,
    socket: &Path,
    disconnect: bool,
    drive: impl FnOnce() -> T,
) -> T {
    let listener = UnixListener::bind(socket).unwrap();
    listener.set_nonblocking(true).unwrap();
    thread::scope(|scope| {
        let server = scope.spawn(|| {
            let mut conn = accept_peer(&listener);
            let mut requests = Vec::new();
            let err =
                nsdb::serve_runtime_provider_session_with_request_reader(out, &mut conn, |s| {
                    let msg = Message::read_from(s)?;
                    let Message::Dispatch {
                        sequence,
                        arguments,
                        ..
                    } = &msg
                    else {
                        panic!("unexpected request {msg:?}");
                    };
                    requests.push((*sequence, arguments.scalars["instance_count"]));
                    if disconnect && *sequence == 1 {
                        // No rejection/frame bytes can reach the client. Keep the read
                        // half open so a retry on the existing connection is observable.
                        s.shutdown(std::net::Shutdown::Write).unwrap();
                        return Err("test dropped provider reply".into());
                    }
                    Ok(msg)
                })
                .unwrap_err();
            assert!(
                err.contains(if disconnect {
                    "test dropped provider reply"
                } else {
                    REJECTED
                }),
                "{err}"
            );
            assert_eq!(requests, [(0, 1), (1, 257)]);
            // The server stops dispatching after rejection. Check the wire too:
            // no queued retry, Finish, or other byte hidden by its terminal loop.
            assert_eq!(conn.read(&mut [0]).unwrap(), 0);
        });
        let result = drive();
        server.join().unwrap();
        assert_eq!(
            listener.accept().unwrap_err().kind(),
            ErrorKind::WouldBlock,
            "client reconnected after terminal rejection"
        );
        result
    })
}

#[test]
fn second_provider_failure_does_not_retry_redeliver_or_commit() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let original = root.join("examples/projects/domains/ns_nova_image_showcase");
    let dir = Artifacts(std::env::temp_dir().join(format!("ns-fail-{}", std::process::id())));
    fs::DirBuilder::new().mode(0o700).create(&dir.0).unwrap();
    let project = dir.0.join("project");
    fs::create_dir(&project).unwrap();
    for path in ["nuis.toml", "fabric_plane.ns"] {
        fs::copy(original.join(path), project.join(path)).unwrap();
    }
    let source = fs::read_to_string(original.join("main.ns")).unwrap();
    let count = "shader_profile_instance_count(\"PixelMagicImageSurface\") + frame_index";
    assert_eq!(source.matches(count).count(), 1);
    fs::write(
        project.join("main.ns"),
        source.replace(count, &format!("{count} * 128")),
    )
    .unwrap();
    let out = dir.0.join("out");
    let (status, stdout, log) = bounded(
        frontdoor()
            .current_dir(&root)
            .arg("build")
            .arg(project)
            .arg(&out)
            .args(["--packaging-mode", "native-session-aot-bundle:window"]),
        &dir.0,
    );
    assert!(status.success(), "{stdout}\n{log}");
    let manifest =
        nuisc::aot::verify_build_manifest(&out.join("nuis.build.manifest.toml")).unwrap();
    assert_eq!(manifest.packaging_mode, "native-session-aot-bundle:window");
    let mut script = script();
    script.events = vec![vec![0, 0]]; // establish the known-good state and saved stream
    let args = script.to_arguments().unwrap();
    let (status, stdout, baseline) = bounded(
        frontdoor()
            .arg("run-artifact")
            .arg(&out)
            .arg("--native-session")
            .args(&args[1..]),
        &dir.0,
    );
    assert!(
        status.success() && stdout.contains("native_draw_provider_invocations: 1"),
        "{stdout}\n{baseline}"
    );
    let accepted = accepted_states(&baseline);
    assert_eq!(accepted.len(), 1);
    let stream = out.join("nuis.runtime.provider-result-stream.toml");
    let saved = fs::read(&stream).unwrap();
    let bytes = expected_frame(0);

    script.events.extend([vec![1, 32], vec![0, 0]]); // failure, then a valid event that must not run
    let refusal = NativeProviderTerminal::Rejected(RejectionCode::Execution);
    let (cli_status, _, cli_log) = bounded(
        frontdoor()
            .arg("run-artifact")
            .arg(&out)
            .arg("--native-session")
            .args(&script.to_arguments().unwrap()[1..]),
        &dir.0,
    );
    assert_eq!(
        cli_status
            .code()
            .and_then(NativeProviderTerminal::from_exit_code),
        Some(refusal),
        "{cli_log}"
    );

    for (disconnect, terminal) in [
        (false, refusal),
        (true, NativeProviderTerminal::TransportInterrupted),
    ] {
        let socket = dir.0.join(if disconnect { "nc" } else { "nr" });
        let (status, _, log) = with_observed_provider(&out, &socket, disconnect, || {
            bounded(
                Command::new(out.join(&manifest.artifact_binary_name))
                    .args(script.to_arguments().unwrap())
                    .env(yir_runtime_host::PROVIDER_DISPATCH_SOCKET_ENV, &socket)
                    .env_remove(yir_runtime_host::PROVIDER_RESULT_STREAM_ENV),
                &dir.0,
            )
        });
        assert_eq!(
            status
                .code()
                .and_then(NativeProviderTerminal::from_exit_code),
            Some(terminal),
            "{log}"
        );
        assert_only_first_frame(&log, accepted[0]);
        assert_eq!(fs::read(&stream).unwrap(), saved);

        // Same inputs, independent live reference session (not replay of the success stream).
        let socket = dir.0.join(if disconnect { "rc" } else { "rr" });
        let yir =
            fs::read_to_string(out.join(format!("{}.yir", manifest.artifact_binary_name))).unwrap();
        let mut events = Vec::new();
        let outcome = with_observed_provider(&out, &socket, disconnect, || {
            run_application_script(
                yir,
                ApplicationProviderSource::Ipc(&socket),
                script.clone(),
                Duration::from_secs(90),
                |reply| {
                    if reply.operation == yir_runtime_host::ApplicationPumpOperation::Event {
                        let state = reply.state.as_ref().unwrap().to_string();
                        match &reply.trace {
                            Ok(trace) => {
                                assert_eq!(trace.presented_frames.len(), 1);
                                assert_eq!(
                                    trace.presented_frames[0].rgba8.as_deref(),
                                    Some(bytes.as_slice())
                                );
                            }
                            Err(_) => assert_eq!(
                                reply.failure_kind,
                                if disconnect {
                                    yir_core::ApplicationFailureKind::ProviderExchange
                                } else {
                                    yir_core::ApplicationFailureKind::ProviderExecution
                                }
                            ),
                        }
                        events.push((state, reply.trace.is_ok()));
                    }
                },
            )
        });
        assert!(outcome.is_err());
        assert_eq!(
            events,
            [
                (accepted[0].to_owned(), true),
                (accepted[0].to_owned(), false)
            ]
        );
        assert_eq!(fs::read(&stream).unwrap(), saved);
    }
}
