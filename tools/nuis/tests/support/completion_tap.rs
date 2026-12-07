use std::io::{self, Read, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use yir_core::{provider_runtime_ipc::Message, ProviderPhysicalCompletion};

#[derive(Clone, Copy, Debug)]
pub(crate) enum Fault {
    Malformed,
    Stale,
    Truncated,
    #[cfg(nuis_window_wire_probe)]
    LostFinish,
}

// nsdb flushes one whole IPC message at a time. Pass the real device output to
// the oracle before changing the second frame's completion evidence.
pub(crate) struct ReplyTap<F> {
    pub(crate) socket: UnixStream,
    pub(crate) frames: usize,
    pending: Vec<u8>,
    fault: Fault,
    first: Option<ProviderPhysicalCompletion>,
    check_pixels: F,
}

impl<F: FnMut(usize, &[u8]) -> io::Result<()>> ReplyTap<F> {
    pub(crate) fn new(socket: UnixStream, fault: Fault, check_pixels: F) -> Self {
        Self {
            socket,
            frames: 0,
            pending: Vec::new(),
            fault,
            first: None,
            check_pixels,
        }
    }
}

impl<F> Read for ReplyTap<F> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.socket.read(buf)
    }
}

impl<F: FnMut(usize, &[u8]) -> io::Result<()>> Write for ReplyTap<F> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.pending.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        let mut bytes = std::mem::take(&mut self.pending);
        let mut input = bytes.as_slice();
        let message = Message::read_from(&mut input).map_err(io::Error::other)?;
        if !input.is_empty() {
            return Err(io::Error::other("unexpected trailing provider bytes"));
        }
        let mut changed = false;
        #[cfg(nuis_window_wire_probe)]
        if matches!(self.fault, Fault::LostFinish) && matches!(message, Message::Closed(_)) {
            if !matches!(message, Message::Closed(1)) || self.frames != 1 {
                return Err(io::Error::other("unexpected Finish receipt or frame count"));
            }
            // The real provider finalized and encoded Closed. Neither this
            // receipt nor its best-effort error reply may reach the client.
            self.socket.shutdown(Shutdown::Write)?;
            eprintln!("batch probe: dropped Closed(1) after verified Metal frame");
            return Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "lost Finish receipt",
            ));
        }
        if let Message::Frame(mut frame) = message {
            if frame.sequence != self.frames || self.frames >= 2 {
                return Err(io::Error::other("unexpected provider frame sequence"));
            }
            (self.check_pixels)(self.frames, &frame.payload)?;
            let fence = ProviderPhysicalCompletion::parse(&frame.completion_wire)
                .map_err(io::Error::other)?;
            if let Some(first) = &self.first {
                if fence.source_clock <= first.source_clock {
                    return Err(io::Error::other("second physical completion was not fresh"));
                }
                match self.fault {
                    #[cfg(nuis_window_wire_probe)]
                    Fault::LostFinish => return Err(io::Error::other("unexpected second draw")),
                    Fault::Truncated => {
                        // Preserve the valid length and fence. EOF must not be
                        // followed by nsdb's best-effort rejection on this socket.
                        self.socket.write_all(&bytes[..bytes.len() - 1])?;
                        self.socket.shutdown(Shutdown::Write)?;
                        self.frames += 1;
                        eprintln!(
                            "window probe: truncated verified frame sequence=1 missing_bytes=1"
                        );
                        return Err(io::Error::new(
                            io::ErrorKind::UnexpectedEof,
                            "truncated second frame",
                        ));
                    }
                    Fault::Malformed => {
                        // Damage one header field, never the length prefix or payload.
                        let end = bytes.len() - frame.payload.len();
                        let field = format!("\n{}\n", frame.completion_wire);
                        let at = bytes[4..end]
                            .windows(field.len())
                            .position(|s| s == field.as_bytes())
                            .ok_or_else(|| io::Error::other("completion field not found"))?;
                        bytes[4 + at + 1] = b'!';
                    }
                    Fault::Stale => {
                        frame.completion_wire = first.to_wire();
                        bytes.clear();
                        Message::Frame(frame)
                            .write_to(&mut bytes)
                            .map_err(io::Error::other)?;
                    }
                }
                changed = true;
            } else {
                self.first = Some(fence);
            }
            self.frames += 1;
        }
        self.socket.write_all(&bytes)?;
        self.socket.flush()?;
        if changed {
            eprintln!(
                "window probe delivered {:?} completion sequence=1",
                self.fault
            );
        }
        Ok(())
    }
}
