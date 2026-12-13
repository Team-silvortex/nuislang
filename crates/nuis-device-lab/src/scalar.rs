//! Little-endian checked scalar bytecode.
use super::*;

pub const MANIFEST: &str = include_str!("../registrations/scalar.toml");
pub const REGISTRATION: DeviceRegistration = DeviceRegistration {
    manifest: MANIFEST,
    implementation_format: FORMAT,
    bind: |graph, bytes| Ok(Box::new(ScalarDevice::bind(graph, bytes)?)),
};

pub struct ScalarDevice(pub Option<Program>);

impl ScalarDevice {
    pub fn bind(graph: &YirModule, bytes: &[u8]) -> Result<Self, String> {
        let program = Program::decode(bytes)?;
        if program != Program::lower(graph)? {
            return Err("scalar program does not match function".into());
        }
        Ok(Self(Some(program)))
    }
}

pub const FORMAT: &str = "lab.scalar-device.program.v1";
pub const MAGIC: &[u8] = b"SCLR\x01";
pub const LOAD_ARG: u8 = 0x10;
pub const RECEIVE_MATCH_I64: u8 = 0x21;
pub const RECEIVE_DEVICE_I64: u8 = 0x22;
pub const MUL_CHECKED_I64: u8 = 0x30;
pub const SEND_I64: u8 = 0x40;

#[derive(Debug, PartialEq)]
pub struct Program {
    entry: String,
    coefficient: Option<i64>,
}

impl Program {
    // Walk the verified function's operands, not its node names or declaration order.
    pub fn lower(graph: &YirModule) -> Result<Self, String> {
        let [function] = graph.functions.as_slice() else {
            return Err("expected one scalar function".into());
        };
        let [param] = function.parameters.as_slice() else {
            return Err("expected one scalar input".into());
        };
        let args = |id: &str, op: &str, arity: usize| {
            graph
                .nodes
                .iter()
                .find(|n| {
                    n.name == id
                        && function.body_nodes.contains(&n.name)
                        && n.op.full_name() == op
                        && n.op.args.len() == arity
                })
                .map(|n| &n.op.args)
                .ok_or_else(|| format!("expected {op} at {id}"))
        };
        let transferred = |id: &str| -> Result<&str, String> {
            let channel = &args(id, "data.input_pipe", 1)?[0];
            Ok(&args(channel, "data.output_pipe", 1)?[0])
        };
        // The consumer of the outgoing pipe may be any registered domain.
        let mut products = graph
            .nodes
            .iter()
            .filter(|n| n.op.full_name() == "mock.scale");
        let product = products.next().ok_or("missing scalar multiply")?;
        if products.next().is_some()
            || !graph.nodes.iter().any(|n| {
                n.op.full_name() == "data.input_pipe"
                    && transferred(&n.name) == Ok(product.name.as_str())
            })
        {
            return Err("expected one exported scalar product".into());
        }
        let mul = args(&product.name, "mock.scale", 2)?;
        let parameter = if mul[0] == param.node {
            args(&param.node, "mock.param_i64", 1)?
        } else if transferred(&mul[0])? == param.node {
            args(&param.node, "cpu.param_i64", 1)?
        } else {
            return Err("expected argument zero via Data".into());
        };
        if parameter[0] != "0" {
            return Err("expected argument zero".into());
        }
        let factor = transferred(&mul[1])?;
        let coefficient = if graph.nodes.iter().any(|n| {
            n.name == factor
                && function.body_nodes.contains(&n.name)
                && n.name != param.node
                && !matches!(n.op.module.as_str(), "cpu" | "data" | "mock")
        }) {
            // The flow contract separately verifies the producer's Data commit.
            None
        } else {
            let immediate = &args(factor, "cpu.const_i64", 1)?[0];
            Some(immediate.parse().map_err(|_| "bad scalar coefficient")?)
        };
        Ok(Self {
            entry: function.name.clone(),
            coefficient,
        })
    }

    pub fn encode(&self) -> Result<Vec<u8>, String> {
        let len = u16::try_from(self.entry.len()).map_err(|_| "entry too long")?;
        let mut bytes = MAGIC.to_vec();
        bytes.extend(len.to_le_bytes());
        bytes.extend(self.entry.as_bytes());
        bytes.extend([LOAD_ARG, 0]);
        if let Some(value) = self.coefficient {
            bytes.push(RECEIVE_MATCH_I64);
            bytes.extend(value.to_le_bytes());
        } else {
            bytes.push(RECEIVE_DEVICE_I64);
        }
        bytes.extend([MUL_CHECKED_I64, SEND_I64]);
        Ok(bytes)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let Some([lo, hi, rest @ ..]) = bytes.strip_prefix(MAGIC) else {
            return Err("invalid scalar program header".into());
        };
        let len = u16::from_le_bytes([*lo, *hi]) as usize;
        let entry = rest
            .get(..len)
            .filter(|s| !s.is_empty())
            .ok_or("invalid scalar entry")?;
        let coefficient = match &rest[len..] {
            [LOAD_ARG, 0, RECEIVE_DEVICE_I64, MUL_CHECKED_I64, SEND_I64] => None,
            [LOAD_ARG, 0, RECEIVE_MATCH_I64, immediate @ .., MUL_CHECKED_I64, SEND_I64] => Some(
                i64::from_le_bytes(immediate.try_into().map_err(|_| "bad immediate width")?),
            ),
            _ => return Err("invalid scalar instruction sequence".into()),
        };
        Ok(Self {
            entry: std::str::from_utf8(entry)
                .map_err(|_| "non-UTF8 scalar entry")?
                .into(),
            coefficient,
        })
    }

    pub fn execute(&self, sample: i64, received: i64) -> Result<i64, String> {
        if self
            .coefficient
            .is_some_and(|expected| received != expected)
        {
            return Err("scalar upload disagrees with program".into());
        }
        sample
            .checked_mul(received)
            .ok_or_else(|| "scalar program overflow".into())
    }
}

impl RegisteredMod for ScalarDevice {
    fn scalar_window_writer(&self) -> Option<yir_core::ScalarWindowWriter> {
        Some(super::fill_window)
    }

    fn scalar_window_reader(&self) -> Option<yir_core::ScalarWindowReader> {
        Some(super::sum_window)
    }

    fn module_name(&self) -> &'static str {
        "mock"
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
        let (op, product) = match &self.0 {
            Some(program) => ("mock.bytecode", program.execute(x, k)?),
            None => (
                "mock.scale",
                x.checked_mul(k).ok_or("scalar device overflow")?,
            ),
        };
        state.push_resource_event(resource, format!("effect {op} {x} * {k} = {product}"));
        Ok(Value::Int(product))
    }
}
