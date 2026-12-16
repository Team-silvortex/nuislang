use std::collections::BTreeMap;

use nuis_semantics::model::{
    AstExpr, NirAddressClass, NirExpr, NirResultFamily, NirResultStage, NirStructDef, NirTypeRef,
};

use super::{
    async_parameter_violation_detail, compatible_types, ensure_result_like, expr_type, i64_type,
    infer_nir_expr_address_class, infer_nir_expr_type, infer_result_stage,
    lower_nested_expr_with_async_and_consts, render_type_name, FunctionSignature, ModuleConstValue,
    NestedExprWithConstsInput,
};

pub(super) fn ensure_ref_like(
    name: &str,
    expr: &NirExpr,
    bindings: &BTreeMap<String, NirTypeRef>,
    signatures: &BTreeMap<String, FunctionSignature>,
    struct_table: &BTreeMap<String, NirStructDef>,
) -> Result<(), String> {
    match infer_nir_expr_type(expr, bindings, signatures, struct_table) {
        Some(ty) if ty.is_ref => Ok(()),
        Some(ty) => Err(format!(
            "{name}(...) expects a `ref` value, found `{}`",
            render_type_name(&ty)
        )),
        None => Ok(()),
    }
}

pub(super) fn ensure_move_like(
    expr: &NirExpr,
    bindings: &BTreeMap<String, NirTypeRef>,
    signatures: &BTreeMap<String, FunctionSignature>,
    struct_table: &BTreeMap<String, NirStructDef>,
) -> Result<(), String> {
    match infer_nir_expr_type(expr, bindings, signatures, struct_table) {
        Some(ty) if ty.is_ref || (ty.name == "Bytes" && ty.generic_args.is_empty()) => Ok(()),
        Some(ty) => Err(format!(
            "move(...) expects an owned resource, found `{}`",
            render_type_name(&ty)
        )),
        None => Ok(()),
    }
}

pub(super) fn ensure_task_like(
    name: &str,
    expr: &NirExpr,
    bindings: &BTreeMap<String, NirTypeRef>,
    signatures: &BTreeMap<String, FunctionSignature>,
    struct_table: &BTreeMap<String, NirStructDef>,
) -> Result<(), String> {
    match infer_nir_expr_type(expr, bindings, signatures, struct_table) {
        Some(ty) if ty.container_kind() == Some(nuis_semantics::model::NirContainerKind::Task) => {
            Ok(())
        }
        Some(ty) => Err(format!(
            "{name}(...) expects `Task<...>`, found `{}`",
            render_type_name(&ty)
        )),
        None => Err(format!(
            "{name}(...) requires a typed task handle in the current frontend"
        )),
    }
}

pub(super) fn ensure_thread_like(
    name: &str,
    expr: &NirExpr,
    bindings: &BTreeMap<String, NirTypeRef>,
    signatures: &BTreeMap<String, FunctionSignature>,
    struct_table: &BTreeMap<String, NirStructDef>,
) -> Result<(), String> {
    match infer_nir_expr_type(expr, bindings, signatures, struct_table) {
        Some(ty) if ty.is_thread_family() => Ok(()),
        Some(ty) => Err(format!(
            "{name}(...) expects `Thread<...>`, found `{}`",
            render_type_name(&ty)
        )),
        None => Err(format!(
            "{name}(...) requires a typed thread handle in the current frontend"
        )),
    }
}

pub(super) fn ensure_mutex_like(
    name: &str,
    expr: &NirExpr,
    bindings: &BTreeMap<String, NirTypeRef>,
    signatures: &BTreeMap<String, FunctionSignature>,
    struct_table: &BTreeMap<String, NirStructDef>,
) -> Result<(), String> {
    match infer_nir_expr_type(expr, bindings, signatures, struct_table) {
        Some(ty) if ty.is_mutex_family() => Ok(()),
        Some(ty) => Err(format!(
            "{name}(...) expects `Mutex<...>`, found `{}`",
            render_type_name(&ty)
        )),
        None => Err(format!(
            "{name}(...) requires a typed mutex handle in the current frontend"
        )),
    }
}

