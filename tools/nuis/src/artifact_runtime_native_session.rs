use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

#[path = "native_session_commands.rs"]
mod commands;

fn canonical(path: &Path) -> Result<PathBuf, String> {
    fs::canonicalize(path).map_err(|e| e.to_string())
}

// A copied manifest can verify against the original build. The doctor and
// launcher must agree on which directory and executable the caller selected.
pub(crate) fn verify_native_bundle_root(root: &Path, output: &Path) -> Result<(), String> {
    if canonical(root)? != canonical(output)? {
        return Err("native session manifest points outside the requested bundle; rebuild or unpack the artifact here".to_owned());
    }
    Ok(())
}

pub(crate) fn verify_native_binary(input: &Path, binary: &Path) -> Result<(), String> {
    if canonical(input)? != canonical(binary)? {
        return Err(
            "native launch binary does not match the verified manifest identity".to_owned(),
        );
    }
    Ok(())
}

/// Only an explicitly lowered draw prepares a live provider; neither profile falls back.
pub(crate) fn handle_run_artifact_with_native_session(
    input: PathBuf,
    mut arguments: Vec<String>,
) -> Result<std::process::ExitCode, String> {
    let directory = input.is_dir();
    let root = if directory {
        input.as_path()
    } else {
        input
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."))
    };
    let manifest_path = root.join("nuis.build.manifest.toml");
    let manifest = manifest_path.as_path();
    if !manifest.is_file() || (!directory && input.ends_with("nuis.compiled.artifact")) {
        return Err("native session launch requires a verified build manifest; unpack standalone artifacts first".to_owned());
    }
    let report = nuisc::aot::verify_build_manifest(manifest)?;
    let output = Path::new(&report.output_dir);
    verify_native_bundle_root(root, output)?;
    let resource = nuisc::aot::resource_session::registration_id(&report.packaging_mode)?;
    let scalar = nuisc::aot::native_session::registration_id(&report.packaging_mode)?;
    if resource.is_none() && scalar.is_none() {
        return Err("native launch requires a matching native-session or native-resource-session packaging profile".to_owned());
    }
    nuisc::aot::verify_nuis_compiled_artifact(Path::new(&report.artifact_path))?;
    let binary = output.join(&report.artifact_binary_name);
    if !directory && !input.ends_with("nuis.build.manifest.toml") {
        verify_native_binary(&input, &binary)?;
    }
    let read = |name: String| fs::read_to_string(output.join(name)).map_err(|e| e.to_string());
    let yir = read(format!("{}.yir", report.artifact_binary_name))?;
    let module = yir_syntax::parse_explicit_module(&yir)?;
    let llvm = read(format!("{}.ll", report.artifact_binary_name))?;
    let bundle = read("bundle.txt".to_owned())?;
    let live_draw = if let Some(id) = resource {
        let args = arguments.iter().map(String::as_str).collect::<Vec<_>>();
        if args.chunks_exact(2).any(|pair| {
            matches!(
                pair[0],
                "--resource-frame" | "--resource-frame-output" | "--resource-frame-fields"
            )
        }) {
            nuisc::aot::resource_session::verify_frame_export_capability(&bundle)?;
        }
        nuisc::aot::resource_session::verify_checkpoint(
            &module,
            &report.packaging_mode,
            &llvm,
            &bundle,
        )?;
        yir_runtime_host::native_resource_session::validate_resource_script(&module, id, &args)?;
        false
    } else {
        let bridge = nuisc::aot::native_session::verify_bridge_for_packaging_mode(
            &module,
            &report.packaging_mode,
            &llvm,
            &bundle,
        )?;
        let id = scalar.unwrap();
        if arguments.chunks_exact(2).any(|p| p[0] == "--event-command") {
            let reg = yir_core::registered_application_session(&module, id)?;
            let sig = yir_core::ApplicationSessionSignature::bind(&module, reg.entries())?;
            commands::expand(
                &sig.event.parameters[sig.state_parameters.len()..],
                &mut arguments,
            )?;
        }
        let args = arguments.iter().map(String::as_str).collect::<Vec<_>>();
        yir_runtime_host::validate_native_application_script(
            &module,
            id,
            bridge.state_layout.source(),
            &args,
        )?;
        bridge.requires_live_draw
    };
    let mut command = Command::new(&binary);
    command.args(arguments);
    if live_draw {
        use crate::artifact_runtime_provider_results::NativeDrawRun;
        let prepared = crate::artifact_runtime_provider_results::prepare_native_draw_results(
            output,
            yir.as_bytes(),
        )?
        .ok_or("strict draw requires a registered live provider; no fallback")?;
        return Ok(match prepared.run_native_draw(&mut command)? {
            NativeDrawRun::Completed(count) => {
                println!("  native_draw_provider_invocations: {count}");
                std::process::ExitCode::SUCCESS
            }
            NativeDrawRun::Terminal(failure) => failure.exit_code().into(),
        });
    }
    let status = command
        .status()
        .map_err(|error| format!("failed to launch native session binary: {error}"))?;
    let host_input = yir_core::native_scalar_session::NativeSessionTerminal::HostInputInterrupted;
    if scalar.is_some() && status.code() == Some(i32::from(host_input.exit_code())) {
        return Ok(host_input.exit_code().into());
    }
    if !status.success() {
        return Err(format!(
            "native session process failed: {status}; no fallback was attempted"
        ));
    }
    Ok(std::process::ExitCode::SUCCESS)
}
