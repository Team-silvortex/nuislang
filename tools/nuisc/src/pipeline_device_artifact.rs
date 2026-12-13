//! Source-to-image driver. Keep every link input private until Nsld and the
//! same admission checks used at launch have accepted the complete image.
use super::{compile, Device, Manifests};
use crate::{aot, nustar_binary, registry};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};
use yir_core::YirModule;

fn host_artifact(
    input: &str,
    graph: &YirModule,
    manifests: &Manifests,
    units: &[nuis_artifact::BuildManifestDomainBuildUnit],
) -> crate::aot::NuisCompiledArtifact {
    use crate::aot_manifest_domain_model::{build_nuis_envelope, BuildManifestExecutionContract};
    use crate::aot_manifest_header_render::{
        append_manifest_header_sections, BuildManifestHeaderRenderInput,
    };
    use crate::aot_manifest_types::BuildManifestContext;
    let mode = "nuis-self-contained-image";
    let domains = manifests
        .values()
        .cloned()
        .map(|manifest| BuildManifestExecutionContract {
            execution: registry::execution_summary(&manifest),
            package_id: manifest.package_id,
            domain_family: manifest.domain_family,
        })
        .collect::<Vec<_>>();
    let envelope = build_nuis_envelope(&domains, mode);
    let lifecycle = crate::aot_lifecycle::build_nuis_lifecycle_contract(&envelope, mode);
    let binary_blob = crate::render::render_yir(graph).into_bytes();
    let context = BuildManifestContext {
        input_path: input.into(),
        output_dir: ".".into(),
        loaded_nustar: domains.iter().map(|d| d.package_id.clone()).collect(),
        compile_cache: None,
        project: None,
        doc_index: None,
        cpu_target: crate::aot_cpu_target::host_cpu_build_target(),
    };
    let engine = crate::engine::default_engine();
    let mut build_manifest_source = String::new();
    append_manifest_header_sections(
        &mut build_manifest_source,
        &context,
        BuildManifestHeaderRenderInput {
            generated_at_unix: 0,
            packaging_mode: mode,
            engine_version: engine.version,
            engine_profile: engine.profile,
            vcs: &crate::aot_vcs_info::VcsInfo::None,
            loaded_nustar: &context.loaded_nustar,
            envelope_path: Path::new("nuis.executable.envelope.toml"),
            envelope: &envelope,
            artifact_path: Path::new("nuis.compiled.artifact"),
            artifact_binary_name: "host.yir",
            artifact_binary_bytes: binary_blob.len(),
            lifecycle: &lifecycle,
        },
    );
    crate::aot_manifest_execution_render::append_execution_contract_manifest_sections(
        &mut build_manifest_source,
        &domains,
    );
    crate::aot_domain_unit_render::append_domain_build_unit_manifest_sections(
        &mut build_manifest_source,
        units,
    );
    let cpu = context.cpu_target;
    crate::aot::NuisCompiledArtifact {
        schema: "nuis-compiled-artifact-v1".into(),
        packaging_mode: mode.into(),
        cpu_target_abi: cpu.abi,
        cpu_target_machine_arch: cpu.machine_arch,
        cpu_target_machine_os: cpu.machine_os,
        cpu_target_object_format: cpu.object_format,
        cpu_target_calling_abi: cpu.calling_abi,
        binary_name: "host.yir".into(),
        binary_bytes: binary_blob.len(),
        build_manifest_bytes: build_manifest_source.len(),
        envelope,
        lifecycle,
        build_manifest_source,
        binary_blob,
        host_objects: vec![],
    }
}