pub(super) fn ensure_mutex_guard_like(
    name: &str,
    expr: &NirExpr,
    bindings: &BTreeMap<String, NirTypeRef>,
    signatures: &BTreeMap<String, FunctionSignature>,
    struct_table: &BTreeMap<String, NirStructDef>,
) -> Result<(), String> {
    match infer_nir_expr_type(expr, bindings, signatures, struct_table) {
        Some(ty) if ty.is_mutex_guard_family() => Ok(()),
        Some(ty) => Err(format!(
            "{name}(...) expects `MutexGuard<...>`, found `{}`",
            render_type_name(&ty)
        )),
        None => Err(format!(
            "{name}(...) requires a typed mutex guard in the current frontend"
        )),
    }
}

pub(super) fn ensure_shared_mutex_like(
    name: &str,
    expr: &NirExpr,
    bindings: &BTreeMap<String, NirTypeRef>,
    signatures: &BTreeMap<String, FunctionSignature>,
    struct_table: &BTreeMap<String, NirStructDef>,
) -> Result<(), String> {
    match infer_nir_expr_type(expr, bindings, signatures, struct_table) {
        Some(ty) if ty.is_shared_mutex_family() => Ok(()),
        Some(ty) => Err(format!(
            "{name}(...) expects `SharedMutex<...>`, found `{}`",
            render_type_name(&ty)
        )),
        None => Err(format!(
            "{name}(...) requires a typed shared mutex in the current frontend"
        )),
    }
}

pub(super) fn ensure_mutex_permit_like(
    name: &str,
    expr: &NirExpr,
    bindings: &BTreeMap<String, NirTypeRef>,
    signatures: &BTreeMap<String, FunctionSignature>,
    struct_table: &BTreeMap<String, NirStructDef>,
) -> Result<(), String> {
    match infer_nir_expr_type(expr, bindings, signatures, struct_table) {
        Some(ty) if ty.is_mutex_permit_family() => Ok(()),
        Some(ty) => Err(format!(
            "{name}(...) expects `MutexPermit<...>`, found `{}`",
            render_type_name(&ty)
        )),
        None => Err(format!(
            "{name}(...) requires a typed mutex permit in the current frontend"
        )),
    }
}

pub(super) fn ensure_mutex_lease_like(
    name: &str,
    expr: &NirExpr,
    bindings: &BTreeMap<String, NirTypeRef>,
    signatures: &BTreeMap<String, FunctionSignature>,
    struct_table: &BTreeMap<String, NirStructDef>,
) -> Result<(), String> {
    match infer_nir_expr_type(expr, bindings, signatures, struct_table) {
        Some(ty) if ty.is_mutex_lease_family() => Ok(()),
        Some(ty) => Err(format!(
            "{name}(...) expects `MutexLease<...>`, found `{}`",
            render_type_name(&ty)
        )),
        None => Err(format!(
            "{name}(...) requires a typed mutex lease in the current frontend"
        )),
    }
}

pub(super) struct CallArgParamCheck<'a> {
    pub(super) callee: &'a str,
    pub(super) arg_index: usize,
    pub(super) arg: &'a NirExpr,
    pub(super) expected_param: &'a NirTypeRef,
    pub(super) bindings: &'a BTreeMap<String, NirTypeRef>,
    pub(super) signatures: &'a BTreeMap<String, FunctionSignature>,
    pub(super) struct_table: &'a BTreeMap<String, NirStructDef>,
    pub(super) is_extern: bool,
}

