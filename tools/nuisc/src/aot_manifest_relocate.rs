use std::{fmt::Write as _, fs, path::Path};

use nuis_artifact::{
    parse_domain_build_unit_blocks as shared_parse_domain_build_unit_blocks, NuisCompiledArtifact,
};

use crate::aot_artifact_hash::parse_artifact_hash_blocks;
use crate::aot_domain_index_render::{
    append_relocated_bridge_registry_manifest_section,
    append_relocated_domain_lowering_plan_index_manifest_section,
    append_relocated_host_bridge_plan_index_manifest_section, write_domain_bridge_registry,
    write_domain_lowering_plan_index, write_host_bridge_plan_index,
};
use crate::aot_domain_unit_render::render_domain_build_unit_manifest_block;
use crate::aot_encoding::fnv1a64_hex;
use crate::aot_manifest_artifacts::{
    write_clock_protocol, write_hetero_calculate_plan, write_project_domain_artifacts,
};
use crate::aot_toml::{
    escape_toml_string, parse_optional_toml_string, parse_optional_toml_string_array,
    render_string_array,
};

pub fn render_relocated_unpacked_build_manifest(
    artifact: &NuisCompiledArtifact,
    output_dir: &Path,
    envelope_path: &Path,
    artifact_path: &Path,
    binary_path: &Path,
) -> Result<String, String> {
    let source = &artifact.build_manifest_source;
    let bound = crate::aot_session_profile::has_bound_inputs(&artifact.packaging_mode);
    let mut artifacts = if bound {
        crate::aot_application_bundle::restore_sources(source, output_dir, &artifact.binary_name)?
    } else {
        // A runtime-only image cannot validate a lock by reading the build host.
        // Reject an incomplete pair before omitting the build-only references.
        let lock = parse_optional_toml_string(source, "galaxy_resolution_lock");
        let digest = parse_optional_toml_string(source, "galaxy_resolution_sha256");
        if lock.is_some() != digest.is_some() {
            return Err(
                "expected galaxy_resolution_lock and galaxy_resolution_sha256 together".into(),
            );
        }
        Vec::new()
    };
    let mut out = String::with_capacity(source.len() + 4096);
    let mut domain_build_units =
        shared_parse_domain_build_unit_blocks(source, Path::new("<artifact>"))
            .map_err(|error| error.to_string())?;
    let required_code_assets =
        parse_optional_toml_string_array(source, "code_asset_requirements").unwrap_or_default();
    // Only use the checkpoint just restored and verified from the embedded
    // payload. Neither the original output path nor a pre-existing YIR is an input.
    let yir = artifacts
        .iter()
        .find(|(kind, _)| kind == "yir")
        .map(|(_, path)| path.as_path());
    let domain_artifacts = write_project_domain_artifacts(
        output_dir,
        yir,
        &mut domain_build_units,
        &required_code_assets,
    )?;
    if bound {
        artifacts.extend(domain_artifacts);
    }
    let clock = parse_optional_toml_string(source, "clock_protocol_inline");
    let plan = parse_optional_toml_string(source, "hetero_calculate_plan_inline");
    let clock_path = write_clock_protocol(output_dir, clock.as_deref())?;
    let plan_path = write_hetero_calculate_plan(output_dir, plan.as_deref())?;
    let bridge_registry_path = write_domain_bridge_registry(output_dir, &domain_build_units)?;
    let host_bridge_plan_index_path =
        write_host_bridge_plan_index(output_dir, &domain_build_units)?;
    let lowering_plan_index_path =
        write_domain_lowering_plan_index(output_dir, &domain_build_units)?;
    if bound {
        for (kind, path) in [
            ("clock_protocol", &clock_path),
            ("hetero_calculate_plan", &plan_path),
            ("domain_bridge_registry", &bridge_registry_path),
            ("host_bridge_plan_index", &host_bridge_plan_index_path),
            ("domain_lowering_plan_index", &lowering_plan_index_path),
        ] {
            if let Some(path) = path {
                artifacts.push((kind.to_owned(), path.clone()));
            }
        }
    }
    let mut skip_section = false;
    let strip_project_path_keys = [
        "manifest_copy = ",
        "plan_index = ",
        "organization_index = ",
        "exchange_index = ",
        "modules_index = ",
        "links_index = ",
        "packet_index = ",
        "host_ffi_index = ",
        "abi_index = ",
    ];

    for raw in source.lines() {
        let line = raw.trim();
        if line == "[nuis_envelope]" || line == "[nuis_artifact]" || line == "[artifacts]" {
            skip_section = true;
            continue;
        }
        if line == "[bridge_registry]"
            || line == "[host_bridge_plan_index]"
            || line == "[domain_lowering_plan_index]"
        {
            skip_section = true;
            continue;
        }
        if line == "[[domain_build_unit]]" {
            skip_section = true;
            continue;
        }
        if line == "[[artifact_hash]]" {
            skip_section = true;
            continue;
        }
        if skip_section && line.starts_with('[') {
            skip_section = false;
        }
        if skip_section {
            continue;
        }
        if let Some((key, _)) = line.split_once('=') {
            let key = key.trim();
            // Only checkpoint-bound bundles restore the metadata sidecars.
            // Do not make a standalone executable depend on the old build tree.
            let metadata = crate::aot_application_bundle::METADATA
                .iter()
                .find(|(candidate, _, _)| *candidate == key);
            if !bound
                && (metadata.is_some()
                    || matches!(
                        key,
                        "doc_index_module_count"
                            | "doc_index_documented_item_count"
                            | "galaxy_resolution_sha256"
                    ))
            {
                continue;
            }
            let relocated = match key {
                "output_dir" => Some(output_dir),
                "clock_protocol_path" => clock_path.as_deref(),
                "hetero_calculate_plan_path" => plan_path.as_deref(),
                _ => metadata.and_then(|(_, kind, _)| {
                    artifacts
                        .iter()
                        .find(|(candidate, _)| candidate == kind)
                        .map(|(_, path)| path.as_path())
                }),
            };
            if let Some(value) = relocated {
                writeln!(
                    out,
                    "{key} = \"{}\"",
                    escape_toml_string(&value.display().to_string())
                )
                .unwrap();
                continue;
            }
        }
        if strip_project_path_keys
            .iter()
            .any(|prefix| line.starts_with(prefix))
        {
            continue;
        }
        out.push_str(raw);
        out.push('\n');
    }

    if !out.ends_with('\n') {
        out.push('\n');
    }
    if !out.ends_with("\n\n") {
        out.push('\n');
    }

    for unit in &domain_build_units {
        out.push_str(&render_domain_build_unit_manifest_block(unit));
    }
    append_relocated_bridge_registry_manifest_section(
        &mut out,
        bridge_registry_path.as_deref(),
        &domain_build_units,
    );
    append_relocated_host_bridge_plan_index_manifest_section(
        &mut out,
        host_bridge_plan_index_path.as_deref(),
        &domain_build_units,
    );
    append_relocated_domain_lowering_plan_index_manifest_section(
        &mut out,
        lowering_plan_index_path.as_deref(),
        &domain_build_units,
    );

    out.push_str("[nuis_envelope]\n");
    writeln!(
        out,
        "path = \"{}\"",
        escape_toml_string(&envelope_path.display().to_string())
    )
    .unwrap();
    writeln!(
        out,
        "schema = \"{}\"",
        escape_toml_string(&artifact.envelope.schema)
    )
    .unwrap();
    writeln!(
        out,
        "executable_kind = \"{}\"",
        escape_toml_string(&artifact.envelope.executable_kind)
    )
    .unwrap();
    writeln!(out, "package_count = {}", artifact.envelope.package_count).unwrap();
    writeln!(
        out,
        "domain_families = {}",
        render_string_array(&artifact.envelope.domain_families)
    )
    .unwrap();
    writeln!(
        out,
        "contract_families = {}",
        render_string_array(&artifact.envelope.contract_families)
    )
    .unwrap();
    writeln!(
        out,
        "function_kind = \"{}\"",
        escape_toml_string(&artifact.envelope.function_kind)
    )
    .unwrap();
    writeln!(
        out,
        "graph_kind = \"{}\"",
        escape_toml_string(&artifact.envelope.graph_kind)
    )
    .unwrap();
    writeln!(
        out,
        "default_time_mode = \"{}\"",
        escape_toml_string(&artifact.envelope.default_time_mode)
    )
    .unwrap();
    out.push('\n');

    out.push_str("[nuis_artifact]\n");
    writeln!(
        out,
        "artifact_path = \"{}\"",
        escape_toml_string(&artifact_path.display().to_string())
    )
    .unwrap();
    writeln!(
        out,
        "artifact_schema = \"{}\"",
        escape_toml_string(&artifact.schema)
    )
    .unwrap();
    writeln!(
        out,
        "artifact_binary_name = \"{}\"",
        escape_toml_string(&artifact.binary_name)
    )
    .unwrap();
    writeln!(out, "artifact_binary_bytes = {}", artifact.binary_bytes).unwrap();
    out.push('\n');

    out.push_str("[artifacts]\n");
    for (kind, path) in &artifacts {
        writeln!(
            out,
            "{kind} = \"{}\"",
            escape_toml_string(&path.display().to_string())
        )
        .unwrap();
    }
    writeln!(
        out,
        "binary = \"{}\"",
        escape_toml_string(&binary_path.display().to_string())
    )
    .unwrap();
    writeln!(
        out,
        "envelope = \"{}\"",
        escape_toml_string(&envelope_path.display().to_string())
    )
    .unwrap();
    out.push('\n');

    for (kind, path) in [("binary", binary_path), ("envelope", envelope_path)] {
        let bytes = fs::read(path).map_err(|error| {
            format!(
                "failed to read unpacked artifact `{}`: {error}",
                path.display()
            )
        })?;
        out.push_str("[[artifact_hash]]\n");
        writeln!(out, "kind = \"{}\"", escape_toml_string(kind)).unwrap();
        writeln!(
            out,
            "path = \"{}\"",
            escape_toml_string(&path.display().to_string())
        )
        .unwrap();
        writeln!(out, "bytes = {}", bytes.len()).unwrap();
        writeln!(out, "fnv1a64 = \"{}\"", fnv1a64_hex(&bytes)).unwrap();
        out.push('\n');
    }
    crate::aot_artifact_hash::append_artifact_hash_manifest_sections(&mut out, &artifacts)?;
    if bound {
        verify_relocated_render_assets(source, &out)?;
    }

    Ok(out)
}

