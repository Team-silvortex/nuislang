//! Park readers before projection or writers after mutation but before delivery.
use super::{DeviceCall, DeviceImage, DeviceInput, HeapBuffer, SharedKind};
use nuis_device_lab::REGISTRATIONS;
use nuis_runtime::device_image::{DeviceEvent, WindowAccess};
use std::{
    collections::BTreeMap, fs, ops::Range, path::PathBuf, sync::mpsc, thread, time::Duration,
};

const TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Read,
    Write,
    Mixed(&'static str),
}

impl Mode {
    fn writes(self, family: &str) -> bool {
        self == Self::Write || matches!(self, Self::Mixed(writer) if writer == family)
    }
}

#[derive(Debug)]
enum Progress {
    Pinned(String, thread::ThreadId, mpsc::Sender<()>),
    Computed(String, bool),
    Published(String),
    Visible(String),
    Failed(String),
    Drained(String),
    Joined,
    Released,
    End,
}

#[path = "tests_mock_device_frames.rs"]
mod frames;
#[path = "tests_mock_device_pipeline.rs"]
mod pipeline;
#[path = "tests_mock_device_pool.rs"]
mod pool;

fn park(tx: &mpsc::Sender<Progress>, family: &str) {
    let (release, wait) = mpsc::channel();
    tx.send(Progress::Pinned(
        family.into(),
        thread::current().id(),
        release,
    ))
    .unwrap();
    wait.recv_timeout(TIMEOUT).expect("window never released");
}

fn progress(event: DeviceEvent<'_>) -> Progress {
    match event {
        DeviceEvent::Computed(name) | DeviceEvent::ComputeFailed(name) => {
            Progress::Computed(name.into(), matches!(event, DeviceEvent::ComputeFailed(_)))
        }
        DeviceEvent::DataCommitted(name) => Progress::Published(name.into()),
        DeviceEvent::Failed(name) => Progress::Failed(name.into()),
        DeviceEvent::Drained(name) => Progress::Drained(name.into()),
        DeviceEvent::CpuJoin => Progress::Joined,
        DeviceEvent::ResourceReleased(SharedKind::Buffer) => Progress::Released,
        DeviceEvent::FrameReleased => Progress::End,
        other => panic!("unexpected resource event: {other:?}"),
    }
}

fn drive_fork(
    rx: &mpsc::Receiver<Progress>,
    coordinator: thread::ThreadId,
    order: [&str; 2],
    failing: Option<&str>,
    mode: Mode,
) {
    let next = || rx.recv_timeout(TIMEOUT).expect("stalled window fork");
    let mut gates = BTreeMap::new();
    for _ in 0..2 {
        let Progress::Pinned(name, id, release) = next() else {
            panic!("publication before both workers were pinned");
        };
        assert_ne!(id, coordinator);
        assert!(gates.insert(name, (id, release)).is_none());
    }
    assert_ne!(gates[order[0]].0, gates[order[1]].0);
    let mut aborted = false;
    for family in order {
        assert!(matches!(rx.try_recv(), Err(mpsc::TryRecvError::Empty)));
        gates.remove(family).unwrap().1.send(()).unwrap();
        let failed = failing == Some(family);
        let computed = next();
        assert!(
            matches!(&computed, Progress::Computed(n, bad) if n == family && *bad == failed),
            "{computed:?}"
        );
        let receipt = next();
        let correct = match &receipt {
            Progress::Drained(n) => aborted && n == family,
            Progress::Failed(n) => !aborted && failed && n == family,
            Progress::Published(n) => !aborted && !failed && n == family,
            _ => false,
        };
        assert!(correct, "{receipt:?}");
        if mode.writes(family) && matches!(receipt, Progress::Published(_)) {
            assert!(matches!(next(), Progress::Visible(name) if name == family));
        }
        aborted |= failed;
    }
    if !aborted {
        assert!(matches!(next(), Progress::Joined));
    }
    assert!(matches!(next(), Progress::Released));
    assert!(matches!(next(), Progress::End));
}

