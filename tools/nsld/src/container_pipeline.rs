pub(crate) use super::container_pipeline_verify::nsld_verify_container_report;

use super::{
    artifact_chain::{nsld_artifact_stage_kind_path_for_plan, NsldArtifactStageKind},
    assembly::nsld_section_manifest_report,
    container,
    container_metadata_bindings::container_metadata_binding_evidence,
    fnv1a64_hex,
    object_output::nsld_object_output_issues,
    toml,
};
use std::{
    fs,
    path::{Path, PathBuf},
};

const NSLD_CONTAINER_MAGIC: &str = "NUISNSLD";
const NSLD_CONTAINER_VERSION: usize = 1;

pub(crate) fn nsld_container_plan_report(
    manifest: &Path,
    plan: &nuisc::linker::LinkPlan,
) -> container::NsldContainerPlanReport {
    let section_manifest = nsld_section_manifest_report(manifest, plan);
    let mut sections = section_manifest.sections;
    let mut blockers = section_manifest.blockers;
    append_native_entry_section(plan, &mut sections, &mut blockers);
    append_object_output_section(plan, &mut sections, &mut blockers);
    append_binding_slots(plan, &mut sections, &mut blockers);
    let output_path = PathBuf::from(&plan.output_dir)
        .join("nuis.nsld.container")
        .display()
        .to_string();
    let section_table_hash = super::assembly::nsld_section_table_hash(&sections);
    let container_layout_hash = container::layout_hash(
        NSLD_CONTAINER_MAGIC,
        NSLD_CONTAINER_VERSION,
        sections.len(),
        &section_table_hash,
        &output_path,
        fnv1a64_hex,
    );
    container::NsldContainerPlanReport {
        manifest: manifest.display().to_string(),
        ready: section_manifest.ready && blockers.is_empty(),
        container_magic: NSLD_CONTAINER_MAGIC.to_owned(),
        container_version: NSLD_CONTAINER_VERSION,
        section_count: sections.len(),
        section_table_hash,
        container_layout_hash,
        output_path,
        sections,
        blockers,
    }
}

fn binding_slots(plan: &nuisc::linker::LinkPlan) -> Option<(PathBuf, usize)> {
    let object = nsld_artifact_stage_kind_path_for_plan(plan, NsldArtifactStageKind::ObjectOutput);
    let count = plan.hetero_calculate.nodes.len() + usize::from(object.exists());
    (count != 0).then(|| {
        (
            Path::new(&plan.output_dir).join("nuis.nsld.binding-slots.bin"),
            count * container::BINDING_WIDTH,
        )
    })
}

fn emit_container_assets(plan: &nuisc::linker::LinkPlan) -> Result<(), String> {
    super::native_entry::emit_native_entry_asset(plan)?;
    if let Some((path, size)) = binding_slots(plan) {
        fs::write(&path, vec![0; size])
            .map_err(|e| format!("failed to write binding slots at `{}`: {e}", path.display()))?;
    }
    Ok(())
}

fn append_binding_slots(
    plan: &nuisc::linker::LinkPlan,
    sections: &mut Vec<super::reports::NsldAssembleSectionDiagnostic>,
    blockers: &mut Vec<String>,
) {
    let Some((path, size)) = binding_slots(plan) else {
        return;
    };
    let expected = vec![0; size];
    if fs::read(&path).as_deref().ok() != Some(expected.as_slice()) {
        blockers.push("relocation:missing-or-invalid-binding-slots".to_owned());
    }
    let order_index = sections.len();
    let kind = container::BINDING_SLOTS;
    sections.push(super::reports::NsldAssembleSectionDiagnostic {
        order_index,
        section_id: format!("sec{order_index:04}.{kind}"),
        section_kind: kind.to_owned(),
        source_path: path.display().to_string(),
        source_hash: fnv1a64_hex(&expected),
        required: true,
    });
}