pub(super) fn ensure_call_arg_matches_param(input: CallArgParamCheck<'_>) -> Result<(), String> {
    let CallArgParamCheck {
        callee,
        arg_index,
        arg,
        expected_param,
        bindings,
        signatures,
        struct_table,
        is_extern,
    } = input;
    let Some(actual_ty) = infer_nir_expr_type(arg, bindings, signatures, struct_table) else {
        return Ok(());
    };
    if compatible_types(expected_param, &actual_ty)
        || (is_extern && supports_host_buffer_handle_bridge(expected_param, &actual_ty))
    {
        return Ok(());
    }
    let param_position = arg_index + 1;
    let bridge_detail = if is_extern && expected_param == &i64_host_value_type() {
        "; only `ref Buffer -> i64` is currently allowed as the narrow host buffer-handle bridge"
    } else {
        ""
    };
    Err(format!(
        "function `{callee}` argument {param_position} expects `{}`, found `{}`{bridge_detail}",
        render_type_name(expected_param),
        render_type_name(&actual_ty)
    ))
}

// Arity is checked at lookup so each source form keeps its own diagnostic.
pub(super) fn checked_impl_call(
    signature: &FunctionSignature,
    lowered_args: Vec<NirExpr>,
    bindings: &BTreeMap<String, NirTypeRef>,
    signatures: &BTreeMap<String, FunctionSignature>,
    struct_table: &BTreeMap<String, NirStructDef>,
) -> Result<NirExpr, String> {
    debug_assert_eq!(signature.params.len(), lowered_args.len());
    for (arg_index, (arg, expected_param)) in lowered_args.iter().zip(&signature.params).enumerate()
    {
        ensure_call_arg_matches_param(CallArgParamCheck {
            callee: &signature.symbol_name,
            arg_index,
            arg,
            expected_param,
            bindings,
            signatures,
            struct_table,
            is_extern: signature.is_extern,
        })?;
    }
    Ok(NirExpr::Call {
        callee: signature.symbol_name.clone(),
        args: lowered_args,
    })
}

pub(super) fn lower_extern_call_arg_for_param(
    arg: NirExpr,
    expected_param: &NirTypeRef,
) -> NirExpr {
    if expected_param == &buffer_ref_type() {
        return NirExpr::HostBufferHandle(Box::new(arg));
    }
    arg
}

pub(super) fn is_owned_extern_buffer_return(signature: &FunctionSignature) -> bool {
    signature.return_type.as_ref() == Some(&buffer_ref_type())
}

pub(super) fn is_owned_extern_utf8_return(signature: &FunctionSignature) -> bool {
    signature.return_type.as_ref() == Some(&string_ref_type())
}

pub(super) fn is_owned_extern_object_return(signature: &FunctionSignature) -> bool {
    signature.return_type.as_ref() == Some(&ffi_object_ref_type())
}

pub(super) fn extern_signature_pattern(signature: &FunctionSignature) -> String {
    let return_type = signature
        .return_type
        .as_ref()
        .map(ffi_type_token)
        .unwrap_or_else(|| "Unit".to_owned());
    let params = signature
        .params
        .iter()
        .map(ffi_type_token)
        .collect::<Vec<_>>()
        .join(",");
    format!("{return_type}({params})")
}

fn ffi_type_token(ty: &NirTypeRef) -> String {
    render_type_name(ty)
        .chars()
        .map(|ch| match ch {
            ' ' | '<' | '>' | ',' => '_',
            _ => ch,
        })
        .collect::<String>()
        .trim_matches('_')
        .to_owned()
}

