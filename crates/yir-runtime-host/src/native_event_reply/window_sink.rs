use super::*;
use std::{
    ffi::c_void,
    fs::File,
    io::BufReader,
    os::fd::{BorrowedFd, RawFd},
    ptr,
};

use yir_core::buffer_pool::{BufferPool, ReturnTicket};

fn trace(seq: usize, event: &str) {
    if std::env::var_os("NUIS_TRACE_WINDOW_POOL").as_deref() == Some(std::ffi::OsStr::new("1")) {
        crate::session_trace::emit(format_args!("window_pool={event} seq={seq}"));
    }
}

// The window protocol permits exactly one outstanding command. Reserve its
// receive slot before writing the command, never on the arrival of a fence.
struct Reservation {
    role: Op,
    bytes: Option<Vec<u8>>,
    ticket: ReturnTicket<Vec<u8>>,
}

struct WindowReader<R> {
    reader: Option<NativeEventReplyReader<R>>,
    pool: BufferPool<Vec<u8>>,
    pending: Option<Reservation>,
}

impl<R: BufRead> WindowReader<R> {
    fn new(input: R) -> io::Result<Self> {
        let mut result = Self {
            reader: Some(NativeEventReplyReader::new(input)),
            pool: BufferPool::new(1, || Ok(Vec::new())).map_err(io::Error::other)?,
            pending: None,
        };
        result.prepare(Op::Open)?;
        Ok(result)
    }

    fn prepare(&mut self, role: Op) -> io::Result<()> {
        let reader = self
            .reader
            .as_ref()
            .ok_or_else(|| invalid("terminal window reader"))?;
        if self.pending.is_some() || role == Op::Close || (reader.next == 0) != (role == Op::Open) {
            return Err(invalid("unexpected window reservation"));
        }
        let (bytes, ticket) = self
            .pool
            .acquire(None)
            .map_err(io::Error::other)?
            .ok_or_else(|| invalid("window slot still held"))?;
        self.pending = Some(Reservation {
            role,
            bytes: Some(bytes),
            ticket,
        });
        trace(reader.next, "reserve");
        Ok(())
    }

    fn read(
        &mut self,
        role: Op,
        acknowledged: impl FnOnce(usize, Option<&FrameSurface>) -> io::Result<()>,
    ) -> io::Result<()> {
        let mut reader = self
            .reader
            .take()
            .ok_or_else(|| invalid("terminal window reader"))?;
        let mut slot = self.pending.take();
        if slot.as_ref().map(|r| r.role) != (role != Op::Close).then_some(role) {
            return Err(invalid("missing or mismatched window reservation"));
        }
        let mut reused = false;
        let mut reply = reader.read_reply_with(role, |len| {
            let reservation = slot
                .as_mut()
                .ok_or_else(|| invalid("unexpected close frame"))?;
            let mut bytes = reservation
                .bytes
                .take()
                .ok_or_else(|| invalid("multiple window frames"))?;
            reused = bytes.capacity() >= len;
            bytes.resize(len, 0);
            Ok(bytes)
        })?;
        crate::window_session::validate_window_frames(role, &reply.frames)
            .map_err(|message| io::Error::new(io::ErrorKind::InvalidData, message))?;
        let seq = reply.sequence;
        let frame = reply.frames.pop();
        if frame.is_some() {
            trace(seq, if reused { "reuse" } else { "allocate" });
        }
        acknowledged(seq, frame.as_ref())?;
        if let Some(reservation) = slot {
            let bytes = match frame {
                Some(surface) => surface.rgba8.ok_or_else(|| invalid("missing RGBA8"))?,
                None => reservation
                    .bytes
                    .ok_or_else(|| invalid("missing window slot"))?,
            };
            reservation
                .ticket
                .release(bytes)
                .map_err(io::Error::other)?;
            trace(seq, "return");
            self.reader = Some(reader);
        } else {
            reader.read_end(|_| {})?;
        }
        Ok(())
    }
}

type Sink = unsafe extern "C" fn(*mut c_void, usize, usize, usize, *const u8, usize) -> i32;

type HostReader = WindowReader<BufReader<File>>;

