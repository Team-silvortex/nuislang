//! Explicit execution is separate from the launcher-manifest inspection path.
use super::{
    parse_nsb_image_header, report::json_string_array, scan_container_loader, scan_payload_region,
};
use nuis_runtime::device_image::{DeviceImage, DeviceRegistration};
use std::fs;

pub(super) fn run(args: &[String], catalog: &[DeviceRegistration]) -> Result<String, String> {
    let mut path = None;
    let mut inputs = Vec::new();
    let mut json = false;
    let mut args = args.iter();
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--nsb" if path.is_none() => path = Some(args.next().ok_or("--nsb expects a path")?),
            "--input" => inputs.push(
                args.next()
                    .ok_or("--input expects an i64")?
                    .parse::<i64>()
                    .map_err(|_| "--input expects an i64")?,
            ),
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
    let calls = image.run(&inputs)?;
    let rows = inputs
        .iter()
        .zip(calls)
        .map(|(input, call)| {
            let value = call.value;
            if json {
                format!(
                    "{{\"input\":{input},\"value\":{value},\"clock\":[{}],\"effects\":[{}]}}",
                    json_string_array(&call.clock_events),
                    json_string_array(&call.effects)
                )
            } else {
                format!(
                    "input={input} value={value} clock={} effects={}",
                    call.clock_events.join(","),
                    call.effects.len()
                )
            }
        })
        .collect::<Vec<_>>();
    Ok(if json {
        format!(
            "{{\"protocol\":\"nuis-host-device-image-v1\",\"calls\":[{}]}}",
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
