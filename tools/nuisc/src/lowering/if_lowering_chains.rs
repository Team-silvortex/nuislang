use super::if_lowering_effects::{
    expr_contains_conditional_effect_primitive, stmts_contain_conditional_effect_primitive,
};
use super::*;

#[path = "if_lowering_fallthrough.rs"]
mod fallthrough;

// A pattern binding is already available inside the matching arm. Substituting
// it into a logical guard would turn a ready field into a fresh, fallible
// variant extraction on the RHS. Keep the binding local to this predicate.
pub(super) fn lower_match_payload_guard(
    matched: &str,
    condition: &NirExpr,
    then_body: &[NirStmt],
    else_body: &[NirStmt],
    state: &mut LoweringState<'_>,
    bindings: &BTreeMap<String, String>,
) -> Result<Option<LoweredIfOutcome>, String> {
    let NirExpr::VariantIs { base, variant } = condition else {
        return Ok(None);
    };
    // An exhaustive match lowers its last arm to the else branch. The
    // original tag still drives both selects, even when that arm continues.
    let in_else = matches!(then_body, [NirStmt::Return(Some(NirExpr::Int(_)))]);
    let (guarded, fallback) = if in_else {
        (else_body, then_body)
    } else {
        (then_body, else_body)
    };
    let [NirStmt::Let { name, ty, value }, NirStmt::If {
        condition: predicate,
        then_body: early,
        else_body: other,
    }, tail @ ..] = guarded
    else {
        return Ok(None);
    };
    let NirExpr::VariantFieldAccess {
        base: source,
        variant: tag,
        field,
    } = value
    else {
        return Ok(None);
    };
    let NirExpr::Binary { op, lhs, rhs } = predicate else {
        return Ok(None);
    };
    let [NirStmt::Return(Some(code @ NirExpr::Int(_)))] = early.as_slice() else {
        return Ok(None);
    };
    if !other.is_empty()
        || !matches!(base.as_ref(), NirExpr::Var(_))
        || source != base
        || !core_exprs::eager_logical_rhs(predicate)
    {
        return Ok(None);
    }
    if in_else {
        if *op != NirBinaryOp::Ne || !complementary_variants(variant, tag, state) {
            return Ok(None);
        }
    } else if tag != variant {
        return Ok(None);
    }
    match op {
        NirBinaryOp::And | NirBinaryOp::Or
            if starts_with_bound_field(lhs, name) && starts_with_bound_field(rhs, name) => {}
        // A scalar check compares the bound payload itself. Only the matching
        // value can continue, and both exits must already be integer literals.
        NirBinaryOp::Ne
            if tail.is_empty()
                && field == "value"
                && ty.as_ref().is_some_and(|ty| {
                    !ty.is_optional && ty.scalar_kind() == Some(NirScalarKind::I64)
                })
                && matches!(lhs.as_ref(), NirExpr::Var(bound) if bound == name)
                && matches!(rhs.as_ref(), NirExpr::Int(_))
                && matches!(fallback, [NirStmt::Return(Some(NirExpr::Int(_)))]) => {}
        _ => return Ok(None),
    }
    let success = match tail {
        // A guard_return must never return from an inlined helper's caller.
        [] if state.call_stack.len() == 1 => None,
        [NirStmt::Return(Some(expr))] if core_exprs::eager_logical_rhs(expr) => Some(expr),
        _ => return Ok(None),
    };
    let Some(immediate) = match_exit_value(fallback, base, variant, state) else {
        return Ok(None);
    };
    let immediate = lower_expr(immediate, state, bindings)?;
    let mut local = bindings.clone();
    local.insert(name.clone(), lower_expr(value, state, bindings)?);
    let predicate = lower_expr(predicate, state, &local)?;
    // A nonmatching payload can be delayed. Resolve it as an unselected
    // value before using the predicate as a condition. The other arm always
    // exits, and supplies its own result.
    let select_arm = |checked, other, state: &mut LoweringState<'_>| {
        let (yes, no) = if in_else {
            (other, checked)
        } else {
            (checked, other)
        };
        lower_select(matched.to_owned(), yes, no, state)
    };
    let always = lower_expr(&NirExpr::Bool(true), state, bindings)?;
    let exits = select_arm(predicate, always, state)?;
    let code = lower_expr(code, state, bindings)?;
    let result = select_arm(code, immediate, state)?;
    if let Some(success) = success {
        // Keep this dependency separate: a lazy select discards the delayed
        // dependencies of its unselected input, including the predicate's binding.
        let success = loop_purity::substitute_branch_binding(success, name, value);
        let success = lower_expr(&success, state, bindings)?;
        Ok(Some(LoweredIfOutcome::Returned(lower_select(
            exits, result, success, state,
        )?)))
    } else {
        lower_guard_return(exits, result, state);
        Ok(Some(LoweredIfOutcome::Continued))
    }
}

