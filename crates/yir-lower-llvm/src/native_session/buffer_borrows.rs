//! Synchronous reborrows of one checked Buffer. The external callback ABI
//! stays scalar; only internal helper calls transport the (address, length).
use super::{function::FunctionAdmission, loops};
use std::collections::BTreeSet;
use yir_core::{EdgeKind, Node, YirFunction, YirFunctionParameter, YirValueOwnership};

pub fn parameter(p: &YirFunctionParameter) -> bool {
    p.ty == "ref Buffer" && p.ownership == YirValueOwnership::Borrowed
}

pub fn passes(a: &FunctionAdmission<'_>, n: &Node, buffer: &str) -> bool {
    if n.op.module != "cpu" {
        return false;
    }
    let (callee, operands) = if let Ok(Some(call)) = loops::scoped::parse(n) {
        (call.callee, call.operands)
    } else {
        let start = match n.op.instruction.as_str() {
            "call_owned_struct" => 2,
            "call_i64" | "call_bool" | "call_i32" | "call_f32" | "call_f64" => 1,
            _ => return false,
        };
        let Some(args) = n.op.args.get(start..) else {
            return false;
        };
        (n.op.args[0].as_str(), args)
    };
    a.module
        .functions
        .iter()
        .find(|f| f.name == callee)
        .is_some_and(|f| {
            operands.len() == f.parameters.len()
                && operands.iter().filter(|x| x.as_str() == buffer).count() == 1
                && operands
                    .iter()
                    .zip(&f.parameters)
                    .any(|(x, p)| x == buffer && parameter(p))
        })
}

pub fn check<'a>(
    a: &FunctionAdmission<'_>,
    f: &'a YirFunction,
    callback: bool,
    body: &BTreeSet<&str>,
) -> Result<Option<&'a str>, String> {
    let mut params = f.parameters.iter().filter(|p| parameter(p));
    let Some(p) = params.next() else {
        return Ok(None);
    };
    if callback || params.next().is_some() {
        return Err("strict Buffer borrow requires one internal helper parameter".into());
    }
    for e in a.module.edges.iter().filter(|e| e.from == p.node) {
        if !body.contains(e.to.as_str()) {
            return Err("strict Buffer borrow escapes its helper".into());
        }
        if !matches!(e.kind, EdgeKind::Dep | EdgeKind::CrossDomainExchange) {
            continue;
        }
        let dst = a.nodes[e.to.as_str()];
        let indexed = dst.op.module == "cpu"
            && matches!(
                dst.op.instruction.as_str(),
                "buffer_len" | "load_at" | "store_at"
            )
            && dst.op.args.first() == Some(&p.node)
            && !dst.op.args[1..].contains(&p.node);
        if !indexed && !passes(a, dst, &p.node) {
            return Err("strict Buffer borrow cannot be captured, freed or returned".into());
        }
    }
    Ok(Some(&p.node))
}
