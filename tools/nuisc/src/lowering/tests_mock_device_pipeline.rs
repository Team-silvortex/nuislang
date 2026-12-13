//! One writer publishes into the same storage two independent readers pin.
use super::*;
use nuis_runtime::device_image::{DeviceFlow, WindowAccess::*};
use std::collections::BTreeSet;

const PROGRAM: &str = include_str!("../../../../examples/device_window_pipeline.ns");
const WORDS: [i64; 7] = [71, 2, 5, -1, 8, 4, 99];

#[test]
fn pipeline_has_one_parent_and_two_terminal_exports() {
    use crate::pipeline::device::compile;
    use nuis_device_lab::bias::{encode, BiasDevice};
    let graph = compile(PROGRAM).unwrap().graph;
    let flow = DeviceFlow::derive(&graph, ["bias", "mock", "delta"]).unwrap();
    assert!(flow.parents["delta"].is_empty());
    for reader in ["mock", "bias"] {
        assert_eq!(flow.parents[reader], BTreeSet::from(["delta".into()]));
    }
    assert_eq!(flow.returns, BTreeSet::from(["bias".into(), "mock".into()]));
    assert_eq!(flow.input_readers, flow.parents.keys().cloned().collect());
    let mut code = encode(&graph).unwrap();
    BiasDevice::bind(&graph, &code).unwrap();
    *code.last_mut().unwrap() ^= 1;
    assert!(BiasDevice::bind(&graph, &code).is_err());
    for (from, to) in [
        ("value + amount", "value * amount"),
        ("offset(shared, factor)", "offset(shared, reflected)"),
        ("left + right", "left + factor"),
        ("left + right", "right + right"),
    ] {
        assert!(
            compile(&PROGRAM.replace(from, to)).is_err(),
            "{from} -> {to}"
        );
    }
}