pub(super) fn ensure_spawn_input_safe(
    name: &str,
    expr: &NirExpr,
    bindings: &BTreeMap<String, NirTypeRef>,
    signatures: &BTreeMap<String, FunctionSignature>,
    struct_table: &BTreeMap<String, NirStructDef>,
) -> Result<(), String> {
    if matches!(expr, NirExpr::Borrow(_) | NirExpr::BorrowEnd(_)) {
        return Err(format!(
            "{name}(...) does not currently allow borrowed task inputs; move or copy a value instead"
        ));
    }
    match infer_nir_expr_type(expr, bindings, signatures, struct_table) {
        Some(ty) if ty.is_ref => {
            let detail = match infer_boundary_address_class(expr, bindings, signatures, struct_table)
            {
                Some(NirAddressClass::Borrowed) => {
                    "borrowed `ref` task inputs, including traversal-derived borrowed refs"
                }
                Some(NirAddressClass::Owned) => {
                    "owned `ref` task inputs yet; pointer ownership transfer across async boundaries is not stabilized"
                }
                None => "`ref` task inputs",
            };
            Err(format!(
                "{name}(...) does not currently allow {detail}, found `{}`",
                render_type_name(&ty)
            ))
        }
        Some(ty) if async_parameter_violation_detail(&ty, struct_table).is_some() => Err(format!(
            "{name}(...) does not currently allow task inputs whose nested payloads cross the async boundary, found `{}`",
            render_type_name(&ty)
        )),
        _ => Ok(()),
    }
}

fn infer_boundary_address_class(
    expr: &NirExpr,
    bindings: &BTreeMap<String, NirTypeRef>,
    signatures: &BTreeMap<String, FunctionSignature>,
    struct_table: &BTreeMap<String, NirStructDef>,
) -> Option<NirAddressClass> {
    infer_nir_expr_address_class(expr, bindings, &BTreeMap::new(), signatures, struct_table)
}

fn supports_host_buffer_handle_bridge(expected: &NirTypeRef, actual: &NirTypeRef) -> bool {
    (expected == &i64_host_value_type() || expected == &buffer_ref_type())
        && (actual == &buffer_ref_type() || actual == &i64_host_value_type())
}

fn i64_host_value_type() -> NirTypeRef {
    NirTypeRef {
        name: "i64".to_owned(),
        generic_args: vec![],
        is_optional: false,
        is_ref: false,
    }
}

fn buffer_ref_type() -> NirTypeRef {
    NirTypeRef {
        name: "Buffer".to_owned(),
        generic_args: vec![],
        is_optional: false,
        is_ref: true,
    }
}

fn string_ref_type() -> NirTypeRef {
    NirTypeRef {
        name: "String".to_owned(),
        generic_args: vec![],
        is_optional: false,
        is_ref: true,
    }
}

fn ffi_object_ref_type() -> NirTypeRef {
    NirTypeRef {
        name: "FfiObject".to_owned(),
        generic_args: vec![],
        is_optional: false,
        is_ref: true,
    }
}

pub(super) struct SingleNestedExprLoweringInput<'a> {
    pub(super) name: &'a str,
    pub(super) args: &'a [AstExpr],
    pub(super) current_domain: &'a str,
    pub(super) current_function_is_async: bool,
    pub(super) bindings: &'a BTreeMap<String, NirTypeRef>,
    pub(super) module_consts: &'a BTreeMap<String, ModuleConstValue>,
    pub(super) signatures: &'a BTreeMap<String, FunctionSignature>,
    pub(super) struct_table: &'a BTreeMap<String, NirStructDef>,
}

pub(super) fn lower_single_nested_expr_with_consts(
    input: SingleNestedExprLoweringInput<'_>,
) -> Result<NirExpr, String> {
    let SingleNestedExprLoweringInput {
        name,
        args,
        current_domain,
        current_function_is_async,
        bindings,
        module_consts,
        signatures,
        struct_table,
    } = input;
    let [value] = args else {
        return Err(format!("{name}(...) expects exactly one argument"));
    };
    lower_nested_expr_with_async_and_consts(NestedExprWithConstsInput {
        expr: value,
        current_domain,
        current_function_is_async,
        bindings,
        module_consts,
        signatures,
        struct_table,
        expected: None,
    })
}

type ResultWrapperBuilder =
    fn(Box<NirExpr>, NirResultStage, Option<Box<NirExpr>>) -> Result<NirExpr, String>;