/// # Safety
/// Use one live reader serially; path is a NUL-terminated UTF-8 string.
#[no_mangle]
unsafe extern "C" fn nuis_native_window_export(
    reader: *mut HostReader,
    path: *const std::ffi::c_char,
) -> i32 {
    if path.is_null() {
        return 1;
    }
    let Ok(path) = unsafe { std::ffi::CStr::from_ptr(path) }.to_str() else {
        return 1;
    };
    let Some(reader) = (unsafe { reader.as_mut() })
        .filter(|r| r.pending.is_none())
        .and_then(|r| r.reader.as_mut())
    else {
        return 1;
    };
    match reader.read_export() {
        Ok(bytes) if bytes.is_empty() => 3,
        Ok(bytes) => {
            match crate::frame_export::write_new_frame(std::path::Path::new(path), || Ok(bytes)) {
                Ok(()) => 0,
                Err(error) => {
                    eprintln!("native source export: {error}");
                    4
                }
            }
        }
        Err(error) => {
            eprintln!("native source export: {error}");
            if error.kind() == io::ErrorKind::UnexpectedEof {
                2
            } else {
                1
            }
        }
    }
}

#[no_mangle]
extern "C" fn nuis_native_window_input_limit() -> usize {
    yir_core::session_input_bytes::MAX_BYTES
}

/// Borrow (do not take ownership of) an exclusively readable session descriptor.
///
/// # Safety
/// The descriptor must be valid and `event_limit` writable.
#[no_mangle]
unsafe extern "C" fn nuis_native_window_reader_new(
    fd: RawFd,
    event_limit: *mut usize,
) -> *mut HostReader {
    if fd < 0 || event_limit.is_null() {
        return ptr::null_mut();
    }
    let Ok(fd) = (unsafe { BorrowedFd::borrow_raw(fd) }).try_clone_to_owned() else {
        return ptr::null_mut();
    };
    unsafe {
        *event_limit = MAX_EVENTS;
    }
    let Ok(reader) = WindowReader::new(BufReader::new(File::from(fd))) else {
        return ptr::null_mut();
    };
    Box::into_raw(Box::new(reader))
}

/// # Safety
/// Call serially with a live handle before sending one event command.
#[no_mangle]
unsafe extern "C" fn nuis_native_window_prepare_event(reader: *mut HostReader) -> i32 {
    let Some(reader) = (unsafe { reader.as_mut() }) else {
        return 1;
    };
    i32::from(reader.prepare(Op::Event).is_err())
}

/// # Safety
/// Use one live handle serially. Sink and context must remain valid throughout;
/// the pixel buffer may not outlive the sink call.
#[no_mangle]
unsafe extern "C" fn nuis_native_window_reader_ack(
    reader: *mut HostReader,
    phase: i32,
    context: *mut c_void,
    sink: Option<Sink>,
) -> i32 {
    let Some(reader) = (unsafe { reader.as_mut() }) else {
        return 1;
    };
    let Some(sink) = sink else { return 1 };
    let role = match phase {
        0 => Op::Open,
        1 => Op::Event,
        2 => Op::Close,
        _ => return 1,
    };
    let result = reader.read(role, |seq, frame| {
        let (w, h, p, n) = match frame.as_ref() {
            Some(f) => {
                let rgba = f.rgba8.as_ref().ok_or_else(|| invalid("missing RGBA8"))?;
                (f.width, f.height, rgba.as_ptr(), rgba.len())
            }
            None => (0, 0, ptr::null(), 0),
        };
        match unsafe { sink(context, seq, w, h, p, n) } {
            0 if frame.is_none() => trace(seq, "empty"),
            0 => trace(seq, "presented"),
            2 if frame.is_some() => trace(seq, "drained"),
            _ => return Err(io::Error::other("window sink rejected acknowledgement")),
        }
        Ok(())
    });
    if let Err(error) = result {
        eprintln!("native window: {error}");
        // EOF alone is not a refusal: only the launcher can supply the exit identity.
        return if error.kind() == io::ErrorKind::UnexpectedEof {
            2
        } else {
            1
        };
    }
    0
}

