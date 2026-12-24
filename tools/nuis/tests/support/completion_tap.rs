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
    LostFinish(usize),
    #[cfg(nuis_window_wire_probe)]
    LostFirstFrame,
    #[cfg(nuis_window_wire_probe)]
    LostSecondFrame,
}

// nsdb flushes one whole IPC message at a time. Pass the real device output to
// the oracle before changing or withholding completion evidence.
pub(crate) struct ReplyTap<F> {
    pub(crate) socket: UnixStream,
    #[cfg(nuis_window_wire_probe)]
    pub(crate) replies: Option<std::fs::File>,
    pub(crate) frames: usize,
    pending: Vec<u8>,
    fault: Fault,
    previous: Option<ProviderPhysicalCompletion>,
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
            previous: None,
            check_pixels,
        }
    }
}

#[cfg(nuis_window_wire_probe)]
fn diagnostic_field<'a>(text: &'a str, prefix: &str) -> io::Result<&'a str> {
    let mut values = text.lines().filter_map(|line| line.strip_prefix(prefix));
    match (values.next(), values.next()) {
        (Some(value), None) => Ok(value),
        _ => Err(io::Error::other(format!(
            "expected one {prefix} diagnostic"
        ))),
    }
}

#[cfg(nuis_window_wire_probe)]
fn metal_completion(text: &str) -> io::Result<ProviderPhysicalCompletion> {
    let field = |prefix: &str| diagnostic_field(text, prefix);
    if field("protocol=")? != "nuis-metal-rgba8-render-provider-runner-v4"
        || field("completion_status=")? != "fence-observed"
    {
        return Err(io::Error::other("invalid Metal completion evidence"));
    }
    ProviderPhysicalCompletion::parse(&format!(
        "{}|{}|{}|{}|{}",
        field("completion_contract=")?,
        field("completion_target_clock_domain=")?,
        field("completion_source_clock_domain=")?,
        field("completion_fence_source=")?,
        field("completion_source_clock=")?,
    ))
    .map_err(io::Error::other)
}

// A successful adapter receipt reached the host, unlike the private worker
// diagnostics below. Neither path may publish its fence as a client frame.
#[cfg(nuis_window_wire_probe)]
fn host_rejection(
    out: &mut impl Write,
    sequence: usize,
    detail: &str,
    host: nsdb::HostOutputRejectionProbe,
) -> io::Result<()> {
    let text = std::str::from_utf8(&host.protocol).map_err(io::Error::other)?;
    let field = |prefix: &str| diagnostic_field(text, prefix);
    let completion = metal_completion(text)?;
    if host.sequence != sequence
        || host.output_index != 0
        || !detail.starts_with("received inherited-fd carrier packet hash mismatch")
        || field("status=")? != "ready"
        || field("output_channel=")? != "inherited-fd"
        || field("output_hash=")? != host.original.to_string()
        || field("output_bytes=")? != host.length.to_string()
        || host.original == host.changed
        || host.expected_packet == host.observed_packet
    {
        return Err(io::Error::other("invalid received output evidence"));
    }
    writeln!(
        out,
        "received-mismatch\t{sequence}\t0x{:016x}\t0x{:016x}\t0x{:016x}\t0x{:016x}",
        host.original, host.changed, host.expected_packet, host.observed_packet
    )?;
    writeln!(
        out,
        "unpublished\t{sequence}\t{}\t0x{:016x}\t{}",
        host.length,
        host.original,
        completion.to_wire()
    )?;
    if let Some((close, elapsed)) = host.lost_close {
        writeln!(out, "lost-close\t{close}\treaped\t{elapsed}")?;
    }
    writeln!(out, "host-retired\t{sequence}\tpacket-hash")
}

#[cfg(nuis_window_wire_probe)]
fn adapter_failure(
    out: &mut impl Write,
    sequence: usize,
    worker: &nsdb::WorkerExitProbe,
) -> io::Result<&'static str> {
    let text = std::str::from_utf8(&worker.diagnostic).map_err(io::Error::other)?;
    let field = |prefix: &str| diagnostic_field(text, prefix);
    let missing = "Metal render stage entry unavailable";
    let failed = "Metal RGBA8 output carrier write failed";
    let invalid = "provider worker multi-output direct-result validation failed";
    let mismatch = "provider worker output mismatch=";
    let count = |msg: &str| text.lines().filter(|line| *line == msg).count();
    let has = |prefix: &str| text.lines().any(|line| line.starts_with(prefix));
    if field("provider worker discarded adapter outputs=")? != "1" {
        return Err(io::Error::other("missing worker output cleanup"));
    }
    let reason = match (worker.status, count(missing), count(failed), count(invalid)) {
        (-5, 1, 0, 0) => "missing-entry",
        (-5, 0, 1, 0) => "output-seal",
        (-7, 0, 0, 1) => "sealed-pixel",
        _ => return Err(io::Error::other("ambiguous Metal adapter failure")),
    };
    if worker.status == -5 {
        if has("status=") || has("output_channel=") || has("output_hash=") || has(mismatch) {
            return Err(io::Error::other("unexpected ready output on adapter error"));
        }
        if reason == "missing-entry" {
            if has("completion_") || has("probe_output_unsealed=") {
                return Err(io::Error::other("unexpected completion before submission"));
            }
            return Ok(reason);
        }
    }
    let completion = metal_completion(text)?;
    let number = |s: &str| s.parse::<u64>().map_err(io::Error::other);
    let length = number(field("output_bytes=")?)?;
    let hash = if worker.status == -7 {
        if field("status=")? != "ready"
            || field("output_channel=")? != "inherited-fd"
            || has("probe_output_unsealed=")
        {
            return Err(io::Error::other("missing successful adapter receipt"));
        }
        let declared = number(field("output_hash=")?)?;
        let values = field(mismatch)?
            .split(':')
            .map(number)
            .collect::<io::Result<Vec<_>>>()?;
        let [slot, bytes, reported, stored, actual] = values.as_slice() else {
            return Err(io::Error::other("invalid worker hash diagnostic"));
        };
        if *slot != 0
            || *bytes != length
            || *reported != declared
            || *stored != declared
            || *actual == declared
        {
            return Err(io::Error::other("not a sealed payload mismatch"));
        }
        writeln!(
            out,
            "sealed-mismatch\t{sequence}\t0x{stored:016x}\t0x{actual:016x}"
        )?;
        declared
    } else {
        number(field("probe_output_unsealed=")?)?
    };
    writeln!(
        out,
        "unpublished\t{sequence}\t{length}\t0x{hash:016x}\t{}",
        completion.to_wire()
    )?;
    writeln!(out, "discarded-output\t{sequence}\t1")?;
    Ok(reason)
}

