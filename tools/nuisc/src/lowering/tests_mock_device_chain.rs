//! Verify the normal source pipeline and byte-only host dispatch.
use super::*;
use nuis_device_lab::delta;
use nuis_runtime::device_image::{DeviceCall, DeviceImage, DeviceInput, HeapBuffer, SharedKind};

#[path = "tests_mock_device_handoff.rs"]
mod handoff;
#[path = "tests_mock_device_windows.rs"]
mod windows;

pub(super) const CHAIN: &str = include_str!("../../../../examples/device_chain.ns");
pub(super) const FORK: &str = include_str!("../../../../examples/device_fork_join.ns");

#[test]
fn fork_requires_both_exports_and_explicit_data_inputs() {
    use crate::pipeline::device::compile;
    let program = compile(FORK).unwrap();
    let graph = &program.graph;
    let flow = |g: &YirModule| nuis_runtime::device_image::DeviceFlow::derive(g, ["mock", "delta"]);
    let schedule = flow(graph).unwrap();
    assert!(schedule.parents.values().all(BTreeSet::is_empty));
    assert_eq!(schedule.returns.len(), 2);
    assert_eq!(schedule.input_readers, schedule.returns);
    let parameters = &graph.functions[0].parameters;
    let view = yir_core::SharedWord::bytes(vec![6], 0).unwrap();
    assert!(yir_exec::FunctionSession::validate_arguments(
        parameters,
        &[yir_core::Value::SharedWord(view)]
    )
    .is_err());
    let unshared = compile(&FORK.replace("reflect(shared)", "reflect(factor)")).unwrap();
    assert_eq!(
        flow(&unshared.graph).unwrap().input_readers,
        BTreeSet::from(["mock".into()])
    );
    for (from, to) in [
        ("left + right", "left + left"),
        ("left + right", "right + 3"),
        ("left + right", "product + right"),
        ("reflect(shared)", "reflect(sample)"),
        ("scale(shared, factor)", "scale(sample, factor)"),
    ] {
        assert!(compile(&FORK.replace(from, to)).is_err(), "{from} -> {to}");
    }
    for (index, edge) in graph.edges.iter().enumerate() {
        if edge.kind != yir_core::EdgeKind::CrossDomainExchange {
            continue;
        }
        let mut broken = graph.clone();
        broken.edges[index].kind = yir_core::EdgeKind::Dep;
        assert!(flow(&broken).is_err(), "{edge:?}");
    }
}

#[test]
fn source_profile_requires_imports_and_data_exchange() {
    for (from, to) in [
        ("mod delta DeltaDevice", "mod unknown DeltaDevice"),
        (
            "use mock ScalarDevice;",
            "use mock ScalarDevice; use mock ScalarDevice;",
        ),
        ("use delta DeltaDevice;", ""),
        ("reflect(returned)", "reflect(product)"),
        ("return 11 - value;", "return value - 11;"),
        ("pub fn scale", "fn scale"),
        (
            "let reflected = reflect(returned);",
            "let twice = reflect(returned); let reflected = reflect(returned);",
        ),
    ] {
        assert!(
            crate::pipeline::device::compile(&CHAIN.replace(from, to)).is_err(),
            "{from}"
        );
    }
    assert!(crate::frontend::parse_nuis_ast(CHAIN).is_err());
}

#[test]
fn source_result_tracks_the_final_export_not_a_reserved_local_name() {
    use crate::pipeline::device::compile;
    let renamed = CHAIN
        .replace("adjusted", "answer")
        .replace("returned", "answer__bias");
    let program = compile(&renamed).unwrap();
    for device in &program.devices {
        device.package(&program.graph).unwrap();
    }

    let premature = CHAIN
        .replace("let reflected", "let early = returned + 3; let reflected")
        .replace("return adjusted + 3;", "return early;");
    let err = compile(&premature).err().unwrap();
    assert!(err.contains("last device export"), "{err}");
}

pub(super) fn emit(root: &Path, source: &str) {
    use crate::pipeline::device;
    let program = device::compile(source).unwrap();
    fs::create_dir(root).unwrap();
    device::write_inputs(root, "device_chain.ns", &program).unwrap();
}