fn append_native_entry_section(
    plan: &nuisc::linker::LinkPlan,
    sections: &mut Vec<super::reports::NsldAssembleSectionDiagnostic>,
    blockers: &mut Vec<String>,
) {
    let source_path = super::native_entry::native_entry_asset_path(plan);
    let source_hash = fs::read(&source_path)
        .map(|bytes| fnv1a64_hex(&bytes))
        .unwrap_or_else(|_| "missing".to_owned());
    if source_hash == "missing" {
        blockers.push(format!(
            "native-entry:{}:missing-source",
            source_path.display()
        ));
    }
    let order_index = sections.len();
    sections.push(super::reports::NsldAssembleSectionDiagnostic {
        order_index,
        section_id: format!(
            "sec{order_index:04}.{}",
            super::native_entry::native_entry_section_kind()
        ),
        section_kind: super::native_entry::native_entry_section_kind().to_owned(),
        source_path: source_path.display().to_string(),
        source_hash,
        required: true,
    });
}

pub(crate) fn nsld_emit_container_plan_report(
    manifest: &Path,
    plan: &nuisc::linker::LinkPlan,
) -> Result<container::NsldContainerPlanEmitReport, String> {
    emit_container_assets(plan)?;
    let report = nsld_container_plan_report(manifest, plan);
    let output_path = PathBuf::from(&plan.output_dir).join("nuis.nsld.container-plan.toml");
    fs::write(&output_path, container::render_container_plan_toml(&report)).map_err(|error| {
        format!(
            "failed to write nsld container plan `{}`: {error}",
            output_path.display()
        )
    })?;

    Ok(container::NsldContainerPlanEmitReport {
        manifest: report.manifest,
        output_path: output_path.display().to_string(),
        ready: report.ready,
        container_layout_hash: report.container_layout_hash,
        section_count: report.section_count,
    })
}

fn append_object_output_section(
    plan: &nuisc::linker::LinkPlan,
    sections: &mut Vec<super::reports::NsldAssembleSectionDiagnostic>,
    blockers: &mut Vec<String>,
) {
    let object_output_path =
        nsld_artifact_stage_kind_path_for_plan(plan, NsldArtifactStageKind::ObjectOutput);
    if !object_output_path.exists() {
        return;
    }
    let output_issues = nsld_object_output_issues(plan);
    if !output_issues.is_empty() {
        blockers.extend(
            output_issues
                .into_iter()
                .map(|issue| format!("object-output:{issue}")),
        );
        return;
    }
    let source_path = object_output_path.display().to_string();
    let source_hash = fs::read(&object_output_path)
        .map(|bytes| fnv1a64_hex(&bytes))
        .unwrap_or_else(|_| "missing".to_owned());
    let order_index = sections.len();
    sections.push(super::reports::NsldAssembleSectionDiagnostic {
        order_index,
        section_id: format!("sec{order_index:04}.native-object-output"),
        section_kind: "native-object-output".to_owned(),
        source_path,
        source_hash,
        required: true,
    });
}

pub(crate) fn nsld_verify_container_plan_report(
    manifest: &Path,
    plan: &nuisc::linker::LinkPlan,
) -> container::NsldContainerPlanVerifyReport {
    let expected_report = nsld_container_plan_report(manifest, plan);
    let expected = container::render_container_plan_toml(&expected_report);
    let input_path = PathBuf::from(&plan.output_dir).join("nuis.nsld.container-plan.toml");
    let mut issues = Vec::new();
    let actual = fs::read_to_string(&input_path).map_err(|error| {
        format!(
            "missing_or_unreadable_container_plan `{}`: {error}",
            input_path.display()
        )
    });
    let (actual_container_layout_hash, actual_section_count) = match actual.as_ref() {
        Ok(source) => (
            toml::string_value(source, "container_layout_hash"),
            toml::usize_value(source, "section_count"),
        ),
        Err(error) => {
            issues.push(error.clone());
            (None, None)
        }
    };
    if let Ok(actual) = actual {
        if actual != expected {
            issues.push("container-plan-content-mismatch".to_owned());
        }
        if actual_container_layout_hash.as_deref()
            != Some(expected_report.container_layout_hash.as_str())
        {
            issues.push(format!(
                "container_layout_hash mismatch: expected {}, found {}",
                expected_report.container_layout_hash,
                actual_container_layout_hash
                    .clone()
                    .unwrap_or_else(|| "missing".to_owned())
            ));
        }
        if actual_section_count != Some(expected_report.section_count) {
            issues.push(format!(
                "section_count mismatch: expected {}, found {}",
                expected_report.section_count,
                actual_section_count
                    .map(|value| value.to_string())
                    .unwrap_or_else(|| "missing".to_owned())
            ));
        }
    }

    container::NsldContainerPlanVerifyReport {
        manifest: manifest.display().to_string(),
        input_path: input_path.display().to_string(),
        valid: issues.is_empty(),
        expected_container_layout_hash: expected_report.container_layout_hash,
        expected_section_count: expected_report.section_count,
        actual_container_layout_hash,
        actual_section_count,
        issues,
    }
}