// The leftmost operand is unconditional, including in a chain of || or &&.
// Require it to need this same snapshot before any RHS could be skipped.
fn starts_with_bound_field(mut expr: &NirExpr, name: &str) -> bool {
    while let NirExpr::Binary { lhs, .. } = expr {
        expr = lhs;
    }
    matches!(expr, NirExpr::FieldAccess { base, .. }
        if matches!(base.as_ref(), NirExpr::Var(bound) if bound == name))
}

// A false tag test identifies the other payload only in a two-variant enum.
fn complementary_variants(first: &str, second: &str, state: &LoweringState<'_>) -> bool {
    let (Some((parent, active)), Some((other_parent, other))) =
        (first.rsplit_once('.'), second.rsplit_once('.'))
    else {
        return false;
    };
    parent == other_parent
        && active != other
        && state.enum_defs.get(parent).is_some_and(|def| {
            def.variants.len() == 2
                && def.variants.iter().any(|v| v.name == active)
                && def.variants.iter().any(|v| v.name == other)
        })
}

// An empty success arm continues in the current frame. The error arm
// can appear on either side of an exhaustive two-variant Result test.
pub(in crate::lowering) fn lower_scalar_error_exit(
    condition: &NirExpr,
    then_body: &[NirStmt],
    else_body: &[NirStmt],
    state: &mut LoweringState<'_>,
    bindings: &BTreeMap<String, String>,
) -> Result<bool, String> {
    let NirExpr::VariantIs { base, variant } = condition else {
        return Ok(false);
    };
    let arm = match (then_body, else_body) {
        ([], arm) | (arm, []) => arm,
        _ => return Ok(false),
    };
    let [NirStmt::Let {
        name,
        ty: Some(ty),
        value: projection,
    }, NirStmt::Return(Some(exit))] = arm
    else {
        return Ok(false);
    };
    let NirExpr::VariantFieldAccess {
        base: source,
        variant: tag,
        field,
    } = projection
    else {
        return Ok(false);
    };
    let Some(result) = tag.strip_suffix(".Err") else {
        return Ok(false);
    };
    let ok = format!("{result}.Ok");
    let tested = if then_body.is_empty() { &ok } else { tag };
    if state.call_stack.len() != 1
        || !matches!(base.as_ref(), NirExpr::Var(_))
        || source != base
        || field != "value"
        || result.rsplit('.').next() != Some("Result")
        || variant != tested
        || !complementary_variants(&ok, tag, state)
        || ty.is_optional
        || ty.is_ref
        || !ty.generic_args.is_empty()
        || ty.scalar_kind() != Some(NirScalarKind::I64)
    {
        return Ok(false);
    }
    // Only the bound code and a literal offset are total here. Calls
    // and checked arithmetic still require a guarded helper.
    let bound = match exit {
        NirExpr::Var(bound) => bound,
        NirExpr::Binary {
            op: NirBinaryOp::Add,
            lhs,
            rhs,
        } => match (lhs.as_ref(), rhs.as_ref()) {
            (NirExpr::Int(_), NirExpr::Var(n)) | (NirExpr::Var(n), NirExpr::Int(_)) => n,
            _ => return Ok(false),
        },
        _ => return Ok(false),
    };
    if bound != name {
        return Ok(false);
    }
    let failed = lower_expr(
        &NirExpr::VariantIs {
            base: base.clone(),
            variant: tag.clone(),
        },
        state,
        bindings,
    )?;
    let code = lower_expr(projection, state, bindings)?;
    // guard_return consumes both inputs. Resolve the inactive projection
    // with a lazy select before any arithmetic can depend on it.
    let zero = lower_expr(&NirExpr::Int(0), state, bindings)?;
    let selected = lower_select(failed.clone(), code, zero, state)?;
    let value = lower_expr(exit, state, &BTreeMap::from([(name.clone(), selected)]))?;
    lower_guard_return(failed, value, state);
    Ok(true)
}

