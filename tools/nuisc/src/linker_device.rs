//! Bind the declared device packages, never arbitrary files found in the build directory.
use super::*;
use crate::{aot, pipeline::device::catalog};

pub fn device_image_plan(dir: &Path) -> Result<LinkPlan, String> {
    let host = dir.join("nuis.compiled.artifact");
    let artifact = aot::parse_nuis_compiled_artifact(&host)?;
    let read = |p: &Path| fs::read(p).map_err(|e| format!("read {}: {e}", p.display()));
    if artifact.binary_name != "host.yir"
        || artifact.packaging_mode != "nuis-self-contained-image"
        || !artifact.host_objects.is_empty()
        || read(&dir.join("nuis.build.manifest.toml"))? != artifact.build_manifest_source.as_bytes()
    {
        return Err("inconsistent device artifact and manifest".into());
    }
    let yir = std::str::from_utf8(&artifact.binary_blob).map_err(|e| e.to_string())?;
    let graph = yir_syntax::parse_explicit_module(yir)?;
    let mut catalog = catalog()?;
    let mut units = Vec::new();
    let declared =
        nuis_artifact::parse_domain_build_unit_blocks(&artifact.build_manifest_source, &host)
            .map_err(|e| e.to_string())?;
    let mut pending = declared.iter();
    let mut manifests = Vec::new();
    let mut infrastructure = crate::pipeline::device::infrastructure()?;
    for family in &artifact.envelope.domain_families {
        if infrastructure.remove(family).is_some() {
            continue;
        }
        let registration = catalog
            .remove(family)
            .ok_or_else(|| format!("unknown or duplicate device {family}"))?;
        let path = dir.join(format!("{family}.nustar"));
        let bridge = path.with_extension("abi");
        let payload = read(&path)?;
        if payload != registration.package(&graph)?
            || read(&bridge)? != registration.bridge()?.as_bytes()
        {
            return Err(format!(
                "inconsistent registered device code or ABI: {family}"
            ));
        }
        let unit = pending.next().ok_or("missing device lowering unit")?;
        if unit != &registration.unit(payload.len())? {
            return Err(format!("device lowering record mismatch: {family}"));
        }
        let mut unit = linker_plan_build::link_unit(unit);
        unit.artifact_bridge_stub_path = Some(bridge.display().to_string());
        unit.artifact_payload_blob_path = Some(path.display().to_string());
        units.push(unit);
        manifests.push(registration.manifest);
    }
    if pending.next().is_some()
        || !infrastructure.is_empty()
        || artifact.envelope.package_count != manifests.len() + 2
    {
        return Err("missing or duplicate host domain".into());
    }
    let output = dir.join("app.nsb").display().to_string();
    let compiled_artifact =
        linker_plan_build::describe_artifact(&host.display().to_string(), &output, &artifact);
    let artifact_lowering_alignment =
        build_artifact_lowering_alignment_summary(&compiled_artifact, &units);
    if !artifact_lowering_alignment.consistent || artifact_lowering_alignment.checked != units.len()
    {
        return Err("device artifact lowering index mismatch".into());
    }
    let l = artifact.lifecycle;
    let lifecycle = LinkPlanLifecycle {
        bootstrap_entry: l.bootstrap_entry,
        tick_policy: l.tick_policy,
        shutdown_policy: l.shutdown_policy,
        yalivia_rpc: l.yalivia_rpc,
        hook_surface: l.hook_surface,
        export_surface: l.export_surface,
        runtime_capability_flags: l.runtime_capability_flags,
    };
    let e = artifact.envelope;
    let (hetero_calculate, clock_protocol) =
        build_registered_device_plan(&lifecycle, &e.default_time_mode, &units, &manifests, yir)?;
    Ok(LinkPlan {
        schema: LINK_PLAN_SCHEMA.into(),
        input: host.display().to_string(),
        output_dir: dir.display().to_string(),
        packaging_mode: artifact.packaging_mode.clone(),
        cpu_target: LinkPlanCpuTarget {
            abi: artifact.cpu_target_abi,
            machine_arch: artifact.cpu_target_machine_arch,
            machine_os: artifact.cpu_target_machine_os,
            object_format: artifact.cpu_target_object_format,
            calling_abi: artifact.cpu_target_calling_abi,
            clang_target: aot::host_cpu_build_target().clang_target,
            cross_compile: false,
        },
        lifecycle,
        envelope: LinkPlanEnvelope {
            schema: e.schema,
            package_count: e.package_count,
            contract_families: e.contract_families,
            domain_families: e.domain_families,
            function_kind: e.function_kind,
            graph_kind: e.graph_kind,
            default_time_mode: e.default_time_mode,
        },
        compiled_artifact,
        bridge_registry_path: None,
        host_bridge_plan_index_path: None,
        lowering_plan_index_path: None,
        lowering_plan_index_source: "compiled_artifact_section".into(),
        artifact_provider_metadata: vec![],
        host_ffi: linker_host_ffi::build_host_ffi_footprint(None),
        domain_units: units,
        artifact_lowering_alignment,
        clock_protocol,
        hetero_calculate,
        final_stage: LinkPlanFinalStage {
            kind: artifact.packaging_mode,
            driver: "nsld-internal-image-writer".into(),
            link_mode: "self-contained".into(),
            output_path: output,
            inputs: vec![host.display().to_string()],
            notes: vec![],
        },
    })
}
