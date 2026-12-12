use std::io::{self, Read, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use yir_core::{provider_runtime_ipc::Message, ProviderPhysicalCompletion};

#[derive(Clone, Copy, Debug)]
pub(crate) enum Fault {
    #[cfg(nuis_window_wire_probe)]
    Observe,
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
    #[cfg(nuis_window_wire_probe)]
    pub(crate) replies: Option<std::fs::File>,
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
            #[cfg(nuis_window_wire_probe)]
            replies: None,
            frames: 0,
            pending: Vec::new(),
            fault,
            first: None,
            check_pixels,
        }
    }
}

// Capture what the provider encoded, not what the host accepted. In particular,
// a rejected dispatch carries a sequence but no argument echo or device fence.
#[cfg(nuis_window_wire_probe)]
fn record_reply(out: &mut std::fs::File, message: &Message) -> io::Result<()> {
    if let Some(releases) = nsdb::take_carrier_releases().map_err(io::Error::other)? {
        let exit = nsdb::take_worker_exit();
        let sequence = match message {
            Message::Frame(frame) if exit.is_none() => Some(frame.sequence),
            Message::Rejected(error)
                if error.code == yir_core::provider_runtime_ipc::RejectionCode::Execution =>
            {
                if let Some(worker) = exit {
                    let diagnostic = String::from_utf8_lossy(&worker.diagnostic);
                    if diagnostic
                        .lines()
                        .filter(|line| *line == "Metal render stage entry unavailable")
                        .count()
                        != 1
                    {
                        return Err(io::Error::other(
                            "missing unique Metal stage lookup failure",
                        ));
                    }
                    writeln!(
                        out,
                        "worker-exit\t{}\t{}\t{}\t{}\tmissing-entry",
                        error.sequence,
                        worker.stage,
                        worker.status,
                        worker
                            .exit_code
                            .ok_or_else(|| io::Error::other("worker was killed"))?
                    )?;
                } else if releases.is_empty() {
                    writeln!(out, "unprepared\t{}", error.sequence)?;
                }
                Some(error.sequence)
            }
            _ if !releases.is_empty() || exit.is_some() => {
                return Err(io::Error::other("unexpected carrier or worker exit"));
            }
            _ => None,
        };
        if let Some(sequence) = sequence {
            for (length, hash) in releases {
                writeln!(out, "released\t{sequence}\t{length}\t0x{hash:016x}")?;
            }
        }
    }
    match message {
        Message::Hello(target) => writeln!(
            out,
            "hello\t{}\t{}\t{}\t{}\t{}",
            target.source_yir_fnv1a64,
            target.module,
            target.instruction,
            target.node,
            target.resource,
        ),
        Message::Frame(frame) => writeln!(
            out,
            "frame\t{}\t{}\t{}\t{}\t{}\t{}",
            frame.sequence,
            frame.request_id,
            frame.provider_family,
            frame.arguments.to_wire().map_err(io::Error::other)?,
            yir_core::provider_runtime_ipc::hash_bytes(&frame.payload),
            frame.completion_wire,
        ),
        Message::Rejected(error) => writeln!(
            out,
            "rejected\t{}\t{:?}\t{:?}",
            error.sequence, error.phase, error.code
        ),
        Message::Closed(count) => writeln!(out, "closed\t{count}"),
        _ => Err(io::Error::other("unexpected window provider reply")),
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
        #[cfg(nuis_window_wire_probe)]
        if let Some(out) = &mut self.replies {
            record_reply(out, &message)?;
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
                    Fault::Observe => {}
                    #[cfg(nuis_window_wire_probe)]
                    Fault::LostFinish => return Err(io::Error::other("unexpected second draw")),
                    Fault::Truncated => {
                        // Preserve the valid length and fence. EOF must not be
                        // followed by nsdb's best-effort rejection on this socket.
                        self.socket.write_all(&bytes[..bytes.len() - 1])?;
                        self.socket.shutdown(Shutdown::Write)?;
                        self.frames += 1;
                        #[cfg(nuis_window_wire_probe)]
                        if let Some(out) = &mut self.replies {
                            writeln!(out, "fault\t1\tTruncated\t1")?;
                        }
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
                changed = matches!(self.fault, Fault::Malformed | Fault::Stale);
            } else {
                self.first = Some(fence);
            }
            self.frames += 1;
        }
        self.socket.write_all(&bytes)?;
        self.socket.flush()?;
        if changed {
            // Shared stderr can interleave with the child's immediate failure diagnostic.
            #[cfg(nuis_window_wire_probe)]
            if let Some(out) = &mut self.replies {
                return writeln!(out, "fault\t1\t{:?}", self.fault);
            }
            let line = format!(
                "window probe delivered {:?} completion sequence=1\n",
                self.fault
            );
            io::stderr().write_all(line.as_bytes())?;
        }
        Ok(())
    }
}