#[test]
fn independent_devices_cannot_substitute_for_each_other() {
    let program = crate::pipeline::device::compile(CHAIN).unwrap();
    let graph = program.graph;
    let device = program
        .devices
        .iter()
        .find(|d| d.manifest.domain_family == "delta")
        .unwrap();
    let bind_delta = |graph: &YirModule, bytes: &[u8]| {
        let binary = nustar_binary::decode(bytes, Path::new("delta.nustar"))?;
        if binary.manifest != device.manifest || binary.implementation_format != delta::FORMAT {
            return Err("unexpected delta implementation".to_string());
        }
        delta::DeltaDevice::bind(graph, &binary.implementation_blob)
    };
    let scalar = package(&graph);
    let accumulator = device.package(&graph).unwrap();
    assert!(scalar_device(&graph, &accumulator).is_err());
    assert!(bind_delta(&graph, &scalar).is_err());
    let mut registry = host_registry().unwrap();
    registry.register(bind_delta(&graph, &accumulator).unwrap());
    assert!(yir_verify::verify_module_with_registry(&graph, &registry).is_err());
    assert!(bind(&graph, &scalar).is_err());
    registry.register(scalar_device(&graph, &scalar).unwrap());
    yir_verify::verify_module_with_registry(&graph, &registry).unwrap();
    let mut changed = graph.clone();
    changed
        .nodes
        .iter_mut()
        .find(|n| n.name == "reflected")
        .unwrap()
        .op
        .args[1] = "12".into();
    assert_eq!(package(&changed), scalar);
    assert_ne!(device.package(&changed).unwrap(), accumulator);
    assert!(bind_delta(&changed, &accumulator).is_err());
    assert!(yir_verify::default_registry().lookup("delta").is_none());
}

// Park both workers *after* bytecode execution and release their receipts one
// at a time. A serialized implementation times out at the second Computed.
fn gated_fork(
    image: DeviceImage,
    inputs: &[i64],
    first: &[&str],
) -> Result<Vec<DeviceCall>, String> {
    gated_inputs(image, inputs, first, None)
}

