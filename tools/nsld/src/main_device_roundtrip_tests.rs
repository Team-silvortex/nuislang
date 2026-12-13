//! Cross-process contract test. Nsld does not parse the provider's instructions.
use super::{
    final_executable_image::parse_final_executable_image_header, fnv1a64_hex,
    nsld_container_report, nsld_emit_final_executable_image_dry_run_report,
    nsld_emit_final_executable_layout_plan_report, nsld_emit_final_executable_report,
    nsld_emit_final_executable_writer_input_report, nsld_emit_final_stage_plan_report,
    nsld_final_executable_layout_plan_report, nsld_final_executable_output_report,
    nsld_prepare_report, nsld_verify_final_executable_emit_report,
};
use nuisc::{aot, linker, nustar_binary};
use std::{
    env, fs,
    path::{Path, PathBuf},
};

fn device_plan(dir: &Path) -> linker::LinkPlan {
    let plan = linker::device_image_plan(dir).unwrap();
    let artifact = aot::parse_nuis_compiled_artifact(&dir.join("nuis.compiled.artifact")).unwrap();
    let registrations = plan
        .domain_units
        .iter()
        .map(|u| {
            nustar_binary::read_from_path(Path::new(u.artifact_payload_blob_path.as_ref().unwrap()))
                .unwrap()
                .manifest
        })
        .collect::<Vec<_>>();
    let schedule = |units: &[linker::LinkPlanDomainUnit], devices: &[_], yir: &str| {
        linker::build_registered_device_plan(
            &plan.lifecycle,
            &plan.envelope.default_time_mode,
            units,
            devices,
            yir,
        )
    };
    let yir = std::str::from_utf8(&artifact.binary_blob).unwrap();
    let (ordering, clock) = schedule(&plan.domain_units, &registrations, yir).unwrap();
    assert_eq!(ordering.data_segments.len(), registrations.len());
    let joins = clock
        .edges
        .iter()
        .filter(|e| e.source == "yir.cpu-join")
        .collect::<Vec<_>>();
    if !joins.is_empty() {
        assert_eq!(joins.len(), 2);
        assert_eq!(ordering.nodes.len(), 2);
        let bootstrap = format!("t0000.{}", plan.lifecycle.bootstrap_entry);
        for node in &ordering.nodes {
            assert_eq!(node.wait_on, [bootstrap.as_str()]);
            assert!(joins
                .iter()
                .any(|e| e.from == format!("{}.data_commit", node.timestamp)
                    && e.to == "cpu.join.answer"
                    && e.relation == "happens-before"));
        }
        assert!(!clock.edges.iter().any(|e| e.source == "yir.data-pipe"));
        let mut reversed = plan.domain_units.clone();
        reversed.reverse();
        assert_eq!(
            schedule(&reversed, &registrations, yir).unwrap().1.edges,
            clock.edges
        );
    } else if registrations.len() == 2 {
        // The consumer was discovered first. Only the YIR exchange determines order.
        assert_eq!(
            ordering.nodes[0].domain_family,
            registrations[1].domain_family
        );
        let mut reversed = plan.domain_units.clone();
        reversed.reverse();
        assert_eq!(
            schedule(&reversed, &registrations, yir).unwrap().1.edges,
            clock.edges
        );
        assert!(schedule(&reversed, &registrations[..1], yir).is_err());
        let mut duplicate = registrations.clone();
        duplicate.push(registrations[0].clone());
        assert!(schedule(&reversed, &duplicate, yir).is_err());
        let mut alias = registrations.clone();
        alias[1].clock_domain_id = registrations[0].clock_domain_id.clone();
        assert!(schedule(&reversed, &alias, yir)
            .unwrap_err()
            .contains("duplicate registered clock"));
        let missing = yir.replace("edge xfer returned reflected", "");
        assert_ne!(missing, yir);
        assert!(schedule(&reversed, &registrations, &missing).is_err());
        // Feeding the last device's result back into the first one creates
        // a cycle that no single-submission-per-domain plan can represent.
        let cycle = yir
            .replace("sample received", "sample adjusted")
            .replace("edge xfer received product", "edge xfer adjusted product");
        assert!(schedule(&reversed, &registrations, &cycle)
            .unwrap_err()
            .contains("cyclic device transfers"));
    }
    assert_eq!(plan.hetero_calculate, ordering);
    assert_eq!(plan.clock_protocol, clock);
    plan
}

