//! Delivery does not return a Buffer. Only the consumer owning the precise
//! frame can send that allocation back, and only to its originating stream.
use super::*;
use nuis_runtime::device_image::{
    FrameBufferPool, PooledFrame, WindowAccess::*, MAX_FRAMES_IN_FLIGHT,
};
use std::{cell::RefCell, collections::BTreeSet};

fn pool(slots: usize, words: usize) -> FrameBufferPool {
    FrameBufferPool::new(
        slots,
        words,
        [
            ("delta", Write, 1..4),
            ("mock", Read, 2..6),
            ("bias", Read, 0..3),
        ],
    )
    .unwrap()
}

fn prepare(i: usize, words: &mut [i64]) -> Result<(), String> {
    assert!(words.iter().all(|w| *w == 0), "stale words on frame {i}");
    words[..6].copy_from_slice(&[71, 2, 5, i as i64 % 5 - 1, 8, 4]);
    if i % 2 == 0 {
        *words.last_mut().unwrap() = i as i64 + 99;
    }
    Ok(())
}

fn check(i: usize, frame: &PooledFrame) {
    let value = 5 - i as i64 % 5;
    assert_eq!(frame.call().value, [196, 163, 134, 109, 88][i % 5]);
    assert_eq!(frame.words()[..6], [71, value, value, value, 8, 4]);
    assert_eq!(
        *frame.words().last().unwrap(),
        if i % 2 == 0 { i as i64 + 99 } else { 0 }
    );
}

fn hold_across_deliveries(image: DeviceImage) {
    let mut held = None;
    let bases = RefCell::new([0; 4]);
    image
        .run_pooled_frames(
            pool(2, 7),
            4,
            |i, words| {
                bases.borrow_mut()[i] = words.as_ptr() as usize;
                prepare(i, words)
            },
            |i, frame| {
                check(i, &frame);
                assert_eq!(frame.words().as_ptr() as usize, bases.borrow()[i]);
                match i {
                    0 => held = Some(frame),
                    1 => {
                        check(0, held.as_ref().unwrap());
                        frame.return_buffer()?;
                    }
                    2 => {
                        let original = held.replace(frame).unwrap();
                        check(0, &original);
                        original.return_buffer()?;
                    }
                    3 => {
                        let other = held.take().unwrap();
                        check(2, &other);
                        other.return_buffer()?;
                        frame.return_buffer()?;
                    }
                    _ => unreachable!(),
                }
                Ok(())
            },
        )
        .unwrap();
    let [a, b, c, d] = bases.into_inner();
    assert_ne!(a, b);
    assert_eq!([c, d], [b, a]);
}

fn missing_and_late_returns(load: impl Fn() -> DeviceImage) {
    let mut stale = None;
    let mut prepared = 0;
    let error = load()
        .run_pooled_frames(
            pool(1, 7),
            2,
            |i, words| {
                prepared += 1;
                prepare(i, words)
            },
            |_, frame| {
                stale = Some(frame);
                Ok(())
            },
        )
        .unwrap_err();
    assert_eq!(prepared, 1);
    assert!(
        error.contains("frame 1: frame buffer pool exhausted"),
        "{error}"
    );

    // Even with an identical layout, an old return cannot supply the next pool.
    let error = load()
        .run_pooled_frames(pool(1, 7), 2, prepare, |i, frame| {
            assert_eq!(i, 0);
            let old = stale.take().unwrap();
            assert_ne!(old.words().as_ptr(), frame.words().as_ptr());
            check(0, &old);
            assert_eq!(old.return_buffer().unwrap_err(), "frame buffer pool closed");
            drop(frame); // A dropped delivery is not a return.
            Ok(())
        })
        .unwrap_err();
    assert!(error.contains("frame buffer pool exhausted"), "{error}");

    let error = load()
        .run_pooled_frames(
            pool(1, 7).with_return_timeout(Duration::from_millis(5)),
            2,
            prepare,
            |_, frame| {
                stale = Some(frame);
                Ok(())
            },
        )
        .unwrap_err();
    assert!(error.contains("return timed out"), "{error}");
    check(0, stale.as_ref().unwrap());
}

fn asynchronous_return(image: DeviceImage) {
    let (send, receive) = mpsc::channel::<PooledFrame>();
    thread::scope(|scope| {
        let consumer = scope.spawn(move || {
            let mut ptr = None;
            for i in 0..8 {
                let frame = receive.recv_timeout(TIMEOUT).unwrap();
                check(i, &frame);
                let current = frame.words().as_ptr() as usize;
                assert_eq!(*ptr.get_or_insert(current), current);
                if i != 7 {
                    frame.return_buffer().unwrap();
                }
            }
        });
        image
            .run_pooled_frames(
                pool(1, 7).with_return_timeout(TIMEOUT),
                8,
                prepare,
                |_, frame| {
                    send.send(frame).unwrap();
                    Ok(())
                },
            )
            .unwrap();
        consumer.join().unwrap();
    });
}

fn long_stream(image: DeviceImage) {
    const SLOTS: usize = 3;
    const COUNT: usize = 1024;
    let mut allocations = BTreeSet::new();
    let mut delivered = 0;
    image
        .run_pooled_frames(pool(SLOTS, 8192), COUNT, prepare, |i, frame| {
            assert_eq!(i, delivered);
            check(i, &frame);
            allocations.insert(frame.words().as_ptr() as usize);
            assert!(allocations.len() <= SLOTS);
            delivered += 1;
            frame.return_buffer()
        })
        .unwrap();
    assert_eq!((delivered, allocations.len()), (COUNT, SLOTS));
}

#[test]
#[ignore = "cross-process fixture: bash scripts/check-mock-device.sh"]
fn replay_frame_buffer_pool() {
    let dir = PathBuf::from(std::env::var_os("NUIS_DEVICE_PROBE").unwrap());
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    let bytes = fs::read(dir.join("app.nsb")).unwrap();
    let load = || DeviceImage::load(&bytes, REGISTRATIONS).unwrap();
    for (slots, words) in [
        (0, 7),
        (MAX_FRAMES_IN_FLIGHT + 1, 7),
        (1, 0),
        (2, usize::MAX),
    ] {
        assert!(FrameBufferPool::new(slots, words, [("delta", Write, 0..1)]).is_err());
    }
    hold_across_deliveries(load());
    missing_and_late_returns(load);
    asynchronous_return(load());
    long_stream(load());
}
