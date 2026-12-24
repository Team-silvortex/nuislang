//! Blocking host-side reader for `--event-input stdin`. One call consumes the
//! reply to one outstanding command. Raw pixels are never published separately.
use crate::native_event_wire::{admit_frame, MAX_REPLY_LINE};
pub use crate::native_event_wire::{MAX_EVENTS, PROTOCOL};
use crate::ApplicationPumpOperation as Op;
use std::io::{self, BufRead, Read};
use yir_core::FrameSurface;

const MAX_DIAGNOSTIC_BYTES: usize = 1024 * 1024;

#[derive(Debug)]
pub struct NativeEventReply {
    pub sequence: usize,
    pub operation: Op,
    /// Scalar State in the writer's display format, not a revalidated YIR value.
    pub state: String,
    /// In presentation order; every surface owns its complete RGBA8 buffer.
    pub frames: Vec<FrameSurface>,
}

pub struct NativeEventReplyReader<R> {
    input: R,
    next: usize,
    closed: bool,
    failed: bool,
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn number(field: Option<&str>) -> io::Result<usize> {
    let s = field.ok_or_else(|| invalid("missing native reply integer"))?;
    if s.is_empty() || (s.len() > 1 && s.starts_with('0')) || !s.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(invalid("invalid native reply integer"));
    }
    s.parse()
        .map_err(|_| invalid("native reply integer overflow"))
}

fn line(input: &mut impl BufRead) -> io::Result<Option<String>> {
    let mut bytes = Vec::new();
    if input
        .take((MAX_REPLY_LINE + 1) as u64)
        .read_until(b'\n', &mut bytes)?
        == 0
    {
        return Ok(None);
    }
    if bytes.len() > MAX_REPLY_LINE {
        return Err(invalid("native reply line exceeds limit"));
    }
    if bytes.pop() != Some(b'\n') {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "incomplete native reply line",
        ));
    }
    String::from_utf8(bytes)
        .map(Some)
        .map_err(|_| invalid("native reply line is not UTF-8"))
}

fn charge_diagnostic(left: &mut usize, line: &str) -> io::Result<()> {
    *left = left
        .checked_sub(line.len() + 1)
        .ok_or_else(|| invalid("native reply diagnostic limit exceeded"))?;
    Ok(())
}

impl<R: BufRead> NativeEventReplyReader<R> {
    /// Only the matching export-end releases bytes to the caller. A truncated
    /// or unsolicited reply permanently invalidates the reader, like a bad frame.
    pub fn read_export(&mut self) -> io::Result<Vec<u8>> {
        if self.failed || self.closed || !(1..=MAX_EVENTS).contains(&self.next) {
            self.failed = true;
            return Err(invalid("unexpected source export"));
        }
        self.failed = true;
        let next_line = |input: &mut R| {
            line(input)?.ok_or_else(|| {
                io::Error::new(io::ErrorKind::UnexpectedEof, "incomplete source export")
            })
        };
        let header = next_line(&mut self.input)?;
        let mut fields = header.split('\t');
        if fields.next() != Some(PROTOCOL)
            || fields.next() != Some("export")
            || number(fields.next())? != self.next
        {
            return Err(invalid("invalid source export header"));
        }
        let length = number(fields.next())?;
        if fields.next().is_some() || length > yir_core::session_input_bytes::MAX_BYTES {
            return Err(invalid("invalid source export length"));
        }
        let mut bytes = vec![0; length];
        self.input.read_exact(&mut bytes)?;
        if next_line(&mut self.input)? != format!("{PROTOCOL}\texport-end\t{}", self.next) {
            return Err(invalid("missing source export receipt"));
        }
        self.next += 1;
        self.failed = false;
        Ok(bytes)
    }

    pub fn new(input: R) -> Self {
        Self {
            input,
            next: 0,
            closed: false,
            failed: false,
        }
    }

