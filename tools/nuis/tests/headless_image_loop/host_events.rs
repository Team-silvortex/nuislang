use super::*;
use std::{
    io::{BufReader, Write},
    os::unix::fs::DirBuilderExt,
    process::Child,
    sync::mpsc,
};
use yir_runtime_host::{
    native_event_reply::NativeEventReplyReader, ApplicationPumpOperation as Op,
};

#[path = "host_input_loss.rs"]
mod host_input_loss;

struct HostChild(Child);
impl Drop for HostChild {
    fn drop(&mut self) {
        drop(self.0.stdin.take());
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn build(label: &str) -> (Artifacts, PathBuf) {
    let dir = Artifacts(std::env::temp_dir().join(format!("ns-{label}-{}", std::process::id())));
    fs::DirBuilder::new().mode(0o700).create(&dir.0).unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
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
    (dir, out)
}

fn launcher(out: &Path) -> Command {
    let mut cmd = frontdoor();
    cmd.arg("run-artifact").arg(out).arg("--native-session");
    cmd
}

#[test]
fn host_selects_each_native_event_after_observing_state_and_rgba() {
    let (dir, out) = build("events");
    let err = dir.0.join("provider.stderr");
    let (status, count) = drive(launcher(&out), &err, None);
    assert!(status.success(), "{}", fs::read_to_string(err).unwrap());
    assert_eq!(count, Some(2));
}

#[test]
fn marker_edits_change_only_the_window_parameter_until_a_redraw() {
    let (dir, out) = build("marker");
    let mut script = script();
    script.events = [
        vec![0, 0],
        vec![1, 77],
        vec![1, 65],
        vec![1, 32],
        vec![1, 32],
        vec![1, 109],
        vec![1, 32],
    ]
    .into();
    let args = script.to_arguments().unwrap();
    let (status, _, log) = bounded(launcher(&out).args(&args[1..]), &dir.0);
    assert!(status.success(), "{log}");
    let states: Vec<_> = log
        .lines()
        .filter_map(|s| s.strip_prefix("nuis: native_session_state=event:"))
        .collect();
    assert_eq!(states.len(), 7, "{log}");
    let green = ", marker_word: 4278255360}";
    let white = ", marker_word: 4294967295}";
    for (before, after, from, to) in [(0, 1, green, white), (4, 5, white, green)] {
        assert_eq!(
            states[before].strip_suffix(from).unwrap(),
            states[after].strip_suffix(to).unwrap()
        );
    }
    assert_eq!(
        states[1], states[2],
        "ignored key must preserve the entire State"
    );
    for (i, (phase, black)) in [(0, false), (1, true), (0, true), (1, false)]
        .into_iter()
        .enumerate()
    {
        let mut expected = expected_frame(phase);
        if black {
            for y in 0..5 {
                for x in 0..20 {
                    let pixel = (y * 160 + x) * 4;
                    expected[pixel..pixel + 3].fill(0);
                }
            }
        }
        assert_eq!(
            fs::read(out.join(format!("nuis.runtime.provider-result.{i:04}.bin"))).unwrap(),
            expected
        );
    }
    assert_eq!(log.matches("nuis: native_session_draw_event=").count(), 4);
}

// Some(tail) drops stdin immediately after the first acknowledged frame,
// leaving stdout open to detect any unsolicited frame, event or close.
fn drive(mut cmd: Command, err: &Path, tail: Option<&[u8]>) -> (ExitStatus, Option<usize>) {
    let mut child = HostChild(
        cmd.args(["window", "--open-args", "160,120", "--event-input", "stdin"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(fs::File::create(err).unwrap())
            .spawn()
            .unwrap(),
    );
    let stdout = child.0.stdout.take().unwrap();
    let (tx, rx) = mpsc::channel();
    let (request, expected) = mpsc::channel();
    let reader = thread::spawn(move || {
        let mut output = NativeEventReplyReader::new(BufReader::new(stdout));
        for role in expected {
            tx.send(output.read_reply(role).unwrap()).unwrap();
        }
        let mut invocations = None;
        output
            .read_end(|line| {
                if let Some(n) = line
                    .trim()
                    .strip_prefix("native_draw_provider_invocations: ")
                {
                    invocations = Some(n.parse::<usize>().unwrap());
                }
            })
            .unwrap();
        invocations
    });
    let receive = |role| {
        request.send(role).unwrap();
        let reply = rx
            .recv_timeout(Duration::from_secs(120))
            .unwrap_or_else(|e| {
                panic!(
                    "waiting for {role:?}: {e}\n{}",
                    fs::read_to_string(&err).unwrap()
                )
            });
        assert_eq!(reply.operation, role);
        (
            reply.state,
            reply
                .frames
                .into_iter()
                .map(|frame| {
                    assert_eq!((frame.width, frame.height), (160, 120));
                    frame.rgba8.unwrap()
                })
                .collect::<Vec<_>>(),
        )
    };
    let (initial, frames) = receive(Op::Open);
    assert!(frames.is_empty());
    let input = child.0.stdin.as_mut().unwrap();
    writeln!(input, "event 9,0").unwrap();
    assert_eq!(receive(Op::Event), (initial, Vec::new()));
    writeln!(input, "event 1,32").unwrap();
    let (state, frames) = receive(Op::Event);
    assert!(state.contains("last_completion_tick: 2,"));
    assert_eq!(frames, [expected_frame(0)]);
    if let Some(tail) = tail {
        input.write_all(tail).unwrap();
    } else {
        // The second draw is chosen by the host using the first returned pixel.
        let kind = if frames[0][0..3] == [255, 0, 255] {
            1
        } else {
            9
        };
        writeln!(input, "event {kind},32").unwrap();
        let (state, frames) = receive(Op::Event);
        assert!(state.contains("last_completion_tick: 4,"));
        assert_eq!(frames, [expected_frame(1)]);
        writeln!(input, "close 1,0").unwrap();
        assert!(receive(Op::Close).1.is_empty());
    }
    drop(child.0.stdin.take());
    drop(request);
    let deadline = Instant::now() + Duration::from_secs(120);
    let status = loop {
        if let Some(status) = child.0.try_wait().unwrap() {
            break status;
        }
        assert!(Instant::now() < deadline, "provider did not Finish");
        thread::sleep(Duration::from_millis(10));
    };
    let count = reader.join().unwrap();
    assert!(
        matches!(rx.try_recv(), Err(mpsc::TryRecvError::Disconnected)),
        "unexpected callback after terminal input"
    );
    (status, count)
}
