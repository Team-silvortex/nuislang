//! Test-only scalar device. No device opcodes or capabilities in the shared IR.
use super::*;
use crate::nustar_codegen_registry::assemble_semantic_registry;
use crate::{nustar_binary, pipeline, registry};
use yir_core::{
    ExecutionState, FunctionParameterContract, InstructionSemantics, RegisteredMod, Value,
};

const ROOT: &str = "tools/nuisc/tests/fixtures/mock-device";
const SOURCE: &str = include_str!("../../tests/fixtures/mock-device/scale.ns");

pub(super) struct ScalarDevice;
pub(super) static PROVIDER: ScalarDevice = ScalarDevice;

impl BootstrapLoweringProvider for ScalarDevice {
    fn domain(&self) -> &'static str {
        "mock"
    }

    fn lowering_entry(&self) -> &'static str {
        "lab.scalar-device.yir.v1"
    }

    fn register_semantics(&self, registry: &mut ModRegistry) -> bool {
        registry.register(ScalarDevice);
        true
    }

    fn lower(
        &self,
        module: &NirModule,
        manifest: &NustarPackageManifest,
        target: Option<&LoweringTargetConfig>,
        host_entries: &BTreeSet<String>,
    ) -> Result<YirModule, String> {
        if target.is_some() || !host_entries.is_empty() {
            return Err("scalar device only supports reference execution".into());
        }
        let [function] = module.functions.as_slice() else {
            return Err("scalar device expects one function".into());
        };
        let [param] = function.params.as_slice() else {
            return Err("scalar device expects one parameter".into());
        };
        let [NirStmt::Return(Some(NirExpr::Binary {
            op: NirBinaryOp::Add,
            lhs,
            rhs,
        }))] = function.body.as_slice()
        else {
            return Err("scalar device expects a biased product".into());
        };
        let NirExpr::Binary {
            op: NirBinaryOp::Mul,
            lhs: sample,
            rhs: factor,
        } = lhs.as_ref()
        else {
            return Err("scalar device expects a product".into());
        };
        let (NirExpr::Var(input), NirExpr::Int(factor), NirExpr::Int(bias)) =
            (sample.as_ref(), factor.as_ref(), rhs.as_ref())
        else {
            return Err("scalar device expects sample * constant + constant".into());
        };
        if input != &param.name
            || param.ty.render() != "i64"
            || function
                .return_type
                .as_ref()
                .map(NirTypeRef::render)
                .as_deref()
                != Some("i64")
        {
            return Err("scalar device expects an i64 -> i64 function".into());
        }
        // Explicit edges: a missing transfer must not be repaired by the text parser.
        let name = &function.name;
        let mut graph = yir_syntax::parse_explicit_module(&format!(
            "yir 0.1
resource cpu0 cpu.host
resource fabric0 data.fabric
resource device0 mock.scalar
function {name} mock helper
function-param {name} {input} i64 value sample
function-result {name} i64 value answer
mock.param_i64 sample device0 0
cpu.const_i64 coefficient cpu0 {factor}
cpu.const_i64 bias cpu0 {bias}
data.output_pipe uplink fabric0 coefficient
data.input_pipe received fabric0 uplink
mock.scale product device0 sample received
data.output_pipe downlink fabric0 product
data.input_pipe returned fabric0 downlink
cpu.add answer cpu0 returned bias
edge xfer coefficient uplink
edge dep uplink received
edge xfer received product
edge dep sample product
edge xfer product downlink
edge dep downlink returned
edge xfer returned answer
edge dep bias answer"
        ))?;
        for node in &graph.nodes {
            if node.op.module == self.domain() && !manifest.ops.contains(&node.op.full_name()) {
                return Err(format!(
                    "undeclared device operation `{}`",
                    node.op.full_name()
                ));
            }
            graph.functions[0].body_nodes.push(node.name.clone());
        }
        Ok(graph)
    }
}