// Inspect the fallback without emitting speculative nodes.
fn match_exit_value<'a>(
    stmts: &'a [NirStmt],
    base: &NirExpr,
    variant: &str,
    state: &LoweringState<'_>,
) -> Option<&'a NirExpr> {
    match stmts {
        [NirStmt::Return(Some(value @ NirExpr::Int(_)))] => Some(value),
        [NirStmt::Let { name, value, .. }, NirStmt::Return(Some(NirExpr::Var(returned)))]
            if name == returned =>
        {
            let NirExpr::VariantFieldAccess {
                base: source,
                variant: tag,
                ..
            } = value
            else {
                return None;
            };
            (base == source.as_ref() && complementary_variants(variant, tag, state))
                .then_some(value)
        }
        _ => None,
    }
}

pub(super) fn lower_return_if_chain(
    stmts: &[NirStmt],
    state: &mut LoweringState<'_>,
    bindings: &BTreeMap<String, String>,
) -> Result<Option<String>, String> {
    if stmts_contain_conditional_effect_primitive(stmts) {
        return Ok(None);
    }
    if fallthrough::needs_join(stmts) {
        return fallthrough::lower(stmts, state, bindings);
    }
    match stmts {
        [NirStmt::Return(Some(value))] | [NirStmt::Expr(value)] => {
            if !is_terminal_branch_pure_expr(value, &state.pure_helpers)
                || expr_contains_conditional_effect_primitive(value)
            {
                return Ok(None);
            }
            Ok(Some(lower_expr(value, state, bindings)?))
        }
        [binding @ (NirStmt::Let { .. } | NirStmt::Const { .. }), tail @ ..] => {
            let pure_helpers = state.pure_helpers.clone();
            let Some((name, value)) = extract_pure_branch_binding(binding, &pure_helpers) else {
                return Ok(None);
            };
            if !branch_binding_contains_function_call(&value)
                && !binding_rebound_in_tail(&name, &value, tail)
            {
                let substituted = tail
                    .iter()
                    .map(|stmt| {
                        super::loop_purity::substitute_stmt_bindings(
                            stmt,
                            &[(name.clone(), value.clone())],
                        )
                    })
                    .collect::<Vec<_>>();
                return lower_return_if_chain(&substituted, state, bindings);
            }
            let lowered = lower_expr(&value, state, bindings)?;
            let mut local_bindings = bindings.clone();
            local_bindings.insert(name, lowered);
            lower_return_if_chain(tail, state, &local_bindings)
        }
        [NirStmt::If {
            condition,
            then_body,
            else_body,
        }] => {
            let condition_name = lower_expr(condition, state, bindings)?;
            if core_exprs::skips_variant_chain(condition, else_body, state, bindings) {
                return lower_return_if_chain(then_body, state, bindings);
            }
            let Some(lhs) = lower_return_if_chain(then_body, state, bindings)? else {
                return Ok(None);
            };
            let Some(rhs) = lower_return_if_chain(else_body, state, bindings)? else {
                return Ok(None);
            };
            Ok(Some(lower_select(condition_name, lhs, rhs, state)?))
        }
        [NirStmt::If {
            condition,
            then_body,
            else_body,
        }, tail @ ..] => {
            let condition_name = lower_expr(condition, state, bindings)?;
            let then_value = lower_return_if_chain(then_body, state, bindings)?;
            let else_value = lower_return_if_chain(else_body, state, bindings)?;

            match (then_value, else_value) {
                (Some(lhs), Some(rhs)) => Ok(Some(lower_select(condition_name, lhs, rhs, state)?)),
                (Some(lhs), None) => {
                    let mut continued = else_body.clone();
                    continued.extend_from_slice(tail);
                    let Some(rhs) = lower_return_if_chain(&continued, state, bindings)? else {
                        return Ok(None);
                    };
                    Ok(Some(lower_select(condition_name, lhs, rhs, state)?))
                }
                (None, Some(rhs)) => {
                    let mut continued = then_body.clone();
                    continued.extend_from_slice(tail);
                    let Some(lhs) = lower_return_if_chain(&continued, state, bindings)? else {
                        return Ok(None);
                    };
                    Ok(Some(lower_select(condition_name, lhs, rhs, state)?))
                }
                (None, None) => {
                    let pure_helpers = state.pure_helpers.clone();
                    let then_binding =
                        lower_binding_if_chain(then_body, state, bindings, &pure_helpers)?;
                    let else_binding =
                        lower_binding_if_chain(else_body, state, bindings, &pure_helpers)?;
                    if let (Some((then_name, then_value)), Some((else_name, else_value))) =
                        (then_binding, else_binding)
                    {
                        if then_name == else_name {
                            let selected =
                                lower_select(condition_name, then_value, else_value, state)?;
                            let mut local_bindings = bindings.clone();
                            local_bindings.insert(then_name, selected);
                            return lower_return_if_chain(tail, state, &local_bindings);
                        }
                    }
                    lower_return_if_chain(tail, state, bindings)
                }
            }
        }
        _ => Ok(None),
    }
}

