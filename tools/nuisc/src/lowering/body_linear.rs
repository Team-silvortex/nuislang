use super::*;

use crate::lowering::if_lowering::stmts_contain_conditional_effect_primitive;

pub(in crate::lowering) fn lower_linear_stmts(
    stmts: &[NirStmt],
    state: &mut LoweringState<'_>,
    bindings: &mut BTreeMap<String, String>,
) -> Result<Option<String>, String> {
    let mut last_bound_name = None;
    for stmt in stmts {
        match stmt {
            NirStmt::Let { name, value, .. } => {
                let lowered = lower_expr(value, state, bindings)?;
                chain_nonpure_expr_stmt(value, &lowered, state);
                bindings.insert(name.clone(), lowered);
                last_bound_name = Some(name.clone());
            }
            NirStmt::Const { name, value, .. } => {
                let lowered = lower_expr(value, state, bindings)?;
                chain_nonpure_expr_stmt(value, &lowered, state);
                bindings.insert(name.clone(), lowered);
                last_bound_name = Some(name.clone());
            }
            NirStmt::Expr(expr) => {
                let lowered = lower_expr(expr, state, bindings)?;
                chain_nonpure_expr_stmt(expr, &lowered, state);
                last_bound_name = None;
            }
            _ => {
                return Err(
                    "minimal nuisc lowering currently only supports shared branch context made of straight-line `let`, `const`, or expression statements"
                        .to_owned(),
                )
            }
        }
    }
    Ok(last_bound_name)
}

pub(in crate::lowering) fn lower_frame_stmts(
    stmts: &[NirStmt],
    state: &mut LoweringState<'_>,
    bindings: &mut BTreeMap<String, String>,
) -> Result<Option<String>, String> {
    lower_stmts(stmts, state, bindings, &mut BTreeMap::new(), true)
}

pub(super) fn lower_inline_stmts(
    stmts: &[NirStmt],
    state: &mut LoweringState<'_>,
    bindings: &mut BTreeMap<String, String>,
    const_bindings: &mut BTreeMap<String, NirExpr>,
) -> Result<Option<String>, String> {
    // An inline continuation may still be an operand of an enclosing
    // select. Its own failure cannot bypass that selection.
    lower_stmts(stmts, state, bindings, const_bindings, false)
}

