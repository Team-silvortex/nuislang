//! A fragment binding captures a received packet by value. Conversion, range
//! checking and provider submission belong to a consumer, not its constructor.
use super::function::FunctionAdmission;
use crate::{
    emit_utils::fresh_reg,
    types::{LlvmValueRef, StructLlvmValueRef},
};
use std::collections::BTreeSet;
use yir_core::{Edge, EdgeKind, Node};

pub(super) fn is_binding(n: &Node) -> bool {
    n.op.module == "shader" && n.op.instruction == "uniform_binding"
}

pub(super) fn binding_slot(kind: &str, slot: &str) -> Result<u32, String> {
    slot.parse::<u32>()
        .ok()
        .filter(|s| *s <= 30)
        .ok_or_else(|| {
            format!("native packet {kind} requires a literal slot in 0..=30, got `{slot}`")
        })
}

pub(super) fn operands(n: &Node) -> Result<(u32, &str), String> {
    let [slot, source] = n.op.args.as_slice() else {
        return Err("native packet uniform requires one literal slot and one window".into());
    };
    Ok((binding_slot("uniform", slot)?, source))
}

pub(super) fn check<'a>(
    n: &Node,
    a: &FunctionAdmission<'_>,
    body: &BTreeSet<&str>,
    incoming: impl Iterator<Item = &'a Edge>,
    outgoing: impl Iterator<Item = &'a Edge>,
) -> Result<(), String> {
    let (_, source) = operands(n)?;
    if !body.contains(source)
        || !a
            .nodes
            .get(source)
            .is_some_and(|p| p.op.full_name() == "data.input_pipe")
    {
        return Err("native packet uniform requires a local received Data window".into());
    }
    let mut transfers = 0;
    for e in incoming {
        if e.kind == EdgeKind::CrossDomainExchange && e.from == source {
            transfers += 1;
        } else if !body.contains(e.from.as_str())
            || !matches!(e.kind, EdgeKind::Effect | EdgeKind::Lifetime)
        {
            return Err(format!(
                "native packet uniform rejects {} from `{}`",
                e.kind.as_str(),
                e.from
            ));
        }
    }
    if transfers != 1 {
        return Err("native packet uniform requires one received-window transfer".into());
    }
    for e in outgoing {
        let dst = a.nodes[e.to.as_str()];
        if !body.contains(e.to.as_str())
            || (matches!(e.kind, EdgeKind::Dep | EdgeKind::CrossDomainExchange)
                && !(e.kind == EdgeKind::Dep
                    && dst.resource == n.resource
                    && dst.op.full_name() == "shader.bind_set"
                    && dst.op.args.iter().skip(1).any(|operand| operand == &n.name)))
        {
            return Err(format!(
                "native packet uniform cannot escape to {} `{}`",
                dst.op.full_name(),
                dst.name
            ));
        }
    }
    Ok(())
}

pub(super) const DESCRIPTOR: &str = "{ i32, i32, [4 x i64] }";

#[cfg(all(test, unix))]
mod tests;

pub(super) fn materialize(
    slot: u32,
    packet: &StructLlvmValueRef,
    body: &mut Vec<String>,
    next: &mut usize,
) -> Result<String, String> {
    let width = packet.fields.len();
    if !(1..=4).contains(&width) {
        return Err("native packet uniform requires one to four i64 fields".into());
    }
    let mut descriptor = "zeroinitializer".to_owned();
    let mut insert = |operand: &str| {
        let reg = fresh_reg(next);
        body.push(format!(
            "  {reg} = insertvalue {DESCRIPTOR} {descriptor}, {operand}"
        ));
        descriptor = reg;
    };
    insert(&format!("i32 {slot}, 0"));
    insert(&format!("i32 {width}, 1"));
    for (lane, (_, field)) in packet.fields.iter().enumerate() {
        let LlvmValueRef::I64(word) = field else {
            return Err("native packet uniform requires i64 words".into());
        };
        insert(&format!("i64 {word}, 2, {lane}"));
    }
    Ok(descriptor)
}