fn gated(
    image: DeviceImage,
    source: &'static [i64],
    mock: Range<usize>,
    delta: Range<usize>,
    first: &str,
    failing: Option<&str>,
    mode: Mode,
) -> Result<Vec<DeviceCall>, String> {
    let buffer = HeapBuffer {
        elements: source.to_vec(),
    };
    let base = buffer.elements.as_ptr() as usize;
    let routes = BTreeMap::from([("mock", mock), ("delta", delta)]);
    let write = mode != Mode::Read;
    let input = match mode {
        Mode::Read => DeviceInput::buffer_windows(buffer, routes.clone()),
        Mode::Write => DeviceInput::buffer_writes(buffer, routes.clone()),
        Mode::Mixed(_) => DeviceInput::buffer_mixed(
            buffer,
            routes.clone().into_iter().map(|(family, range)| {
                let access = if mode.writes(family) {
                    WindowAccess::Write
                } else {
                    WindowAccess::Read
                };
                (family, access, range)
            }),
        ),
    }
    .unwrap();
    let (tx, rx) = mpsc::channel();
    thread::scope(|scope| {
        let coordinator = scope.spawn(move || {
            image.run_inputs_observed([input], move |event| {
                let progress = match event {
                    DeviceEvent::WindowBorrowed {
                        family,
                        start,
                        words,
                    } => {
                        let range = &routes[family];
                        assert_eq!(start, range.start);
                        // A copy of the right numbers at a different address is not a shared window.
                        assert_eq!(words.as_ptr() as usize, base + start * size_of::<i64>());
                        assert_eq!(words, &source[range.clone()]);
                        if !write {
                            park(&tx, family);
                        }
                        assert_eq!(words, &source[range.clone()]);
                        return;
                    }
                    DeviceEvent::Computed(name) | DeviceEvent::ComputeFailed(name) => {
                        if write {
                            park(&tx, name);
                        }
                        progress(event)
                    }
                    DeviceEvent::WindowPublished {
                        family,
                        start,
                        words,
                    } => {
                        assert!(mode.writes(family));
                        let range = &routes[family];
                        assert_eq!((start, words.len()), (range.start, range.len()));
                        assert_eq!(words.as_ptr() as usize, base + start * size_of::<i64>());
                        let sum: i64 = source[range.clone()].iter().sum();
                        let expected = if family == "mock" { sum * 7 } else { 11 - sum };
                        assert!(words.iter().all(|v| *v == expected));
                        Progress::Visible(family.into())
                    }
                    _ => progress(event),
                };
                tx.send(progress).unwrap();
            })
        });
        let second = if first == "mock" { "delta" } else { "mock" };
        drive_fork(
            &rx,
            coordinator.thread().id(),
            [first, second],
            failing,
            mode,
        );
        let result = coordinator.join().unwrap();
        if let Ok(calls) = &result {
            assert_eq!(calls.len(), 1);
            assert_eq!(
                calls[0]
                    .buffer
                    .as_ref()
                    .map(|b| b.elements.as_ptr() as usize),
                write.then_some(base)
            );
        }
        assert!(matches!(
            rx.try_recv(),
            Err(mpsc::TryRecvError::Disconnected)
        ));
        result
    })
}

#[test]
#[ignore = "cross-process fixture: bash scripts/check-mock-device.sh"]
fn replay_device_windows() {
    let dir = PathBuf::from(std::env::var_os("NUIS_DEVICE_PROBE").unwrap());
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    let bytes = fs::read(dir.join("app.nsb")).unwrap();
    let load = || DeviceImage::load(&bytes, REGISTRATIONS).unwrap();
    const SOURCE: &[i64] = &[71, 2, 5, -1, 8, 4, 99];
    for first in ["mock", "delta"] {
        for (left, right, x, y) in [(1..3, 3..6, 7, 11), (1..4, 2..6, 6, 16)] {
            let calls = gated(load(), SOURCE, left, right, first, None, Mode::Read).unwrap();
            let [call] = calls.as_slice() else {
                panic!("expected one call")
            };
            assert_eq!(call.value, x * 7 + (11 - y));
            assert!(call
                .effects
                .contains(&format!("effect mock.bytecode {x} * 7 = {}", x * 7)));
            assert!(call
                .effects
                .contains(&format!("effect delta.bytecode 11 - {y} = {}", 11 - y)));
            assert_eq!(call.effects.len(), 10);
            assert_eq!(call.clock_events.len(), 7);
        }
        // Fail in either window reader or after projection in the device ISA.
        for (source, failed, message) in [
            (
                &[0, i64::MAX, 2, -2, 3, 9][..],
                "mock",
                "device window sum overflow",
            ),
            (
                &[0, 4, 5, 1, i64::MAX, 0][..],
                "delta",
                "device window sum overflow",
            ),
            (
                &[0, i64::MAX, -2, 1, 4, 1][..],
                "mock",
                "scalar program overflow",
            ),
        ] {
            let error =
                gated(load(), source, 1..4, 2..6, first, Some(failed), Mode::Read).unwrap_err();
            assert!(error.contains(message), "{error}");
        }
        let restarted = gated(load(), SOURCE, 1..4, 2..6, first, None, Mode::Read).unwrap();
        assert_eq!(restarted[0].value, 37);
    }

    for routes in [
        vec![("mock", 0..1), ("other", 0..2)],
        vec![("mock", 0..1), ("delta", 1..2), ("other", 0..2)],
    ] {
        let input = DeviceInput::buffer_windows(
            HeapBuffer {
                elements: vec![1, 2],
            },
            routes,
        )
        .unwrap();
        let error = load()
            .run_inputs_observed([input], |_| panic!("invalid routes dispatched"))
            .unwrap_err();
        assert!(error.contains("match all Data readers"), "{error}");
    }
}