pub(crate) fn nsld_container_report(
    manifest: &Path,
    plan: &nuisc::linker::LinkPlan,
) -> container::NsldContainerReport {
    let container_plan = nsld_container_plan_report(manifest, plan);
    let sections = container::section_entries(&container_plan.sections, fnv1a64_hex);
    let container_section_table_hash =
        container::container_section_table_hash(&sections, fnv1a64_hex);
    let loader_entry_kind = "lifecycle-bootstrap".to_owned();
    let loader_entry_abi_contract = super::native_entry::native_entry_abi_contract().to_owned();
    let loader_entry_machine_arch =
        super::native_entry::native_entry_machine_arch(&plan.cpu_target.machine_arch)
            .unwrap_or("unsupported")
            .to_owned();
    let loader_entry_symbol = plan.lifecycle.bootstrap_entry.clone();
    let loader_entry_section_id = sections
        .iter()
        .find(|section| section.section_kind == super::native_entry::native_entry_section_kind())
        .map(|section| section.section_id.clone())
        .unwrap_or_else(|| "missing".to_owned());
    let mut loader_symbols = container::loader_symbols(
        &loader_entry_kind,
        &loader_entry_symbol,
        &loader_entry_section_id,
        &sections,
    );
    loader_symbols.extend(container::hetero_loader_symbols(
        &plan.hetero_calculate.nodes,
        &sections,
        loader_symbols.len(),
    ));
    loader_symbols.extend(container::native_object_loader_symbols(
        &sections,
        loader_symbols.len(),
    ));
    let loader_symbol_table_hash =
        container::loader_symbol_table_hash(&loader_symbols, fnv1a64_hex);
    let mut blockers = container_plan.blockers.clone();
    let relocations = container::relocations(&loader_symbols, &sections).unwrap_or_else(|error| {
        blockers.push(error);
        Vec::new()
    });
    let relocation_table_hash = container::relocation_table_hash(&relocations, fnv1a64_hex);
    let compatibility_domains = container::compatibility_domains(plan, &sections);
    let compatibility_domain_table_hash =
        container::compatibility_domain_table_hash(&compatibility_domains, fnv1a64_hex);
    let external_imports = container::external_imports(plan);
    let external_import_table_hash =
        container::external_import_table_hash(&external_imports, fnv1a64_hex);
    let backend_artifact_payloads = container::backend_artifact_payloads(plan, &sections);
    let backend_artifact_payload_table_hash =
        container::backend_artifact_payload_table_hash(&backend_artifact_payloads, fnv1a64_hex);
    let provider_dispatch =
        super::container_provider_dispatch::provider_dispatch_evidence(&plan.output_dir);
    let metadata_binding_evidence = container_metadata_binding_evidence(plan);
    let metadata_binding_table_hash =
        container::metadata_binding_table_hash(&metadata_binding_evidence.bindings, fnv1a64_hex);
    let metadata_table_hash = container::metadata_table_hash(
        &container::ContainerMetadataTableHashes {
            container_section: &container_section_table_hash,
            loader_symbol: &loader_symbol_table_hash,
            relocation: &relocation_table_hash,
            compatibility_domain: &compatibility_domain_table_hash,
            external_import: &external_import_table_hash,
            backend_artifact_payload: &backend_artifact_payload_table_hash,
            provider_dispatch: &provider_dispatch.table_hash,
            metadata_binding: &metadata_binding_table_hash,
        },
        fnv1a64_hex,
    );
    blockers.extend(provider_dispatch.blockers.iter().cloned());
    blockers.extend(metadata_binding_evidence.blockers);
    let loader_blockers = container::loader_blockers(&external_imports, &blockers);
    let ready = container_plan.ready && blockers.is_empty();
    let loader_readiness = if !ready {
        "blocked"
    } else if external_imports
        .iter()
        .any(|external_import| external_import.required)
    {
        "host-assisted"
    } else {
        "self-contained"
    }
    .to_owned();
    let payload_size_bytes = container::payload_size(&sections);
    let payload_hash = container::payload_hash(&sections, fnv1a64_hex);
    let container_hash = container::file_hash(
        &container_plan,
        &sections,
        &loader_entry_kind,
        &loader_entry_abi_contract,
        &loader_entry_machine_arch,
        &loader_entry_symbol,
        &loader_entry_section_id,
        &loader_symbols,
        &relocations,
        &compatibility_domains,
        &external_imports,
        &backend_artifact_payloads,
        &provider_dispatch.entries,
        &metadata_binding_evidence.bindings,
        &loader_readiness,
        &loader_blockers,
        payload_size_bytes,
        &payload_hash,
        fnv1a64_hex,
    );
    container::NsldContainerReport {
        clock_protocol_inline: nuisc::linker::render_clock_protocol_toml(&plan.clock_protocol),
        manifest: manifest.display().to_string(),
        ready,
        container_magic: container_plan.container_magic,
        container_version: container_plan.container_version,
        metadata_table_hash,
        metadata_binding_table_hash,
        metadata_bindings: metadata_binding_evidence.bindings,
        container_layout_hash: container_plan.container_layout_hash,
        container_hash,
        loader_readiness,
        loader_blockers,
        loader_entry_kind,
        loader_entry_abi_contract,
        loader_entry_machine_arch,
        loader_entry_symbol,
        loader_entry_section_id,
        loader_symbol_table_hash,
        loader_symbols,
        relocation_table_hash,
        relocations,
        compatibility_domain_table_hash,
        compatibility_domains,
        external_import_table_hash,
        external_imports,
        backend_artifact_payload_table_hash,
        backend_artifact_payloads,
        provider_dispatch_contract: provider_dispatch.contract,
        provider_dispatch_validation_status: provider_dispatch.status,
        provider_dispatch_table_hash: provider_dispatch.table_hash,
        provider_dispatch_selected_set_hash: provider_dispatch.selected_set_hash,
        provider_dispatches: provider_dispatch.entries,
        payload_size_bytes,
        payload_hash,
        payload_path: format!("{}.payload", container_plan.output_path),
        output_path: container_plan.output_path,
        section_count: container_plan.section_count,
        container_section_table_hash,
        sections,
        blockers,
    }
}

