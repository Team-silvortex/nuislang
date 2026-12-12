use super::super::failure::RunFailure;
use super::input::{values, MAX_ARGUMENT_BYTES, MAX_EVENTS};
use crate::ApplicationSession;
use std::io::{BufRead, Read, Write};
use yir_core::{native_scalar_session::ScalarKind, Value};
use yir_exec::ExecutionTrace;

use crate::native_event_wire::{admit_frame, MAX_REPLY_LINE, PROTOCOL};

enum Command {
    Export,
    StageSelection,
    Event(Vec<Value>, EventInput),
    Close(Vec<Value>),
}

enum EventInput {
    Current,
    Staged,
    Bytes(Box<[u8]>),
}

fn read_command(
    input: &mut impl BufRead,
    event: &[ScalarKind],
    close: &[ScalarKind],
    delivered: usize,
) -> Result<Command, RunFailure> {
    // Longest command prefix plus CRLF. Never allocate to an unbounded newline.
    const MAX_LINE: usize = MAX_ARGUMENT_BYTES + 24;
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
    let can_replace = delivered < MAX_EVENTS && yir_core::session_input_bytes::attached();
    if can_replace {
        match line {
            "export" => return Ok(Command::Export),
            "stage-selection" => return Ok(Command::StageSelection),
            _ => {}
        }
    }
    if op == "replace" {
        if !can_replace {
            return Err("replacement not admitted for this session or event budget".into());
        }
        let (length, args) = args.split_once(' ').unwrap_or((args, ""));
        let count = length
            .parse::<usize>()
            .ok()
            .filter(|n| *n <= yir_core::session_input_bytes::MAX_BYTES && length == n.to_string())
            .ok_or("invalid replacement byte count")?;
        if args.len() > MAX_ARGUMENT_BYTES {
            return Err("native event arguments exceed byte limit".into());
        }
        let args = values(args, event)?;
        let mut bytes = vec![0; count];
        input.read_exact(&mut bytes).map_err(|e| {
            RunFailure::input_interrupted(format!("incomplete native event attachment: {e}"))
        })?;
        return Ok(Command::Event(
            args,
            EventInput::Bytes(bytes.into_boxed_slice()),
        ));
    }
    if args.len() > MAX_ARGUMENT_BYTES {
        return Err("native event arguments exceed byte limit".into());
    }
    match op {
        "event" if delivered < MAX_EVENTS => {
            Ok(Command::Event(values(args, event)?, EventInput::Current))
        }
        "apply-staged" if can_replace => {
            Ok(Command::Event(values(args, event)?, EventInput::Staged))
        }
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
    let send = |out: &mut _, seq, role, state: &Value, trace: &ExecutionTrace| {
        reply(out, seq, role, state, trace).map_err(|e| format!("native event output: {e}"))
    };
    send(&mut out, 0, "open", session.state(), opened)?;
    let mut delivered = 0;
    let mut staged = None;
    loop {
        let seq = delivered + 1;
        let (role, trace) = match read_command(&mut input, event, close, delivered)? {
            Command::Export => {
                let bytes = yir_core::session_input_bytes::export_selected(session.state())
                    .map_err(str::to_owned)?;
                // Read-only query. Never enter the callback or commit a staged input.
                write_export(&mut out, seq, &bytes)
                    .map_err(|e| format!("native export output: {e}"))?;
                delivered += 1;
                continue;
            }
            Command::StageSelection => {
                let bytes = yir_core::session_input_bytes::export_selected(session.state())
                    .map_err(str::to_owned)?;
                staged = (!bytes.is_empty()).then(|| bytes.into_boxed_slice());
                ("event", ExecutionTrace::default())
            }
            Command::Event(args, source) => {
                let replacement = match source {
                    EventInput::Current => None,
                    EventInput::Staged => staged.take(),
                    EventInput::Bytes(bytes) => {
                        staged = None;
                        Some(bytes)
                    }
                };
                if let Some(bytes) = replacement {
                    yir_core::session_input_bytes::try_replacement::<RunFailure>(bytes, || {
                        let trace = session.replacement_event(args)?;
                        if trace.presented_frames.len() > 1 {
                            return Err("replacement event must present at most one frame".into());
                        }
                        send(&mut out, seq, "event", session.state(), &trace)?;
                        Ok(!trace.presented_frames.is_empty())
                    })?;
                    delivered += 1;
                    continue;
                }
                ("event", session.event(args)?)
            }
            Command::Close(args) => (
                "close",
                session
                    .close(args)?
                    .ok_or("native session already closed")?,
            ),
        };
        send(&mut out, seq, role, session.state(), &trace)?;
        if role == "close" {
            return Ok(session.completion_status()?);
        }
        delivered += 1;
    }
}

fn write_export(out: &mut impl Write, seq: usize, bytes: &[u8]) -> std::io::Result<()> {
    writeln!(out, "{PROTOCOL}\texport\t{seq}\t{}", bytes.len())?;
    out.write_all(bytes)?;
    writeln!(out, "{PROTOCOL}\texport-end\t{seq}")?;
    out.flush()
}

#[cfg(test)]
#[path = "event_stream_commit_tests.rs"]
mod commit_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_export_is_pathless_and_shares_the_attached_event_budget() {
        let read = |mut input: &[u8], n| read_command(&mut input, &[], &[], n);
        assert!(read(b"export\n", 0).is_err());
        yir_core::session_input_bytes::scoped(Some(Box::new([])), || {
            assert!(matches!(
                read(b"export\n", MAX_EVENTS - 1),
                Ok(Command::Export)
            ));
            assert!(read(b"export\n", MAX_EVENTS).is_err());
            assert!(read(b"export output.ppm\n", 0).is_err());
            assert!(matches!(
                read(b"close\n", MAX_EVENTS),
                Ok(Command::Close(_))
            ));
        })
        .unwrap();
    }

    #[test]
    fn selection_staging_is_attached_bounded_and_typed() {
        let read = |mut bytes: &[u8], n| read_command(&mut bytes, &[ScalarKind::I64], &[], n);
        for cmd in [b"stage-selection\n".as_slice(), b"apply-staged 7\n"] {
            assert!(read(cmd, 0).is_err());
        }
        yir_core::session_input_bytes::scoped(Some(Box::new([])), || {
            assert!(matches!(read(b"stage-selection\n", MAX_EVENTS - 1), Ok(Command::StageSelection)));
            assert!(matches!(read(b"apply-staged 7\n", MAX_EVENTS - 1), Ok(Command::Event(v, EventInput::Staged)) if v == [Value::Int(7)]));
            for cmd in [b"stage-selection x\n".as_slice(), b"apply-staged true\n"] {
                assert!(read(cmd, 0).is_err());
            }
            for cmd in [b"stage-selection\n".as_slice(), b"apply-staged 7\n"] {
                assert!(read(cmd, MAX_EVENTS).is_err());
            }
        }).unwrap();
    }

    #[test]
    fn replacement_payload_is_bounded_binary_and_requires_opt_in() {
        let read = |input: &mut &[u8], n| read_command(input, &[ScalarKind::I64], &[], n);
        assert!(read(&mut &b"replace 1 3\nx"[..], 0).is_err());
        yir_core::session_input_bytes::scoped(Some(Box::new([])), || {
            let mut stream = &b"replace 3 7\n\0\n\xffclose\n"[..];
            assert!(
                matches!(read(&mut stream, 63), Ok(Command::Event(args, EventInput::Bytes(b)))
                if args == [Value::Int(7)] && *b == [0, 10, 255])
            );
            assert!(matches!(read(&mut stream, 64), Ok(Command::Close(_))));
            for mut bad in [
                b"replace 1048577 7\n".as_slice(),
                b"replace +3 7\n",
                b"replace 03 7\n",
                b"replace 0 true\n",
            ] {
                assert!(read(&mut bad, 0).is_err());
            }
            assert!(read(&mut &b"replace 0 7\n"[..], 64).is_err());
            assert_eq!(
                read(&mut &b"replace 3 7\nab"[..], 0)
                    .err()
                    .unwrap()
                    .terminal,
                Some(yir_core::native_scalar_session::NativeSessionTerminal::HostInputInterrupted)
            );
        })
        .unwrap();
    }

    #[test]
    fn streamed_inputs_are_typed_bounded_and_require_explicit_close() {
        let read = |mut line: &[u8], n| read_command(&mut line, &[ScalarKind::Bool], &[], n);
        assert!(
            matches!(read(b"event true\r\n", 63), Ok(Command::Event(v, EventInput::Current)) if v == [Value::Bool(true)])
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
            read(&vec![b'x'; MAX_ARGUMENT_BYTES + 25], 0)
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
