use super::terminal_probe::{accept_peer, accepted_states, assert_only_first_frame};
use super::*;
use std::{
    io::{self, Read, Write},
    os::unix::{
        fs::DirBuilderExt,
        net::{UnixListener, UnixStream},
    },
};
use yir_core::{
    native_scalar_session::NativeProviderTerminal, provider_runtime_ipc::Message,
    ProviderPhysicalCompletion,
};

#[path = "fresh_session.rs"]
mod fresh_session;

#[derive(Clone, Copy, Debug)]
enum Fault {
    Malformed,
    Stale,
}

// The production nsdb server flushes each whole IPC message. Intercept a reply
// only after device execution; neither the dispatch nor its pixels are faked.
struct ReplyTap {
    socket: UnixStream,
    pending: Vec<u8>,
    fault: Fault,
    first: Option<ProviderPhysicalCompletion>,
    frames: usize,
}

impl Read for ReplyTap {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.socket.read(buf)
    }
}

impl Write for ReplyTap {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.pending.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        let mut bytes = std::mem::take(&mut self.pending);
        let mut input = bytes.as_slice();
        let message = Message::read_from(&mut input).unwrap();
        assert!(input.is_empty());
        if let Message::Frame(mut frame) = message {
            assert_eq!(frame.sequence, self.frames);
            assert!(self.frames < 2);
            assert_eq!(frame.payload, expected_frame(self.frames));
            let fence = ProviderPhysicalCompletion::parse(&frame.completion_wire).unwrap();
            if let Some(first) = &self.first {
                assert!(fence.source_clock > first.source_clock);
                match self.fault {
                    Fault::Malformed => {
                        // Damage only the fence contract tag, not the framing,
                        // payload hash or byte count. Deliver the entire reply.
                        let at = bytes
                            .windows(frame.completion_wire.len())
                            .position(|s| s == frame.completion_wire.as_bytes())
                            .unwrap();
                        bytes[at] = b'!';
                    }
                    Fault::Stale => {
                        frame.completion_wire = first.to_wire();
                        bytes.clear();
                        Message::Frame(frame).write_to(&mut bytes).unwrap();
                    }
                }
            } else {
                self.first = Some(fence);
            }
            self.frames += 1;
        }
        self.socket.write_all(&bytes)?;
        self.socket.flush()
    }
}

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
                let mut tap = ReplyTap {
                    socket: accept_peer(&listener),
                    pending: Vec::new(),
                    fault,
                    first: None,
                    frames: 0,
                };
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
