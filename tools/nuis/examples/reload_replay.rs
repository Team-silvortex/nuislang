//! Independent read-only consumer for the reload window's saved color/gray pair.
use std::{env, fs, path::PathBuf, process::ExitCode};

use yir_core::{session_input_bytes, ProviderCompletionClockKind, Value};
use yir_runtime_host::{with_registered_provider_application_session, ApplicationProviderSource};

fn replay() -> Result<(), String> {
    let paths: Vec<_> = env::args_os().skip(1).map(PathBuf::from).collect();
    let [yir, input, stream, captures] = paths.as_slice() else {
        return Err("expected YIR INPUT_PPM RESULT_STREAM CAPTURE_DIRECTORY".into());
    };
    let source = fs::read_to_string(yir).map_err(|e| e.to_string())?;
    let bytes = fs::read(input).map_err(|e| e.to_string())?;
    let args = |a, b| vec![Value::Int(a), Value::Int(b)];

    // The input snapshot lives on the thread that invokes the registered callbacks.
    session_input_bytes::scoped(Some(bytes.into_boxed_slice()), || {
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
                for (kind, code, index) in [(0, 0, Some(0)), (1, 71, None), (1, 32, Some(1))] {
                    let trace = session.event(args(kind, code))?;
                    let Some(index) = index else {
                        if !trace.presented_frames.is_empty()
                            || trace.provider_completion_witnesses != previous
                        {
                            return Err("grayscale edit consumed a frame".into());
                        }
                        continue;
                    };
                    let [frame] = trace.presented_frames.as_slice() else {
                        return Err(format!("expected exactly one frame at index {index}"));
                    };
                    let expected = fs::read(captures.join(format!("installed-{index}.rgba")))
                        .map_err(|e| e.to_string())?;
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
                    println!(
                        "frame {index} {} {} {tick}",
                        witness.source, witness.resource
                    );
                    previous = trace.provider_completion_witnesses;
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
