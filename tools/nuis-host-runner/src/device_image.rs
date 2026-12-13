//! Explicit execution is separate from the launcher-manifest inspection path.
use super::{
    parse_nsb_image_header, report::json_string_array, scan_container_loader, scan_payload_region,
};
use nuis_runtime::device_image::{
    DeviceCall, DeviceImage, DeviceInput, DeviceRegistration, FrameBufferPool, HeapBuffer,
    WindowAccess, MAX_FRAMES_IN_FLIGHT,
};
use std::fs;

#[derive(Debug, PartialEq)]
enum Echo {
    Number(i64),
    Windows(&'static str, Vec<String>),
}

impl Echo {
    fn render(self, json: bool) -> String {
        match self {
            Self::Number(value) => value.to_string(),
            Self::Windows(key, routes) if json => {
                format!("{{\"{key}\":[{}]}}", json_string_array(&routes))
            }
            Self::Windows(_, routes) => routes.join(","),
        }
    }
}

fn parse_words(text: &str) -> Result<(&str, Vec<i64>), String> {
    let (selector, words) = text
        .split_once(':')
        .ok_or("expected selector:word,word,...")?;
    let words = words
        .split(',')
        .map(str::parse::<i64>)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| "invalid i64 word")?;
    Ok((selector, words))
}

type Binding<'a> = (&'a str, WindowAccess, std::ops::Range<usize>);

fn parse_routes<'a>(flag: &str, selector: &'a str) -> Result<Vec<Binding<'a>>, String> {
    let mut routes = Vec::new();
    for binding in selector.split(',') {
        let (family, range) = binding
            .split_once('=')
            .ok_or("expected family=start..end")?;
        let (start, end) = range
            .split_once("..")
            .ok_or("expected a half-open window")?;
        let start = start.parse::<usize>().map_err(|_| "invalid window start")?;
        let end = end.parse::<usize>().map_err(|_| "invalid window end")?;
        if flag == "--input-buffer-mixed" {
            let (family, mode) = family
                .split_once('/')
                .ok_or("expected family/read or family/write")?;
            let access = match mode {
                "read" => WindowAccess::Read,
                "write" => WindowAccess::Write,
                _ => return Err("expected read or write access".into()),
            };
            routes.push((family, access, start..end));
        } else {
            routes.push((family, WindowAccess::Write, start..end));
        }
    }
    if flag == "--input-buffer-mixed"
        && (!routes.iter().any(|r| r.1 == WindowAccess::Read)
            || !routes.iter().any(|r| r.1 == WindowAccess::Write))
    {
        return Err("mixed Buffer requires both read and write windows".into());
    }
    Ok(routes)
}

fn parse_input(flag: &str, text: &str) -> Result<(Echo, DeviceInput), String> {
    if flag == "--input" {
        let value = text.parse().map_err(|_| "--input expects an i64")?;
        return Ok((Echo::Number(value), DeviceInput::scalar(value)));
    }
    let (selector, words) = parse_words(text)?;
    if matches!(
        flag,
        "--input-buffer-windows" | "--input-buffer-writes" | "--input-buffer-mixed"
    ) {
        let routes = parse_routes(flag, selector)?;
        let plain = routes.iter().map(|(name, _, range)| (*name, range.clone()));
        let buffer = HeapBuffer { elements: words };
        let (key, input) = match flag {
            "--input-buffer-writes" => ("writes", DeviceInput::buffer_writes(buffer, plain)?),
            "--input-buffer-mixed" => ("mixed", DeviceInput::buffer_mixed(buffer, routes)?),
            _ => ("windows", DeviceInput::buffer_windows(buffer, plain)?),
        };
        return Ok((
            Echo::Windows(key, selector.split(',').map(str::to_owned).collect()),
            input,
        ));
    }
    let index = selector
        .parse::<usize>()
        .map_err(|_| "invalid word index")?;
    let echo = *words.get(index).ok_or("shared word index out of bounds")?;
    let input = match flag {
        "--input-buffer" => DeviceInput::buffer(HeapBuffer { elements: words }, index)?,
        "--input-bytes" => DeviceInput::bytes(words, index)?,
        _ => return Err("unknown device input".into()),
    };
    Ok((Echo::Number(echo), input))
}

