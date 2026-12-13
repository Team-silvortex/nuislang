//! Read-only two-input adder. Both registers come from Data, never the host ABI.
use super::*;

pub const REGISTRATION: DeviceRegistration = DeviceRegistration {
    manifest: include_str!("../registrations/bias.toml"),
    implementation_format: "lab.bias.adder.v1",
    bind: |graph, bytes| Ok(Box::new(BiasDevice::bind(graph, bytes)?)),
};

const ADD_CHECKED: &[u8] = b"BIAS\x01\x31";

pub struct BiasDevice(pub Option<[String; 2]>);

fn operands(graph: &YirModule) -> Result<&[String; 2], String> {
    let mut ops = graph.nodes.iter().filter(|n| n.op.module == "bias");
    let op = ops.next().ok_or("missing bias instruction")?;
    if ops.next().is_some() || op.op.instruction != "offset" {
        return Err("expected one bias offset".into());
    }
    op.op
        .args
        .as_slice()
        .try_into()
        .map_err(|_| "invalid bias operands".into())
}

pub fn encode(graph: &YirModule) -> Result<Vec<u8>, String> {
    let [entry] = graph.functions.as_slice() else {
        return Err("expected one bias entry".into());
    };
    let mut code = ADD_CHECKED.to_vec();
    for name in operands(graph)? {
        let index = entry
            .body_nodes
            .iter()
            .position(|id| id == name)
            .filter(|_| {
                graph
                    .nodes
                    .iter()
                    .any(|n| n.name == *name && n.op.full_name() == "data.input_pipe")
            })
            .ok_or("bias operands must arrive through Data")?;
        code.extend(
            u16::try_from(index)
                .map_err(|_| "bias register overflow")?
                .to_le_bytes(),
        );
    }
    Ok(code)
}

impl BiasDevice {
    pub fn bind(graph: &YirModule, bytes: &[u8]) -> Result<Self, String> {
        let Some([a, b, c, d]) = bytes.strip_prefix(ADD_CHECKED) else {
            return Err("invalid bias program".into());
        };
        if bytes != encode(graph)? {
            return Err("bias registers do not match function".into());
        }
        let registers = &graph.functions[0].body_nodes;
        let read = |lo, hi| registers[usize::from(u16::from_le_bytes([lo, hi]))].clone();
        Ok(Self(Some([read(*a, *b), read(*c, *d)])))
    }
}

impl RegisteredMod for BiasDevice {
    fn scalar_window_reader(&self) -> Option<yir_core::ScalarWindowReader> {
        Some(super::sum_window)
    }

    fn module_name(&self) -> &'static str {
        "bias"
    }

    fn describe(&self, node: &Node, resource: &Resource) -> Result<InstructionSemantics, String> {
        if resource.kind.raw != "bias.adder"
            || node.op.instruction != "offset"
            || node.op.args.len() != 2
            || node.op.args[0] == node.op.args[1]
        {
            return Err("expected two distinct inputs for bias.offset".into());
        }
        Ok(InstructionSemantics::effect(node.op.args.clone()))
    }

    fn execute(
        &self,
        _: &Node,
        resource: &Resource,
        state: &mut ExecutionState,
    ) -> Result<Value, String> {
        let [sample, bias] = self.0.as_ref().ok_or("bias program not bound")?;
        let x = state.expect_int(sample)?;
        let k = state.expect_int(bias)?;
        let value = x.checked_add(k).ok_or("bias program overflow")?;
        state.push_resource_event(
            resource,
            format!("effect bias.bytecode {x} + {k} = {value}"),
        );
        Ok(Value::Int(value))
    }
}