fn lower_stmts(
    stmts: &[NirStmt],
    state: &mut LoweringState<'_>,
    bindings: &mut BTreeMap<String, String>,
    const_bindings: &mut BTreeMap<String, NirExpr>,
    frame_body: bool,
) -> Result<Option<String>, String> {
    let mut index = 0;
    while index < stmts.len() {
        let stmt = &stmts[index];
        match stmt {
            NirStmt::Let { name, value, .. } => {
                let lowered = lower_expr(value, state, bindings)?;
                chain_nonpure_expr_stmt(value, &lowered, state);
                bindings.insert(name.clone(), lowered);
                refresh_const_binding(const_bindings, name, value);
            }
            NirStmt::Const { name, value, .. } => {
                let lowered = lower_expr(value, state, bindings)?;
                chain_nonpure_expr_stmt(value, &lowered, state);
                bindings.insert(name.clone(), lowered);
                refresh_const_binding(const_bindings, name, value);
            }
            NirStmt::Print(value) => {
                let lowered = lower_expr(value, state, bindings)?;
                let print_name = format!("print_{}", state.print_counter);
                state.print_counter += 1;
                state.yir.nodes.push(Node {
                    name: print_name.clone(),
                    resource: "cpu0".to_owned(),
                    op: Operation {
                        module: "cpu".to_owned(),
                        instruction: "print".to_owned(),
                        args: vec![lowered.clone()],
                    },
                });
                push_dep_edges(state, &lowered, &print_name);
                state.yir.edges.push(Edge {
                    kind: EdgeKind::Effect,
                    from: lowered,
                    to: print_name.clone(),
                });
                chain_statement_effect(state, &print_name);
            }
            NirStmt::Await(value) => {
                let awaited = match value {
                    NirExpr::Call { callee, args } => {
                        lower_async_call_boundary(callee, args, state, bindings)?
                    }
                    _ => lower_expr(value, state, bindings)?,
                };
                let await_name = push_await_node(state, &awaited);
                state.yir.edges.push(Edge {
                    kind: EdgeKind::Effect,
                    from: awaited,
                    to: await_name.clone(),
                });
                chain_statement_effect(state, &await_name);
            }
            NirStmt::If {
                condition,
                then_body,
                else_body,
            } => {
                let exit = if frame_body {
                    record_try::before_continuation(
                        &stmts[..index],
                        stmt,
                        &stmts[index + 1..],
                        state,
                    )
                } else {
                    None
                };
                if let Some(exit) = exit {
                    let failed = lower_expr(condition, state, bindings)?;
                    let value = exit.lower(&failed, state, bindings)?;
                    lower_guard_return(failed, value, state);
                    let guard = state
                        .last_effect_anchor
                        .clone()
                        .expect("guard_return is an effect");
                    let start = state.yir.nodes.len();
                    let edges = state.yir.edges.len();
                    // Project the success value only after the error exit.
                    // After the guard this is still the current frame, not
                    // an inline operand. A following `?` can also exit it.
                    let returned = lower_stmts(else_body, state, bindings, const_bindings, true)?;
                    edge_helpers::order_emitted_roots_after(state, start, edges, &guard);
                    if returned.is_some() {
                        return Ok(returned);
                    }
                    index += 1;
                    continue;
                }
                if frame_body
                    && if_lowering::lower_scalar_error_exit(
                        condition, then_body, else_body, state, bindings,
                    )?
                {
                    index += 1;
                    continue;
                }
                if let Some(returned) = lower_early_return_continuation_if(
                    condition,
                    then_body,
                    else_body,
                    &stmts[index + 1..],
                    state,
                    bindings,
                    const_bindings,
                )? {
                    return Ok(Some(returned));
                }
                // An empty success arm falls through to the immediately following
                // return. Reuse the two-return lowering, not a guard that could
                // accidentally exit an inlined helper's caller.
                let tail = &stmts[index + 1..];
                let then_body = if then_body.is_empty()
                    && can_join_scalar_returns(condition, tail, else_body, state, bindings)
                {
                    tail
                } else {
                    then_body
                };
                if let Some(returned) = lower_if_stmt(
                    condition,
                    then_body,
                    else_body,
                    state,
                    bindings,
                    const_bindings,
                )? {
                    return Ok(Some(returned));
                }
            }
            NirStmt::While { condition, body } => {
                if let Some(returned) =
                    lower_while_stmt(condition, body, state, bindings, const_bindings)?
                {
                    return Ok(Some(returned));
                }
            }
            NirStmt::Break => return Err(unsupported_loop_control_stmt_message("break")),
            NirStmt::Continue => return Err(unsupported_loop_control_stmt_message("continue")),
            NirStmt::Expr(expr) => {
                let lowered = lower_expr(expr, state, bindings)?;
                chain_nonpure_expr_stmt(expr, &lowered, state);
            }
            NirStmt::Return(value) => {
                if let Some(value) = value {
                    if let Some(tail) =
                        crate::lowering::guarded_owned_returns::lower_tail(value, state, bindings)?
                    {
                        return Ok(Some(tail));
                    }
                }
                let returned = match value {
                    Some(value) => {
                        let lowered = lower_expr(value, state, bindings)?;
                        chain_nonpure_expr_stmt(value, &lowered, state);
                        Some(lowered)
                    }
                    None => None,
                };
                return Ok(returned);
            }
        }
        index += 1;
    }

    Ok(None)
}

fn can_join_scalar_returns(
    condition: &NirExpr,
    tail: &[NirStmt],
    other: &[NirStmt],
    state: &LoweringState<'_>,
    bindings: &BTreeMap<String, String>,
) -> bool {
    let ([NirStmt::Return(Some(left))], [NirStmt::Return(Some(right))]) = (tail, other) else {
        return false;
    };
    scalar_return_type(state) && local_select_inputs([condition, left, right], bindings)
}

pub(in crate::lowering) fn scalar_return_type(state: &LoweringState<'_>) -> bool {
    let result = state
        .call_stack
        .last()
        .and_then(|name| state.function_map.get(name.as_str()))
        .and_then(|function| function.return_type.as_ref());
    result.is_some_and(|ty| !ty.is_optional && (ty.is_integer_scalar() || ty.is_bool_scalar()))
}