impl Device {
    pub(crate) fn unit(
        &self,
        len: usize,
    ) -> Result<nuis_artifact::BuildManifestDomainBuildUnit, String> {
        let device = &self.manifest;
        let family = &device.domain_family;
        let ([target], [abi], [_]) = (
            device.lowering_targets.as_slice(),
            device.abi_profiles.as_slice(),
            device.unit_types.as_slice(),
        ) else {
            return Err(format!("ambiguous device profile: {family}"));
        };
        Ok(nuis_artifact::BuildManifestDomainBuildUnit {
            package_id: device.package_id.clone(),
            contract_family: format!("nustar.{}", device.domain_family),
            domain_family: device.domain_family.clone(),
            abi: Some(abi.clone()),
            machine_arch: None,
            machine_os: None,
            backend_family: Some(device.frontend.clone()),
            vendor: None,
            device_class: None,
            target_device: Some(device.unit_types[0].clone()),
            ir_format: Some(self.provider.runtime.implementation_format.into()),
            dispatch_abi: Some(abi.clone()),
            backend_priority: Some(1),
            verification: None,
            selected_lowering_target: Some(target.clone()),
            packaging_role: "heterogeneous-domain".into(),
            artifact_stub_path: None,
            artifact_stub_inline: None,
            artifact_payload_path: None,
            artifact_bridge_stub_path: Some(format!("{family}.abi")),
            artifact_ir_sidecar_path: None,
            artifact_bridge_stub_inline: None,
            artifact_payload_blob_path: Some(format!("{family}.nustar")),
            artifact_payload_blob_bytes: Some(len),
            artifact_payload_format: Some("nustar-binary-v1".into()),
            artifact_payload_blob_inline: None,
        })
    }

    pub(crate) fn package(&self, graph: &YirModule) -> Result<Vec<u8>, String> {
        let code = (self.provider.encode)(graph)?;
        let mut image = nustar_binary::default_binary(self.manifest.clone(), code);
        image.implementation_format = self.provider.runtime.implementation_format.into();
        Ok(nustar_binary::encode(&image))
    }

    pub(crate) fn bridge(&self) -> Result<String, String> {
        let m = &self.manifest;
        let [abi] = m.abi_profiles.as_slice() else {
            return Err("expected one device ABI".into());
        };
        Ok(format!(
            "{}\n{}\n{abi}\n",
            m.package_id, m.yir_lowering_entry
        ))
    }
}

pub(crate) fn write_inputs(
    dir: &Path,
    input: &str,
    program: &super::Program,
) -> Result<(), String> {
    let write = |name: &str, bytes: &[u8]| {
        fs::write(dir.join(name), bytes).map_err(|e| format!("write {name}: {e}"))
    };
    let mut units = Vec::new();
    for device in &program.devices {
        let family = &device.manifest.domain_family;
        let payload = device.package(&program.graph)?;
        units.push(device.unit(payload.len())?);
        write(&format!("{family}.nustar"), &payload)?;
        write(&format!("{family}.abi"), device.bridge()?.as_bytes())?;
    }
    let host = host_artifact(input, &program.graph, &program.manifests, &units);
    aot::write_nuis_compiled_artifact(&dir.join("nuis.compiled.artifact"), &host)?;
    write(
        "nuis.build.manifest.toml",
        host.build_manifest_source.as_bytes(),
    )?;
    Ok(())
}

struct Stage(PathBuf);
impl Drop for Stage {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn build_device(input: &Path, output: &Path) -> Result<(), String> {
    if input.extension().and_then(|v| v.to_str()) != Some("ns")
        || output.extension().and_then(|v| v.to_str()) != Some("nsb")
    {
        return Err("usage: nuisc build-device <source.ns> <output.nsb>".into());
    }
    let source = fs::read_to_string(input).map_err(|e| format!("read {}: {e}", input.display()))?;
    let program = compile(&source)?;
    let input_name = input
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("invalid device source name")?;
    let parent = output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let work = parent.join(format!(".nuis-device-{}", std::process::id()));
    fs::create_dir(&work).map_err(|e| format!("create device link directory: {e}"))?;
    let stage = Stage(work);
    write_inputs(&stage.0, input_name, &program)?;
    let linker = std::env::current_exe()
        .map_err(|e| e.to_string())?
        .with_file_name(format!("nsld{}", std::env::consts::EXE_SUFFIX));
    let status = Command::new(&linker)
        .current_dir(&stage.0)
        .arg("link-device")
        .arg(".")
        .status()
        .map_err(|e| format!("start sibling nsld (build both nuisc and nsld): {e}"))?;
    if !status.success() {
        return Err(format!("device link failed: {status}"));
    }
    let sealed = stage.0.join("app.nsb");
    let bytes = fs::read(&sealed).map_err(|e| format!("read linked image: {e}"))?;
    nuis_runtime::device_image::DeviceImage::load(&bytes, nuis_device_lab::REGISTRATIONS)?;
    fs::rename(sealed, output).map_err(|e| format!("publish {}: {e}", output.display()))?;
    println!("linked {}", output.display());
    Ok(())
}