// Keep just the input template and a bounded summary, not a row per frame.
fn repeat_pooled(
    image: DeviceImage,
    inputs: &[(&str, &str)],
    count: usize,
    slots: usize,
    json: bool,
) -> Result<String, String> {
    let [(flag @ ("--input-buffer-mixed" | "--input-buffer-writes"), text)] = inputs else {
        return Err("--repeat-pooled requires one writable Buffer input".into());
    };
    let (selector, words) = parse_words(text)?;
    let pool = FrameBufferPool::new(slots, words.len(), parse_routes(flag, selector)?)?;
    let mut buffers = std::collections::BTreeSet::new();
    let mut frames = 0;
    let mut last = 0;
    image.run_pooled_frames(
        pool,
        count,
        |_, buffer| {
            buffer.copy_from_slice(&words);
            Ok(())
        },
        |index, frame| {
            buffers.insert(frame.words().as_ptr() as usize);
            if index != frames || buffers.len() > slots {
                return Err("unexpected pooled frame or allocation".into());
            }
            last = frame.call().value;
            frame.return_buffer()?;
            frames += 1;
            Ok(())
        },
    )?;
    if frames != count {
        return Err("missing pooled frame".into());
    }
    let distinct = buffers.len();
    let reuses = frames - distinct;
    Ok(if json {
        format!(
            r#"{{"protocol":"nuis-host-buffer-pool-v1","frames":{frames},"slots":{slots},"distinct_buffers":{distinct},"reuses":{reuses},"last_value":{last}}}"#
        )
    } else {
        format!("frames={frames} slots={slots} distinct_buffers={distinct} reuses={reuses} last_value={last}")
    })
}

