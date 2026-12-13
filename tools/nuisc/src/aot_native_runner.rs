use std::{path::Path, process::Command};

use yir_core::YirModule;

use crate::aot::CpuBuildTarget;

pub(crate) fn requires_window_bundle(yir: &YirModule) -> bool {
    yir.nodes
        .iter()
        .any(|node| node.op.module == "cpu" && node.op.instruction == "window")
}

pub(crate) fn build_application_bundle(
    yir_path: &Path,
    output_dir: &Path,
    cpu_target: &CpuBuildTarget,
    packaging_mode: &str,
) -> Result<(), String> {
    if cpu_target.cross_compile {
        return Err(format!(
            "application AOT bundle packaging does not support cross-compiling yet; requested `{}` -> {}",
            cpu_target.abi, cpu_target.clang_target
        ));
    }
    let mut command = Command::new("cargo");
    command.arg("run");
    // The caller's working directory selects its Galaxy tree, not the packager.
    // Keep relative YIR and output paths anchored at that caller.
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    if manifest.is_file() {
        command.arg("--manifest-path").arg(manifest);
    }
    command
        .arg("-p")
        .arg("yir-pack-aot")
        .arg("--")
        .arg(yir_path)
        .arg(output_dir);
    if let Some(id) = crate::aot_resource_session::registration_id(packaging_mode)? {
        command.args(["--resource-session", id]);
    } else if let Some(id) = crate::aot_native_session::registration_id(packaging_mode)? {
        command.args(["--native-session", id]);
        if let Some(policy) = crate::aot_native_session::build_policy(packaging_mode)? {
            command
                .arg(if policy.is_i64() {
                    "--native-i64-print-policy"
                } else {
                    "--native-literal-print-policy"
                })
                .arg(policy.token());
        }
    } else {
        command.arg("4");
        if packaging_mode == "headless-aot-bundle" {
            command.arg("--headless");
        }
    }
    let output = command
        .output()
        .map_err(|error| format!("failed to invoke cargo for yir-pack-aot: {error}"))?;

    if !output.status.success() {
        return Err(format!(
            "yir-pack-aot failed:\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ));
    }

    Ok(())
}

pub(crate) fn compile_native_binary(
    ll_path: &Path,
    shim_path: &Path,
    llvm_object_path: &Path,
    runtime_object_path: &Path,
    exe_path: &Path,
    cpu_target: &CpuBuildTarget,
) -> Result<(), String> {
    run_clang(
        Command::new("clang")
            .arg("-target")
            .arg(&cpu_target.clang_target)
            .arg("-c")
            .arg(ll_path)
            .arg("-O2")
            .arg("-o")
            .arg(llvm_object_path),
        "LLVM program object",
    )?;
    run_clang(
        Command::new("clang")
            .arg("-target")
            .arg(&cpu_target.clang_target)
            .arg("-c")
            .arg(shim_path)
            .arg("-O2")
            .arg("-o")
            .arg(runtime_object_path),
        "runtime shim object",
    )?;
    run_clang(
        Command::new("clang")
            .arg("-target")
            .arg(&cpu_target.clang_target)
            .arg(llvm_object_path)
            .arg(runtime_object_path)
            .arg("-O2")
            .arg("-o")
            .arg(exe_path),
        "compatibility executable",
    )
}

fn run_clang(command: &mut Command, artifact_kind: &str) -> Result<(), String> {
    let output = command
        .output()
        .map_err(|error| format!("failed to invoke clang for {artifact_kind}: {error}"))?;

    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "clang failed while producing {artifact_kind}:\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ))
    }
}
