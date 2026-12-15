use std::path::PathBuf;
use yir_core::{native_scalar_session::ScalarKind, Value};

pub(super) use crate::native_event_wire::MAX_EVENTS;
// Each event may include an input/output path pair in addition to its scalars.
pub(super) const MAX_ARGC: usize = 6 * MAX_EVENTS + 11;
pub(super) const MAX_ARGUMENT_BYTES: usize = 4096;

pub(super) struct Script {
    pub open: Vec<Value>,
    pub file: Option<std::path::PathBuf>,
    pub presented_output: Option<std::path::PathBuf>,
    pub input: EventInput,
}

pub(super) enum EventInput {
    Script {
        events: Vec<ScriptEvent>,
        close: Vec<Value>,
    },
    Stdin {
        event: Vec<ScalarKind>,
        close: Vec<ScalarKind>,
    },
}

pub(super) enum ScriptEvent {
    Call(Vec<Value>),
    Capture {
        args: Vec<Value>,
        output: PathBuf,
    },
    Replace {
        args: Vec<Value>,
        source: PathBuf,
        output: PathBuf,
    },
    ExportSource(PathBuf),
}

pub(super) fn parse(
    arguments: &[&str],
    id: &str,
    kinds: &[Vec<ScalarKind>; 3],
    state_slots: usize,
) -> Result<Script, String> {
    if arguments.len() >= MAX_ARGC || arguments.iter().any(|arg| arg.len() > MAX_ARGUMENT_BYTES) {
        return Err("native application script exceeds its input bounds".to_owned());
    }
    let mut selected = None;
    let mut open = None;
    let mut close = None;
    let mut events = Vec::new();
    let mut stdin = false;
    let mut file = None;
    let mut presented_output = None;
    let mut source: Option<PathBuf> = None;
    let mut destination: Option<PathBuf> = None;
    let mut outputs = std::collections::BTreeSet::new();
    let mut arguments = arguments.iter();
    while let Some(&option) = arguments.next() {
        let value = arguments
            .next()
            .ok_or("native application script option requires a value")?;
        if (source.is_some() || destination.is_some())
            && !matches!(
                option,
                "--event-file" | "--event-frame-output" | "--event-args"
            )
        {
            return Err("document paths must immediately precede their event".into());
        }
        // Path options increase the argument allowance, not the event budget.
        let has_event_slot = events.len() < MAX_EVENTS;
        match option {
            "--application-session" if selected.is_none() => selected = Some(*value),
            "--input-file" if file.is_none() && !value.is_empty() => file = Some((*value).into()),
            "--presented-frame-output" if presented_output.is_none() && !value.is_empty() => {
                presented_output = Some((*value).into());
            }
            "--open-args" if open.is_none() => open = Some(values(value, &kinds[0])?),
            "--event-file" if source.is_none() && !value.is_empty() => {
                source = Some((*value).into());
            }
            "--event-frame-output" if destination.is_none() && !value.is_empty() => {
                destination = Some((*value).into());
            }
            "--event-args" | "--export-source" if !has_event_slot => {
                return Err(format!(
                    "native application script exceeds its input bounds (maximum {MAX_EVENTS} events including source exports)"
                ));
            }
            "--event-args" => {
                let args = values(value, &kinds[1][state_slots..])?;
                events.push(match (source.take(), destination.take()) {
                    (None, None) => ScriptEvent::Call(args),
                    (None, Some(output)) if outputs.insert(output.clone()) => {
                        ScriptEvent::Capture { args, output }
                    }
                    (Some(source), Some(output)) if outputs.insert(output.clone()) => {
                        ScriptEvent::Replace {
                            args,
                            source,
                            output,
                        }
                    }
                    _ => return Err("document events require a unique output path".into()),
                });
            }
            "--export-source" if !value.is_empty() => {
                let path = PathBuf::from(value);
                if !outputs.insert(path.clone()) {
                    return Err("source export needs a unique output path".into());
                }
                events.push(ScriptEvent::ExportSource(path));
            }
            "--close-args" if close.is_none() => {
                close = Some(values(value, &kinds[2][state_slots..])?)
            }
            "--event-input" if !stdin && *value == "stdin" => stdin = true,
            _ => {
                return Err(format!(
                    "unsupported, duplicate or excess native application option `{option}`"
                ))
            }
        }
    }
    if selected != Some(id) {
        return Err("native application session registration identity mismatch".to_owned());
    }
    if source.is_some() || destination.is_some() {
        return Err("document paths require an event".into());
    }
    if presented_output
        .as_ref()
        .is_some_and(|p| outputs.contains(p))
    {
        return Err("script outputs need distinct paths".into());
    }
    if events
        .iter()
        .any(|e| matches!(e, ScriptEvent::Replace { .. } | ScriptEvent::Capture { .. }))
        && presented_output.is_some()
    {
        return Err("document outputs cannot be combined with --presented-frame-output".into());
    }
    if stdin && presented_output.is_some() {
        return Err("--presented-frame-output requires a scripted close, not stdin".to_owned());
    }
    Ok(Script {
        file,
        presented_output,
        open: open.ok_or("--open-args is required (use an empty value for no arguments)")?,
        input: if stdin {
            if !events.is_empty() || close.is_some() {
                return Err(
                    "--event-input stdin cannot be combined with --event-args or --close-args"
                        .into(),
                );
            }
            EventInput::Stdin {
                event: kinds[1][state_slots..].to_vec(),
                close: kinds[2][state_slots..].to_vec(),
            }
        } else {
            EventInput::Script {
                events,
                close: close
                    .ok_or("--close-args is required (use an empty value for no arguments)")?,
            }
        },
    })
}

