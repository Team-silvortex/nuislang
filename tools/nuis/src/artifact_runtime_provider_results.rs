use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, ExitStatus},
};

#[path = "artifact_runtime_provider_lifecycle.rs"]
mod lifecycle;
pub(crate) use lifecycle::{ProviderLaunchOutcome, ProviderLaunchPolicy};

#[cfg(unix)]
#[path = "artifact_runtime_provider_ipc.rs"]
mod ipc;

#[cfg(all(target_os = "macos", test))]
pub(crate) use ipc::transport;

#[cfg(all(target_os = "macos", test))]
pub(crate) use ipc::run_command_with_request_reader;

pub(crate) struct PreparedRuntimeProviderResults {
    pub(crate) stream_path: PathBuf,
    pub(crate) source_yir_path: PathBuf,
    pub(crate) target_count: usize,
    output_dir: PathBuf,
}

pub(crate) enum NativeDrawRun {
    Completed(usize),
    Terminal(yir_core::native_scalar_session::NativeSessionTerminal),
}

impl PreparedRuntimeProviderResults {
    pub(crate) fn run_native_draw(&self, command: &mut Command) -> Result<NativeDrawRun, String> {
        #[cfg(unix)]
        {
            ipc::run_native_draw(&self.output_dir, command)
        }
        #[cfg(not(unix))]
        {
            let _ = command;
            Err("no native draw transport on this host".into())
        }
    }
    pub(crate) fn run_command_with_policy(
        &self,
        command: &mut Command,
        timeout: Option<std::time::Duration>,
        policy: ProviderLaunchPolicy,
    ) -> Result<(ExitStatus, ProviderLaunchOutcome), String> {
        #[cfg(unix)]
        {
            ipc::run_command_with_policy(&self.output_dir, command, timeout, policy)
        }
        #[cfg(not(unix))]
        {
            let _ = (command, timeout, policy);
            Err("runtime provider IPC requires a registered host transport".to_owned())
        }
    }

    pub(crate) fn run_command_bounded(
        &self,
        command: &mut Command,
        timeout: std::time::Duration,
    ) -> Result<(ExitStatus, usize), String> {
        #[cfg(unix)]
        {
            ipc::run_command_with_timeout(&self.output_dir, command, Some(timeout))
        }
        #[cfg(not(unix))]
        {
            let _ = (command, timeout);
            Err("runtime provider IPC requires a registered host transport".to_owned())
        }
    }

    pub(crate) fn run_command(&self, command: &mut Command) -> Result<(ExitStatus, usize), String> {
        #[cfg(unix)]
        {
            ipc::run_command(&self.output_dir, command)
        }
        #[cfg(not(unix))]
        {
            let _ = command;
            Err("runtime provider IPC requires a registered host transport".to_owned())
        }
    }

    pub(crate) fn print_text(&self, invocation_count: usize) {
        println!("  runtime_provider_result_targets: {}", self.target_count);
        println!("  runtime_provider_result_invocations: {invocation_count}");
        println!("  runtime_provider_dispatch_trigger: child-yir-node-ipc");
        println!(
            "  runtime_provider_result_source_yir: {}",
            self.source_yir_path.display()
        );
        println!(
            "  runtime_provider_result_stream: {}",
            self.stream_path.display()
        );
    }
}

pub(crate) fn prepare_runtime_provider_results(
    output_dir: &Path,
) -> Result<Option<PreparedRuntimeProviderResults>, String> {
    prepare_results(output_dir, None)
}

pub(crate) fn prepare_native_draw_results(
    output_dir: &Path,
    verified_yir: &[u8],
) -> Result<Option<PreparedRuntimeProviderResults>, String> {
    prepare_results(output_dir, Some(&fnv1a64_hex(verified_yir)))
}