pub(in crate::lowering) fn lower_guard_return_chain(
    stmts: &[NirStmt],
    state: &mut LoweringState<'_>,
    bindings: &BTreeMap<String, String>,
) -> Result<Option<String>, String> {
    lower_guard_return_chain_with_prefix_effects(stmts, state, bindings, false)
}

pub(in crate::lowering) fn lower_function_guard_return_chain(
    stmts: &[NirStmt],
    state: &mut LoweringState<'_>,
    bindings: &BTreeMap<String, String>,
) -> Result<Option<String>, String> {
    lower_guard_return_chain_with_prefix_effects(stmts, state, bindings, true)
}

fn lower_guard_return_chain_with_prefix_effects(
    stmts: &[NirStmt],
    state: &mut LoweringState<'_>,
    bindings: &BTreeMap<String, String>,
    allow_prefix_effects: bool,
) -> Result<Option<String>, String> {
    if !allow_prefix_effects && stmts_contain_conditional_effect_primitive(stmts) {
        return Ok(None);
    }
    if fallthrough::needs_join(stmts) {
        return fallthrough::lower(stmts, state, bindings);
    }
    match stmts {
        [NirStmt::Print(_), ..] if allow_prefix_effects && state.call_stack.len() > 1 => {
            // A print before an inlined callee's first guard always runs.
            // Preserve it once, then select the callee's result, not a
            // guard_return from the caller. A failed attempt rolls back both.
            let end = stmts
                .iter()
                .take_while(|s| matches!(s, NirStmt::Print(_)))
                .count();
            crate::lowering::body_lowering::lower_frame_stmts(
                &stmts[..end],
                state,
                &mut bindings.clone(),
            )?;
            lower_guard_return_chain_with_prefix_effects(&stmts[end..], state, bindings, true)
        }
        [NirStmt::Return(Some(value))] | [NirStmt::Expr(value)] => {
            if !is_terminal_branch_pure_expr(value, &state.pure_helpers)
                || expr_contains_conditional_effect_primitive(value)
            {
                return Ok(None);
            }
            Ok(Some(lower_expr(value, state, bindings)?))
        }
        [binding @ (NirStmt::Let { .. } | NirStmt::Const { .. }), tail @ ..] => {
            let pure_helpers = state.pure_helpers.clone();
            let (raw_name, raw_value) = match binding {
                NirStmt::Let { name, value, .. } | NirStmt::Const { name, value, .. } => {
                    (name.clone(), value.clone())
                }
                _ => unreachable!("binding pattern is exhaustive"),
            };
            if allow_prefix_effects {
                let lowered = lower_expr(&raw_value, state, bindings)?;
                let mut local_bindings = bindings.clone();
                local_bindings.insert(raw_name, lowered);
                return lower_guard_return_chain_with_prefix_effects(
                    tail,
                    state,
                    &local_bindings,
                    true,
                );
            }
            let contains_effect = expr_contains_conditional_effect_primitive(&raw_value);
            let contains_call = branch_binding_contains_function_call(&raw_value);
            let Some((name, value)) = extract_pure_branch_binding(binding, &pure_helpers) else {
                return Ok(None);
            };
            if contains_effect {
                return Ok(None);
            }
            if !contains_call && !binding_rebound_in_tail(&name, &value, tail) {
                let substituted = tail
                    .iter()
                    .map(|stmt| {
                        super::loop_purity::substitute_stmt_bindings(
                            stmt,
                            &[(name.clone(), value.clone())],
                        )
                    })
                    .collect::<Vec<_>>();
                return lower_guard_return_chain_with_prefix_effects(
                    &substituted,
                    state,
                    bindings,
                    false,
                );
            }
            let lowered = lower_expr(&value, state, bindings)?;
            let mut local_bindings = bindings.clone();
            local_bindings.insert(name, lowered);
            lower_guard_return_chain_with_prefix_effects(tail, state, &local_bindings, false)
        }
        [NirStmt::If {
            condition,
            then_body,
            else_body,
        }, tail @ ..]
            if !else_body.is_empty() =>
        {
            if expr_contains_conditional_effect_primitive(condition) {
                return Ok(None);
            }
            let condition_name = lower_expr(condition, state, bindings)?;
            let then_return = lower_return_if_chain(then_body, state, bindings)?;
            let else_return = lower_return_if_chain(else_body, state, bindings)?;

            if let Some(lhs) = then_return {
                let mut continued = else_body.clone();
                continued.extend_from_slice(tail);
                let Some(rhs) = lower_return_if_chain(&continued, state, bindings)? else {
                    return Ok(None);
                };
                return Ok(Some(lower_select(condition_name, lhs, rhs, state)?));
            }
            if let Some(rhs) = else_return {
                let mut continued = then_body.clone();
                continued.extend_from_slice(tail);
                let Some(lhs) = lower_return_if_chain(&continued, state, bindings)? else {
                    return Ok(None);
                };
                return Ok(Some(lower_select(condition_name, lhs, rhs, state)?));
            }
            Ok(None)
        }
        [NirStmt::If {
            condition,
            then_body,
            else_body,
        }, tail @ ..]
            if else_body.is_empty() =>
        {
            if expr_contains_conditional_effect_primitive(condition) {
                return Ok(None);
            }
            let condition_name = lower_expr(condition, state, bindings)?;
            let Some(lhs) = lower_return_if_chain(then_body, state, bindings)? else {
                return Ok(None);
            };
            let Some(rhs) =
                lower_guard_return_chain_with_prefix_effects(tail, state, bindings, false)?
            else {
                return Ok(None);
            };
            Ok(Some(lower_select(condition_name, lhs, rhs, state)?))
        }
        _ => Ok(None),
    }
}

