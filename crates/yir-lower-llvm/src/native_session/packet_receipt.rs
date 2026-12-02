//! Opaque per-draw SSA receipts. Projection exposes scalars, never a frame,
//! handle, new provider request or a caller-supplied clock.
use crate::{
    emit_utils::fresh_reg,
    types::{LlvmLoweringState, LlvmValueRef},
};
use std::collections::{BTreeMap, BTreeSet};
use yir_core::Node;

pub(super) const TY: &str = "[3 x i64]";
pub(super) fn projection(op: &str) -> bool {
    matches!(
        op,
        "completion_token" | "completion_clock" | "completion_root" | "is_frame_ready"
    )
}

pub(super) fn admits(n: &Node, nodes: &BTreeMap<&str, &Node>, body: &BTreeSet<&str>) -> bool {
    let (source, expected) = match n.op.args.as_slice() {
        [src, state] if n.op.instruction == "observe" && state == "frame_ready" => {
            (src, "draw_instanced")
        }
        [src] if projection(&n.op.instruction) || super::frame_downlink::payload(n) => {
            (src, "observe")
        }
        _ => return false,
    };
    body.contains(source.as_str())
        && nodes.get(source.as_str()).is_some_and(|p| {
            p.resource == n.resource && p.op.module == "shader" && p.op.instruction == expected
        })
}

#[derive(Default)]
pub(super) struct Receipts(BTreeMap<String, String>);
impl Receipts {
    pub fn frame_token(&self, n: &Node, s: &mut LlvmLoweringState) -> Result<String, String> {
        let receipt = self
            .0
            .get(&n.op.args[0])
            .ok_or("missing local frame observation")?;
        let reg = fresh_reg(&mut s.next_reg);
        s.body
            .push(format!("  {reg} = extractvalue {TY} {receipt}, 0"));
        Ok(reg)
    }
    pub fn bind(&mut self, n: &Node, value: String) {
        self.0.insert(n.name.clone(), value);
    }
    pub fn lower(&mut self, n: &Node, s: &mut LlvmLoweringState) -> Result<(), String> {
        let value = self
            .0
            .get(&n.op.args[0])
            .ok_or("missing native draw receipt")?;
        if n.op.instruction == "observe" {
            self.bind(n, value.clone());
        } else {
            let lane = match n.op.instruction.as_str() {
                "completion_token" => 0,
                "completion_clock" | "is_frame_ready" => 1,
                "completion_root" => 2,
                _ => return Err("unsupported native frame projection".into()),
            };
            let word = fresh_reg(&mut s.next_reg);
            s.body
                .push(format!("  {word} = extractvalue {TY} {value}, {lane}"));
            let field = if n.op.instruction == "is_frame_ready" {
                let i1 = fresh_reg(&mut s.next_reg);
                let i64 = fresh_reg(&mut s.next_reg);
                s.body.push(format!("  {i1} = icmp sgt i64 {word}, 0"));
                s.body.push(format!("  {i64} = zext i1 {i1} to i64"));
                LlvmValueRef::Bool { i1, i64 }
            } else {
                LlvmValueRef::I64(word)
            };
            s.registers.insert(n.name.clone(), field);
        }
        Ok(())
    }
}
