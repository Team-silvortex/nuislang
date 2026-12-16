use super::*;

// A direct worker already produced the exact tagged return value. If the
// error arm only forwards its unchanged payload, exiting with that value
// avoids projecting either inactive field. Require the canonical form of
// the success binding too. No generated identifier is trusted by name.
pub(super) fn forwarded<'a>(
    result: &NirTypeRef,
    binding: &'a NirStmt,
    branch: &'a NirStmt,
) -> Option<(&'a str, &'a str)> {
    let step = propagation(result, binding, branch)?;
    match step.exit {
        Exit::Forward(name) => Some((name, step.callee)),
        Exit::Repack { .. } => None,
    }
}

struct Propagation<'a> {
    callee: &'a str,
    ty: &'a NirTypeRef,
    exit: Exit<'a>,
}

fn propagation<'a>(
    result: &NirTypeRef,
    binding: &'a NirStmt,
    branch: &'a NirStmt,
) -> Option<Propagation<'a>> {
    let NirStmt::Let {
        name,
        ty: Some(ty),
        value: NirExpr::Call { callee, .. },
    } = binding
    else {
        return None;
    };
    let NirStmt::If {
        condition: NirExpr::VariantIs { base, variant },
        then_body,
        else_body,
    } = branch
    else {
        return None;
    };
    let [NirStmt::Let {
        name: error,
        value:
            projection @ NirExpr::VariantFieldAccess {
                base: source,
                variant: tag,
                field,
            },
        ..
    }, NirStmt::Return(Some(
        exit @ NirExpr::StructLiteral {
            type_name,
            type_args,
            fields,
        },
    ))] = then_body.as_slice()
    else {
        return None;
    };
    let [NirStmt::Let {
        name: payload,
        value:
            NirExpr::VariantFieldAccess {
                base: owner,
                variant: ok,
                field: slot,
            },
        ..
    }, NirStmt::Let {
        value: NirExpr::Var(alias),
        ..
    }] = else_body.as_slice()
    else {
        return None;
    };
    (ty.name == result.name
        && !ty.is_ref
        && !ty.is_optional
        && !result.is_ref
        && !result.is_optional
        && result.name.rsplit('.').next() == Some("Result")
        && matches!(base.as_ref(), NirExpr::Var(id) if id == name)
        && variant.strip_suffix(".Err") == Some(result.name.as_str())
        && source == base
        && tag == variant
        && field == "value"
        && type_name == variant
        && type_args == &result.generic_args
        && matches!(fields.as_slice(), [(key, NirExpr::Var(id))] if key == "value" && id == error)
        && owner == base
        && ok.strip_suffix(".Ok") == Some(result.name.as_str())
        && slot == "value"
        && alias == payload)
        .then_some(Propagation {
            callee,
            ty,
            exit: if ty == result {
                Exit::Forward(name)
            } else {
                Exit::Repack {
                    error,
                    projection,
                    exit,
                }
            },
        })
}

pub(super) enum Exit<'a> {
    Forward(&'a str),
    Repack {
        error: &'a str,
        projection: &'a NirExpr,
        exit: &'a NirExpr,
    },
}

impl Exit<'_> {
    pub(super) fn lower(
        self,
        failed: &str,
        state: &mut LoweringState<'_>,
        bindings: &BTreeMap<String, String>,
    ) -> Result<String, String> {
        match self {
            Self::Forward(source) => bindings
                .get(source)
                .cloned()
                .ok_or_else(|| format!("missing Result binding `{source}`")),
            Self::Repack {
                error,
                projection,
                exit,
            } => {
                // The success layouts differ. Build the caller's Err with
                // the original code, selecting away the inactive field on Ok.
                let code = lower_expr(projection, state, bindings)?;
                let zero = lower_expr(&NirExpr::Int(0), state, bindings)?;
                let selected = lower_select(failed.to_owned(), code, zero, state)?;
                lower_expr(exit, state, &BTreeMap::from([(error.to_owned(), selected)]))
            }
        }
    }
}

fn plain_payload(ty: &NirTypeRef, state: &LoweringState<'_>) -> bool {
    (ty.scalar_kind() == Some(NirScalarKind::I64)
        || state.struct_defs.contains_key(ty.name.as_str()))
        && scalar_record_shape::Shape::from_definitions(ty, &state.struct_defs).is_some()
}

fn is_return_guard(stmt: &NirStmt) -> bool {
    matches!(stmt, NirStmt::If { then_body, else_body, .. }
        if else_body.is_empty() && matches!(then_body.as_slice(), [NirStmt::Return(Some(_))]))
}

// A select around the final value cannot undo a guard_return in the
// continuation. Resolve an earlier failure before that guard can run.
pub(super) fn before_continuation<'a>(
    prefix: &'a [NirStmt],
    branch: &'a NirStmt,
    tail: &[NirStmt],
    state: &LoweringState<'_>,
) -> Option<Exit<'a>> {
    let [caller] = state.call_stack.as_slice() else {
        return None;
    };
    let function = state.function_map.get(caller.as_str())?;
    let result = function.return_type.as_ref()?;
    let step = propagation(result, prefix.last()?, branch)?;
    let [ok, err] = result.generic_args.as_slice() else {
        return None;
    };
    let [input, error] = step.ty.generic_args.as_slice() else {
        return None;
    };
    let record_call = step.ty == result
        && state.struct_defs.contains_key(ok.name.as_str())
        && matches!(tail.first()?,
            NirStmt::Let { value: NirExpr::Call { callee, .. }, .. }
            | NirStmt::Return(Some(NirExpr::Call { callee, .. }))
                if state.direct_call_functions.contains(callee));
    if !record_call && !tail.iter().any(is_return_guard) {
        return None;
    }
    if !state.direct_call_functions.contains(step.callee)
        || state.function_map.get(step.callee)?.return_type.as_ref() != Some(step.ty)
        || err != error
        || err.is_ref
        || !err.generic_args.is_empty()
        || err.is_optional
        || err.scalar_kind() != Some(NirScalarKind::I64)
        || !plain_payload(ok, state)
        || (step.ty != result && !plain_payload(input, state))
        || !owned_layout_is_variant_union(&function_owned_struct_layout(function, state)?)
    {
        return None;
    }
    Some(step.exit)
}
