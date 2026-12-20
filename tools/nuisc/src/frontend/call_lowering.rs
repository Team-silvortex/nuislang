use std::collections::{BTreeMap, BTreeSet};

use nuis_semantics::model::{AstExpr, NirExpr, NirStructDef, NirTypeRef};

use super::metadata::hidden_private_field_count;
use super::name_suggestions::suggest_similar_name;
use super::{
    current_module_structs_contains, impl_method_symbol_names, infer_nir_expr_type,
    lower_direct_call_builtin_or_named_call, lower_expr_with_async,
    lower_routed_call_or_core_builtin, resolve_declared_or_inferred, DirectCallBuiltinInput,
    ExprWithAsyncInput, FunctionSignature, ModuleConstValue, RoutedCallLoweringInput,
};

pub(super) struct CallLoweringInput<'a> {
    pub(super) callee: &'a str,
    pub(super) generic_args: &'a [nuis_semantics::model::AstTypeRef],
    pub(super) args: &'a [AstExpr],
    pub(super) current_domain: &'a str,
    pub(super) current_function_is_async: bool,
    pub(super) bindings: &'a BTreeMap<String, NirTypeRef>,
    pub(super) module_consts: &'a BTreeMap<String, ModuleConstValue>,
    pub(super) signatures: &'a BTreeMap<String, FunctionSignature>,
    pub(super) struct_table: &'a BTreeMap<String, NirStructDef>,
    pub(super) expected: Option<&'a NirTypeRef>,
    pub(super) allow_async_calls: bool,
}

pub(super) fn lower_call_expr_with_async(input: CallLoweringInput<'_>) -> Result<NirExpr, String> {
    let CallLoweringInput {
        callee,
        generic_args,
        args,
        current_domain,
        current_function_is_async,
        bindings,
        module_consts,
        signatures,
        struct_table,
        expected,
        allow_async_calls,
    } = input;
    if let Some(payload_struct_constructor) =
        lower_payload_struct_constructor_sugar(PayloadStructConstructorInput {
            callee,
            generic_args,
            args,
            current_domain,
            current_function_is_async,
            bindings,
            module_consts,
            signatures,
            struct_table,
            expected,
            allow_async_calls,
        })?
    {
        return Ok(payload_struct_constructor);
    }
    if let Some(routed_or_core) = lower_routed_call_or_core_builtin(RoutedCallLoweringInput {
        callee,
        generic_args,
        args,
        current_domain,
        current_function_is_async,
        bindings,
        module_consts,
        signatures,
        struct_table,
        expected,
    })? {
        return Ok(routed_or_core);
    }
    if let Some(explicit_trait_call) =
        lower_explicit_trait_qualified_call(ExplicitTraitQualifiedCallInput {
            callee,
            generic_args,
            args,
            current_domain,
            current_function_is_async,
            bindings,
            module_consts,
            signatures,
            struct_table,
            expected,
            allow_async_calls,
        })?
    {
        return Ok(explicit_trait_call);
    }
    lower_direct_call_builtin_or_named_call(DirectCallBuiltinInput {
        callee,
        args,
        current_domain,
        current_function_is_async,
        bindings,
        _module_consts: module_consts,
        signatures,
        struct_table,
        allow_async_calls,
    })?
    .ok_or_else(|| unknown_function_error(callee, signatures))
}

fn unknown_function_error(
    callee: &str,
    signatures: &BTreeMap<String, FunctionSignature>,
) -> String {
    if let Some(suggested) = suggest_function_name(callee, signatures) {
        return format!("unknown function `{callee}`; did you mean `{suggested}`?");
    }
    format!("unknown function `{callee}`")
}

fn suggest_function_name(
    callee: &str,
    signatures: &BTreeMap<String, FunctionSignature>,
) -> Option<String> {
    let candidates = signatures
        .keys()
        .filter(|name| !name.starts_with("impl."))
        .cloned()
        .collect::<BTreeSet<_>>();
    suggest_similar_name(callee, &candidates)
}