pub(super) fn run(args: &[String], catalog: &[DeviceRegistration]) -> Result<String, String> {
    let mut path = None;
    let mut inputs = Vec::new();
    let mut depth = None;
    let mut repeat = None;
    let mut json = false;
    let mut args = args.iter();
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--nsb" if path.is_none() => path = Some(args.next().ok_or("--nsb expects a path")?),
            "--repeat-pooled" if repeat.is_none() => {
                repeat = Some(
                    args.next()
                        .and_then(|v| v.parse::<usize>().ok())
                        .filter(|n| *n != 0)
                        .ok_or("--repeat-pooled expects a positive count")?,
                );
            }
            "--frames-in-flight" if depth.is_none() => {
                depth = Some(
                    args.next()
                        .and_then(|v| v.parse::<usize>().ok())
                        .filter(|n| (1..=MAX_FRAMES_IN_FLIGHT).contains(n))
                        .ok_or_else(|| {
                            format!("--frames-in-flight expects 1..={MAX_FRAMES_IN_FLIGHT}")
                        })?,
                );
            }
            "--input"
            | "--input-buffer"
            | "--input-bytes"
            | "--input-buffer-windows"
            | "--input-buffer-mixed"
            | "--input-buffer-writes" => inputs.push((
                flag.as_str(),
                args.next()
                    .ok_or_else(|| format!("{flag} expects a value"))?
                    .as_str(),
            )),
            "--json" => json = true,
            _ => return Err(format!("unsupported device image argument: {flag}")),
        }
    }
    let path = path.ok_or("--invoke-yir requires --nsb")?;
    if inputs.is_empty() {
        return Err("--invoke-yir requires at least one --input".into());
    }
    let bytes = fs::read(path).map_err(|e| format!("cannot read {path}: {e}"))?;
    let region = parse_nsb_image_header(&bytes)
        .and_then(|header| header.payload_region(&bytes))
        .ok_or("invalid NSB image header")?;
    let scan = scan_payload_region(Some(region));
    let loader = scan_container_loader(Some(region), &scan.kind);
    if !loader.handoff_ready {
        return Err(format!(
            "container handoff refused: {}",
            loader.handoff_blockers.join(", ")
        ));
    }
    let image = DeviceImage::load(&bytes, catalog)?;
    if let Some(count) = repeat {
        return repeat_pooled(image, &inputs, count, depth.unwrap_or(1), json);
    }
    let (echoes, inputs): (Vec<_>, Vec<_>) = inputs
        .into_iter()
        .map(|(flag, text)| parse_input(flag, text))
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .unzip();
    let version = if depth.is_some() {
        3
    } else if echoes.iter().any(|echo| matches!(echo, Echo::Windows(..))) {
        2
    } else {
        1
    };
    let mut rows = Vec::with_capacity(echoes.len());
    let mut echoes = echoes.into_iter();
    let mut deliver = |index: usize, call: DeviceCall| -> Result<(), String> {
        let input = echoes
            .next()
            .ok_or("unexpected device result")?
            .render(json);
        let frame = match depth {
            Some(_) if json => format!("\"frame\":{index},"),
            Some(_) => format!("frame={index} "),
            None => String::new(),
        };
        let value = call.value;
        let output = call
            .buffer
            .map(|buffer| {
                let words = buffer
                    .elements
                    .iter()
                    .map(i64::to_string)
                    .collect::<Vec<_>>()
                    .join(",");
                if json {
                    format!(",\"buffer\":[{words}]")
                } else {
                    format!(" buffer=[{words}]")
                }
            })
            .unwrap_or_default();
        rows.push(if json {
                format!(
                    "{{{frame}\"input\":{input},\"value\":{value}{output},\"clock\":[{}],\"effects\":[{}]}}",
                    json_string_array(&call.clock_events),
                    json_string_array(&call.effects)
                )
            } else {
                format!(
                    "{frame}input={input} value={value}{output} clock={} effects={}",
                    call.clock_events.join(","),
                    call.effects.len()
                )
            });
        Ok(())
    };
    if let Some(depth) = depth {
        image.run_frames(inputs, depth, deliver)?;
    } else {
        for (index, call) in image.run_inputs(inputs)?.into_iter().enumerate() {
            deliver(index, call)?;
        }
    }
    if echoes.next().is_some() {
        return Err("missing device result".into());
    }
    Ok(if json {
        format!(
            "{{\"protocol\":\"nuis-host-device-image-v{version}\",\"calls\":[{}]}}",
            rows.join(",")
        )
    } else {
        rows.join("\n")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_window_is_bounded_and_cannot_be_redefined() {
        for value in ["0", "-1", "32x", "33", ""] {
            let args = ["--frames-in-flight", value].map(String::from);
            assert!(run(&args, &[]).unwrap_err().contains("--frames-in-flight"));
        }
        let args = ["--frames-in-flight", "1", "--frames-in-flight", "2"].map(String::from);
        assert!(run(&args, &[]).unwrap_err().contains("unsupported"));
    }

    #[test]
    fn shared_input_requires_an_in_bounds_word() {
        for flag in ["--input-buffer", "--input-bytes"] {
            for input in ["7", "-1:7", "0:", "0:7,", "2:7,8", "0:7,no"] {
                assert!(parse_input(flag, input).is_err(), "{flag} {input}");
            }
            assert_eq!(parse_input(flag, "1:7,-5,11").unwrap().0, Echo::Number(-5));
        }
    }

    #[test]
    fn window_arguments_require_distinct_readers_and_valid_ranges() {
        let flag = "--input-buffer-windows";
        for routes in [
            "a=0..2",
            "a=0..1,a=1..2",
            "a=0..3,b=1..1",
            "a=0..1,b=2..4",
            "a=0..1,b=1..=2",
            "a=0..2,b=-1..2",
            "0..2,b=1..3",
        ] {
            assert!(
                parse_input(flag, &format!("{routes}:1,2,3")).is_err(),
                "{routes}"
            );
        }
        assert!(parse_input(flag, "a=0..2,b=1..3:1,2,3").is_ok());
        let write = "--input-buffer-writes";
        assert!(parse_input(write, "a=0..2,b=1..3:1,2,3").is_err());
        assert!(parse_input(write, "b=2..3,a=0..2:1,2,3").is_ok());
    }

    #[test]
    fn mixed_windows_require_distinct_explicit_access_modes() {
        let flag = "--input-buffer-mixed";
        for binding in [
            "a=0..2,b/read=1..3",
            "a/rw=0..2,b/read=1..3",
            "a/read=0..2,b/read=1..3",
            "a/write=0..1,b/write=1..3",
            "a/read=0..1,a/write=1..3",
            "a/read=0..1,b/write=1..4",
        ] {
            assert!(
                parse_input(flag, &format!("{binding}:1,2,3")).is_err(),
                "{binding}"
            );
        }
        // A well-formed overlap still needs the loaded graph's clock proof.
        assert!(parse_input(flag, "a/write=0..2,b/read=1..3:1,2,3").is_ok());
    }

    #[test]
    fn device_execution_never_accepts_external_launcher_overrides() {
        for flag in [
            "--manifest",
            "--lifecycle-hook",
            "--scheduler-entry",
            "--invoke-native-entry",
            "--nsb",
        ] {
            let args = ["--nsb", "app.nsb", "--input", "-2", flag].map(String::from);
            assert!(run(&args, &[]).unwrap_err().contains("unsupported"));
        }
        assert!(run(&["--nsb".into(), "app.nsb".into()], &[])
            .unwrap_err()
            .contains("--input"));
    }
}