impl RegisteredMod for ScalarDevice {
    fn module_name(&self) -> &'static str {
        self.domain()
    }

    fn describe(&self, node: &Node, resource: &Resource) -> Result<InstructionSemantics, String> {
        if resource.kind.raw != "mock.scalar" {
            return Err("scalar device requires a mock.scalar resource".into());
        }
        match (node.op.instruction.as_str(), node.op.args.as_slice()) {
            ("param_i64", [index]) if index == "0" => Ok(InstructionSemantics::pure(vec![])),
            ("scale", [sample, factor]) => Ok(InstructionSemantics::effect(vec![
                sample.clone(),
                factor.clone(),
            ])),
            _ => Err(format!(
                "invalid device instruction `{}`",
                node.op.full_name()
            )),
        }
    }

    fn function_parameter(
        &self,
        node: &Node,
        _: &Resource,
    ) -> Result<Option<FunctionParameterContract>, String> {
        Ok(
            (node.op.instruction == "param_i64").then(|| FunctionParameterContract {
                index: 0,
                ty: "i64".into(),
                ownership: YirValueOwnership::Value,
            }),
        )
    }

    fn execute(
        &self,
        node: &Node,
        resource: &Resource,
        state: &mut ExecutionState,
    ) -> Result<Value, String> {
        let [sample, factor] = node.op.args.as_slice() else {
            return Err("device parameter must be bound by its call frame".into());
        };
        let x = state.expect_int(sample)?;
        let k = state.expect_int(factor)?;
        let product = x.checked_mul(k).ok_or("scalar device overflow")?;
        state.push_resource_event(resource, format!("effect mock.scale {x} * {k} = {product}"));
        Ok(Value::Int(product))
    }
}

fn lower(source: &str) -> Result<pipeline::VerifiedYirArtifacts, String> {
    pipeline::compile_ast_in_registry(
        crate::frontend::parse_nuis_ast(source)?,
        &pipeline::PipelineCompileOptions::default(),
        Path::new(ROOT),
    )
}

#[test]
fn registered_scalar_device_exchanges_values_with_cpu_via_data() {
    let root = Path::new(ROOT);
    registry::ensure_registered_domains_valid(root).unwrap();
    let checkpoint = lower(SOURCE).unwrap();
    let nir = checkpoint.nir;
    let graph = checkpoint.yir;
    let ids = registry::required_package_ids(root, &graph).unwrap();
    assert_eq!(checkpoint.loaded_nustar, ids);
    assert_eq!(ids, ["lab.scalar-device", "official.cpu", "official.data"]);
    let plan =
        registry::plan_bindings(root, &nir, &graph, &nir.domain, &nir.unit, &[], &[]).unwrap();
    let device = plan
        .bindings
        .iter()
        .find(|b| b.domain_family == "mock")
        .unwrap();
    assert_eq!(device.package_id, "lab.scalar-device");
    assert_eq!(device.matched_resources, ["device0"]);
    assert!(device.undeclared_ops.is_empty());
    assert_eq!(graph.node_lanes["product"], "scalar");
    assert!(graph
        .nodes
        .iter()
        .any(|n| n.name == "scheduler_contract_mock_clock_type"
            && n.op.args[0].contains("domain=lab.scalar.clock.v1;")));

    let manifests = registry::load_required_manifests(root, &graph).unwrap();
    let registry = assemble_semantic_registry(&manifests).unwrap();
    let mut session = yir_exec::FunctionSession::new(&graph, &registry).unwrap();
    for (sample, product, answer) in [(6, 42, 45), (-2, -14, -11), (0, 0, 3)] {
        let call = session.invoke("apply", vec![Value::Int(sample)]).unwrap();
        assert_eq!(call.value, Value::Int(answer));
        let events = &call.trace.events;
        assert_eq!(events.len(), 5, "{events:?}");
        assert!(events[0].starts_with("effect data.output_pipe "));
        assert!(events[1].starts_with("effect data.input_pipe ") && events[1].ends_with(": 7"));
        assert_eq!(
            events[2],
            format!("effect mock.scale {sample} * 7 = {product}")
        );
        assert!(events[3].starts_with("effect data.output_pipe "));
        assert!(
            events[4].starts_with("effect data.input_pipe ")
                && events[4].ends_with(&format!(": {product}"))
        );
    }
}

