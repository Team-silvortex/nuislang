//! Big-endian reverse subtraction on a private accumulator.
use super::*;

pub const MANIFEST: &str = include_str!("../registrations/delta.toml");
pub const FORMAT: &str = "lab.delta.accumulator.v1";
pub const REGISTRATION: DeviceRegistration = DeviceRegistration {
    manifest: MANIFEST,
    implementation_format: FORMAT,
    bind: |graph, bytes| Ok(Box::new(DeltaDevice::bind(graph, bytes)?)),
};

pub struct DeltaDevice(pub Option<i64>);

fn pivot(graph: &YirModule) -> Result<i64, String> {
    let mut ops = graph
        .nodes
        .iter()
        .filter(|n| n.op.full_name() == "delta.reflect");
    let op = ops.next().ok_or("missing delta instruction")?;
    if ops.next().is_some() || op.op.args.len() != 2 {
        return Err("invalid delta program".into());
    }
    op.op.args[1]
        .parse()
        .map_err(|_| "invalid delta pivot".into())
}

pub fn encode(graph: &YirModule) -> Result<Vec<u8>, String> {
    // Load big-endian immediate, subtract the input from the accumulator, publish.
    let mut code = b"DLTA\x01\xa1".to_vec();
    code.extend(pivot(graph)?.to_be_bytes());
    code.extend([0xb2, 0xff]);
    Ok(code)
}

impl DeltaDevice {
    pub fn bind(graph: &YirModule, bytes: &[u8]) -> Result<Self, String> {
        let code = bytes
            .strip_prefix(b"DLTA\x01\xa1")
            .and_then(|v| v.strip_suffix(&[0xb2, 0xff]))
            .ok_or("invalid delta opcode")?;
        let value = i64::from_be_bytes(code.try_into().map_err(|_| "invalid delta width")?);
        if value != pivot(graph)? {
            return Err("delta program does not match function".into());
        }
        Ok(Self(Some(value)))
    }
}

impl RegisteredMod for DeltaDevice {
    fn scalar_window_writer(&self) -> Option<yir_core::ScalarWindowWriter> {
        Some(super::fill_window)
    }

    fn scalar_window_reader(&self) -> Option<yir_core::ScalarWindowReader> {
        Some(super::sum_window)
    }

    fn module_name(&self) -> &'static str {
        "delta"
    }

    fn describe(&self, node: &Node, resource: &Resource) -> Result<InstructionSemantics, String> {
        if resource.kind.raw != "delta.accumulator" {
            return Err("delta requires an accumulator".into());
        }
        match (node.op.instruction.as_str(), node.op.args.as_slice()) {
            ("param_i64", [index]) if index == "0" => Ok(InstructionSemantics::pure(vec![])),
            ("reflect", [value, pivot]) if pivot.parse::<i64>().is_ok() => {
                Ok(InstructionSemantics::effect(vec![value.clone()]))
            }
            _ => Err("invalid delta instruction".into()),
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
        let [input, literal] = node.op.args.as_slice() else {
            return Err("expected delta operand".into());
        };
        let x = state.expect_int(input)?;
        let (op, k) = match self.0 {
            Some(k) => ("delta.bytecode", k),
            None => (
                "delta.reflect",
                literal.parse::<i64>().map_err(|_| "invalid pivot")?,
            ),
        };
        let value = k.checked_sub(x).ok_or("delta overflow")?;
        state.push_resource_event(resource, format!("effect {op} {k} - {x} = {value}"));
        Ok(Value::Int(value))
    }
}
