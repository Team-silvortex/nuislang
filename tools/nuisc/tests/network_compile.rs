#[path = "network_compile/http.rs"]
mod http;
#[path = "network_compile/lanes.rs"]
mod lanes;
#[path = "network_compile/loops.rs"]
mod loops;
#[path = "network_compile/sessions.rs"]
mod sessions;
#[path = "network_compile/transport.rs"]
mod transport;

use std::path::Path;

use nuis_semantics::model::{NirExpr, NirStmt};

fn compiled_project(path: &str) -> nuisc::pipeline::PipelineArtifacts {
    nuisc::pipeline::compile_project(Path::new(path))
        .unwrap_or_else(|error| panic!("project `{path}` should compile: {error}"))
}

fn stmt_contains_host_callee(stmt: &NirStmt, callee: &str) -> bool {
    match stmt {
        NirStmt::Let { value, .. }
        | NirStmt::Const { value, .. }
        | NirStmt::Print(value)
        | NirStmt::Await(value)
        | NirStmt::Expr(value)
        | NirStmt::Return(Some(value)) => expr_contains_host_callee(value, callee),
        NirStmt::If {
            condition,
            then_body,
            else_body,
        } => {
            expr_contains_host_callee(condition, callee)
                || then_body
                    .iter()
                    .any(|stmt| stmt_contains_host_callee(stmt, callee))
                || else_body
                    .iter()
                    .any(|stmt| stmt_contains_host_callee(stmt, callee))
        }
        NirStmt::While { condition, body } => {
            expr_contains_host_callee(condition, callee)
                || body
                    .iter()
                    .any(|stmt| stmt_contains_host_callee(stmt, callee))
        }
        NirStmt::Break | NirStmt::Continue | NirStmt::Return(None) => false,
    }
}

fn expr_contains_host_callee(expr: &NirExpr, callee: &str) -> bool {
    match expr {
        NirExpr::CpuExternCall {
            callee: found,
            args,
            ..
        } => {
            found == callee
                || args
                    .iter()
                    .any(|arg| expr_contains_host_callee(arg, callee))
        }
        NirExpr::Call {
            callee: found,
            args,
        } => {
            found == callee
                || args
                    .iter()
                    .any(|arg| expr_contains_host_callee(arg, callee))
        }
        NirExpr::Binary { lhs, rhs, .. } => {
            expr_contains_host_callee(lhs, callee) || expr_contains_host_callee(rhs, callee)
        }
        NirExpr::StructLiteral { fields, .. } => fields
            .iter()
            .any(|(_, value)| expr_contains_host_callee(value, callee)),
        NirExpr::FieldAccess { base, .. }
        | NirExpr::Borrow(base)
        | NirExpr::Move(base)
        | NirExpr::Await(base)
        | NirExpr::NetworkValue(base)
        | NirExpr::NetworkConfigReady(base)
        | NirExpr::NetworkSendReady(base)
        | NirExpr::NetworkRecvReady(base)
        | NirExpr::NetworkAcceptReady(base) => expr_contains_host_callee(base, callee),
        NirExpr::NetworkResult { value, .. } => expr_contains_host_callee(value, callee),
        _ => false,
    }
}
