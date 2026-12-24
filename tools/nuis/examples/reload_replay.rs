//! Read-only replay of the reload window's recorded edits and draws.
use std::{
    collections::BTreeMap,
    env, fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

use yir_core::{
    provider_runtime_ipc::hash_bytes, session_input_bytes, ProviderCompletionClockKind, Value,
};
use yir_runtime_host::{
    native_event_reply::MAX_EVENTS, snapshot_session_input,
    with_registered_provider_application_session, ApplicationProviderSource,
};

const SPACE: i64 = 32;

fn recorded_keys(captures: &Path) -> Result<Vec<i64>, String> {
    let bytes = snapshot_session_input(&captures.join("responder-keys.txt"))?;
    let keys = std::str::from_utf8(&bytes).map_err(|e| e.to_string())?;
    if keys.lines().count() >= MAX_EVENTS {
        return Err("responder keys exceed the window event budget".into());
    }
    keys.lines()
        .enumerate()
        .map(|(index, code)| {
            code.parse::<u32>()
                .ok()
                .filter(|&value| char::from_u32(value).is_some())
                .map(i64::from)
                .ok_or_else(|| format!("invalid responder key on line {}", index + 1))
        })
        .collect()
}

#[derive(Debug)]
struct Replacement {
    bytes: Box<[u8]>,
    expect_no_frame: bool,
}

// Sequence 1 is the initial render. Edits and rejected replacements both
// advance the event number without consuming a result from the draw stream.
fn recorded_inputs(captures: &Path, keys: &[i64]) -> Result<BTreeMap<usize, Replacement>, String> {
    let manifest = snapshot_session_input(&captures.join("replacements.tsv"))?;
    let rows = std::str::from_utf8(&manifest).map_err(|e| e.to_string())?;
    parse_replacements(rows, keys, |sequence| {
        snapshot_session_input(&captures.join(format!("replacement-{sequence}.bin")))
    })
}

// A missing refusal row turns a Space into a redraw. On equal successive
// draws it could consume the next result before the queue reports exhaustion.
// Require evidence for every requested draw, not permission to skip callbacks.
fn check_capture_budget(
    keys: &[i64],
    inputs: &BTreeMap<usize, Replacement>,
    installed: impl Fn(usize) -> bool,
) -> Result<(), String> {
    // Parsing has already bound each refusal to a distinct Space.
    let spaces = keys.iter().filter(|&&code| code == SPACE).count();
    let refusals = inputs.values().filter(|r| r.expect_no_frame).count();
    let draws = 1 + spaces - refusals;
    for i in 0..draws {
        if !installed(i) {
            return Err(format!("missing installed frame {i} for recorded inputs"));
        }
    }
    Ok(())
}

fn parse_replacements(
    rows: &str,
    keys: &[i64],
    snapshot: impl Fn(usize) -> Result<Box<[u8]>, String>,
) -> Result<BTreeMap<usize, Replacement>, String> {
    let mut inputs = BTreeMap::new();
    let mut previous = 1;
    for row in rows.lines() {
        let sequence = row
            .split_once('\t')
            .and_then(|(event, _)| event.parse::<usize>().ok())
            .ok_or("invalid replacement event")?;
        if sequence <= previous || keys.get(sequence - 2) != Some(&SPACE) {
            return Err("expected increasing replacement events on Space".into());
        }
        // The original three columns require a presentation. Only an explicit
        // window acknowledgement can witness a no-frame replacement.
        let attachment = row.strip_suffix("\tno-frame");
        let bytes = snapshot(sequence)?;
        if attachment.unwrap_or(row)
            != format!("{sequence}\t{}\t{}", bytes.len(), hash_bytes(&bytes))
        {
            return Err(format!("replacement input mismatch at event {sequence}"));
        }
        previous = sequence;
        inputs.insert(
            sequence,
            Replacement {
                bytes,
                expect_no_frame: attachment.is_some(),
            },
        );
    }
    if inputs.is_empty() {
        return Err("missing recorded replacement".into());
    }
    Ok(inputs)
}

fn replay() -> Result<(), String> {
    const GRAY: i64 = 71;
    const FLIP: i64 = 70;
    const USAGE: &str = "expected YIR INPUT_PPM RESULT_STREAM CAPTURE_DIRECTORY \
                         [--skip-grayscale|--flip-after-grayscale|--three-frames|--recorded-keys|--recorded-inputs]";
    let mut cli = env::args_os().skip(1);
    let paths: Vec<_> = cli.by_ref().take(4).map(PathBuf::from).collect();
    let [yir, input, stream, captures] = paths.as_slice() else {
        return Err(USAGE.into());
    };
    let mut replacements = BTreeMap::new();
    let keys = match (cli.next(), cli.next()) {
        (None, None) => vec![GRAY, SPACE],
        (Some(flag), None) if flag == "--skip-grayscale" => vec![SPACE],
        (Some(flag), None) if flag == "--flip-after-grayscale" => vec![GRAY, FLIP, SPACE],
        (Some(flag), None) if flag == "--three-frames" => vec![GRAY, SPACE, FLIP, SPACE],
        (Some(flag), None) if flag == "--recorded-keys" => recorded_keys(captures)?,
        (Some(flag), None) if flag == "--recorded-inputs" => {
            let keys = recorded_keys(captures)?;
            replacements = recorded_inputs(captures, &keys)?;
            keys
        }
        _ => return Err(USAGE.into()),
    };
    // Only Space requests another frame. Nuis interprets the edits between draws.
    if keys.last() != Some(&SPACE) {
        return Err("expected a final Space redraw".into());
    }
    let installed = |i| captures.join(format!("installed-{i}.rgba"));
    if !replacements.is_empty() {
        check_capture_budget(&keys, &replacements, |i| installed(i).is_file())?;
    }
    let source = fs::read_to_string(yir).map_err(|e| e.to_string())?;
    let bytes = snapshot_session_input(input)?;
    let args = |a, b| vec![Value::Int(a), Value::Int(b)];

    // The input snapshot lives on the thread that invokes the registered callbacks.
    session_input_bytes::scoped(Some(bytes), || {
        with_registered_provider_application_session(
            &source,
            ApplicationProviderSource::Replay(stream),
            "reload",
            args(160, 120),
            |session, opened| {
                println!("opened");
                if !opened.presented_frames.is_empty()
                    || !opened.provider_completion_witnesses.is_empty()
                {
                    return Err("unexpected frame or completion at open".into());
                }
                let mut previous = opened.provider_completion_witnesses;
                let mut last_tick = None;
                let mut index = 0;
                let events = std::iter::once((0, 0)).chain(keys.into_iter().map(|code| (1, code)));
                for (offset, (kind, code)) in events.enumerate() {
                    let sequence = offset + 1;
                    let replacement = replacements.remove(&sequence);
                    let before = replacement
                        .as_ref()
                        .filter(|r| r.expect_no_frame)
                        .map(|_| session.state().clone());
                    let input = replacement.map(|r| r.bytes);
                    session.deliver_input_event(args(kind, code), input, |state, trace| {
                        // Replay the callback, never skip it based on the recorded outcome.
                        if let Some(committed) = before {
                            if !trace.presented_frames.is_empty()
                                || trace.provider_completion_witnesses != previous
                                || *state != committed
                            {
                                return Err(format!(
                                    "replacement event {sequence} did not preserve the session"
                                ));
                            }
                            println!("replacement-no-frame {sequence} {index}");
                            return Ok(());
                        }
                        if kind == 1 && code != SPACE {
                            if !trace.presented_frames.is_empty()
                                || trace.provider_completion_witnesses != previous
                            {
                                return Err(format!("filter key {code} consumed a frame"));
                            }
                            return Ok(());
                        }
                        let [frame] = trace.presented_frames.as_slice() else {
                            return Err(format!("expected exactly one frame at index {index}"));
                        };
                        let expected = fs::read(installed(index)).map_err(|e| e.to_string())?;
                        if (frame.width, frame.height) != (160, 120)
                            || frame.rgba8.as_ref() != Some(&expected)
                        {
                            return Err(format!("replay disagrees with installed frame {index}"));
                        }
                        let mut draws = trace
                            .provider_completion_witnesses
                            .values()
                            .filter(|w| w.clock_kind == ProviderCompletionClockKind::PhysicalFence);
                        let witness = draws.next().ok_or("missing draw completion")?;
                        if draws.next().is_some() {
                            return Err("unexpected additional draw site".into());
                        }
                        let tick = witness
                            .physical_source_clock
                            .ok_or("missing recorded clock")?;
                        if last_tick.is_some_and(|last| tick <= last) {
                            return Err(format!("non-advancing completion at frame {index}"));
                        }
                        last_tick = Some(tick);
                        println!(
                            "frame {index} {} {} {tick}",
                            witness.source, witness.resource
                        );
                        previous.clone_from(&trace.provider_completion_witnesses);
                        index += 1;
                        Ok(())
                    })?;
                }
                let closed = session.close(args(0, 0))?.ok_or("missing close")?;
                if !closed.presented_frames.is_empty()
                    || closed.provider_completion_witnesses != previous
                {
                    return Err("unexpected frame or completion at close".into());
                }
                Ok(())
            },
        )
    })?
}

fn main() -> ExitCode {
    match replay() {
        Ok(()) => {
            // The runtime has also checked that the replay queue is empty.
            println!("finished");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEYS: &[i64] = &[71, SPACE, 70, SPACE, 85, SPACE, SPACE, 85, SPACE];

    fn row(event: usize, bytes: &[u8]) -> String {
        format!("{event}\t{}\t{}\n", bytes.len(), hash_bytes(bytes))
    }

    #[test]
    fn snapshots_follow_event_numbers_not_presentation_counts() {
        let records = row(8, &[8]) + &row(10, &[10]);
        let mut inputs =
            parse_replacements(&records, KEYS, |seq| Ok(Box::new([seq as u8]))).unwrap();
        let consumed: Vec<_> = (1..=KEYS.len() + 1)
            .filter_map(|seq| inputs.remove(&seq).map(|input| (seq, input.bytes[0])))
            .collect();
        assert_eq!(consumed, [(8, 8), (10, 10)]);
        assert!(inputs.is_empty());
    }

    #[test]
    fn no_frame_is_an_observed_outcome_not_a_missing_attachment() {
        let keys = [SPACE, SPACE, 85, SPACE];
        let second = row(3, b"short").replace('\n', "\tno-frame\n");
        let records = row(2, b"full") + &second;
        let inputs = parse_replacements(&records, &keys, |seq| {
            Ok(if seq == 2 {
                Box::new(*b"full")
            } else {
                Box::new(*b"short")
            })
        })
        .unwrap();
        assert!(!inputs[&2].expect_no_frame);
        assert!(inputs[&3].expect_no_frame);
        assert_eq!(inputs[&3].bytes.as_ref(), b"short");
        for bad in [
            second.replace("no-frame", "skip"),
            second.replace("no-frame", "no-frame\tno-frame"),
            second.replace("no-frame", "no-frame\t"),
            second.replacen("3\t", "4\t", 1),
        ] {
            assert!(parse_replacements(&bad, &keys, |_| Ok(Box::new(*b"short"))).is_err());
        }
        assert!(parse_replacements(&second, &keys, |_| Err("missing".into())).is_err());
        assert!(parse_replacements(&second, &keys, |_| Ok(Box::new(*b"other"))).is_err());
    }

    #[test]
    fn a_missing_refusal_must_not_borrow_the_next_identical_draw() {
        let keys = [71, SPACE, 70, SPACE, 85, SPACE, SPACE, SPACE, 85, SPACE];
        let portrait = row(8, b"p");
        let short = row(9, b"x");
        let expected = "missing installed frame 6 for recorded inputs";
        let parse = |rows: &str| {
            parse_replacements(rows, &keys, |seq| {
                Ok(Box::new([if seq == 8 { b'p' } else { b'x' }]))
            })
            .unwrap()
        };
        for bad in [portrait.clone(), portrait.clone() + &short] {
            assert_eq!(
                check_capture_budget(&keys, &parse(&bad), |i| i < 6).unwrap_err(),
                expected
            );
        }
        let records = portrait + &short.replace('\n', "\tno-frame\n");
        let inputs = parse(&records);
        check_capture_budget(&keys, &inputs, |i| i < 6).unwrap();
        assert!(check_capture_budget(&keys, &inputs, |i| i != 4).is_err());
    }

    #[test]
    fn replacement_requires_one_ordered_row_per_attached_space() {
        let good = row(8, b"p6");
        for rows in [
            String::new(),
            row(0, b"p6"),
            row(1, b"p6"),
            row(9, b"p6"),
            row(11, b"p6"),
            row(usize::MAX, b"p6"),
            good.repeat(2),
            row(10, b"p6") + &good,
            format!("0{good}"),
            good.replace("\t2\t", "\t3\t"),
            good.replace('\n', "\tfile\n"),
            good.replace('8', "bad"),
        ] {
            assert!(
                parse_replacements(&rows, KEYS, |_| Ok(Box::new(*b"p6"))).is_err(),
                "{rows:?}"
            );
        }
    }

    #[test]
    fn missing_or_different_bytes_cannot_reuse_an_attachment() {
        let records = row(8, b"new");
        assert!(parse_replacements(&records, KEYS, |_| Err("missing".into())).is_err());
        let err = parse_replacements(&records, KEYS, |_| Ok(Box::new(*b"old"))).unwrap_err();
        assert_eq!(err, "replacement input mismatch at event 8");
    }
}