// A select may materialize both operands. Purity alone would also admit
// checked arithmetic, calls and reads through borrowed resources.
pub(in crate::lowering) fn local_select_inputs<const N: usize>(
    inputs: [&NirExpr; N],
    bindings: &BTreeMap<String, String>,
) -> bool {
    let mut pending = Vec::from(inputs);
    while let Some(value) = pending.pop() {
        match value {
            NirExpr::Bool(_) | NirExpr::Int(_) => {}
            NirExpr::Var(name) if bindings.contains_key(name) => {}
            NirExpr::Binary { op, lhs, rhs } => {
                use NirBinaryOp::*;
                match op {
                    Div | Rem => return false,
                    Add | Sub | Mul | Eq | Ne | Lt | Le | Ge | Gt | And | Or | Xor => {}
                }
                pending.extend([lhs.as_ref(), rhs.as_ref()]);
            }
            _ => return false,
        }
    }
    true
}

fn lower_early_return_continuation_if(
    condition: &NirExpr,
    then_body: &[NirStmt],
    else_body: &[NirStmt],
    tail: &[NirStmt],
    state: &mut LoweringState<'_>,
    bindings: &BTreeMap<String, String>,
    const_bindings: &BTreeMap<String, NirExpr>,
) -> Result<Option<String>, String> {
    if tail.is_empty()
        || stmts_contain_conditional_effect_primitive(else_body)
        || stmts_contain_conditional_effect_primitive(tail)
    {
        return Ok(None);
    }
    let Some(PreparedTerminalBranch::Return(early_return)) =
        prepare_terminal_branch(then_body, &state.pure_helpers)
    else {
        return Ok(None);
    };
    if else_body.is_empty()
        || !else_body
            .iter()
            .any(|stmt| matches!(stmt, NirStmt::Let { .. } | NirStmt::Const { .. }))
        || !else_body.iter().all(|stmt| {
            matches!(
                stmt,
                NirStmt::Let { .. } | NirStmt::Const { .. } | NirStmt::Expr(_)
            )
        })
    {
        return Ok(None);
    }

    let condition_name = lower_expr(condition, state, bindings)?;
    let early_return_name = lower_expr(&early_return, state, bindings)?;
    let mut local_bindings = bindings.clone();
    let Some(_) = lower_linear_stmts(else_body, state, &mut local_bindings)? else {
        return Ok(None);
    };
    let mut local_const_bindings = const_bindings.clone();
    let Some(tail_return_name) =
        lower_inline_stmts(tail, state, &mut local_bindings, &mut local_const_bindings)?
    else {
        return Ok(None);
    };
    Ok(Some(lower_select(
        condition_name,
        early_return_name,
        tail_return_name,
        state,
    )?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scalar_fallthrough_never_speculates_reads_calls_or_checked_arithmetic() {
        let bindings = BTreeMap::from([("n".to_owned(), "arg_n".to_owned())]);
        let n = NirExpr::Var("n".into());
        let binary = |op, operand| NirExpr::Binary {
            op,
            lhs: Box::new(n.clone()),
            rhs: Box::new(operand),
        };
        let condition = binary(NirBinaryOp::Gt, NirExpr::Int(1));
        let sum = binary(NirBinaryOp::Add, NirExpr::Int(40));
        assert!(local_select_inputs([&condition, &sum, &n], &bindings));
        for value in [
            NirExpr::Var("unbound".into()),
            NirExpr::SessionInputByte(Box::new(n.clone())),
            NirExpr::LoadAt {
                buffer: Box::new(NirExpr::Var("buffer".into())),
                index: Box::new(n.clone()),
            },
            NirExpr::Call {
                callee: "read".into(),
                args: vec![n.clone()],
            },
            binary(NirBinaryOp::Div, n.clone()),
            binary(NirBinaryOp::Rem, n.clone()),
        ] {
            let nested = binary(NirBinaryOp::Add, value);
            let test = binary(NirBinaryOp::Eq, nested.clone());
            assert!(!local_select_inputs([&test, &n, &sum], &bindings));
            assert!(!local_select_inputs([&condition, &nested, &sum], &bindings));
            assert!(!local_select_inputs([&condition, &sum, &nested], &bindings));
        }
    }
}