enum Fault {
    MissingTransfer,
    MissingJoin(&'static str),
    SerializeRoots,
}

fn link_and_check(dir: &Path, fault: Option<Fault>) {
    let mut plan = device_plan(dir);
    if let Some(fault) = fault {
        // Emit a consistently sealed image so the host must check semantic ordering.
        let clock = &mut plan.clock_protocol;
        match fault {
            Fault::SerializeRoots => {
                let edge = clock
                    .edges
                    .iter_mut()
                    .find(|e| e.source == "hetero.node.1")
                    .unwrap();
                edge.from = plan.hetero_calculate.nodes[0].timestamp.clone();
            }
            _ => {
                let index = clock
                    .edges
                    .iter()
                    .position(|edge| match fault {
                        Fault::MissingTransfer => edge.source == "yir.data-pipe",
                        Fault::MissingJoin(family) => {
                            edge.source == "yir.cpu-join"
                                && edge.from.ends_with(&format!(".{family}.data_commit"))
                        }
                        _ => unreachable!(),
                    })
                    .unwrap();
                clock.edges.remove(index);
                for (i, edge) in clock.edges.iter_mut().enumerate() {
                    edge.index = i;
                }
                clock.validation.checked -= 3;
            }
        }
    }
    let manifest = &dir.join("nuis.build.manifest.toml");
    nsld_prepare_report(manifest, &plan).unwrap();
    let container = nsld_container_report(manifest, &plan);
    let original_payload = fs::read(&container.payload_path).unwrap();
    nsld_emit_final_stage_plan_report(manifest, &plan).unwrap();
    nsld_emit_final_executable_writer_input_report(manifest, &plan).unwrap();
    nsld_emit_final_executable_layout_plan_report(manifest, &plan).unwrap();
    let layout = nsld_final_executable_layout_plan_report(manifest, &plan);
    nsld_emit_final_executable_image_dry_run_report(manifest, &plan).unwrap();
    let emit = nsld_emit_final_executable_report(manifest, &plan).unwrap();
    assert!(emit.emitted, "{:?}", emit.blockers);
    let verified = nsld_verify_final_executable_emit_report(manifest, &plan);
    assert!(verified.valid, "{:?}", verified.issues);
    let output = nsld_final_executable_output_report(manifest, &plan);
    assert_eq!(
        output.backend_artifact_candidate_count,
        plan.domain_units.len()
    );
    assert!(output.backend_artifact_selected_payload_consumed);

    // Use the linker's layout only as an independent oracle for the byte-only reader.
    let bytes = fs::read(dir.join("app.nsb")).unwrap();
    let header = parse_final_executable_image_header(&bytes).unwrap();
    assert_eq!(header.layout_hash, layout.layout_hash);
    assert_eq!(header.byte_map_hash, layout.byte_map_hash);
    let region = &bytes[header.payload_offset..];
    assert_eq!(region.len(), header.payload_span);
    let payload = |kind: &str| {
        let mut entries = layout
            .byte_map_entries
            .iter()
            .filter(|e| e.payload_kind == kind);
        let entry = entries.next().unwrap();
        assert!(entries.next().is_none());
        (
            entry,
            &region[entry.offset..entry.offset + entry.size_bytes],
        )
    };
    let (container_entry, container_bytes) = payload("nsld-container-payload");
    // The byte map covers the pre-relocation input. Check every pointer in
    // the image, then undo just the zero-initialized slots to check its hash.
    let mut unpatched = container_bytes.to_vec();
    assert_eq!(container.relocations.len(), container.loader_symbols.len());
    for relocation in &container.relocations {
        let target = container
            .loader_symbols
            .iter()
            .find(|s| s.symbol_id == relocation.target_symbol_id)
            .unwrap();
        let start = relocation.source_offset;
        let slot = &mut unpatched[start..start + 8];
        let address = header.payload_offset + container_entry.offset + target.offset;
        assert_eq!(slot, (address as u64).to_le_bytes());
        slot.fill(0);
    }
    assert_eq!(fnv1a64_hex(&unpatched), container_entry.content_hash);
    assert_eq!(unpatched, original_payload);
    let section = |kind: &str| {
        let mut sections = container.sections.iter().filter(|s| s.section_kind == kind);
        let entry = sections.next().unwrap();
        assert!(sections.next().is_none());
        let data = &container_bytes[entry.offset..entry.offset + entry.size_bytes];
        assert_eq!(fnv1a64_hex(data), entry.payload_hash);
        data
    };
    let decoded = nuis_artifact::nsb::decode_image(&bytes).unwrap();
    assert_eq!(decoded.compiled_artifact, section("compiled-artifact"));
    assert_eq!(decoded.backends.len(), plan.domain_units.len());
    for unit in &plan.domain_units {
        let candidate = format!(
            "{}:{}:{}",
            unit.domain_family,
            unit.backend_family.as_ref().unwrap(),
            unit.target_device.as_ref().unwrap()
        );
        let (backend, device) = payload(&format!("nustar-backend-artifact:{candidate}"));
        assert_eq!(fnv1a64_hex(device), backend.content_hash);
        let recovered = decoded
            .backends
            .iter()
            .find(|b| b.domain == unit.domain_family)
            .unwrap();
        assert_eq!(recovered.bytes, device);
        assert_eq!(
            device,
            fs::read(unit.artifact_payload_blob_path.as_ref().unwrap()).unwrap()
        );
    }
    let clock = decoded.clock.unwrap();
    assert_eq!(
        clock,
        nuis_artifact::ClockProtocol::from(&plan.clock_protocol)
    );
    let mut corrupt = bytes.clone();
    let key = b"clock_protocol_inline = ";
    let start = corrupt.windows(key.len()).position(|v| v == key).unwrap();
    let id = clock.domains[0].clock_domain_id.as_bytes();
    let index = corrupt[start..]
        .windows(id.len())
        .position(|v| v == id)
        .unwrap();
    corrupt[start + index] ^= 1;
    nuis_artifact::nsb::seal_image(&mut corrupt).unwrap();
    assert!(nuis_artifact::nsb::decode_image(&corrupt)
        .unwrap_err()
        .to_string()
        .contains("clock root mismatch"));
}

#[test]
#[ignore = "cross-process fixture: bash scripts/check-mock-device.sh"]
fn link_device_roundtrip() {
    let dir = PathBuf::from(env::var_os("NUIS_DEVICE_PROBE").unwrap());
    for case in ["base", "changed", "chain"] {
        link_and_check(&dir.join(case), None);
    }
    for (base, name, fault) in [
        ("chain", "missing-edge", Fault::MissingTransfer),
        ("fork", "missing-delta", Fault::MissingJoin("delta")),
        ("fork", "missing-mock", Fault::MissingJoin("mock")),
        ("fork", "serial", Fault::SerializeRoots),
    ] {
        let incomplete = dir.join(name);
        fs::create_dir(&incomplete).unwrap();
        for name in [
            "nuis.compiled.artifact",
            "nuis.build.manifest.toml",
            "mock.nustar",
            "delta.nustar",
            "mock.abi",
            "delta.abi",
        ] {
            fs::copy(dir.join(base).join(name), incomplete.join(name)).unwrap();
        }
        link_and_check(&incomplete, Some(fault));
    }
}