pub(super) fn values(raw: &str, kinds: &[ScalarKind]) -> Result<Vec<Value>, String> {
    let tokens = if raw.is_empty() {
        Vec::new()
    } else {
        raw.split(',').collect::<Vec<_>>()
    };
    if tokens.len() != kinds.len() {
        return Err("native application script scalar argument count mismatch".to_owned());
    }
    tokens
        .iter()
        .zip(kinds)
        .map(|(token, kind)| {
            let value = match kind {
                ScalarKind::Bool => token.parse().ok().map(Value::Bool),
                ScalarKind::I32 => token.parse().ok().map(Value::I32),
                ScalarKind::I64 => token.parse().ok().map(Value::Int),
                ScalarKind::F32 => token.parse().ok().map(Value::F32),
                ScalarKind::F64 => token.parse().ok().map(Value::F64),
            };
            value.ok_or_else(|| format!("invalid native scalar argument for {kind:?}"))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_event_limit(result: Result<Script, String>) {
        let error = result.err().expect("a 65th event must fail before open");
        assert!(
            error.contains("native application script exceeds its input bounds")
                && error.contains("64 events including source exports"),
            "{error}"
        );
    }

    #[test]
    fn file_option_preserves_the_script_event_budget() {
        let kinds = [vec![], vec![], vec![]];
        let mut args = vec![
            "--application-session",
            "window",
            "--open-args",
            "",
            "--close-args",
            "",
            "--input-file",
            "frame.ppm",
            "--presented-frame-output",
            "out.ppm",
        ];
        for _ in 0..MAX_EVENTS {
            args.extend(["--event-args", ""]);
        }
        let parsed = parse(&args, "window", &kinds, 0).unwrap();
        assert!(
            matches!(parsed.input, EventInput::Script { events, .. } if events.len() == MAX_EVENTS)
        );
        args.extend(["--event-args", ""]);
        assert_event_limit(parse(&args, "window", &kinds, 0));
    }

    #[test]
    fn all_document_events_fit_without_raising_the_event_limit() {
        let mut args = [
            "--application-session",
            "batch",
            "--open-args",
            "",
            "--close-args",
            "",
        ]
        .map(str::to_owned)
        .to_vec();
        for i in 0..=MAX_EVENTS {
            args.extend([
                "--event-file".into(),
                "shared-input".into(),
                "--event-frame-output".into(),
                format!("out-{i}"),
                "--event-args".into(),
                String::new(),
            ]);
            if i + 1 >= MAX_EVENTS {
                let refs = args.iter().map(String::as_str).collect::<Vec<_>>();
                assert_eq!(
                    parse(&refs, "batch", &[vec![], vec![], vec![]], 0).is_ok(),
                    i + 1 == MAX_EVENTS
                );
            }
        }
    }

    #[test]
    fn document_paths_belong_to_exactly_one_script_event() {
        let kinds = [vec![], vec![], vec![]];
        let prefix = [
            "--application-session",
            "batch",
            "--open-args",
            "",
            "--close-args",
            "",
        ];
        let parse_tail = |opts: &[&str]| parse(&[&prefix[..], opts].concat(), "batch", &kinds, 0);
        let first = [
            "--event-file",
            "a",
            "--event-frame-output",
            "one",
            "--event-args",
            "",
        ];
        let EventInput::Script { events, .. } =
            parse_tail(&[&first[..], &["--event-args", ""]].concat())
                .unwrap()
                .input
        else {
            panic!("script expected")
        };
        assert_eq!(events.len(), 2);
        assert!(
            matches!(&events[0], ScriptEvent::Replace { source, output, .. } if source == std::path::Path::new("a") && output == std::path::Path::new("one"))
        );
        assert!(matches!(events[1], ScriptEvent::Call(_)));
        for tail in [
            &first[..2],
            &first[..4],
            &["--event-file", "a", "--event-args", ""],
            &["--event-file", "a", "--event-input", "stdin"],
            &[
                "--event-frame-output",
                "",
                "--event-file",
                "a",
                "--event-args",
                "",
            ],
        ] {
            assert!(parse_tail(tail).is_err(), "{tail:?}");
        }
        for extra in [
            &first[..],
            &first[2..],
            &["--presented-frame-output", "last"],
            &["--event-input", "stdin"],
        ] {
            assert!(parse_tail(&[&first[..], extra].concat()).is_err());
        }
        let EventInput::Script { events, .. } = parse_tail(&first[2..]).unwrap().input else {
            panic!("script expected")
        };
        assert!(
            matches!(events.as_slice(), [ScriptEvent::Capture { output, .. }] if output == std::path::Path::new("one"))
        );
        assert!(
            parse_tail(&[&first[2..], &["--presented-frame-output", "last"]].concat()).is_err()
        );
    }

    #[test]
    fn source_queries_are_ordered_counted_and_cannot_consume_replacement_paths() {
        let kinds = [vec![], vec![], vec![]];
        let prefix = [
            "--application-session",
            "batch",
            "--open-args",
            "",
            "--close-args",
            "",
        ];
        let parse_tail = |t: &[&str]| parse(&[&prefix[..], t].concat(), "batch", &kinds, 0);
        let EventInput::Script { events, .. } = parse_tail(&[
            "--event-args",
            "",
            "--export-source",
            "raw",
            "--event-args",
            "",
            "--presented-frame-output",
            "displayed",
        ])
        .unwrap()
        .input
        else {
            panic!("expected script")
        };
        assert!(
            matches!(events.as_slice(),[ScriptEvent::Call(_),ScriptEvent::ExportSource(p),ScriptEvent::Call(_)] if p == std::path::Path::new("raw"))
        );
        for bad in [
            &["--export-source", ""][..],
            &["--export-source", "raw", "--export-source", "raw"],
            &["--export-source", "raw", "--presented-frame-output", "raw"],
            &[
                "--export-source",
                "raw",
                "--event-file",
                "in",
                "--event-frame-output",
                "raw",
                "--event-args",
                "",
            ],
            &[
                "--event-file",
                "in",
                "--export-source",
                "raw",
                "--event-args",
                "",
            ],
        ] {
            assert!(parse_tail(bad).is_err(), "{bad:?}");
        }
        assert!(parse(
            &[
                "--application-session",
                "batch",
                "--open-args",
                "",
                "--export-source",
                "raw",
                "--event-input",
                "stdin"
            ],
            "batch",
            &kinds,
            0
        )
        .is_err());
        let mut tail = ["--event-args", ""].repeat(MAX_EVENTS - 1);
        tail.extend(["--export-source", "raw"]);
        assert!(parse_tail(&tail).is_ok());
        tail.extend(["--export-source", "another"]);
        assert_event_limit(parse_tail(&tail));
    }

    #[test]
    fn presented_output_rejects_streamed_duplicate_and_empty_paths() {
        let kinds = [vec![], vec![], vec![]];
        for tail in [
            vec![
                "--event-input",
                "stdin",
                "--presented-frame-output",
                "out.ppm",
            ],
            vec!["--close-args", "", "--presented-frame-output", ""],
            vec![
                "--close-args",
                "",
                "--presented-frame-output",
                "first",
                "--presented-frame-output",
                "second",
            ],
        ] {
            let mut args = vec!["--application-session", "reload", "--open-args", ""];
            args.extend(tail);
            assert!(parse(&args, "reload", &kinds, 0).is_err());
        }
    }
}