    /// Blocks until the matching State line, EOF or an error. On failure the
    /// staged buffers are dropped and the stream cannot deliver another reply.
    /// The caller owns transport deadlines and the child's exit status.
    pub fn read_reply(&mut self, expected: Op) -> io::Result<NativeEventReply> {
        self.read_reply_with(expected, |len| Ok(vec![0; len]))
    }

    // Check the wire envelope and pixel budget before allocating or resizing
    // any storage. A caller-supplied slot is consumed on an incomplete reply.
    fn read_reply_with(
        &mut self,
        expected: Op,
        mut storage: impl FnMut(usize) -> io::Result<Vec<u8>>,
    ) -> io::Result<NativeEventReply> {
        if self.failed {
            return Err(invalid("native reply reader is terminal"));
        }
        self.failed = true;
        if self.closed
            || (self.next == 0) != (expected == Op::Open)
            || (expected == Op::Event && self.next > MAX_EVENTS)
        {
            return Err(invalid("unexpected native callback phase"));
        }
        let role = match expected {
            Op::Open => "open",
            Op::Event => "event",
            Op::Close => "close",
        };
        let mut frames = Vec::new();
        let mut pending = 0;
        let mut diagnostics = MAX_DIAGNOSTIC_BYTES;
        loop {
            let line = line(&mut self.input)?.ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "missing native callback acknowledgement",
                )
            })?;
            if !line.starts_with("nuis-event-") && frames.is_empty() {
                charge_diagnostic(&mut diagnostics, &line)?;
                continue;
            }
            let mut fields = line.split('\t');
            if fields.next() != Some(PROTOCOL) {
                return Err(invalid("invalid native reply protocol"));
            }
            let tag = fields.next();
            if number(fields.next())? != self.next {
                return Err(invalid("native reply sequence mismatch"));
            }
            if tag == Some("frame") {
                let width = number(fields.next())?;
                let height = number(fields.next())?;
                let len = number(fields.next())?;
                if fields.next().is_some() {
                    return Err(invalid("extra native frame header fields"));
                }
                pending = admit_frame(width, height, len, frames.len(), pending)?;
                let mut rgba = storage(len)?;
                if rgba.len() != len {
                    return Err(invalid("incorrect RGBA8 slot length"));
                }
                self.input.read_exact(&mut rgba)?;
                frames.push(
                    FrameSurface::from_rgba8(width, height, rgba)
                        .map_err(|_| invalid("invalid native frame"))?,
                );
                continue;
            }
            if tag != Some(role) || number(fields.next())? != frames.len() {
                return Err(invalid(
                    "native acknowledgement role or frame count mismatch",
                ));
            }
            let state = fields
                .next()
                .filter(|s| !s.trim().is_empty() && !s.chars().any(char::is_control))
                .ok_or_else(|| invalid("missing or invalid native reply State"))?;
            if fields.next().is_some() {
                return Err(invalid("extra native acknowledgement fields"));
            }
            let reply = NativeEventReply {
                sequence: self.next,
                operation: expected,
                state: state.to_owned(),
                frames,
            };
            self.next += 1;
            self.closed = expected == Op::Close;
            self.failed = false;
            return Ok(reply);
        }
    }

    /// Drain bounded launcher diagnostics after close or a deliberate host
    /// disconnect. Reject any unsolicited protocol data. EOF is not a Finish.
    pub fn read_end(mut self, mut diagnostic: impl FnMut(&str)) -> io::Result<()> {
        if self.failed {
            return Err(invalid("native reply reader is terminal"));
        }
        let mut left = MAX_DIAGNOSTIC_BYTES;
        while let Some(line) = line(&mut self.input)? {
            if line.starts_with("nuis-event-") {
                return Err(invalid("unsolicited native reply"));
            }
            charge_diagnostic(&mut left, &line)?;
            diagnostic(&line);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;

#[cfg(unix)]
mod window_sink;
