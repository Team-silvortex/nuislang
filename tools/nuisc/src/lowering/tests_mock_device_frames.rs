//! Force a younger frame past a stalled reader. No sleeps or scheduler guesses.
use super::*;
use nuis_runtime::device_image::{FrameEvent, WindowAccess::*, MAX_FRAMES_IN_FLIGHT};
use std::sync::{Arc, Mutex};

#[derive(Debug)]
enum Step {
    Gate(usize, mpsc::Sender<()>),
    Ready(usize),
    Failed(usize),
    Delivered(usize),
}

#[derive(Clone, Copy, Default)]
struct Proof {
    base: usize,
    source: [i64; 7],
    written: [i64; 7],
    borrows: usize,
    publications: usize,
    joins: usize,
    released: usize,
    frames: usize,
}

impl Proof {
    fn input(&mut self, index: usize, fail: bool) -> DeviceInput {
        let i = index as i64;
        self.source = [71, 2, 5, i - 1, 8, 4, 99 - i];
        if fail {
            self.source[5] = i64::MAX / 2;
        }
        self.written = self.source;
        self.written[1..4].fill(5 - i);
        let buffer = HeapBuffer {
            elements: self.source.to_vec(),
        };
        self.base = buffer.elements.as_ptr() as usize;
        DeviceInput::buffer_mixed(
            buffer,
            [
                ("mock", Read, 2..6),
                ("bias", Read, 0..3),
                ("delta", Write, 1..4),
            ],
        )
        .unwrap()
    }

    fn check(&self, family: &str, start: usize, words: &[i64], publish: bool) {
        let range = match family {
            "delta" => 1..4,
            "mock" => 2..6,
            "bias" => 0..3,
            _ => panic!("unexpected window: {family}"),
        };
        assert_eq!(start, range.start);
        assert_eq!(
            words.as_ptr() as usize,
            self.base + start * size_of::<i64>()
        );
        let expected = if family == "delta" && !publish {
            self.source
        } else {
            self.written
        };
        assert_eq!(words, &expected[range]);
    }

    fn observe(&mut self, event: DeviceEvent<'_>) {
        assert_eq!(self.frames, 0, "event after frame release");
        match event {
            DeviceEvent::WindowBorrowed {
                family,
                start,
                words,
            } => {
                assert_eq!(self.publications, usize::from(family != "delta"));
                self.check(family, start, words, false);
                self.borrows += 1;
            }
            DeviceEvent::WindowPublished {
                family,
                start,
                words,
            } => {
                assert_eq!(family, "delta");
                self.check(family, start, words, true);
                self.publications += 1;
            }
            DeviceEvent::CpuJoin => self.joins += 1,
            DeviceEvent::ResourceReleased(SharedKind::Buffer) => self.released += 1,
            DeviceEvent::FrameReleased => {
                assert_eq!(self.released, 1);
                self.frames += 1;
            }
            _ => (),
        }
    }

    fn returned(&self, index: usize, call: &DeviceCall) {
        assert_eq!(self.frames, 1);
        assert_eq!(call.value, [196, 163, 134, 109, 88][index]);
        let output = &call.buffer.as_ref().unwrap().elements;
        assert_eq!(output.as_ptr() as usize, self.base);
        assert_eq!(output.as_slice(), self.written);
        assert_eq!(call.clock_events.len(), 10);
        assert_eq!(call.clock_events.last().unwrap(), "cpu.join.answer");
        assert_eq!(call.effects.len(), 11);
    }
}

