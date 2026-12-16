use super::*;

// A direct worker already produced the exact tagged return value. If the
// error arm only forwards its unchanged payload, exiting with that value
// avoids projecting either inactive field. Require the canonical form of
// the success binding too. No generated identifier is trusted by name.
pub(super) fn forwarded<'a>(
    result: &NirTypeRef,
    binding: &'a NirStmt,
    branch: &NirStmt,
) -> Option<(&'a str, &'a str)> {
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
            NirExpr::VariantFieldAccess {
                base: source,
                variant: tag,
                field,
            },
        ..
    }, NirStmt::Return(Some(NirExpr::StructLiteral {
        type_name,
        type_args,
        fields,
    }))] = then_body.as_slice()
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
    (ty == result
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
        .then_some((name, callee))
}

// Inline helpers cannot exit the caller. Keep the old select path for
// ready continuations and differently typed Result values.
pub(super) fn before_call<'a>(
    prefix: &'a [NirStmt],
    branch: &NirStmt,
    tail: &[NirStmt],
    state: &LoweringState<'_>,
) -> Option<&'a str> {
    let [caller] = state.call_stack.as_slice() else {
        return None;
    };
    let call = match tail.first()? {
        NirStmt::Let { value, .. } | NirStmt::Return(Some(value)) => value,
        _ => return None,
    };
    let NirExpr::Call { callee: next, .. } = call else {
        return None;
    };
    let function = state.function_map.get(caller.as_str())?;
    let result = function.return_type.as_ref()?;
    let (name, callee) = forwarded(result, prefix.last()?, branch)?;
    let [ok, err] = result.generic_args.as_slice() else {
        return None;
    };
    if !state.direct_call_functions.contains(next)
        || !state.direct_call_functions.contains(callee)
        || state.function_map.get(callee)?.return_type.as_ref() != Some(result)
        || err.is_ref
        || !err.generic_args.is_empty()
        || err.is_optional
        || err.scalar_kind() != Some(NirScalarKind::I64)
        || !state.struct_defs.contains_key(ok.name.as_str())
        || scalar_record_shape::Shape::from_definitions(ok, &state.struct_defs).is_none()
        || !owned_layout_is_variant_union(&function_owned_struct_layout(function, state)?)
    {
        return None;
    }
    Some(name)
}