fn prepare_results(
    output_dir: &Path,
    verified_yir: Option<&str>,
) -> Result<Option<PreparedRuntimeProviderResults>, String> {
    ensure_runtime_provider_manifest(output_dir)?;
    let targets = nsdb::provider_runtime_result_targets(output_dir, None)?;
    if targets.is_empty() {
        return Ok(None);
    }
    let [target] = targets.as_slice() else {
        return Err("runtime provider dispatch currently requires exactly one target".to_owned());
    };
    let source = verified_yir.unwrap_or(&target.source_yir_fnv1a64);
    let source_yir_path = find_source_yir(output_dir, source)?;
    if source != target.source_yir_fnv1a64 {
        // Only a verified native draw can supersede a prior session's registration.
        refresh_provider_registration(output_dir, source)?;
    }
    Ok(Some(PreparedRuntimeProviderResults {
        stream_path: nsdb::provider_runtime_result_stream_path(output_dir),
        source_yir_path,
        target_count: targets.len(),
        output_dir: output_dir.to_owned(),
    }))
}

fn runtime_trace(output_dir: &Path) -> crate::artifact_runtime_trace::HeteroRuntimeTraceSummary {
    let plan = crate::load_link_plan_for_output_dir(output_dir);
    let evidence =
        crate::artifact_doctor_mirrors::collect_backend_artifact_payload_evidence(Some(output_dir));
    crate::artifact_runtime_trace::HeteroRuntimeTraceSummary::from_link_plan(
        plan.as_ref(),
        &evidence,
    )
}

fn refresh_provider_registration(output_dir: &Path, verified_yir: &str) -> Result<(), String> {
    let path = output_dir.join(crate::artifact_device_sample::DEVICE_PROVIDER_SAMPLE_FILE_NAME);
    let previous = fs::read_to_string(&path).map_err(|err| err.to_string())?;
    let (generated, _) =
        runtime_trace(output_dir).render_device_provider_sample_manifest_toml(output_dir)?;
    nsdb::verify_runtime_registration_refresh(output_dir, &previous, &generated, verified_yir)?;
    // Leave the trace, decoders and last output alone. Only the provider can
    // replace its output after actually executing the new request.
    nuis_artifact::atomic_write_artifact_file(&path, generated.as_bytes())
        .map_err(|err| format!("cannot refresh runtime provider registration: {err}"))
}

fn ensure_runtime_provider_manifest(output_dir: &Path) -> Result<(), String> {
    let path = output_dir.join(crate::artifact_device_sample::DEVICE_PROVIDER_SAMPLE_FILE_NAME);
    match fs::symlink_metadata(&path) {
        // Existing evidence must pass discovery before any refresh is considered.
        Ok(meta) if meta.is_file() => return Ok(()),
        Ok(_) => return Err("runtime provider manifest is not a regular file".into()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(format!("cannot inspect runtime provider manifest: {error}")),
    }
    let trace = runtime_trace(output_dir);
    if !trace.available() {
        return Ok(());
    }
    let persisted = trace.persist_nsdb_trace(Some(output_dir));
    if !persisted.provider_sample_manifest_persisted {
        return Err(format!(
            "runtime provider registration preparation failed: {}",
            persisted
                .provider_sample_manifest_error
                .as_deref()
                .unwrap_or("manifest not persisted")
        ));
    }
    Ok(())
}

fn find_source_yir(output_dir: &Path, expected_hash: &str) -> Result<PathBuf, String> {
    let mut matches = fs::read_dir(output_dir)
        .map_err(|error| format!("failed to enumerate runtime YIR artifacts: {error}"))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(|value| value.to_str()) == Some("yir"))
        .filter(|path| {
            fs::read(path)
                .ok()
                .is_some_and(|source| fnv1a64_hex(&source) == expected_hash)
        })
        .collect::<Vec<_>>();
    matches.sort();
    matches
        .into_iter()
        .next()
        .ok_or_else(|| format!("runtime provider source YIR `{expected_hash}` is unavailable"))
}

fn fnv1a64_hex(bytes: &[u8]) -> String {
    let mut hash = 0xcbf29ce484222325u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("0x{hash:016x}")
}
