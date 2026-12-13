//! Verify the normal source pipeline and byte-only host dispatch.
use super::*;
use nuis_device_lab::delta;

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
    image: nuis_runtime::device_image::DeviceImage,
    inputs: &[i64],
    first: &[&str],
) -> Vec<nuis_runtime::device_image::DeviceCall> {
    use nuis_runtime::device_image::DeviceEvent;
    use std::{sync::mpsc, thread, time::Duration};
    const TIMEOUT: Duration = Duration::from_secs(10);
    #[derive(Debug)]
    enum Progress {
        Held(String, thread::ThreadId, mpsc::Sender<()>),
        Committed(String),
        Joined,
    }

    let (tx, rx) = mpsc::channel();
    let next = || rx.recv_timeout(TIMEOUT).expect("stalled fork");
    thread::scope(|scope| {
        let coordinator = scope.spawn(move || {
            image.run_observed(inputs, move |event| match event {
                DeviceEvent::Computed(family) => {
                    let (release, gate) = mpsc::channel();
                    tx.send(Progress::Held(
                        family.into(),
                        thread::current().id(),
                        release,
                    ))
                    .unwrap();
                    gate.recv_timeout(TIMEOUT)
                        .expect("receipt was never released");
                }
                DeviceEvent::DataCommitted(family) => {
                    tx.send(Progress::Committed(family.into())).unwrap()
                }
                DeviceEvent::CpuJoin => tx.send(Progress::Joined).unwrap(),
            })
        });
        for &fast in first {
            let mut workers = std::collections::BTreeMap::new();
            for _ in 0..2 {
                let Progress::Held(family, id, release) = next() else {
                    panic!("progress before both workers were in flight");
                };
                assert_ne!(coordinator.thread().id(), id);
                assert!(workers.insert(family, (id, release)).is_none());
            }
            assert_ne!(workers["mock"].0, workers["delta"].0);
            let slow = if fast == "mock" { "delta" } else { "mock" };
            for family in [fast, slow] {
                assert!(matches!(rx.try_recv(), Err(mpsc::TryRecvError::Empty)));
                workers.remove(family).unwrap().1.send(()).unwrap();
                let event = next();
                assert!(
                    matches!(&event, Progress::Committed(name) if name == family),
                    "{event:?}"
                );
            }
            assert!(matches!(next(), Progress::Joined));
        }
        let calls = coordinator.join().unwrap().unwrap();
        assert!(matches!(
            rx.try_recv(),
            Err(mpsc::TryRecvError::Disconnected)
        ));
        calls
    })
}

#[test]
#[ignore = "cross-process fixture: bash scripts/check-mock-device.sh"]
fn replay_device_fork() {
    use nuis_device_lab::REGISTRATIONS;
    use nuis_runtime::device_image::DeviceImage;
    let dir = PathBuf::from(std::env::var_os("NUIS_DEVICE_PROBE").unwrap());
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    let bytes = fs::read(dir.join("app.nsb")).unwrap();
    let load = || DeviceImage::load(&bytes, REGISTRATIONS).unwrap();
    let inputs = [6, 6, -2, 0];
    let first = ["mock", "delta", "delta", "mock"];
    let calls = gated_fork(load(), &inputs, &first);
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
    let joined = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let flag = joined.clone();
    let error = load()
        .run_observed(&[i64::MAX, 6], move |event| {
            if event == nuis_runtime::device_image::DeviceEvent::CpuJoin {
                flag.store(true, std::sync::atomic::Ordering::SeqCst);
            }
        })
        .unwrap_err();
    assert!(error.contains("scalar program overflow"));
    assert!(!joined.load(std::sync::atomic::Ordering::SeqCst));
}

#[test]
#[ignore = "cross-process fixture: bash scripts/check-mock-device.sh"]
fn replay_device_chain() {
    use nuis_device_lab::{delta as consumer, scalar, REGISTRATIONS};
    use nuis_runtime::device_image::{DeviceImage, DeviceRegistration};
    let dir = PathBuf::from(std::env::var_os("NUIS_DEVICE_PROBE").unwrap());
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    let bytes = fs::read(dir.join("app.nsb")).unwrap();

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
