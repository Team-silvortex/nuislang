use super::terminal_probe::{accept_peer, accepted_states, assert_only_first_frame};
use super::*;
use std::{
    io::{self, Read},
    os::unix::{fs::DirBuilderExt, net::UnixListener},
};
use yir_core::{native_scalar_session::NativeProviderTerminal, provider_runtime_ipc::Message};

#[path = "fresh_session.rs"]
mod fresh_session;

#[path = "../support/completion_tap.rs"]
mod completion_tap;
use completion_tap::{Fault, ReplyTap};

#[test]
fn invalid_second_completion_does_not_retry_redeliver_or_commit() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = Artifacts(std::env::temp_dir().join(format!("ns-fence-{}", std::process::id())));
    fs::DirBuilder::new().mode(0o700).create(&dir.0).unwrap();
    let out = dir.0.join("out");
    let (status, stdout, log) = bounded(
        frontdoor()
            .current_dir(&root)
            .arg("build")
            .arg(root.join("examples/projects/domains/ns_nova_image_showcase"))
            .arg(&out)
            .args(["--packaging-mode", "native-session-aot-bundle:window"]),
        &dir.0,
    );
    assert!(status.success(), "{stdout}\n{log}");
    let manifest =
        nuisc::aot::verify_build_manifest(&out.join("nuis.build.manifest.toml")).unwrap();
    let mut script = script();
    script.events = vec![vec![0, 0]];
    let (status, stdout, baseline) = bounded(
        frontdoor()
            .arg("run-artifact")
            .arg(&out)
            .arg("--native-session")
            .args(&script.to_arguments().unwrap()[1..]),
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
    script.events.extend([vec![1, 32], vec![0, 0]]);
    for fault in [Fault::Malformed, Fault::Stale] {
        let socket = dir.0.join(format!("{fault:?}"));
        let listener = UnixListener::bind(&socket).unwrap();
        listener.set_nonblocking(true).unwrap();
        let (status, _, log) = thread::scope(|scope| {
            let server = scope.spawn(|| {
                let mut tap = ReplyTap::new(accept_peer(&listener), fault, |sequence, pixels| {
                    assert_eq!(pixels, expected_frame(sequence));
                    Ok(())
                });
                let mut requests = Vec::new();
                let err =
                    nsdb::serve_runtime_provider_session_with_request_reader(&out, &mut tap, |s| {
                        if s.frames == 2 {
                            assert_eq!(
                                s.read(&mut [0]).unwrap(),
                                0,
                                "retry or terminal request after invalid fence"
                            );
                            return Err("client closed after second completion".into());
                        }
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
                        Ok(msg)
                    })
                    .unwrap_err();
                assert!(
                    err.contains("client closed after second completion"),
                    "{err}"
                );
                assert_eq!(requests, [(0, 1), (1, 3)]);
                assert_eq!(tap.frames, 2);
            });
            let result = bounded(
                Command::new(out.join(&manifest.artifact_binary_name))
                    .args(script.to_arguments().unwrap())
                    .env(yir_runtime_host::PROVIDER_DISPATCH_SOCKET_ENV, &socket)
                    .env_remove(yir_runtime_host::PROVIDER_RESULT_STREAM_ENV),
                &dir.0,
            );
            server.join().unwrap();
            result
        });
        assert_eq!(
            listener.accept().unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
        assert_eq!(
            status
                .code()
                .and_then(NativeProviderTerminal::from_exit_code),
            Some(NativeProviderTerminal::InvalidCompletion),
            "{fault:?}: {log}"
        );
        assert_only_first_frame(&log, accepted[0]);
        assert_eq!(fs::read(&stream).unwrap(), saved);
    }
    fresh_session::verify_after_failure(&dir.0, &out, &baseline);
}