struct ExplicitTraitQualifiedCallInput<'a> {
    callee: &'a str,
    generic_args: &'a [nuis_semantics::model::AstTypeRef],
    args: &'a [AstExpr],
    current_domain: &'a str,
    current_function_is_async: bool,
    bindings: &'a BTreeMap<String, NirTypeRef>,
    module_consts: &'a BTreeMap<String, ModuleConstValue>,
    signatures: &'a BTreeMap<String, FunctionSignature>,
    struct_table: &'a BTreeMap<String, NirStructDef>,
    expected: Option<&'a NirTypeRef>,
    allow_async_calls: bool,
}

fn lower_explicit_trait_qualified_call(
    input: ExplicitTraitQualifiedCallInput<'_>,
) -> Result<Option<NirExpr>, String> {
    let ExplicitTraitQualifiedCallInput {
        callee,
        generic_args,
        args,
        current_domain,
        current_function_is_async,
        bindings,
        module_consts,
        signatures,
        struct_table,
        expected,
        allow_async_calls,
    } = input;
    let Some((trait_name, method)) = callee.rsplit_once('.') else {
        return Ok(None);
    };
    if signatures.contains_key(callee) {
        return Ok(None);
    }

    let lowered_args = args
        .iter()
        .map(|arg| {
            lower_expr_with_async(ExprWithAsyncInput {
                expr: arg,
                current_domain,
                current_function_is_async,
                bindings,
                module_consts,
                signatures,
                struct_table,
                expected: None,
                allow_async_calls,
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let receiver_ty = if let Some(first_arg) = lowered_args.first() {
        let Some(receiver_ty) = infer_nir_expr_type(first_arg, bindings, signatures, struct_table)
        else {
            return Ok(None);
        };
        if !generic_args.is_empty() {
            return Err(format!(
                "trait method `{callee}` does not accept explicit generic arguments when a receiver argument is already present"
            ));
        }
        receiver_ty
    } else {
        match generic_args {
            [receiver_ty] => super::lower_type_ref(receiver_ty),
            [] if expected.is_some() => expected.cloned().unwrap(),
            [] => {
                return Err(format!(
                    "trait method `{callee}` without receiver argument cannot infer `Self`; add an explicit self type like `{callee}<Type>()` or place the call in a context with a concrete expected return type"
                ))
            }
            _ => {
                return Err(format!(
                    "trait method `{callee}` without receiver argument expects exactly 1 explicit self type argument, found {}",
                    generic_args.len()
                ))
            }
        }
    };
    let Some(signature) = impl_method_symbol_names(trait_name, &receiver_ty, method)
        .into_iter()
        .find_map(|symbol_name| signatures.get(&symbol_name))
    else {
        return Err(format!(
            "trait method `{callee}` has no impl for `{}`",
            receiver_ty.render()
        ));
    };
    if signature.params.len() != lowered_args.len() {
        return Err(format!(
            "trait method `{callee}` for `{}` expects {} args, found {}",
            receiver_ty.render(),
            signature.params.len(),
            lowered_args.len()
        ));
    }
    super::call_helpers::checked_impl_call(
        signature,
        lowered_args,
        bindings,
        signatures,
        struct_table,
    )
    .map(Some)
}

struct PayloadStructConstructorInput<'a> {
    callee: &'a str,
    generic_args: &'a [nuis_semantics::model::AstTypeRef],
    args: &'a [AstExpr],
    current_domain: &'a str,
    current_function_is_async: bool,
    bindings: &'a BTreeMap<String, NirTypeRef>,
    module_consts: &'a BTreeMap<String, ModuleConstValue>,
    signatures: &'a BTreeMap<String, FunctionSignature>,
    struct_table: &'a BTreeMap<String, NirStructDef>,
    expected: Option<&'a NirTypeRef>,
    allow_async_calls: bool,
}

fn lower_payload_struct_constructor_sugar(
    input: PayloadStructConstructorInput<'_>,
) -> Result<Option<NirExpr>, String> {
    let PayloadStructConstructorInput {
        callee,
        generic_args,
        args,
        current_domain,
        current_function_is_async,
        bindings,
        module_consts,
        signatures,
        struct_table,
        expected,
        allow_async_calls,
    } = input;
    if signatures.contains_key(callee) {
        return Ok(None);
    }
    let Some(definition) = struct_table.get(callee) else {
        return Ok(None);
    };
    if definition.fields.len() != 1 {
        return Err(format!(
            "payload-style struct constructor `{callee}(...)` requires struct `{callee}` to have exactly one field"
        ));
    }
    let hidden_private_fields = hidden_private_field_count(definition);
    if hidden_private_fields > 0 && !current_module_structs_contains(callee) {
        return Err(format!(
            "struct literal `{}` cannot be constructed outside its defining module because it hides {} private field(s); either mark fields `pub` in the defining module or provide a public constructor function",
            callee, hidden_private_fields
        ));
    }
    if args.len() != 1 {
        return Err(format!(
            "payload-style struct constructor `{callee}(...)` expects exactly 1 arg"
        ));
    }
    let field = &definition.fields[0];
    let constructor_ty = if definition.generic_params.is_empty() {
        if !generic_args.is_empty() {
            return Err(format!(
                "payload-style struct constructor `{callee}(...)` does not accept explicit generic arguments because struct `{callee}` is not generic"
            ));
        }
        NirTypeRef {
            name: callee.to_owned(),
            generic_args: Vec::new(),
            is_optional: false,
            is_ref: false,
        }
    } else if !generic_args.is_empty() {
        if generic_args.len() != definition.generic_params.len() {
            return Err(format!(
                "payload-style struct constructor `{callee}<...>(...)` expects {} generic argument(s), found {}",
                definition.generic_params.len(),
                generic_args.len()
            ));
        }
        NirTypeRef {
            name: callee.to_owned(),
            generic_args: generic_args.iter().map(super::lower_type_ref).collect(),
            is_optional: false,
            is_ref: false,
        }
    } else if let Some(expected) = expected {
        let expected_matches_parent = expected.name.eq(callee
            .rsplit_once('.')
            .map(|(parent, _)| parent)
            .unwrap_or_default());
        if expected.name != callee && !expected_matches_parent {
            return Err(format!(
                "payload-style struct constructor `{callee}(...)` requires expected type `{callee}<...>` or its parent enum type, found `{}`",
                expected.render()
            ));
        }
        if expected.generic_args.len() != definition.generic_params.len()
            || expected.is_optional
            || expected.is_ref
        {
            return Err(format!(
                "payload-style struct constructor `{callee}(...)` requires expected type `{callee}<...>` or its parent enum type, found `{}`",
                expected.render()
            ));
        }
        NirTypeRef {
            name: callee.to_owned(),
            generic_args: expected.generic_args.clone(),
            is_optional: false,
            is_ref: false,
        }
    } else {
        let lowered_arg = lower_expr_with_async(ExprWithAsyncInput {
            expr: &args[0],
            current_domain,
            current_function_is_async,
            bindings,
            module_consts,
            signatures,
            struct_table,
            expected: None,
            allow_async_calls,
        })?;
        let Some(inferred_arg_ty) =
            infer_nir_expr_type(&lowered_arg, bindings, signatures, struct_table)
        else {
            return Err(format!(
                "cannot infer generic arguments for payload-style struct constructor `{callee}(...)`; add an explicit expected type"
            ));
        };
        infer_payload_constructor_type_from_arg(callee, definition, &field.ty, &inferred_arg_ty)?
    };
    let field_ty = if definition.generic_params.is_empty() {
        field.ty.clone()
    } else {
        super::instantiate_struct_field_type(&constructor_ty, definition, &field.ty)
    };
    let lowered = lower_expr_with_async(ExprWithAsyncInput {
        expr: &args[0],
        current_domain,
        current_function_is_async,
        bindings,
        module_consts,
        signatures,
        struct_table,
        expected: Some(&field_ty),
        allow_async_calls,
    })?;
    let inferred = infer_nir_expr_type(&lowered, bindings, signatures, struct_table);
    let _ = resolve_declared_or_inferred(&field.name, Some(field_ty), inferred)?;
    Ok(Some(NirExpr::StructLiteral {
        type_name: callee.to_owned(),
        type_args: constructor_ty.generic_args,
        fields: vec![(field.name.clone(), lowered)],
    }))
}

fn infer_payload_constructor_type_from_arg(
    callee: &str,
    definition: &NirStructDef,
    field_ty: &NirTypeRef,
    arg_ty: &NirTypeRef,
) -> Result<NirTypeRef, String> {
    let mut substitutions = BTreeMap::<String, NirTypeRef>::new();
    unify_payload_constructor_type_pattern(
        field_ty,
        arg_ty,
        &definition
            .generic_params
            .iter()
            .map(|param| param.name.as_str())
            .collect::<Vec<_>>(),
        &mut substitutions,
        callee,
    )?;
    let generic_args = definition
        .generic_params
        .iter()
        .map(|param| {
            substitutions.get(&param.name).cloned().ok_or_else(|| {
                payload_constructor_missing_generic_error(callee, &param.name, definition, arg_ty)
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(NirTypeRef {
        name: callee.to_owned(),
        generic_args,
        is_optional: false,
        is_ref: false,
    })
}

fn payload_constructor_missing_generic_error(
    callee: &str,
    missing_generic: &str,
    definition: &NirStructDef,
    arg_ty: &NirTypeRef,
) -> String {
    if let Some((parent, variant)) = callee.rsplit_once('.') {
        if parent == "Result" && matches!(variant, "Ok" | "Err") {
            let known_payload = arg_ty.render();
            let shape = if variant == "Ok" {
                format!("Result<{known_payload}, {missing_generic}>")
            } else {
                format!("Result<{missing_generic}, {known_payload}>")
            };
            return format!(
                "ambiguous Result constructor `{callee}(...)`: could not infer `{missing_generic}` for `{shape}`; add explicit type arguments or place the call in a context with expected type `Result<T, E>`"
            );
        }
    }
    format!(
        "cannot infer generic argument `{missing_generic}` for payload-style struct constructor `{callee}(...)` with target `{}`; add an explicit expected type",
        definition.name
    )
}

fn unify_payload_constructor_type_pattern(
    pattern: &NirTypeRef,
    concrete: &NirTypeRef,
    generic_names: &[&str],
    substitutions: &mut BTreeMap<String, NirTypeRef>,
    callee: &str,
) -> Result<(), String> {
    if pattern.generic_args.is_empty()
        && !pattern.is_optional
        && !pattern.is_ref
        && generic_names.contains(&pattern.name.as_str())
    {
        if let Some(existing) = substitutions.get(&pattern.name) {
            if existing.render() != concrete.render() {
                return Err(format!(
                    "payload-style struct constructor `{callee}(...)` inferred conflicting types `{}` and `{}` for generic parameter `{}`",
                    existing.render(),
                    concrete.render(),
                    pattern.name
                ));
            }
        } else {
            substitutions.insert(pattern.name.clone(), concrete.clone());
        }
        return Ok(());
    }
    if pattern.name != concrete.name
        || pattern.generic_args.len() != concrete.generic_args.len()
        || pattern.is_optional != concrete.is_optional
        || pattern.is_ref != concrete.is_ref
    {
        return Err(format!(
            "cannot infer generic arguments for payload-style struct constructor `{callee}(...)`; add an explicit expected type"
        ));
    }
    for (pattern_arg, concrete_arg) in pattern.generic_args.iter().zip(&concrete.generic_args) {
        unify_payload_constructor_type_pattern(
            pattern_arg,
            concrete_arg,
            generic_names,
            substitutions,
            callee,
        )?;
    }
    Ok(())
}
