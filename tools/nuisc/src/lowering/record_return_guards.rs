use super::*;

// Keep the payload free of work by accepting a single integer literal.
// The enclosing function must supply the matching union ABI.
fn literal_error(exit: &NirExpr, state: &LoweringState<'_>) -> bool {
    let NirExpr::StructLiteral {
        type_name,
        type_args,
        fields,
    } = exit
    else {
        return false;
    };
    let Some(function) = state
        .call_stack
        .last()
        .and_then(|name| state.function_map.get(name.as_str()))
    else {
        return false;
    };
    let Some(result) = &function.return_type else {
        return false;
    };
    let [ok, err] = type_args.as_slice() else {
        return false;
    };
    result.name.rsplit('.').next() == Some("Result")
        && type_name.strip_suffix(".Err") == Some(result.name.as_str())
        && type_args == &result.generic_args
        && !err.is_optional
        && err.scalar_kind() == Some(NirScalarKind::I64)
        && scalar_record_shape::Shape::from_definitions(ok, &state.struct_defs).is_some()
        && matches!(fields.as_slice(), [(field, NirExpr::Int(_))] if field == "value")
        && function_owned_struct_layout(function, state)
            .is_some_and(|layout| owned_layout_is_variant_union(&layout))
}

enum Test {
    Ready,
    RecordCall,
    ScalarCheck,
}

// Record helpers can contain matches and checked arithmetic outside the
// scalar outliner's catalog. They must remain separate calls with ready
// arguments. A scalar range check may be inlined only if its whole body is
// one total return.
fn classify(expr: &NirExpr, tagged: bool, state: &LoweringState<'_>) -> Option<Test> {
    if core_exprs::eager_logical_rhs(expr) {
        return Some(Test::Ready);
    }
    let (call, expected) = match expr {
        NirExpr::Binary {
            op: NirBinaryOp::Eq | NirBinaryOp::Ne,
            lhs,
            rhs,
        } => {
            let kind = match rhs.as_ref() {
                NirExpr::Int(_) => NirScalarKind::I64,
                NirExpr::Bool(_) => NirScalarKind::Bool,
                _ => return None,
            };
            (lhs.as_ref(), kind)
        }
        NirExpr::Binary {
            op: NirBinaryOp::Lt | NirBinaryOp::Le | NirBinaryOp::Gt | NirBinaryOp::Ge,
            lhs,
            rhs,
        } if tagged => {
            // Only classify the call here. Lower the unmodified comparison
            // behind the preceding guard, keeping its original operand order.
            let (call, peer) = match (lhs.as_ref(), rhs.as_ref()) {
                (call @ NirExpr::Call { .. }, peer) | (peer, call @ NirExpr::Call { .. }) => {
                    (call, peer)
                }
                _ => return None,
            };
            if !core_exprs::eager_logical_rhs(peer) {
                return None;
            }
            (call, NirScalarKind::I64)
        }
        NirExpr::Call { .. } if tagged => (expr, NirScalarKind::Bool),
        _ => return None,
    };
    let NirExpr::Call { callee, args } = call else {
        return None;
    };
    let function = state.function_map.get(callee.as_str())?;
    let result = function.return_type.as_ref()?;
    if function.is_async
        || result.is_optional
        || result.scalar_kind() != Some(expected)
        || args.len() != function.params.len()
        || !args.iter().all(core_exprs::eager_logical_rhs)
    {
        return None;
    }
    if tagged
        && expected == NirScalarKind::Bool
        && matches!(function.params.as_slice(), [p] if !p.ty.is_optional && p.ty.scalar_kind() == Some(NirScalarKind::I64))
        && matches!(function.body.as_slice(), [NirStmt::Return(Some(value))] if core_exprs::eager_logical_rhs(value))
    {
        return Some(Test::ScalarCheck);
    }
    (state.direct_call_functions.contains(callee)
        && function
            .params
            .iter()
            .any(|p| state.struct_defs.contains_key(p.ty.name.as_str()))
        && function.params.iter().all(|p| {
            scalar_record_shape::Shape::from_definitions(&p.ty, &state.struct_defs).is_some()
        }))
    .then_some(Test::RecordCall)
}

// A || B || C with one literal exit can be emitted as three consecutive
// guards. Require both a record call and a lazy RHS before changing paths.
pub(super) fn disjunctive_return<'a>(
    mut condition: &'a NirExpr,
    then_body: &'a [NirStmt],
    else_body: &[NirStmt],
    state: &LoweringState<'_>,
) -> Option<(&'a NirExpr, Vec<&'a NirExpr>)> {
    let [NirStmt::Return(Some(exit))] = then_body else {
        return None;
    };
    if !else_body.is_empty()
        || state.call_stack.len() != 1
        || !matches!(
            condition,
            NirExpr::Binary {
                op: NirBinaryOp::Or,
                ..
            }
        )
    {
        return None;
    }
    let tagged = !matches!(exit, NirExpr::Int(_) | NirExpr::Bool(_));
    if tagged && !literal_error(exit, state) {
        return None;
    }
    let mut terms = Vec::new();
    let mut guarded_call = false;
    let mut record_call = false;
    while let NirExpr::Binary {
        op: NirBinaryOp::Or,
        lhs,
        rhs,
    } = condition
    {
        let test = classify(rhs, tagged, state)?;
        guarded_call |= !matches!(test, Test::Ready);
        record_call |= matches!(test, Test::RecordCall);
        terms.push(rhs.as_ref());
        condition = lhs;
    }
    if !guarded_call {
        return None;
    }
    record_call |= matches!(classify(condition, tagged, state)?, Test::RecordCall);
    terms.push(condition);
    record_call.then_some((exit, terms))
}