/// # Safety
/// Release a handle returned by `new` exactly once, after the last ack call.
#[no_mangle]
unsafe extern "C" fn nuis_native_window_reader_free(reader: *mut HostReader) {
    if !reader.is_null() {
        drop(unsafe { Box::from_raw(reader) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_slot_survives_present_then_drain_and_close_never_returns_it_again() {
        let wire = b"nuis-event-v1\topen\t0\t0\ts\n\
nuis-event-v1\tframe\t1\t1\t1\t4\nABCDnuis-event-v1\tevent\t1\t1\ts\n\
nuis-event-v1\tframe\t2\t1\t1\t4\nWXYZnuis-event-v1\tevent\t2\t1\ts\n\
nuis-event-v1\tclose\t3\t0\ts\n";
        let mut reader = WindowReader::new(&wire[..]).unwrap();
        reader.read(Op::Open, |_, _| Ok(())).unwrap();
        let mut installed = None;
        let mut address = None;
        for event in 1..=2 {
            reader.prepare(Op::Event).unwrap();
            assert!(reader.prepare(Op::Event).is_err());
            assert!(reader.pool.acquire(None).unwrap().is_none());
            reader
                .read(Op::Event, |seq, frame| {
                    assert_eq!(seq, event);
                    let pixels = frame.unwrap().rgba8.as_ref().unwrap();
                    if seq == 1 {
                        address = Some(pixels.as_ptr());
                        installed = Some(pixels.clone());
                    } else {
                        assert_eq!(address, Some(pixels.as_ptr()));
                        assert_eq!(pixels, b"WXYZ");
                    }
                    Ok(())
                })
                .unwrap();
        }
        reader
            .read(Op::Close, |_, frame| {
                assert!(frame.is_none());
                Ok(())
            })
            .unwrap();
        assert_eq!(installed.unwrap(), b"ABCD");
        assert!(reader.prepare(Op::Event).is_err());
        assert!(reader
            .read(Op::Close, |_, _| panic!("duplicate close"))
            .is_err());
        let (bytes, _ticket) = reader.pool.acquire(None).unwrap().unwrap();
        assert_eq!(address, Some(bytes.as_ptr()));
        assert!(reader.pool.acquire(None).unwrap().is_none());
    }

    #[test]
    fn no_return_on_truncated_stale_or_rejected_frame() {
        for (tail, expected) in [
            ("AB", 0),
            ("ABCDnuis-event-v1\tevent\t0\t1\ts\n", 0),
            ("ABCDnuis-event-v1\tevent\t1\t1\ts\n", 1),
        ] {
            let wire =
                format!("nuis-event-v1\topen\t0\t0\ts\nnuis-event-v1\tframe\t1\t1\t1\t4\n{tail}");
            let mut reader = WindowReader::new(wire.as_bytes()).unwrap();
            reader.read(Op::Open, |_, _| Ok(())).unwrap();
            reader.prepare(Op::Event).unwrap();
            let mut seen = 0;
            assert!(reader
                .read(Op::Event, |_, _| {
                    seen += 1;
                    Err(io::Error::other("consumer rejected frame"))
                })
                .is_err());
            assert_eq!(seen, expected);
            assert!(reader.pool.acquire(None).unwrap().is_none());
            assert!(reader.prepare(Op::Event).is_err());
        }
    }

    #[test]
    fn missing_and_invalid_acks_are_distinct_and_both_terminal() {
        use std::{io::Write, os::fd::AsRawFd, os::unix::net::UnixStream};

        unsafe extern "C" fn count(
            ctx: *mut c_void,
            _: usize,
            _: usize,
            _: usize,
            _: *const u8,
            _: usize,
        ) -> i32 {
            unsafe { *ctx.cast::<usize>() += 1 };
            0
        }
        for (tail, expected) in [(&b""[..], 2), (&b"nuis-event-v1\tclose\t1\t0\ts\n"[..], 1)] {
            let (read, mut write) = UnixStream::pair().unwrap();
            write.write_all(b"nuis-event-v1\topen\t0\t0\ts\n").unwrap();
            write.write_all(tail).unwrap();
            drop(write);
            let mut calls = 0usize;
            let context = (&mut calls as *mut usize).cast();
            let mut limit = 0;
            unsafe {
                let reader = nuis_native_window_reader_new(read.as_raw_fd(), &mut limit);
                assert!(!reader.is_null());
                assert_eq!(
                    nuis_native_window_reader_ack(reader, 0, context, Some(count)),
                    0
                );
                assert_eq!(nuis_native_window_prepare_event(reader), 0);
                assert_eq!(
                    nuis_native_window_reader_ack(reader, 1, context, Some(count)),
                    expected
                );
                assert_eq!(
                    nuis_native_window_reader_ack(reader, 2, context, Some(count)),
                    1
                );
                nuis_native_window_reader_free(reader);
            }
            assert_eq!(calls, 1);
        }
    }

    #[test]
    fn empty_ack_after_frame_is_not_a_second_delivery() {
        let wire = b"nuis-event-v1\topen\t0\t0\ts\nnuis-event-v1\tframe\t1\t1\t1\t4\nRGBA\
nuis-event-v1\tevent\t1\t1\ts\nnuis-event-v1\tevent\t2\t0\ts\nnuis-event-v1\tclose\t3\t0\ts\n";
        let mut replies = Vec::new();
        let mut reader = WindowReader::new(&wire[..]).unwrap();
        for op in [Op::Open, Op::Event, Op::Event, Op::Close] {
            if op == Op::Event {
                reader.prepare(op).unwrap();
            }
            reader
                .read(op, |seq, frame| {
                    replies.push((seq, frame.map(|f| f.rgba8.clone().unwrap())));
                    Ok(())
                })
                .unwrap();
        }
        assert!(reader
            .read(Op::Event, |_, _| panic!("after close"))
            .is_err());
        assert_eq!(
            replies,
            [(0, None), (1, Some(b"RGBA".to_vec())), (2, None), (3, None)]
        );
    }

    #[test]
    fn a_failed_sink_or_unsolicited_trailer_cannot_be_retried_as_close() {
        let wire = b"nuis-event-v1\topen\t0\t0\ts\nnuis-event-v1\tclose\t1\t0\ts\n\
nuis-event-v1\tevent\t2\t0\ts\n";
        for reject_open in [true, false] {
            let mut reader = WindowReader::new(&wire[..]).unwrap();
            let mut seen = Vec::new();
            let open = reader.read(Op::Open, |seq, _| {
                seen.push(seq);
                if reject_open {
                    Err(invalid("sink failed"))
                } else {
                    Ok(())
                }
            });
            assert_eq!(open.is_err(), reject_open);
            assert!(reader
                .read(Op::Close, |seq, _| {
                    seen.push(seq);
                    Ok(())
                })
                .is_err());
            assert_eq!(
                seen.as_slice(),
                if reject_open { &[0][..] } else { &[0, 1][..] }
            );
            assert!(reader
                .read(Op::Close, |_, _| panic!("duplicate close"))
                .is_err());
        }
    }

    #[test]
    fn close_frames_multiple_frames_and_partial_acks_never_reach_sink() {
        for (events, tail) in [
            (
                0,
                "nuis-event-v1\tframe\t1\t1\t1\t4\nRGBA\
nuis-event-v1\tclose\t1\t1\ts\n",
            ),
            (
                1,
                "nuis-event-v1\tframe\t1\t1\t1\t4\nRGBA\
nuis-event-v1\tframe\t1\t1\t1\t4\nRGBA\
nuis-event-v1\tevent\t1\t2\ts\n",
            ),
            (1, "nuis-event-v1\tframe\t1\t1\t1\t4\nRGBA"),
        ] {
            let wire = format!("nuis-event-v1\topen\t0\t0\ts\n{tail}");
            let mut reader = WindowReader::new(wire.as_bytes()).unwrap();
            reader
                .read(Op::Open, |n, _| {
                    assert_eq!(n, 0);
                    Ok(())
                })
                .unwrap();
            let op = if events == 0 { Op::Close } else { Op::Event };
            if op == Op::Event {
                reader.prepare(op).unwrap();
            }
            assert!(reader.read(op, |_, _| panic!("invalid frame")).is_err());
            assert!(reader
                .read(Op::Close, |_, _| panic!("after failure"))
                .is_err());
        }
    }
}