pub(crate) fn nsld_emit_container_report(
    manifest: &Path,
    plan: &nuisc::linker::LinkPlan,
) -> Result<container::NsldContainerEmitReport, String> {
    emit_container_assets(plan)?;
    let report = nsld_container_report(manifest, plan);
    if !report.ready
        && report
            .blockers
            .iter()
            .any(|blocker| blocker.starts_with("metadata-binding:"))
    {
        return Err(format!(
            "refusing to emit nsld container with invalid immutable metadata binding: {}",
            report.blockers.join(", ")
        ));
    }
    let output_path = PathBuf::from(&report.output_path);
    let payload_path = PathBuf::from(&report.payload_path);
    fs::write(&payload_path, container::payload_bytes(&report.sections)).map_err(|error| {
        format!(
            "failed to write nsld container payload `{}`: {error}",
            payload_path.display()
        )
    })?;
    fs::write(&output_path, container::render_container_toml(&report)).map_err(|error| {
        format!(
            "failed to write nsld container `{}`: {error}",
            output_path.display()
        )
    })?;

    Ok(container::NsldContainerEmitReport {
        manifest: report.manifest,
        output_path: output_path.display().to_string(),
        payload_path: payload_path.display().to_string(),
        ready: report.ready,
        metadata_table_hash: report.metadata_table_hash,
        metadata_binding_table_hash: report.metadata_binding_table_hash,
        metadata_binding_count: report.metadata_bindings.len(),
        container_layout_hash: report.container_layout_hash,
        container_hash: report.container_hash,
        payload_size_bytes: report.payload_size_bytes,
        payload_hash: report.payload_hash,
        section_count: report.section_count,
    })
}