fn gated_inputs(
    image: DeviceImage,
    inputs: &[i64],
    first: &[&str],
    kind: Option<SharedKind>,
) -> Result<Vec<DeviceCall>, String> {
    use nuis_runtime::device_image::DeviceEvent;
    use std::{sync::mpsc, thread, time::Duration};
    const TIMEOUT: Duration = Duration::from_secs(10);
    #[derive(Debug)]
    enum Progress {
        Read(String, thread::ThreadId, SharedKind, usize, i64),
        Held(String, thread::ThreadId, mpsc::Sender<()>, bool),
        Committed(String),
        Failed(String),
        Drained(String),
        Joined,
        Freed(SharedKind),
        Released,
    }

    let (tx, rx) = mpsc::channel();
    let next = || rx.recv_timeout(TIMEOUT).expect("stalled fork");
    thread::scope(|scope| {
        let coordinator = scope.spawn(move || {
            let arguments = inputs.iter().map(|&value| match kind {
                Some(SharedKind::Buffer) => DeviceInput::buffer(
                    HeapBuffer {
                        elements: vec![31, value, -17],
                    },
                    1,
                )
                .unwrap(),
                Some(SharedKind::Bytes) => DeviceInput::bytes(vec![42, value, 83], 1).unwrap(),
                None => DeviceInput::scalar(value),
            });
            image.run_inputs_observed(arguments, move |event| match event {
                DeviceEvent::WindowBorrowed { .. } | DeviceEvent::WindowPublished { .. } => {
                    panic!("unexpected window on word input")
                }
                DeviceEvent::SharedRead {
                    family,
                    kind,
                    index,
                    value,
                } => {
                    tx.send(Progress::Read(
                        family.into(),
                        thread::current().id(),
                        kind,
                        index,
                        value,
                    ))
                    .unwrap();
                }
                DeviceEvent::Computed(family) | DeviceEvent::ComputeFailed(family) => {
                    let (release, gate) = mpsc::channel();
                    tx.send(Progress::Held(
                        family.into(),
                        thread::current().id(),
                        release,
                        matches!(event, DeviceEvent::ComputeFailed(_)),
                    ))
                    .unwrap();
                    gate.recv_timeout(TIMEOUT)
                        .expect("receipt was never released");
                }
                DeviceEvent::DataCommitted(family) => {
                    tx.send(Progress::Committed(family.into())).unwrap()
                }
                DeviceEvent::CpuJoin => tx.send(Progress::Joined).unwrap(),
                DeviceEvent::Failed(family) => tx.send(Progress::Failed(family.into())).unwrap(),
                DeviceEvent::Drained(family) => tx.send(Progress::Drained(family.into())).unwrap(),
                DeviceEvent::ResourceReleased(kind) => tx.send(Progress::Freed(kind)).unwrap(),
                DeviceEvent::FrameReleased => tx.send(Progress::Released).unwrap(),
            })
        });
        for (&fast, &input) in first.iter().zip(inputs) {
            let mut workers = std::collections::BTreeMap::new();
            let mut readers = std::collections::BTreeMap::new();
            while workers.len() < 2 {
                let event = next();
                if let Progress::Read(family, id, actual, index, value) = event {
                    assert_eq!((Some(actual), index, value), (kind, 1, input));
                    assert!(readers.insert(family, id).is_none());
                    continue;
                }
                let Progress::Held(family, id, release, failed) = event else {
                    panic!("progress before both workers were in flight: {event:?}");
                };
                assert_eq!(readers.get(&family).copied(), kind.map(|_| id));
                assert_eq!(failed, input == i64::MAX && family == "mock");
                assert_ne!(coordinator.thread().id(), id);
                assert!(workers.insert(family, (id, release)).is_none());
            }
            assert_ne!(workers["mock"].0, workers["delta"].0);
            let slow = if fast == "mock" { "delta" } else { "mock" };
            let mut aborted = false;
            for family in [fast, slow] {
                assert!(matches!(rx.try_recv(), Err(mpsc::TryRecvError::Empty)));
                workers.remove(family).unwrap().1.send(()).unwrap();
                let event = next();
                if aborted {
                    assert!(
                        matches!(&event, Progress::Drained(name) if name == family),
                        "{event:?}"
                    );
                } else if input == i64::MAX && family == "mock" {
                    assert!(
                        matches!(&event, Progress::Failed(name) if name == family),
                        "{event:?}"
                    );
                    aborted = true;
                } else {
                    assert!(
                        matches!(&event, Progress::Committed(name) if name == family),
                        "{event:?}"
                    );
                }
            }
            if !aborted {
                assert!(matches!(next(), Progress::Joined));
            }
            if let Some(expected) = kind {
                assert!(matches!(next(), Progress::Freed(actual) if actual == expected));
            }
            assert!(matches!(next(), Progress::Released));
            if aborted {
                break;
            }
        }
        let calls = coordinator.join().unwrap();
        assert!(matches!(
            rx.try_recv(),
            Err(mpsc::TryRecvError::Disconnected)
        ));
        calls
    })
}

fn replay_cpu_snapshot(image: DeviceImage) {
    use yir_core::{ExecutionState, Node, Operation, Resource, ResourceKind};

    let registry = host_registry().unwrap();
    let mut state = ExecutionState::default();
    let address = state.alloc_heap_buffer(3, 99);
    state.write_heap_buffer_at(Some(address), 1, 6).unwrap();
    state.bind_value("source", Value::Pointer(Some(address)));
    let cpu = Resource {
        name: "cpu0".into(),
        kind: ResourceKind::parse("cpu.host"),
    };
    let copy = Node {
        name: "snapshot".into(),
        resource: cpu.name.clone(),
        op: Operation::parse("cpu.copy_buffer_owned", vec!["source".into()]).unwrap(),
    };
    let Value::OwnedBytes(snapshot) = registry
        .lookup("cpu")
        .unwrap()
        .execute(&copy, &cpu, &mut state)
        .unwrap()
    else {
        panic!("expected an owned Bytes snapshot");
    };
    // Retire the modified Buffer first. Its original snapshot must still
    // deliver the old word, even with the CPU heap gone.
    state.write_heap_buffer_at(Some(address), 1, -2).unwrap();
    let buffer = state.buffers.remove(&address).unwrap();
    drop(state);
    let calls = image
        .run_inputs([
            DeviceInput::buffer(buffer, 1).unwrap(),
            DeviceInput::bytes(snapshot, 1).unwrap(),
        ])
        .unwrap();
    assert_eq!(calls.iter().map(|c| c.value).collect::<Vec<_>>(), [-1, 47]);
}

