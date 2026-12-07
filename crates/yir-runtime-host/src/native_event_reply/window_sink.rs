use super::*;
use std::{
    ffi::c_void,
    fs::File,
    io::BufReader,
    os::fd::{BorrowedFd, RawFd},
    ptr,
};

struct WindowReader<R>(Option<NativeEventReplyReader<R>>);

impl<R: BufRead> WindowReader<R> {
    fn read(
        &mut self,
        role: Op,
        acknowledged: impl FnOnce(usize, Option<FrameSurface>) -> io::Result<()>,
    ) -> io::Result<()> {
        let mut reader = self
            .0
            .take()
            .ok_or_else(|| invalid("terminal window reader"))?;
        let mut reply = reader.read_reply(role)?;
        crate::window_session::validate_window_frames(role, &reply.frames)
            .map_err(|message| io::Error::new(io::ErrorKind::InvalidData, message))?;
        acknowledged(reply.sequence, reply.frames.pop())?;
        if role == Op::Close {
            reader.read_end(|_| {})?;
        } else {
            self.0 = Some(reader);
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
    let Some(reader) = (unsafe { reader.as_mut() }).and_then(|r| r.0.as_mut()) else {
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
    Box::into_raw(Box::new(WindowReader(Some(NativeEventReplyReader::new(
        BufReader::new(File::from(fd)),
    )))))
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
        if unsafe { sink(context, seq, w, h, p, n) } == 0 {
            Ok(())
        } else {
            Err(io::Error::other("window sink rejected acknowledgement"))
        }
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
        let mut reader = WindowReader(Some(NativeEventReplyReader::new(&wire[..])));
        for op in [Op::Open, Op::Event, Op::Event, Op::Close] {
            reader
                .read(op, |seq, frame| {
                    replies.push((seq, frame.map(|f| f.rgba8.unwrap())));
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
            let mut reader = WindowReader(Some(NativeEventReplyReader::new(&wire[..])));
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
            let mut reader = WindowReader(Some(NativeEventReplyReader::new(wire.as_bytes())));
            reader
                .read(Op::Open, |n, _| {
                    assert_eq!(n, 0);
                    Ok(())
                })
                .unwrap();
            let op = if events == 0 { Op::Close } else { Op::Event };
            assert!(reader.read(op, |_, _| panic!("invalid frame")).is_err());
            assert!(reader
                .read(Op::Close, |_, _| panic!("after failure"))
                .is_err());
        }
    }
}