pub(super) struct ResultWrapperCallInput<'a> {
    pub(super) name: &'a str,
    pub(super) args: &'a [AstExpr],
    pub(super) current_domain: &'a str,
    pub(super) current_function_is_async: bool,
    pub(super) bindings: &'a BTreeMap<String, NirTypeRef>,
    pub(super) module_consts: &'a BTreeMap<String, ModuleConstValue>,
    pub(super) signatures: &'a BTreeMap<String, FunctionSignature>,
    pub(super) struct_table: &'a BTreeMap<String, NirStructDef>,
    pub(super) family: NirResultFamily,
    pub(super) build: ResultWrapperBuilder,
    pub(super) expected_shape: &'a str,
}

pub(super) fn lower_result_wrapper_call_with_consts(
    input: ResultWrapperCallInput<'_>,
) -> Result<NirExpr, String> {
    let ResultWrapperCallInput {
        name,
        args,
        current_domain,
        current_function_is_async,
        bindings,
        module_consts,
        signatures,
        struct_table,
        family,
        build,
        expected_shape,
    } = input;
    let (value, completion_clock) = match args {
        [value] => (value, None),
        [value, completion_clock] => (value, Some(completion_clock)),
        _ => return Err(format!("{name}(...) expects 1 or 2 args")),
    };
    let lowered = lower_single_nested_expr_with_consts(SingleNestedExprLoweringInput {
        name,
        args: std::slice::from_ref(value),
        current_domain,
        current_function_is_async,
        bindings,
        module_consts,
        signatures,
        struct_table,
    })?;
    let Some(stage) = infer_result_stage(&lowered) else {
        return Err(format!("{name}(...) {expected_shape}"));
    };
    if !family.supports_stage(stage) {
        return Err(format!(
            "{name}(...) inferred incompatible `{}` stage `{}`",
            family.type_name(),
            stage.render()
        ));
    }
    let payload = expr_type(&lowered, bindings, signatures, struct_table)
        .ok_or_else(|| format!("{name}(...) could not infer payload type for result wrapper"))?;
    validate_result_stage_payload(stage, &payload)
        .map_err(|error| format!("{name}(...): {error}"))?;
    let completion_clock = completion_clock
        .map(|clock| {
            lower_nested_expr_with_async_and_consts(NestedExprWithConstsInput {
                expr: clock,
                current_domain,
                current_function_is_async,
                bindings,
                module_consts,
                signatures,
                struct_table,
                expected: Some(&i64_type()),
            })
            .map(Box::new)
        })
        .transpose()?;
    build(Box::new(lowered), stage, completion_clock)
}

fn validate_result_stage_payload(
    stage: NirResultStage,
    payload: &NirTypeRef,
) -> Result<(), String> {
    stage.validate_payload(payload)
}

pub(super) struct ResultObserverCallInput<'a, FBuild>
where
    FBuild: Fn(NirExpr) -> NirExpr,
{
    pub(super) name: &'a str,
    pub(super) args: &'a [AstExpr],
    pub(super) current_domain: &'a str,
    pub(super) current_function_is_async: bool,
    pub(super) bindings: &'a BTreeMap<String, NirTypeRef>,
    pub(super) module_consts: &'a BTreeMap<String, ModuleConstValue>,
    pub(super) signatures: &'a BTreeMap<String, FunctionSignature>,
    pub(super) struct_table: &'a BTreeMap<String, NirStructDef>,
    pub(super) family: NirResultFamily,
    pub(super) build: FBuild,
}