#[test]
#[ignore = "cross-process fixture: bash scripts/check-mock-device.sh"]
fn replay_shared_device_fork() {
    let dir = PathBuf::from(std::env::var_os("NUIS_DEVICE_PROBE").unwrap());
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    let bytes = fs::read(dir.join("app.nsb")).unwrap();
    let load = || DeviceImage::load(&bytes, nuis_device_lab::REGISTRATIONS).unwrap();
    replay_cpu_snapshot(load());
    for kind in [SharedKind::Buffer, SharedKind::Bytes] {
        let calls = gated_inputs(load(), &[6, -2], &["mock", "delta"], Some(kind)).unwrap();
        assert_eq!(calls.iter().map(|c| c.value).collect::<Vec<_>>(), [47, -1]);
        for call in calls {
            let view = format!("shared[{kind:?}:1]");
            // Data carries the immutable projection, not a precomputed scalar.
            assert_eq!(call.effects.iter().filter(|e| e.contains(&view)).count(), 2);
            assert_eq!(call.effects.len(), 10);
            assert_eq!(call.clock_events.len(), 7);
        }
        for fast in ["mock", "delta"] {
            let error =
                gated_inputs(load(), &[6, i64::MAX, 9], &["delta", fast], Some(kind)).unwrap_err();
            assert!(error.contains("scalar program overflow"), "{error}");
            let reopened = gated_inputs(load(), &[9], &["mock"], Some(kind)).unwrap();
            assert_eq!(reopened[0].value, 65);
        }
    }
}

#[test]
#[ignore = "cross-process fixture: bash scripts/check-mock-device.sh"]
fn replay_device_fork() {
    use nuis_device_lab::REGISTRATIONS;
    let dir = PathBuf::from(std::env::var_os("NUIS_DEVICE_PROBE").unwrap());
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    let bytes = fs::read(dir.join("app.nsb")).unwrap();
    let load = || DeviceImage::load(&bytes, REGISTRATIONS).unwrap();
    let inputs = [6, 6, -2, 0];
    let first = ["mock", "delta", "delta", "mock"];
    let calls = gated_fork(load(), &inputs, &first).unwrap();
    assert_eq!(calls.len(), inputs.len());
    for (i, (call, x)) in calls.iter().zip(inputs).enumerate() {
        let (product, difference) = (x * 7, 11 - x);
        assert_eq!(call.value, product + difference);
        let mock_first = first[i] == "mock";
        let (a, b) = if mock_first {
            ("t0002.mock", "t0001.delta")
        } else {
            ("t0001.delta", "t0002.mock")
        };
        assert_eq!(
            call.clock_events,
            [
                "t0001.delta.submit".to_string(),
                "t0002.mock.submit".to_string(),
                format!("{a}.complete"),
                format!("{a}.data_commit"),
                format!("{b}.complete"),
                format!("{b}.data_commit"),
                "cpu.join.answer".to_string()
            ]
        );
        let mut expected = vec![
            format!("effect mock.bytecode {x} * 7 = {product}"),
            format!("effect delta.bytecode 11 - {x} = {difference}"),
        ];
        for value in [x, 7, product, difference] {
            expected.push(format!(
                "effect data.output_pipe @fabric0 [data.fabric]: pipe[output {value}]"
            ));
            expected.push(format!(
                "effect data.input_pipe @fabric0 [data.fabric]: {value}"
            ));
        }
        let ops = call
            .effects
            .iter()
            .filter(|s| s.contains(".bytecode"))
            .collect::<Vec<_>>();
        let index = usize::from(!mock_first);
        assert_eq!(ops, [&expected[index], &expected[1 - index]]);
        let mut actual = call.effects.clone();
        actual.sort();
        expected.sort();
        assert_eq!(actual, expected);
    }
    // MIN overflows both independent operations, so either failure may arrive first.
    let error = load().run(&[i64::MIN, 6]).unwrap_err();
    assert!(
        error.contains("delta overflow") || error.contains("scalar program overflow"),
        "{error}"
    );
    // A failed second invocation must stop the batch. In the first case
    // delta has already committed; in the second its receipt is drain-only.
    for fast in ["delta", "mock"] {
        let error = gated_fork(load(), &[6, i64::MAX, 9], &["mock", fast]).unwrap_err();
        assert!(error.contains("scalar program overflow"), "{error}");
        let reopened = gated_fork(load(), &[9], &["delta"]).unwrap();
        assert_eq!(reopened.len(), 1);
        assert_eq!(reopened[0].value, 65);
        assert_eq!(reopened[0].clock_events.len(), 7);
        assert_eq!(reopened[0].effects.len(), 10);
    }
}