fn run(
    image: DeviceImage,
    order: [&str; 2],
    failing: Option<&str>,
) -> Result<Vec<DeviceCall>, String> {
    let mut source = WORDS;
    match failing {
        Some("delta") => source[1..4].copy_from_slice(&[i64::MIN, 0, 0]),
        Some("bias") => source[0] = i64::MAX - 10,
        Some("mock") => source[5] = i64::MAX / 5,
        None => (),
        _ => unreachable!(),
    }
    let mut written = source;
    written[1..4].fill(5);
    let buffer = HeapBuffer {
        elements: source.to_vec(),
    };
    let base = buffer.elements.as_ptr() as usize;
    let input = DeviceInput::buffer_mixed(
        buffer,
        [
            ("mock", Read, 2..6),
            ("delta", Write, 1..4),
            ("bias", Read, 0..3),
        ],
    )
    .unwrap();
    let (tx, rx) = mpsc::channel();
    let next = || rx.recv_timeout(TIMEOUT).expect("stalled pipeline");
    thread::scope(|scope| {
        let coordinator = scope.spawn(move || {
            image.run_inputs_observed([input], move |event| {
                let check = |start: usize, words: &[i64], range: Range<usize>, expected: &[i64]| {
                    assert_eq!(start, range.start);
                    assert_eq!(words.as_ptr() as usize, base + start * size_of::<i64>());
                    assert_eq!(words, &expected[range]);
                };
                let step = match event {
                    DeviceEvent::WindowBorrowed {
                        family,
                        start,
                        words,
                    } => {
                        let (range, expected) = match family {
                            "delta" => (1..4, &source),
                            "mock" => (2..6, &written),
                            "bias" => (0..3, &written),
                            _ => panic!("unexpected reader {family}"),
                        };
                        check(start, words, range.clone(), expected);
                        park(&tx, family);
                        check(start, words, range, expected);
                        return;
                    }
                    DeviceEvent::WindowPublished {
                        family,
                        start,
                        words,
                    } => {
                        assert_eq!(family, "delta");
                        check(start, words, 1..4, &written);
                        Progress::Visible(family.into())
                    }
                    _ => progress(event),
                };
                tx.send(step).unwrap();
            })
        });
        let Progress::Pinned(name, worker, release) = next() else {
            panic!("producer must borrow first");
        };
        assert_eq!(name, "delta");
        assert_ne!(worker, coordinator.thread().id());
        assert!(matches!(rx.try_recv(), Err(mpsc::TryRecvError::Empty)));
        release.send(()).unwrap();
        let failed = failing == Some("delta");
        assert!(matches!(next(), Progress::Computed(n, bad) if n == "delta" && bad == failed));
        if failed {
            assert!(matches!(next(), Progress::Failed(n) if n == "delta"));
            assert!(matches!(next(), Progress::Released));
            assert!(matches!(next(), Progress::End));
        } else {
            assert!(matches!(next(), Progress::Published(n) if n == "delta"));
            assert!(matches!(next(), Progress::Visible(n) if n == "delta"));
            drive_fork(&rx, coordinator.thread().id(), order, failing, Mode::Read);
        }
        let result = coordinator.join().unwrap();
        assert!(matches!(
            rx.try_recv(),
            Err(mpsc::TryRecvError::Disconnected)
        ));
        if let Ok(calls) = &result {
            assert_eq!(calls.len(), 1);
            let call = &calls[0];
            assert_eq!(call.value, 196);
            let output = &call.buffer.as_ref().unwrap().elements;
            assert_eq!(output.as_ptr() as usize, base);
            assert_eq!(output.as_slice(), written);
            let clock = &call.clock_events;
            assert_eq!(clock.len(), 10);
            assert_eq!(
                clock[..3],
                [
                    "t0001.delta.submit",
                    "t0001.delta.complete",
                    "t0001.delta.data_commit"
                ]
            );
            assert!(clock[3..5].contains(&"t0002.bias.submit".to_string()));
            assert!(clock[3..5].contains(&"t0003.mock.submit".to_string()));
            for (i, family) in order.iter().enumerate() {
                let stamp = if *family == "bias" {
                    "t0002.bias"
                } else {
                    "t0003.mock"
                };
                assert_eq!(clock[5 + i * 2], format!("{stamp}.complete"));
                assert_eq!(clock[6 + i * 2], format!("{stamp}.data_commit"));
            }
            assert_eq!(clock[9], "cpu.join.answer");
        }
        result
    })
}

#[test]
#[ignore = "cross-process fixture: bash scripts/check-mock-device.sh"]
fn replay_window_pipeline() {
    let dir = PathBuf::from(std::env::var_os("NUIS_DEVICE_PROBE").unwrap());
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    let bytes = fs::read(dir.join("app.nsb")).unwrap();
    let load = || DeviceImage::load(&bytes, REGISTRATIONS).unwrap();
    let missing = [
        nuis_device_lab::delta::REGISTRATION,
        nuis_device_lab::scalar::REGISTRATION,
    ];
    assert!(DeviceImage::load(&bytes, &missing)
        .err()
        .unwrap()
        .contains("lab.bias-device"));
    let denied = DeviceInput::buffer_mixed(
        HeapBuffer {
            elements: WORDS.to_vec(),
        },
        [
            ("delta", Read, 1..4),
            ("bias", Write, 0..3),
            ("mock", Read, 3..6),
        ],
    )
    .unwrap();
    let error = load()
        .run_inputs_observed([denied], |_| panic!("unregistered writer dispatched"))
        .unwrap_err();
    assert!(
        error.contains("bias does not accept Buffer writes"),
        "{error}"
    );

    let error = run(load(), ["bias", "mock"], Some("delta")).unwrap_err();
    assert!(error.contains("delta overflow"), "{error}");
    for order in [["bias", "mock"], ["mock", "bias"]] {
        for (failed, message) in [
            ("bias", "bias program overflow"),
            ("mock", "scalar program overflow"),
        ] {
            let error = run(load(), order, Some(failed)).unwrap_err();
            assert!(error.contains(message), "{error}");
        }
        run(load(), order, None).unwrap();
    }
}