pub(super) fn lower_result_observer_call_with_consts<FBuild>(
    input: ResultObserverCallInput<'_, FBuild>,
) -> Result<NirExpr, String>
where
    FBuild: Fn(NirExpr) -> NirExpr,
{
    let ResultObserverCallInput {
        name,
        args,
        current_domain,
        current_function_is_async,
        bindings,
        module_consts,
        signatures,
        struct_table,
        family,
        build,
    } = input;
    let lowered = lower_single_nested_expr_with_consts(SingleNestedExprLoweringInput {
        name,
        args,
        current_domain,
        current_function_is_async,
        bindings,
        module_consts,
        signatures,
        struct_table,
    })?;
    ensure_result_like(name, &lowered, family, bindings, signatures, struct_table)?;
    Ok(build(lowered))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ref_node() -> NirTypeRef {
        NirTypeRef {
            name: "Node".to_owned(),
            generic_args: vec![],
            is_optional: false,
            is_ref: true,
        }
    }

    fn thread_i64() -> NirTypeRef {
        NirTypeRef {
            name: "Thread".to_owned(),
            generic_args: vec![NirTypeRef {
                name: "i64".to_owned(),
                generic_args: vec![],
                is_optional: false,
                is_ref: false,
            }],
            is_optional: false,
            is_ref: false,
        }
    }

    #[test]
    fn spawn_input_error_mentions_owned_ref_boundary_for_owned_pointer_expr() {
        let expr = NirExpr::AllocNode {
            value: Box::new(NirExpr::Int(1)),
            next: Box::new(NirExpr::Null),
        };
        let error = ensure_spawn_input_safe(
            "spawn",
            &expr,
            &BTreeMap::new(),
            &BTreeMap::new(),
            &BTreeMap::new(),
        )
        .unwrap_err();
        assert!(error.contains("owned `ref` task inputs yet"));
        assert!(
            error.contains("pointer ownership transfer across async boundaries is not stabilized")
        );
    }

    #[test]
    fn spawn_input_error_mentions_borrowed_ref_boundary_for_traversal_pointer_expr() {
        let mut bindings = BTreeMap::new();
        bindings.insert("head".to_owned(), ref_node());
        let expr = NirExpr::LoadNext(Box::new(NirExpr::Borrow(Box::new(NirExpr::Var(
            "head".to_owned(),
        )))));
        let error = ensure_spawn_input_safe(
            "spawn",
            &expr,
            &bindings,
            &BTreeMap::new(),
            &BTreeMap::new(),
        )
        .unwrap_err();
        assert!(error.contains("borrowed `ref` task inputs"));
        assert!(error.contains("traversal-derived borrowed refs"));
    }

    #[test]
    fn accepts_host_buffer_handle_bridge_for_extern_i64_slot() {
        let expr = NirExpr::AllocBuffer {
            len: Box::new(NirExpr::Int(8)),
            fill: Box::new(NirExpr::Int(0)),
        };
        ensure_call_arg_matches_param(CallArgParamCheck {
            callee: "host_stdin_read",
            arg_index: 0,
            arg: &expr,
            expected_param: &i64_host_value_type(),
            bindings: &BTreeMap::new(),
            signatures: &BTreeMap::new(),
            struct_table: &BTreeMap::new(),
            is_extern: true,
        })
        .unwrap();
    }

    #[test]
    fn rejects_non_buffer_ref_for_extern_i64_slot() {
        let expr = NirExpr::AllocNode {
            value: Box::new(NirExpr::Int(1)),
            next: Box::new(NirExpr::Null),
        };
        let error = ensure_call_arg_matches_param(CallArgParamCheck {
            callee: "host_stdin_read",
            arg_index: 0,
            arg: &expr,
            expected_param: &i64_host_value_type(),
            bindings: &BTreeMap::new(),
            signatures: &BTreeMap::new(),
            struct_table: &BTreeMap::new(),
            is_extern: true,
        })
        .unwrap_err();
        assert!(error.contains("expects `i64`, found `ref Node`"));
        assert!(error.contains("`ref Buffer -> i64`"));
    }

    #[test]
    fn spawn_input_rejects_staged_thread_handles() {
        let mut bindings = BTreeMap::new();
        bindings.insert("worker".to_owned(), thread_i64());
        let error = ensure_spawn_input_safe(
            "spawn",
            &NirExpr::Var("worker".to_owned()),
            &bindings,
            &BTreeMap::new(),
            &BTreeMap::new(),
        )
        .unwrap_err();
        assert!(error.contains("nested payloads cross the async boundary"));
        assert!(error.contains("Thread<i64>"));
    }
}