#[test]
#[ignore = "cross-process fixture: bash scripts/check-mock-device.sh"]
fn replay_device_chain() {
    use nuis_device_lab::{delta as consumer, scalar, REGISTRATIONS};
    use nuis_runtime::device_image::DeviceRegistration;
    let dir = PathBuf::from(std::env::var_os("NUIS_DEVICE_PROBE").unwrap());
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    let bytes = fs::read(dir.join("app.nsb")).unwrap();

    let chain = DeviceImage::load(&bytes, REGISTRATIONS).unwrap();
    let error = chain
        .run_inputs_observed([DeviceInput::bytes(vec![42], 0).unwrap()], |_| {
            panic!("a chain must refuse shared inputs before submission")
        })
        .unwrap_err();
    assert!(error.contains("independent Data readers"), "{error}");

    for incomplete in [&[scalar::REGISTRATION], &[consumer::REGISTRATION]] {
        assert!(DeviceImage::load(&bytes, incomplete)
            .err()
            .unwrap()
            .contains("unregistered package"));
    }
    let duplicate = [
        scalar::REGISTRATION,
        consumer::REGISTRATION,
        scalar::REGISTRATION,
    ];
    assert!(DeviceImage::load(&bytes, &duplicate)
        .err()
        .unwrap()
        .contains("ambiguous package"));
    let wrong = [
        DeviceRegistration {
            implementation_format: consumer::FORMAT,
            ..scalar::REGISTRATION
        },
        consumer::REGISTRATION,
    ];
    assert!(DeviceImage::load(&bytes, &wrong)
        .err()
        .unwrap()
        .contains("registration mismatch"));

    // Neither provider lookup nor submission order may depend on catalog order.
    let reversed = [consumer::REGISTRATION, scalar::REGISTRATION];
    let run = |catalog| {
        DeviceImage::load(&bytes, catalog)
            .unwrap()
            .run(&[6, -2, 0])
            .unwrap()
    };
    let calls = run(&reversed);
    assert_eq!(calls, run(REGISTRATIONS));
    assert_eq!(calls.len(), 3);
    for (call, sample) in calls.iter().zip([6, -2, 0]) {
        let product = sample * 7;
        let diff = 11 - product;
        assert_eq!(call.value, diff + 3);
        let events = &call.effects;
        assert_eq!(events.len(), 8, "{events:?}");
        for (index, value) in [(0, 7), (3, product), (6, diff)] {
            assert_eq!(
                events[index],
                format!("effect data.output_pipe @fabric0 [data.fabric]: pipe[output {value}]")
            );
            assert_eq!(
                events[index + 1],
                format!("effect data.input_pipe @fabric0 [data.fabric]: {value}")
            );
        }
        assert_eq!(
            events[2],
            format!("effect mock.bytecode {sample} * 7 = {product}")
        );
        assert_eq!(
            events[5],
            format!("effect delta.bytecode 11 - {product} = {diff}")
        );
        assert_eq!(
            call.clock_events,
            [
                "t0001.mock.submit",
                "t0001.mock.complete",
                "t0001.mock.data_commit",
                "t0002.delta.submit",
                "t0002.delta.complete",
                "t0002.delta.data_commit",
            ]
        );
    }

    for (input, message) in [
        (i64::MAX, "scalar program overflow"),
        (i64::MIN / 7, "delta overflow"),
    ] {
        let err = DeviceImage::load(&bytes, REGISTRATIONS)
            .unwrap()
            .run(&[6, input, 0])
            .unwrap_err();
        assert!(err.contains(message), "{err}");
    }
}