#[test]
#[ignore = "cross-process fixture: bash scripts/check-mock-device.sh"]
fn replay_exclusive_windows() {
    let dir = PathBuf::from(std::env::var_os("NUIS_DEVICE_PROBE").unwrap());
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    let bytes = fs::read(dir.join("app.nsb")).unwrap();
    let load = || DeviceImage::load(&bytes, REGISTRATIONS).unwrap();
    const SOURCE: &[i64] = &[71, 2, 5, -1, 8, 4, 99];
    for first in ["mock", "delta"] {
        let calls = gated(load(), SOURCE, 1..3, 3..6, first, None, Mode::Write).unwrap();
        assert_eq!(calls[0].value, 49);
        assert_eq!(
            calls[0].buffer.as_ref().unwrap().elements,
            [71, 49, 49, 0, 0, 0, 99]
        );
        assert_eq!(calls[0].clock_events.len(), 7);
        assert_eq!(calls[0].effects.len(), 10);

        for (source, failed, message) in [
            (
                &[0, i64::MAX, -1, 2, 3, 9][..],
                "mock",
                "scalar program overflow",
            ),
            (
                &[0, 2, 3, i64::MAX, 1, 0][..],
                "delta",
                "device window sum overflow",
            ),
        ] {
            let error =
                gated(load(), source, 1..3, 3..6, first, Some(failed), Mode::Write).unwrap_err();
            assert!(error.contains(message), "{error}");
        }
        // Swap spatial order and leave a gap. No failed call may leak its writes.
        let reopened = gated(load(), SOURCE, 4..6, 1..3, first, None, Mode::Write).unwrap();
        assert_eq!(reopened[0].value, 88);
        assert_eq!(
            reopened[0].buffer.as_ref().unwrap().elements,
            [71, 4, 4, -1, 84, 84, 99]
        );
    }
    let input = DeviceInput::buffer_writes(
        HeapBuffer {
            elements: SOURCE.to_vec(),
        },
        [("mock", 1..3), ("other", 3..5)],
    )
    .unwrap();
    let error = load()
        .run_inputs_observed([input], |_| panic!("invalid writer dispatched"))
        .unwrap_err();
    assert!(error.contains("match all Data readers"), "{error}");
}

#[test]
#[ignore = "cross-process fixture: bash scripts/check-mock-device.sh"]
fn replay_mixed_fork() {
    let dir = PathBuf::from(std::env::var_os("NUIS_DEVICE_PROBE").unwrap());
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    let bytes = fs::read(dir.join("app.nsb")).unwrap();
    let load = || DeviceImage::load(&bytes, REGISTRATIONS).unwrap();
    const SOURCE: &[i64] = &[71, 2, 5, -1, 8, 4, 99];
    for first in ["mock", "delta"] {
        for (writer, expected) in [
            ("mock", [71, 49, 49, -1, 8, 4, 99]),
            ("delta", [71, 2, 5, 0, 0, 0, 99]),
        ] {
            let mode = Mode::Mixed(writer);
            let calls = gated(load(), SOURCE, 1..3, 3..6, first, None, mode).unwrap();
            assert_eq!(calls[0].value, 49);
            assert_eq!(calls[0].buffer.as_ref().unwrap().elements, expected);
            let error = gated(
                load(),
                &[0, i64::MAX, -1, 2, 3, 9],
                1..3,
                3..6,
                first,
                Some("mock"),
                mode,
            )
            .unwrap_err();
            assert!(error.contains("scalar program overflow"), "{error}");
        }
    }
    for (a, b) in [
        (WindowAccess::Read, WindowAccess::Write),
        (WindowAccess::Write, WindowAccess::Read),
    ] {
        let input = DeviceInput::buffer_mixed(
            HeapBuffer {
                elements: SOURCE.to_vec(),
            },
            [("delta", a, 1..4), ("mock", b, 2..6)],
        )
        .unwrap();
        let error = load()
            .run_inputs_observed([input], |_| panic!("unordered overlap dispatched"))
            .unwrap_err();
        assert!(
            error.contains("unordered Buffer read/write overlap"),
            "{error}"
        );
    }
}