pub(super) fn lower_binding_if_chain(
    stmts: &[NirStmt],
    state: &mut LoweringState<'_>,
    bindings: &BTreeMap<String, String>,
    pure_helpers: &BTreeSet<String>,
) -> Result<Option<(String, String)>, String> {
    if stmts_contain_conditional_effect_primitive(stmts) {
        return Ok(None);
    }
    match stmts {
        [NirStmt::Let { name, value, .. }] | [NirStmt::Const { name, value, .. }] => {
            if !is_terminal_branch_pure_expr(value, pure_helpers)
                || expr_contains_conditional_effect_primitive(value)
            {
                return Ok(None);
            }
            Ok(Some((name.clone(), lower_expr(value, state, bindings)?)))
        }
        [binding @ (NirStmt::Let { .. } | NirStmt::Const { .. }), tail @ ..] => {
            let Some((name, value)) = extract_pure_branch_binding(binding, pure_helpers) else {
                return Ok(None);
            };
            if binding_rebound_in_tail(&name, &value, tail) {
                let lowered = lower_expr(&value, state, bindings)?;
                let mut local_bindings = bindings.clone();
                local_bindings.insert(name, lowered);
                return lower_binding_if_chain(tail, state, &local_bindings, pure_helpers);
            }
            let substituted: Vec<NirStmt> = tail
                .iter()
                .map(|stmt| {
                    super::loop_purity::substitute_stmt_bindings(
                        stmt,
                        &[(name.clone(), value.clone())],
                    )
                })
                .collect();
            lower_binding_if_chain(&substituted, state, bindings, pure_helpers)
        }
        [NirStmt::If {
            condition,
            then_body,
            else_body,
        }] => {
            let condition_name = lower_expr(condition, state, bindings)?;
            if core_exprs::skips_variant_chain(condition, else_body, state, bindings) {
                return lower_binding_if_chain(then_body, state, bindings, pure_helpers);
            }
            let Some((lhs_name, lhs_value)) =
                lower_binding_if_chain(then_body, state, bindings, pure_helpers)?
            else {
                return Ok(None);
            };
            let Some((rhs_name, rhs_value)) =
                lower_binding_if_chain(else_body, state, bindings, pure_helpers)?
            else {
                return Ok(None);
            };
            if lhs_name != rhs_name {
                return Ok(None);
            }
            Ok(Some((
                lhs_name,
                lower_select(condition_name, lhs_value, rhs_value, state)?,
            )))
        }
        _ => Ok(None),
    }
}

