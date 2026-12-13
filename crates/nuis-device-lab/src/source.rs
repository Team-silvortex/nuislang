//! Each provider owns its source expression and its private program encoder.
//! The compiler only sees an operation and the mapping of its operands.
use super::{bias, delta, scalar, DeviceRegistration, YirModule};
use nuis_semantics::model::{NirBinaryOp, NirExpr, NirFunction, NirStmt};

pub enum Operand {
    Argument(usize),
    Immediate(i64),
}

pub struct SourceProvider {
    pub runtime: DeviceRegistration,
    pub resource: &'static str,
    pub instruction: &'static str,
    pub register: fn(&mut yir_core::ModRegistry),
    pub lower: fn(&NirFunction) -> Result<Vec<Operand>, String>,
    pub encode: fn(&YirModule) -> Result<Vec<u8>, String>,
}

pub static PROVIDERS: &[SourceProvider] = &[
    SourceProvider {
        runtime: bias::REGISTRATION,
        resource: "bias.adder",
        instruction: "offset",
        register: |registry| registry.register(bias::BiasDevice(None)),
        lower: |f| {
            binary(
                f,
                NirBinaryOp::Add,
                "offset expects a + b in parameter order",
            )
        },
        encode: bias::encode,
    },
    SourceProvider {
        runtime: delta::REGISTRATION,
        resource: "delta.accumulator",
        instruction: "reflect",
        register: |registry| registry.register(delta::DeltaDevice(None)),
        lower: reflect,
        encode: delta::encode,
    },
    SourceProvider {
        runtime: scalar::REGISTRATION,
        resource: "mock.scalar",
        instruction: "scale",
        register: |registry| registry.register(scalar::ScalarDevice(None)),
        lower: |f| {
            binary(
                f,
                NirBinaryOp::Mul,
                "scale expects a * b in parameter order",
            )
        },
        encode: |graph| scalar::Program::lower(graph)?.encode(),
    },
];

fn binary(
    function: &NirFunction,
    expected: NirBinaryOp,
    error: &str,
) -> Result<Vec<Operand>, String> {
    if let ([a, b], [NirStmt::Return(Some(NirExpr::Binary { op, lhs, rhs }))]) =
        (function.params.as_slice(), function.body.as_slice())
    {
        if *op == expected
            && matches!(
                (lhs.as_ref(), rhs.as_ref()),
                (NirExpr::Var(x), NirExpr::Var(y)) if x == &a.name && y == &b.name
            )
        {
            return Ok(vec![Operand::Argument(0), Operand::Argument(1)]);
        }
    }
    Err(error.into())
}

fn reflect(function: &NirFunction) -> Result<Vec<Operand>, String> {
    if let (
        [a],
        [NirStmt::Return(Some(NirExpr::Binary {
            op: NirBinaryOp::Sub,
            lhs,
            rhs,
        }))],
    ) = (function.params.as_slice(), function.body.as_slice())
    {
        if let (NirExpr::Int(k), NirExpr::Var(x)) = (lhs.as_ref(), rhs.as_ref()) {
            if x == &a.name {
                return Ok(vec![Operand::Argument(0), Operand::Immediate(*k)]);
            }
        }
    }
    Err("reflect expects constant - argument".into())
}
