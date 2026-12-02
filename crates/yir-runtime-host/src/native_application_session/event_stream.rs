use super::super::failure::RunFailure;
use super::input::{values, MAX_ARGUMENT_BYTES, MAX_EVENTS};
use crate::ApplicationSession;
use std::io::{BufRead, Read, Write};
use yir_core::{native_scalar_session::ScalarKind, Value};
use yir_exec::ExecutionTrace;

use crate::native_event_wire::{admit_frame, MAX_REPLY_LINE, PROTOCOL};

enum Command {
    Event(Vec<Value>),
    Close(Vec<Value>),
}

fn read_command(
    input: &mut impl BufRead,
    event: &[ScalarKind],
    close: &[ScalarKind],
    delivered: usize,
) -> Result<Command, RunFailure> {
    // Longest command prefix plus CRLF. Never allocate to an unbounded newline.
    const MAX_LINE: usize = MAX_ARGUMENT_BYTES + 8;
    let mut line = Vec::new();
    input
        .take((MAX_LINE + 1) as u64)
        .read_until(b'\n', &mut line)
        .map_err(|e| RunFailure::input_interrupted(format!("native event input: {e}")))?;
    if line.len() > MAX_LINE {
        return Err("native event command exceeds line limit".into());
    }
    if line.pop() != Some(b'\n') {
        return Err(RunFailure::input_interrupted(
            "native event input ended before a complete command; explicit close required".into(),
        ));
    }
    let line = std::str::from_utf8(line.strip_suffix(b"\r").unwrap_or(&line))
        .map_err(|_| "invalid UTF-8 in native event input")?;
    let (op, args) = line.split_once(' ').unwrap_or((line, ""));
    if args.len() > MAX_ARGUMENT_BYTES {
        return Err("native event arguments exceed byte limit".into());
    }
    match op {
        "event" if delivered < MAX_EVENTS => Ok(Command::Event(values(args, event)?)),
        "event" => Err("native event limit exceeded".into()),
        "close" => Ok(Command::Close(values(args, close)?)),
        _ => Err("expected native event or close command".into()),
    }
}

fn reply(
    out: &mut impl Write,
    seq: usize,
    role: &str,
    state: &Value,
    trace: &ExecutionTrace,
) -> std::io::Result<()> {
    let acknowledgement = format!(
        "{PROTOCOL}\t{role}\t{seq}\t{}\t{state}\n",
        trace.presented_frames.len()
    );
    if acknowledgement.len() > MAX_REPLY_LINE {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    let mut pending = 0;
    for (index, frame) in trace.presented_frames.iter().enumerate() {
        let bytes = frame
            .rgba8
            .as_deref()
            .ok_or(std::io::ErrorKind::InvalidData)?;
        pending = admit_frame(frame.width, frame.height, bytes.len(), index, pending)?;
        writeln!(
            out,
            "{PROTOCOL}\tframe\t{seq}\t{}\t{}\t{}",
            frame.width,
            frame.height,
            bytes.len()
        )?;
        out.write_all(bytes)?;
    }
    out.write_all(acknowledgement.as_bytes())?;
    out.flush()
}

pub(super) fn drive(
    session: &mut ApplicationSession,
    opened: &ExecutionTrace,
    event: &[ScalarKind],
    close: &[ScalarKind],
    mut input: impl BufRead,
    mut out: impl Write,
) -> Result<(), RunFailure> {
    let mut send = |seq, role, state: &Value, trace: &ExecutionTrace| {
        reply(&mut out, seq, role, state, trace).map_err(|e| format!("native event output: {e}"))
    };
    send(0, "open", session.state(), opened)?;
    let mut delivered = 0;
    loop {
        let seq = delivered + 1;
        let (role, trace) = match read_command(&mut input, event, close, delivered)? {
            Command::Event(args) => ("event", session.event(args)?),
            Command::Close(args) => (
                "close",
                session
                    .close(args)?
                    .ok_or("native session already closed")?,
            ),
        };
        send(seq, role, session.state(), &trace)?;
        if role == "close" {
            return Ok(session.completion_status()?);
        }
        delivered += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streamed_inputs_are_typed_bounded_and_require_explicit_close() {
        let read = |mut line: &[u8], n| read_command(&mut line, &[ScalarKind::Bool], &[], n);
        assert!(
            matches!(read(b"event true\r\n", 63), Ok(Command::Event(v)) if v == [Value::Bool(true)])
        );
        assert!(matches!(read(b"close\n", 64), Ok(Command::Close(v)) if v.is_empty()));
        assert!(read(b"event true\n", 64).is_err());
        use yir_core::native_scalar_session::NativeSessionTerminal;
        for line in [b"".as_slice(), b"close", b"event true"] {
            assert_eq!(
                read(line, 0).err().unwrap().terminal,
                Some(NativeSessionTerminal::HostInputInterrupted)
            );
        }
        for line in [
            b"event 1\n".as_slice(),
            b"event true,false\n",
            b"close 1\n",
            b"event \xff\n",
        ] {
            assert_eq!(read(line, 0).err().unwrap().terminal, None);
        }
        assert_eq!(
            read(&vec![b'x'; MAX_ARGUMENT_BYTES + 10], 0)
                .err()
                .unwrap()
                .terminal,
            None
        );
    }

    #[test]
    fn event_input_preflight_rejects_mixed_or_unknown_sources() {
        let kinds = [vec![], vec![ScalarKind::I64], vec![ScalarKind::I64]];
        let prefix = ["--application-session", "demo", "--open-args", ""];
        let parse = |opts: &[&str]| {
            super::super::input::parse(&[prefix.as_slice(), opts].concat(), "demo", &kinds, 1)
        };
        assert!(parse(&["--event-input", "stdin"]).is_ok());
        assert!(parse(&["--close-args", ""]).is_ok());
        for bad in [
            vec!["--event-input", "file"],
            vec!["--event-input", "stdin", "--event-input", "stdin"],
            vec!["--event-input", "stdin", "--close-args", ""],
            vec!["--event-args", "", "--event-input", "stdin"],
        ] {
            assert!(parse(&bad).is_err());
        }
    }
}
