#[path = "memory_compile/addressing.rs"]
mod addressing;
#[path = "memory_compile/byte_guards.rs"]
mod byte_guards;
#[path = "memory_compile/bytes.rs"]
mod bytes;
#[cfg(all(
    any(target_os = "macos", target_os = "linux"),
    target_pointer_width = "64"
))]
#[path = "support/fixture.rs"]
mod fixture;
#[path = "memory_compile/host_io.rs"]
mod host_io;
#[path = "memory_compile/scalars.rs"]
mod scalars;
#[path = "memory_compile/tasks.rs"]
mod tasks;
#[path = "memory_compile/text.rs"]
mod text;
#[path = "memory_compile/threads.rs"]
mod threads;

use std::path::Path;

use nuis_semantics::model::{NirExpr, NirStmt};

fn compiled_source(path: &str) -> nuisc::pipeline::PipelineArtifacts {
    nuisc::pipeline::compile_source_path(Path::new(path))
        .unwrap_or_else(|error| panic!("source `{path}` should compile: {error}"))
}

fn nir_contains_host_callee(module: &nuis_semantics::model::NirModule, callee: &str) -> bool {
    module
        .functions
        .iter()
        .flat_map(|function| function.body.iter())
        .any(|stmt| stmt_contains_host_callee(stmt, callee))
}

fn stmt_contains_host_callee(stmt: &NirStmt, callee: &str) -> bool {
    match stmt {
        NirStmt::Let { value, .. }
        | NirStmt::Const { value, .. }
        | NirStmt::Print(value)
        | NirStmt::Await(value)
        | NirStmt::Expr(value) => expr_contains_host_callee(value, callee),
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
        NirStmt::Return(Some(value)) => expr_contains_host_callee(value, callee),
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
        NirExpr::Call { args, .. } | NirExpr::MethodCall { args, .. } => args
            .iter()
            .any(|arg| expr_contains_host_callee(arg, callee)),
        NirExpr::StructLiteral { fields, .. } => fields
            .iter()
            .any(|(_, value)| expr_contains_host_callee(value, callee)),
        NirExpr::FieldAccess { base, .. }
        | NirExpr::Borrow(base)
        | NirExpr::Move(base)
        | NirExpr::Await(base)
        | NirExpr::LoadValue(base)
        | NirExpr::LoadNext(base)
        | NirExpr::BufferLen(base)
        | NirExpr::Free(base)
        | NirExpr::CastI64ToI32(base)
        | NirExpr::CastI32ToI64(base)
        | NirExpr::CastI64ToBool(base)
        | NirExpr::CastBoolToI64(base)
        | NirExpr::CastI64ToF32(base)
        | NirExpr::CastF32ToI64(base)
        | NirExpr::CastI64ToF64(base)
        | NirExpr::CastF64ToI64(base) => expr_contains_host_callee(base, callee),
        NirExpr::Binary { lhs, rhs, .. } => {
            expr_contains_host_callee(lhs, callee) || expr_contains_host_callee(rhs, callee)
        }
        NirExpr::AllocNode { value, next }
        | NirExpr::StoreValue {
            target: value,
            value: next,
        } => expr_contains_host_callee(value, callee) || expr_contains_host_callee(next, callee),
        NirExpr::StoreNext { target, next } => {
            expr_contains_host_callee(target, callee) || expr_contains_host_callee(next, callee)
        }
        NirExpr::AllocBuffer {
            len: value,
            fill: next,
        }
        | NirExpr::LoadAt {
            buffer: value,
            index: next,
        } => expr_contains_host_callee(value, callee) || expr_contains_host_callee(next, callee),
        NirExpr::StoreAt {
            buffer,
            index,
            value,
        } => {
            expr_contains_host_callee(buffer, callee)
                || expr_contains_host_callee(index, callee)
                || expr_contains_host_callee(value, callee)
        }
        _ => false,
    }
}
