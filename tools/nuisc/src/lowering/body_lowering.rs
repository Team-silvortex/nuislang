use super::*;

#[path = "body_calls.rs"]
mod body_calls;
#[path = "body_control.rs"]
mod body_control;
#[path = "body_effects.rs"]
mod body_effects;
#[path = "body_linear.rs"]
mod body_linear;

pub(super) use body_calls::{lower_async_call_boundary, lower_call_expr, lower_unary_cpu_expr};
pub(super) use body_control::{lower_function_body, lower_if_stmt, lower_while_stmt};
pub(super) use body_effects::{
    chain_nonpure_expr_stmt, chain_statement_effect, eval_const_i64_with_env,
};
use body_linear::lower_inline_stmts;
pub(super) use body_linear::{
    local_select_inputs, lower_frame_stmts, lower_linear_stmts, scalar_return_type,
};

use body_control::unsupported_loop_control_stmt_message;
use body_effects::{eval_const_bool_with_env, refresh_const_binding};
