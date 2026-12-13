//! A fixed, single-block device ISA, private to the test provider.
use super::*;
use std::{fs, path::PathBuf};

#[path = "tests_mock_device_chain.rs"]
mod chain;

use nuis_device_lab::scalar::{Program, FORMAT, MAGIC};
fn package(graph: &YirModule) -> Vec<u8> {
    let device = registry::load_manifest_for_domain(Path::new(ROOT), PROVIDER.domain()).unwrap();
    let code = Program::lower(graph).unwrap().encode().unwrap();
    let mut image = nustar_binary::default_binary(device, code);
    image.implementation_format = FORMAT.into();
    nustar_binary::encode(&image)
}

fn scalar_device(graph: &YirModule, bytes: &[u8]) -> Result<ScalarDevice, String> {
    use crate::registry_manifest_parse::parse_manifest;

    let image = nustar_binary::decode(bytes, Path::new("scalar.nustar"))?;
    // Admission is still owned by the statically linked test provider.
    // Do not consult the source registry or trust an arbitrary embedded manifest.
    let expected = parse_manifest(nuis_device_lab::scalar::MANIFEST, Path::new("scalar.toml"))?;
    if image.implementation_format != FORMAT || image.manifest != expected {
        return Err("unexpected scalar implementation".into());
    }
    ScalarDevice::bind(graph, &image.implementation_blob)
}

fn host_registry() -> Result<ModRegistry, String> {
    use crate::registry_manifest_parse::parse_manifest;
    assemble_semantic_registry(&[
        parse_manifest(
            include_str!("../../../../nustar-packages/cpu.toml"),
            Path::new("cpu.toml"),
        )?,
        parse_manifest(
            include_str!("../../../../nustar-packages/data.toml"),
            Path::new("data.toml"),
        )?,
    ])
}

fn bind(graph: &YirModule, bytes: &[u8]) -> Result<ModRegistry, String> {
    let mut registry = host_registry()?;
    registry.register(scalar_device(graph, bytes)?);
    yir_verify::verify_module_with_registry(graph, &registry)?;
    Ok(registry)
}

fn check_calls(graph: &YirModule, bytes: &[u8], factor: i64, bias: i64) {
    let registry = bind(graph, bytes).unwrap();
    let mut session = yir_exec::FunctionSession::new(graph, &registry).unwrap();
    for sample in [6, -2, 0] {
        let call = session.invoke("apply", vec![Value::Int(sample)]).unwrap();
        let product = sample * factor;
        assert_eq!(call.value, Value::Int(product + bias));
        let events = &call.trace.events;
        assert_eq!(events.len(), 5, "{events:?}");
        assert!(events[0].starts_with("effect data.output_pipe "));
        assert!(
            events[1].starts_with("effect data.input_pipe ")
                && events[1].ends_with(&format!(": {factor}"))
        );
        assert_eq!(
            events[2],
            format!("effect mock.bytecode {sample} * {factor} = {product}")
        );
        assert!(events[3].starts_with("effect data.output_pipe "));
        assert!(
            events[4].starts_with("effect data.input_pipe ")
                && events[4].ends_with(&format!(": {product}"))
        );
    }
}

#[test]
fn scalar_program_tracks_the_upload_but_not_host_bias() {
    let graph = lower(SOURCE).unwrap().yir;
    let changed = lower(&SOURCE.replace("7 + 3", "5 + 8")).unwrap().yir;
    let host = lower(&SOURCE.replace("7 + 3", "7 + 8")).unwrap().yir;
    let bytes = package(&graph);
    assert_ne!(bytes, package(&changed));
    assert_eq!(bytes, package(&host));
    check_calls(&graph, &bytes, 7, 3);
    check_calls(&host, &bytes, 7, 8);
    check_calls(&changed, &package(&changed), 5, 8);
    assert!(bind(&changed, &bytes)
        .err()
        .unwrap()
        .contains("does not match"));
    let renamed = lower(&SOURCE.replace("apply", "other")).unwrap().yir;
    assert!(bind(&renamed, &bytes).is_err());
}