// Capture what the provider encoded, not what the host accepted. In particular,
// a rejected dispatch carries a sequence but no argument echo or device fence.
#[cfg(nuis_window_wire_probe)]
fn record_reply(out: &mut std::fs::File, message: &Message) -> io::Result<()> {
    if let Some(releases) = nsdb::take_carrier_releases().map_err(io::Error::other)? {
        let exit = nsdb::take_worker_exit();
        let host = nsdb::take_host_output_rejection().map_err(io::Error::other)?;
        if host.is_some() && exit.is_some() {
            return Err(io::Error::other("conflicting host and worker rejections"));
        }
        let sequence = match message {
            Message::Frame(frame) if exit.is_none() && host.is_none() => Some(frame.sequence),
            Message::Rejected(error)
                if error.code == yir_core::provider_runtime_ipc::RejectionCode::Execution =>
            {
                if let Some(worker) = exit {
                    let reason = adapter_failure(out, error.sequence, &worker)?;
                    writeln!(
                        out,
                        "worker-exit\t{}\t{}\t{}\t{}\t{reason}",
                        error.sequence,
                        worker.stage,
                        worker.status,
                        worker
                            .exit_code
                            .ok_or_else(|| io::Error::other("worker was killed"))?
                    )?;
                } else if let Some(host) = host {
                    host_rejection(out, error.sequence, &error.detail, host)?;
                } else if releases.is_empty() {
                    writeln!(out, "unprepared\t{}", error.sequence)?;
                }
                Some(error.sequence)
            }
            _ if !releases.is_empty() || exit.is_some() || host.is_some() => {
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
        if let (Fault::LostFinish(expected), Message::Closed(count)) = (self.fault, &message) {
            if *count != expected || self.frames != expected {
                return Err(io::Error::other("unexpected Finish receipt or frame count"));
            }
            // The real provider finalized and encoded Closed. Neither this
            // receipt nor its best-effort error reply may reach the client.
            self.socket.shutdown(Shutdown::Write)?;
            if let Some(out) = &mut self.replies {
                writeln!(out, "fault\t{expected}\tLostFinish")?;
            } else {
                eprintln!("batch probe: dropped Closed(1) after verified Metal frame");
            }
            return Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "lost Finish receipt",
            ));
        }
        if let Message::Frame(mut frame) = message {
            // Fault scripts target the first pair. A passive observer follows
            // the whole session and checks each fence against its predecessor.
            let pair_only = match self.fault {
                #[cfg(nuis_window_wire_probe)]
                Fault::Observe => false,
                _ => true,
            };
            if frame.sequence != self.frames || (pair_only && self.frames >= 2) {
                return Err(io::Error::other("unexpected provider frame sequence"));
            }
            (self.check_pixels)(self.frames, &frame.payload)?;
            let fence = ProviderPhysicalCompletion::parse(&frame.completion_wire)
                .map_err(io::Error::other)?;
            if let Some(previous) = &self.previous {
                if fence.source_clock <= previous.source_clock {
                    return Err(io::Error::other("physical completion was not fresh"));
                }
            }
            #[cfg(nuis_window_wire_probe)]
            if matches!(
                (self.fault, frame.sequence),
                (Fault::LostFirstFrame, 0) | (Fault::LostSecondFrame, 1)
            ) {
                // This frame is complete, but not even its length prefix may
                // reach the client. Block the subsequent error reply as well.
                self.socket.shutdown(Shutdown::Write)?;
                if let Some(out) = &mut self.replies {
                    writeln!(out, "fault\t{}\t{:?}", frame.sequence, self.fault)?;
                }
                return Err(io::Error::new(
                    io::ErrorKind::BrokenPipe,
                    if frame.sequence == 0 {
                        "lost first completed frame"
                    } else {
                        "lost second completed frame"
                    },
                ));
            }
            if let Some(previous) = &self.previous {
                match self.fault {
                    #[cfg(nuis_window_wire_probe)]
                    Fault::Observe | Fault::LostFinish(2) => {}
                    #[cfg(nuis_window_wire_probe)]
                    Fault::LostFinish(_) | Fault::LostFirstFrame | Fault::LostSecondFrame => {
                        return Err(io::Error::other("unexpected second draw"))
                    }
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
                        frame.completion_wire = previous.to_wire();
                        bytes.clear();
                        Message::Frame(frame)
                            .write_to(&mut bytes)
                            .map_err(io::Error::other)?;
                    }
                }
                changed = matches!(self.fault, Fault::Malformed | Fault::Stale);
            }
            self.previous = Some(fence);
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
