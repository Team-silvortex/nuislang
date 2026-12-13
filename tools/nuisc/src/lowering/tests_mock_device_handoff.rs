//! Reuse one verified Data edge in both access directions. Timestamps alone
//! cannot make the same overlap valid in the independent fork fixture.
use super::{DeviceImage, DeviceInput, HeapBuffer, SharedKind};
use nuis_device_lab::REGISTRATIONS;
use nuis_runtime::device_image::{DeviceEvent::*, WindowAccess::*};
use std::{
    fs,
    path::PathBuf,
    sync::{Arc, Mutex},
};

const SOURCE: &[i64] = &[71, 2, 5, -1, 8, 4, 99];

#[test]
fn dynamic_coefficient_is_bound_to_the_transferred_device_operand() {
    use crate::pipeline::device::compile;
    use nuis_device_lab::scalar::{Program, ScalarDevice};
    let graph = compile(include_str!(
        "../../../../examples/device_window_handoff.ns"
    ))
    .unwrap()
    .graph;
    let fork = compile(super::FORK).unwrap().graph;
    let dynamic = Program::lower(&graph).unwrap().encode().unwrap();
    let fixed = Program::lower(&fork).unwrap().encode().unwrap();
    assert!(ScalarDevice::bind(&graph, &fixed).is_err());
    assert!(ScalarDevice::bind(&fork, &dynamic).is_err());
    let program = Program::decode(&dynamic).unwrap();
    assert_eq!(program.execute(22, 5).unwrap(), 110);
    assert_eq!(program.execute(22, -2).unwrap(), -44);
    assert!(Program::decode(&fixed).unwrap().execute(22, 5).is_err());
}

#[test]
#[ignore = "cross-process fixture: bash scripts/check-mock-device.sh"]
fn replay_ordered_windows() {
    let dir = PathBuf::from(std::env::var_os("NUIS_DEVICE_PROBE").unwrap());
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    let bytes = fs::read(dir.join("app.nsb")).unwrap();
    let replay =
        |source: &[i64],
         delta,
         mock,
         expected: Vec<nuis_runtime::device_image::DeviceEvent<'static>>| {
            let buffer = HeapBuffer {
                elements: source.to_vec(),
            };
            let base = buffer.elements.as_ptr() as usize;
            let input =
                DeviceInput::buffer_mixed(buffer, [("mock", mock, 2..6), ("delta", delta, 1..4)])
                    .unwrap();
            let pending = Arc::new(Mutex::new(expected.into_iter()));
            let observed = pending.clone();
            let result = DeviceImage::load(&bytes, REGISTRATIONS)
                .unwrap()
                .run_inputs_observed([input], move |event| {
                    if let WindowBorrowed { start, words, .. }
                    | WindowPublished { start, words, .. } = event
                    {
                        assert_eq!(words.as_ptr() as usize, base + start * size_of::<i64>());
                    }
                    assert_eq!(Some(event), observed.lock().unwrap().next());
                });
            assert!(pending.lock().unwrap().next().is_none());
            result.map(|mut calls| {
                assert_eq!(calls.len(), 1);
                let call = calls.pop().unwrap();
                assert_eq!(
                    call.buffer.as_ref().unwrap().elements.as_ptr() as usize,
                    base
                );
                assert_eq!(
                    call.clock_events,
                    [
                        "t0001.delta.submit",
                        "t0001.delta.complete",
                        "t0001.delta.data_commit",
                        "t0002.mock.submit",
                        "t0002.mock.complete",
                        "t0002.mock.data_commit",
                    ]
                );
                call
            })
        };
    let first = WindowBorrowed {
        family: "delta",
        start: 1,
        words: &[2, 5, -1],
    };
    let publish = WindowPublished {
        family: "delta",
        start: 1,
        words: &[5, 5, 5],
    };
    let released = ResourceReleased(SharedKind::Buffer);

    // Failure upstream must not even lend the dependent window.
    let error = replay(
        &[71, i64::MIN, 0, 0, 8, 4, 99],
        Write,
        Read,
        vec![
            WindowBorrowed {
                family: "delta",
                start: 1,
                words: &[i64::MIN, 0, 0],
            },
            ComputeFailed("delta"),
            Failed("delta"),
            released,
            FrameReleased,
        ],
    )
    .unwrap_err();
    assert!(error.contains("delta overflow"), "{error}");

    // A failed reader cannot undo or republish a committed writer.
    let error = replay(
        &[71, 2, 5, -1, i64::MAX, 4, 99],
        Write,
        Read,
        vec![
            first,
            Computed("delta"),
            DataCommitted("delta"),
            publish,
            WindowBorrowed {
                family: "mock",
                start: 2,
                words: &[5, 5, i64::MAX, 4],
            },
            ComputeFailed("mock"),
            Failed("mock"),
            released,
            FrameReleased,
        ],
    )
    .unwrap_err();
    assert!(error.contains("window sum overflow"), "{error}");

    let raw = replay(
        SOURCE,
        Write,
        Read,
        vec![
            first,
            Computed("delta"),
            DataCommitted("delta"),
            publish,
            WindowBorrowed {
                family: "mock",
                start: 2,
                words: &[5, 5, 8, 4],
            },
            Computed("mock"),
            DataCommitted("mock"),
            released,
            FrameReleased,
        ],
    )
    .unwrap();
    assert_eq!(raw.value, 113);
    assert_eq!(raw.buffer.unwrap().elements, [71, 5, 5, 5, 8, 4, 99]);

    let war = replay(
        SOURCE,
        Read,
        Write,
        vec![
            first,
            Computed("delta"),
            DataCommitted("delta"),
            WindowBorrowed {
                family: "mock",
                start: 2,
                words: &[5, -1, 8, 4],
            },
            Computed("mock"),
            DataCommitted("mock"),
            WindowPublished {
                family: "mock",
                start: 2,
                words: &[80, 80, 80, 80],
            },
            released,
            FrameReleased,
        ],
    )
    .unwrap();
    assert_eq!(war.value, 83);
    assert_eq!(war.buffer.unwrap().elements, [71, 2, 80, 80, 80, 80, 99]);
}