#[test]
fn scalar_program_rejects_malformed_or_misbound_code() {
    let graph = lower(SOURCE).unwrap().yir;
    let program = Program::lower(&graph).unwrap();
    let code = program.encode().unwrap();
    for end in 0..code.len() {
        assert!(Program::decode(&code[..end]).is_err());
    }
    let mut trailing = code.clone();
    trailing.push(0);
    assert!(Program::decode(&trailing).is_err());
    let start = MAGIC.len() + 2 + graph.functions[0].name.len();
    for pos in [
        0,
        4,
        6,
        start,
        start + 1,
        start + 2,
        code.len() - 2,
        code.len() - 1,
    ] {
        let mut bad = code.clone();
        bad[pos] ^= 0xff;
        assert!(Program::decode(&bad).is_err(), "byte {pos}");
    }
    let mut bytes = package(&graph);
    *bytes.last_mut().unwrap() ^= 1;
    assert!(bind(&graph, &bytes).err().unwrap().contains("checksum"));
    assert!(program.execute(6, 5).unwrap_err().contains("upload"));
    assert!(program
        .execute(i64::MAX, 7)
        .unwrap_err()
        .contains("overflow"));
}

fn host_graph(bytes: &[u8]) -> YirModule {
    let artifact = crate::aot::decode_nuis_compiled_artifact_binary(bytes).unwrap();
    assert_eq!(artifact.binary_name, "host.yir");
    yir_syntax::parse_explicit_module(std::str::from_utf8(&artifact.binary_blob).unwrap()).unwrap()
}

#[test]
#[ignore = "cross-process fixture: bash scripts/check-mock-device.sh"]
fn emit_device_link_inputs() {
    let dir = PathBuf::from(std::env::var_os("NUIS_DEVICE_PROBE").unwrap());
    for (case, factor, bias) in [("base", 7, 3), ("changed", 5, 8)] {
        let root = dir.join(case);
        let source = include_str!("../../tests/fixtures/mock-device/single.ns")
            .replace("returned + 3", &format!("returned + {bias}"))
            .replace("coefficient = 7", &format!("coefficient = {factor}"));
        chain::emit(&root, &source);
        check_calls(
            &host_graph(&fs::read(root.join("nuis.compiled.artifact")).unwrap()),
            &fs::read(root.join("mock.nustar")).unwrap(),
            factor,
            bias,
        );
    }
    chain::emit(&dir.join("chain"), chain::CHAIN);
    chain::emit(&dir.join("fork"), chain::FORK);
}

#[test]
#[ignore = "cross-process fixture: bash scripts/check-mock-device.sh"]
fn replay_device_link_outputs() {
    let dir = PathBuf::from(std::env::var_os("NUIS_DEVICE_PROBE").unwrap());
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
    let mut base = None;
    for (case, factor, bias) in [("base.nsb", 7, 3), ("changed.nsb", 5, 8)] {
        let bytes = fs::read(dir.join(case)).unwrap();
        let image = nuis_artifact::nsb::decode_image(&bytes).unwrap();
        let graph = host_graph(image.compiled_artifact);
        let [backend] = image.backends.as_slice() else {
            panic!("expected just the registered scalar backend")
        };
        assert_eq!(backend.domain, PROVIDER.domain());
        assert_eq!(backend.family, "nustar-mock");
        assert_eq!(backend.target, "ScalarDevice");
        assert_eq!(backend.format, "nustar-binary-v1");
        check_calls(&graph, backend.bytes, factor, bias);
        if let Some(original) = &base {
            assert!(bind(original, backend.bytes)
                .err()
                .unwrap()
                .contains("does not match"));
        } else {
            base = Some(graph);
        }
    }
}