fn verify_relocated_render_assets(original: &str, relocated: &str) -> Result<(), String> {
    let inventory = |source: &str| -> Result<_, String> {
        let rows = parse_artifact_hash_blocks(source, Path::new("<application-artifact>"))?;
        let mut assets = Vec::new();
        for row in rows {
            if row.kind == "domain_codegen_table_shader_render"
                || row.kind.starts_with("domain_code_asset_shader_render_")
                || row.kind == "domain_code_asset_contribution_table"
            {
                let name = Path::new(&row.path)
                    .file_name()
                    .ok_or("missing render asset filename")?
                    .to_owned();
                assets.push((row.kind, name, row.bytes, row.fnv1a64));
            }
        }
        assets.sort();
        Ok(assets)
    };
    let before = inventory(original)?;
    let after = inventory(relocated)?;
    let has_render = before
        .iter()
        .chain(&after)
        .any(|(kind, ..)| kind != "domain_code_asset_contribution_table");
    if has_render && before != after {
        return Err(
            "restored Shader render assets do not match the embedded application manifest"
                .to_owned(),
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::verify_relocated_render_assets;

    #[test]
    fn relocated_render_inventory_allows_new_parents_and_order_only() {
        let rows = [
            ("domain_codegen_table_shader_render", "render.toml"),
            ("domain_code_asset_shader_render_0", "project.metal"),
            ("domain_code_asset_contribution_table", "contributions.toml"),
        ]
        .map(|(kind, file)| {
            format!(
                "[[artifact_hash]]\nkind = \"{kind}\"\npath = \"build/{file}\"\n\
                 bytes = 9\nfnv1a64 = \"0x0123456789abcdef\"\n\n"
            )
        });
        let original = rows.concat();
        let moved = rows
            .iter()
            .rev()
            .cloned()
            .collect::<String>()
            .replace("build/", "new/app/");
        verify_relocated_render_assets(&original, &moved).unwrap();
        for row in &rows {
            for changed in [
                original.replace(row, ""),
                format!("{original}{row}"),
                original.replace(row, &row.replace("build/", "build/other-")),
                original.replace(row, &row.replace("bytes = 9", "bytes = 8")),
                original.replace(row, &row.replace("abcdef", "abcdee")),
            ] {
                assert!(verify_relocated_render_assets(&original, &changed).is_err());
            }
        }
        assert!(verify_relocated_render_assets("", &moved).is_err());
        assert!(verify_relocated_render_assets(&original, "").is_err());
    }
}