fn exercise(image: DeviceImage, failed: Option<usize>, sink_fails: bool) {
    let proofs = Arc::new(Mutex::new([Proof::default(); 5]));
    let (tx, rx) = mpsc::channel();
    let next = || rx.recv_timeout(TIMEOUT).expect("stalled frame pipeline");
    let paused = |first: usize| {
        let mut gates = BTreeMap::new();
        for _ in 0..2 {
            let step = next();
            let Step::Gate(i, resume) = step else {
                panic!("expected concurrent frames: {step:?}")
            };
            assert!(gates.insert(i, resume).is_none());
        }
        let proof = proofs.lock().unwrap();
        assert_ne!(proof[first].base, proof[first + 1].base);
        assert_eq!(proof[first].released + proof[first + 1].released, 0);
        [
            gates.remove(&first).unwrap(),
            gates.remove(&(first + 1)).unwrap(),
        ]
    };
    let mut admitted = Vec::new();
    let mut delivered = Vec::new();
    let result = thread::scope(|scope| {
        let run = scope.spawn(|| {
            let inputs = (0..5).map(|i| {
                admitted.push(i);
                proofs.lock().unwrap()[i].input(i, failed == Some(i))
            });
            let events = tx.clone();
            let state = proofs.clone();
            image.run_frames_observed(
                inputs,
                2,
                move |i, event| {
                    let step = match event {
                        FrameEvent::Ready => Step::Ready(i),
                        FrameEvent::Failed => Step::Failed(i),
                        FrameEvent::Device(event) => {
                            state.lock().unwrap()[i].observe(event);
                            if let DeviceEvent::WindowBorrowed {
                                family,
                                start,
                                words,
                            } = event
                            {
                                if matches!((i, family), (0 | 2, "mock") | (1 | 3, "delta")) {
                                    let (resume, wait) = mpsc::channel();
                                    events.send(Step::Gate(i, resume)).unwrap();
                                    wait.recv_timeout(TIMEOUT).expect("reader never resumed");
                                    state.lock().unwrap()[i].check(family, start, words, false);
                                }
                            }
                            return;
                        }
                    };
                    events.send(step).unwrap();
                },
                |i, call| {
                    proofs.lock().unwrap()[i].returned(i, &call);
                    delivered.push(i);
                    tx.send(Step::Delivered(i)).unwrap();
                    if sink_fails {
                        Err("sink closed".into())
                    } else {
                        Ok(())
                    }
                },
            )
        });
        let [old, young] = paused(0);
        young.send(()).unwrap();
        if failed == Some(1) {
            assert!(matches!(next(), Step::Failed(1)));
        } else {
            assert!(matches!(next(), Step::Ready(1)));
        }
        {
            let proof = proofs.lock().unwrap();
            assert_eq!((proof[0].released, proof[1].released), (0, 1));
            assert_eq!(
                proof[2].base, 0,
                "reorder buffer did not apply backpressure"
            );
        }
        old.send(()).unwrap();
        if failed == Some(0) {
            assert!(matches!(next(), Step::Failed(0)));
        } else {
            assert!(matches!(next(), Step::Ready(0)));
            assert!(matches!(next(), Step::Delivered(0)));
        }
        if failed.is_none() && !sink_fails {
            assert!(matches!(next(), Step::Delivered(1)));
            let [a, b] = paused(2);
            a.send(()).unwrap();
            assert!(matches!(next(), Step::Ready(2)));
            assert!(matches!(next(), Step::Delivered(2)));
            // A rolling window admits 4 without waiting for the rest of a batch.
            assert!(matches!(next(), Step::Ready(4)));
            assert_eq!(proofs.lock().unwrap()[3].released, 0);
            b.send(()).unwrap();
            assert!(matches!(next(), Step::Ready(3)));
            assert!(matches!(next(), Step::Delivered(3)));
            assert!(matches!(next(), Step::Delivered(4)));
        }
        run.join().unwrap()
    });
    if let Some(i) = failed {
        assert!(result
            .unwrap_err()
            .contains(&format!("frame {i}: scalar program overflow")));
        assert_eq!(delivered, (0..i).collect::<Vec<_>>());
    } else if sink_fails {
        assert_eq!(result.unwrap_err(), "frame 0: sink closed");
        assert_eq!(delivered, [0]);
    } else {
        result.unwrap();
        assert_eq!(delivered, [0, 1, 2, 3, 4]);
    }
    assert!(rx.try_recv().is_err());
    let count = if failed.is_some() || sink_fails { 2 } else { 5 };
    assert_eq!(admitted, (0..count).collect::<Vec<_>>());
    for i in admitted {
        let p = proofs.lock().unwrap()[i];
        assert_eq!(
            (p.borrows, p.publications, p.released, p.frames),
            (3, 1, 1, 1)
        );
        assert_eq!(p.joins, usize::from(failed != Some(i)));
    }
}

#[test]
#[ignore = "cross-process fixture: bash scripts/check-mock-device.sh"]
fn replay_continuous_frames() {
    let dir = PathBuf::from(std::env::var_os("NUIS_DEVICE_PROBE").unwrap());
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    let bytes = fs::read(dir.join("app.nsb")).unwrap();
    let load = || DeviceImage::load(&bytes, REGISTRATIONS).unwrap();
    for depth in [0, MAX_FRAMES_IN_FLIGHT + 1] {
        assert!(load().run_frames([], depth, |_, _| unreachable!()).is_err());
    }
    exercise(load(), Some(0), false);
    exercise(load(), Some(1), false);
    exercise(load(), None, true);
    exercise(load(), None, false);
}