fn binding_rebound_in_tail(name: &str, value: &NirExpr, tail: &[NirStmt]) -> bool {
    // Forward textual substitution cannot preserve a snapshot when either the
    // binding or one of its inputs is rebound. Keep its already-evaluated YIR
    // value instead; nested scopes conservatively count as conflicts too.
    let mut dependencies = BTreeSet::from([name]);
    let mut expressions = vec![value];
    while let Some(expr) = expressions.pop() {
        if let NirExpr::Var(name) = expr {
            dependencies.insert(name.as_str());
        }
        crate::nir_walk::walk_child_exprs(expr, &mut |child| expressions.push(child));
    }
    let mut bodies = vec![tail];
    while let Some(body) = bodies.pop() {
        for stmt in body {
            match stmt {
                NirStmt::Let { name, .. } | NirStmt::Const { name, .. } => {
                    if dependencies.contains(name.as_str()) {
                        return true;
                    }
                }
                NirStmt::If {
                    then_body,
                    else_body,
                    ..
                } => {
                    bodies.extend([then_body.as_slice(), else_body.as_slice()]);
                }
                NirStmt::While { body, .. } => bodies.push(body),
                _ => {}
            }
        }
    }
    false
}

pub(super) fn lower_binding_if_chain_with_shared_context(
    condition_name: &str,
    then_body: &[NirStmt],
    else_body: &[NirStmt],
    state: &mut LoweringState<'_>,
    bindings: &BTreeMap<String, String>,
) -> Result<Option<LoweredIfOutcome>, String> {
    let (shared_prefix, then_core, else_core, shared_suffix) =
        split_shared_branch_context(then_body, else_body);
    if shared_prefix.is_empty() && shared_suffix.is_empty() {
        return Ok(None);
    }

    let pure_helpers = state.pure_helpers.clone();
    let mut local_bindings = bindings.clone();
    super::body_lowering::lower_linear_stmts(shared_prefix, state, &mut local_bindings)?;

    let Some((lhs_name, lhs_value)) =
        lower_binding_if_chain(then_core, state, &local_bindings, &pure_helpers)?
    else {
        return Ok(None);
    };
    let Some((rhs_name, rhs_value)) =
        lower_binding_if_chain(else_core, state, &local_bindings, &pure_helpers)?
    else {
        return Ok(None);
    };
    if lhs_name != rhs_name {
        return Ok(None);
    }

    let selected = lower_select(condition_name.to_owned(), lhs_value, rhs_value, state)?;
    local_bindings.insert(lhs_name.clone(), selected.clone());

    let outcome_name = if shared_suffix.is_empty() {
        lhs_name
    } else {
        let suffix_last_bound =
            super::body_lowering::lower_linear_stmts(shared_suffix, state, &mut local_bindings)?;
        suffix_last_bound.unwrap_or(lhs_name)
    };
    let Some(outcome_value) = local_bindings.get(&outcome_name).cloned() else {
        return Err(format!(
            "minimal nuisc lowering expected shared branch binding `{outcome_name}` to be available after shared suffix lowering"
        ));
    };

    Ok(Some(LoweredIfOutcome::Bind {
        name: outcome_name,
        value: outcome_value,
    }))
}