#[test]
fn device_lowering_uses_the_source_expression() {
    let graph = lower(&SOURCE.replace("7 + 3", "5 + 8")).unwrap().yir;
    let mut manifests = registry::load_required_manifests(Path::new(ROOT), &graph).unwrap();
    // The envelope carries the identity, not the test process's compiled implementation.
    let device = manifests
        .iter_mut()
        .find(|m| m.domain_family == "mock")
        .unwrap();
    let binary = nustar_binary::default_binary(device.clone(), vec![]);
    let bytes = nustar_binary::encode(&binary);
    let decoded = nustar_binary::decode(&bytes, Path::new("scalar.nustar")).unwrap();
    assert_eq!(decoded.manifest, *device);
    *device = decoded.manifest;
    let registry = assemble_semantic_registry(&manifests).unwrap();
    let mut session = yir_exec::FunctionSession::new(&graph, &registry).unwrap();
    assert_eq!(
        session.invoke("apply", vec![Value::Int(6)]).unwrap().value,
        Value::Int(38)
    );
    assert!(lower(&SOURCE.replace(" * ", " - "))
        .err()
        .unwrap()
        .contains("expects a product"));
}

#[test]
fn device_and_cross_domain_edges_are_not_optional() {
    let graph = lower(SOURCE).unwrap().yir;
    let root = Path::new(ROOT);
    let mut manifests = registry::load_required_manifests(root, &graph).unwrap();
    let registry = assemble_semantic_registry(&manifests).unwrap();
    for (from, to) in [
        ("coefficient", "uplink"),
        ("received", "product"),
        ("product", "downlink"),
        ("returned", "answer"),
    ] {
        let mut broken = graph.clone();
        broken
            .edges
            .iter_mut()
            .find(|e| e.from == from && e.to == to)
            .unwrap()
            .kind = EdgeKind::Dep;
        let error = yir_verify::verify_module_with_registry(&broken, &registry).unwrap_err();
        assert!(error.contains("requires `xfer`"), "{error}");
    }
    let mut broken = graph.clone();
    broken
        .nodes
        .iter_mut()
        .find(|n| n.name == "product")
        .unwrap()
        .resource = "cpu0".into();
    let error = yir_verify::verify_module_with_registry(&broken, &registry).unwrap_err();
    assert!(error.contains("mock.scalar"), "{error}");
    assert!(
        registry::required_package_ids(Path::new(crate::NUSTAR_REGISTRY_ROOT), &graph).is_err()
    );
    assert!(yir_verify::default_registry().lookup("mock").is_none());
    manifests.retain(|m| m.domain_family != "mock");
    let host = assemble_semantic_registry(&manifests).unwrap();
    let error = yir_exec::FunctionSession::new(&graph, &host).err().unwrap();
    assert!(error.contains("unregistered mod `mock`"), "{error}");
}

#[test]
fn wrong_entry_cannot_borrow_another_domains_implementation() {
    let checkpoint = lower(SOURCE).unwrap();
    let root = Path::new(ROOT);
    let mut device = registry::load_manifest_for_domain(root, "mock").unwrap();
    let cpu = registry::load_manifest_for_domain(root, "cpu").unwrap();
    device.yir_lowering_entry = cpu.yir_lowering_entry.clone();
    assert!(crate::lowering::lower_nir_to_yir(&checkpoint.nir, &device, None).is_err());
    assert!(assemble_semantic_registry(&[cpu, device]).is_err());
    let error = pipeline::compile_source(SOURCE).err().unwrap();
    assert!(
        error.contains("no nustar package is indexed for mod domain `mock`"),
        "{error}"
    );
}