pub(super) fn lower_return_if_chain_with_shared_context(
    condition_name: &str,
    then_body: &[NirStmt],
    else_body: &[NirStmt],
    state: &mut LoweringState<'_>,
    bindings: &BTreeMap<String, String>,
) -> Result<Option<LoweredIfOutcome>, String> {
    let (shared_prefix, then_core, else_core, shared_suffix) =
        split_shared_branch_context(then_body, else_body);
    if shared_suffix.is_empty() {
        return Ok(None);
    }

    let pure_helpers = state.pure_helpers.clone();
    let mut local_bindings = bindings.clone();
    super::body_lowering::lower_linear_stmts(shared_prefix, state, &mut local_bindings)?;

    let Some((lhs_name, lhs_value)) =
        lower_binding_if_chain(then_core, state, &local_bindings, &pure_helpers)?
    else {
        return Ok(None);
    };
    let Some((rhs_name, rhs_value)) =
        lower_binding_if_chain(else_core, state, &local_bindings, &pure_helpers)?
    else {
        return Ok(None);
    };
    if lhs_name != rhs_name {
        return Ok(None);
    }

    let selected = lower_select(condition_name.to_owned(), lhs_value, rhs_value, state)?;
    local_bindings.insert(lhs_name, selected);

    let Some(returned) = lower_return_if_chain(shared_suffix, state, &local_bindings)? else {
        return Ok(None);
    };
    Ok(Some(LoweredIfOutcome::Returned(returned)))
}

fn split_shared_branch_context<'a>(
    then_body: &'a [NirStmt],
    else_body: &'a [NirStmt],
) -> (&'a [NirStmt], &'a [NirStmt], &'a [NirStmt], &'a [NirStmt]) {
    let shared_prefix_len = then_body
        .iter()
        .zip(else_body.iter())
        .take_while(|(lhs, rhs)| lhs == rhs)
        .count();

    let then_remaining = &then_body[shared_prefix_len..];
    let else_remaining = &else_body[shared_prefix_len..];

    let max_shared_suffix_len = then_remaining.len().min(else_remaining.len());
    let mut shared_suffix_len = 0usize;
    while shared_suffix_len < max_shared_suffix_len
        && then_remaining[then_remaining.len() - 1 - shared_suffix_len]
            == else_remaining[else_remaining.len() - 1 - shared_suffix_len]
    {
        shared_suffix_len += 1;
    }

    let then_core_end = then_remaining.len().saturating_sub(shared_suffix_len);
    let else_core_end = else_remaining.len().saturating_sub(shared_suffix_len);

    (
        &then_body[..shared_prefix_len],
        &then_remaining[..then_core_end],
        &else_remaining[..else_core_end],
        &then_remaining[then_core_end..],
    )
}

fn branch_binding_contains_function_call(expr: &NirExpr) -> bool {
    match expr {
        NirExpr::Call { .. } | NirExpr::MethodCall { .. } => true,
        NirExpr::FieldAccess { base, .. }
        | NirExpr::VariantIs { base, .. }
        | NirExpr::VariantFieldAccess { base, .. } => branch_binding_contains_function_call(base),
        NirExpr::Binary { lhs, rhs, .. } => {
            branch_binding_contains_function_call(lhs) || branch_binding_contains_function_call(rhs)
        }
        NirExpr::StructLiteral { fields, .. } => fields
            .iter()
            .any(|(_, value)| branch_binding_contains_function_call(value)),
        _ => false,
    }
}
