use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum DirectCallScalarKind {
    Bool,
    I32,
    I64,
    F32,
    F64,
    BorrowedBuffer,
    TraversalPointer,
    OwnedBytes,
    OwnedExternalBuffer,
}

pub(super) fn direct_call_scalar_kind(ty: &NirTypeRef) -> Option<DirectCallScalarKind> {
    if ty.is_mutex_permit_family() && ty.generic_args.len() == 1 && !ty.is_optional {
        return Some(DirectCallScalarKind::I64);
    }
    if ty.is_optional || !ty.generic_args.is_empty() {
        return None;
    }
    if ty.is_ref {
        return match ty.name.as_str() {
            "Buffer" => Some(DirectCallScalarKind::BorrowedBuffer),
            "Node" => Some(DirectCallScalarKind::TraversalPointer),
            _ => None,
        };
    }
    if ty.name == "Bytes" {
        return Some(DirectCallScalarKind::OwnedBytes);
    }
    if ty.is_bool_scalar() {
        Some(DirectCallScalarKind::Bool)
    } else if ty.name == "i32" {
        Some(DirectCallScalarKind::I32)
    } else if ty.name == "i64" {
        Some(DirectCallScalarKind::I64)
    } else if ty.name == "f32" {
        Some(DirectCallScalarKind::F32)
    } else if ty.name == "f64" {
        Some(DirectCallScalarKind::F64)
    } else {
        None
    }
}

pub(super) fn is_scheduler_scalar_kind(kind: DirectCallScalarKind) -> bool {
    matches!(
        kind,
        DirectCallScalarKind::Bool
            | DirectCallScalarKind::I32
            | DirectCallScalarKind::I64
            | DirectCallScalarKind::F32
            | DirectCallScalarKind::F64
    )
}

pub(in crate::lowering) fn supports_direct_call_signature(function: &NirFunction) -> bool {
    direct_call_signature_kind(function)
        .is_some_and(|kind| kind != DirectCallScalarKind::OwnedExternalBuffer)
}

pub(super) fn direct_call_signature_kind(function: &NirFunction) -> Option<DirectCallScalarKind> {
    let return_kind = direct_call_return_kind(function)?;
    for param in &function.params {
        direct_call_scalar_kind(&param.ty)?;
    }
    Some(return_kind)
}

pub(super) fn direct_call_return_kind(function: &NirFunction) -> Option<DirectCallScalarKind> {
    if function
        .return_type
        .as_ref()
        .is_some_and(NirTypeRef::is_mutex_permit_family)
    {
        return None;
    }
    let return_type = function.return_type.as_ref()?;
    let return_kind = if is_owned_external_buffer_type(return_type) {
        DirectCallScalarKind::OwnedExternalBuffer
    } else {
        direct_call_scalar_kind(return_type)?
    };
    if matches!(
        return_kind,
        DirectCallScalarKind::BorrowedBuffer | DirectCallScalarKind::TraversalPointer
    ) {
        return None;
    }
    Some(return_kind)
}

// A private place binding exposes a call previously nested in store_at.
// Only a straight-line return of the same borrowed parameter (or its
// local alias) can stay inline. An actual producer still needs a transfer.
fn forwards_buffer_param(function: &NirFunction) -> bool {
    let [prefix @ .., NirStmt::Return(Some(NirExpr::Var(result)))] = function.body.as_slice()
    else {
        return false;
    };
    let mut aliases = function
        .params
        .iter()
        .filter(|p| is_owned_external_buffer_type(&p.ty))
        .map(|p| p.name.as_str())
        .collect::<BTreeSet<_>>();
    if aliases.is_empty() {
        return false;
    }
    for stmt in prefix {
        let value = match stmt {
            NirStmt::Let { name, value, .. } | NirStmt::Const { name, value, .. } => {
                if aliases.contains(name.as_str()) {
                    return false;
                }
                if matches!(value, NirExpr::Var(source) if aliases.contains(source.as_str())) {
                    aliases.insert(name);
                    continue;
                }
                value
            }
            NirStmt::Expr(value) | NirStmt::Print(value) => value,
            _ => return false,
        };
        if !only_borrows_buffers(value, &aliases) {
            return false;
        }
    }
    aliases.contains(result.as_str())
}

// Reads and writes do not transfer the receiver. Still check every index
// and value: an alias passed to free, move, or another call is not proven safe.
fn only_borrows_buffers(expr: &NirExpr, aliases: &BTreeSet<&str>) -> bool {
    let mut pending = vec![expr];
    while let Some(expr) = pending.pop() {
        match expr {
            NirExpr::Var(name) if aliases.contains(name.as_str()) => return false,
            NirExpr::BufferLen(buffer) if matches!(&**buffer, NirExpr::Var(_)) => {}
            NirExpr::LoadAt { buffer, index } if matches!(&**buffer, NirExpr::Var(_)) => {
                pending.push(index);
            }
            NirExpr::StoreAt {
                buffer,
                index,
                value,
            } if matches!(&**buffer, NirExpr::Var(_)) => {
                pending.push(index);
                pending.push(value);
            }
            _ => crate::nir_walk::walk_child_exprs(expr, &mut |child| pending.push(child)),
        }
    }
    true
}

pub(in crate::lowering) fn collect_owned_external_buffer_return_helpers(
    module: &NirModule,
) -> BTreeSet<String> {
    let eligible = module
        .functions
        .iter()
        .filter(|function| !function.is_async)
        .filter(|function| {
            direct_call_signature_kind(function) == Some(DirectCallScalarKind::OwnedExternalBuffer)
        })
        .map(|function| function.name.as_str())
        .collect::<BTreeSet<_>>();
    let Some(main) = module
        .functions
        .iter()
        .find(|function| function.name == "main")
    else {
        return BTreeSet::new();
    };
    let mut roots = BTreeSet::new();
    for stmt in &main.body {
        if let NirStmt::Let {
            name,
            value: NirExpr::Call { callee, args },
            ..
        } = stmt
        {
            if crate::frontend::is_update_receiver(name)
                && eligible.contains(callee.as_str())
                && module
                    .functions
                    .iter()
                    .any(|f| f.name == *callee && forwards_buffer_param(f))
            {
                for arg in args {
                    super::expr_collect_called_functions(arg, &eligible, &mut roots);
                }
                continue;
            }
        }
        super::stmt_collect_called_functions(main, stmt, &eligible, &mut roots);
    }
    let mut selected = roots.clone();
    for root in roots {
        let Some(function) = module
            .functions
            .iter()
            .find(|function| function.name == root)
        else {
            continue;
        };
        selected.extend(super::function_called_functions(
            function,
            &function.body,
            &eligible,
        ));
    }
    selected
}

pub(in crate::lowering) fn owned_external_buffer_helper_lowering_order(
    module: &NirModule,
    selected: &BTreeSet<String>,
) -> Result<Vec<String>, String> {
    let eligible = selected.iter().map(String::as_str).collect::<BTreeSet<_>>();
    let dependencies = module
        .functions
        .iter()
        .filter(|function| selected.contains(&function.name))
        .map(|function| {
            (
                function.name.clone(),
                super::function_called_functions(function, &function.body, &eligible),
            )
        })
        .collect::<BTreeMap<_, _>>();
    let mut pending = selected.clone();
    let mut order = Vec::with_capacity(selected.len());
    while !pending.is_empty() {
        let Some(next) = pending
            .iter()
            .find(|name| {
                dependencies
                    .get(name.as_str())
                    .is_none_or(|called| called.iter().all(|callee| !pending.contains(callee)))
            })
            .cloned()
        else {
            return Err(
                "recursive owned-buffer helper transfers remain closed during bootstrap lowering"
                    .to_owned(),
            );
        };
        pending.remove(&next);
        order.push(next);
    }
    Ok(order)
}

pub(super) fn owned_external_buffer_metadata_for_node(
    yir: &YirModule,
    node_name: &str,
) -> Result<Vec<String>, String> {
    let node = yir
        .nodes
        .iter()
        .find(|node| node.name == node_name)
        .ok_or_else(|| format!("owned external buffer return references missing `{node_name}`"))?;
    let (abi, destructor, destructor_hash) = match (
        node.op.module.as_str(),
        node.op.instruction.as_str(),
    ) {
        ("cpu", "extern_call_owned_buffer") => {
            let contract = yir_core::ffi::parse_owned_buffer_return_contract(&node.op.args)
                .map_err(|error| {
                    format!("owned external buffer helper has invalid authority: {error}")
                })?;
            (
                contract.abi,
                contract.destructor_symbol,
                contract.destructor_signature_hash,
            )
        }
        ("cpu", "call_owned_external_buffer") => {
            let contract = yir_core::ffi::parse_owned_buffer_function_transfer_contract(
                node.op.args.get(1..).unwrap_or_default(),
            )
            .map_err(|error| {
                format!("owned external buffer helper call has invalid authority: {error}")
            })?;
            (
                contract.abi,
                contract.destructor_symbol,
                contract.destructor_signature_hash,
            )
        }
        _ => {
            return Err(format!(
                "owned external buffer helper must return one registered producer or helper transfer, found `{}.{}`",
                node.op.module, node.op.instruction
            ));
        }
    };
    Ok(
        yir_core::ffi::owned_buffer_function_transfer_metadata(abi, destructor, destructor_hash)
            .into_iter()
            .collect(),
    )
}

pub(super) fn owned_external_buffer_metadata_for_helper(
    yir: &YirModule,
    function_name: &str,
) -> Result<Vec<String>, String> {
    let function = yir
        .functions
        .iter()
        .find(|function| function.name == function_name)
        .ok_or_else(|| format!("owned external buffer helper `{function_name}` is unavailable"))?;
    let result = function
        .result
        .as_ref()
        .ok_or_else(|| format!("owned external buffer helper `{function_name}` has no result"))?;
    let node = yir
        .nodes
        .iter()
        .find(|node| node.name == result.node)
        .ok_or_else(|| {
            format!("owned external buffer helper `{function_name}` result is missing")
        })?;
    if node.op.module != "cpu" || node.op.instruction != "return_owned_external_buffer" {
        return Err(format!(
            "owned external buffer helper `{function_name}` lacks its registered return transfer"
        ));
    }
    let contract = yir_core::ffi::parse_owned_buffer_function_transfer_contract(&node.op.args[1..])
        .map_err(|error| {
            format!("owned external buffer helper `{function_name}` has invalid transfer: {error}")
        })?;
    if !contract.inputs.is_empty() {
        return Err(format!(
            "owned external buffer helper `{function_name}` return transfer has trailing inputs"
        ));
    }
    Ok(node.op.args[1..].to_vec())
}

fn is_owned_external_buffer_type(ty: &NirTypeRef) -> bool {
    ty.is_ref && !ty.is_optional && ty.generic_args.is_empty() && ty.name == "Buffer"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_captured_borrowed_parameter_skips_owned_transfer() {
        let source = include_str!("../../../../../scripts/bootstrap/fixtures/assignment_places.ns");
        let parse = |input: &str| crate::frontend::parse_nuis_module(input).unwrap();
        let requires_transfer = |input: &str| {
            collect_owned_external_buffer_return_helpers(&parse(input)).contains("base")
        };
        assert!(!requires_transfer(source));
        for prefix in [
            "let alias = buf; return alias;",
            "print(buf[0]); return buf;",
        ] {
            assert!(
                !requires_transfer(&source.replace("return buf;", prefix)),
                "{prefix}"
            );
        }
        assert!(requires_transfer(&source.replace(
            "base(buf)[slot()]",
            "let alias = base(buf); alias[slot()]"
        )));
        for replacement in [
            "free(buf); return buf;",
            "let alias = buf; free(alias); return buf;",
            "let alias = buf; free(buf); return alias;",
            "let alias = alloc_buffer(2, 0); return alias;",
            "if false { return buf; } return buf;",
            "return alloc_buffer(6, 0);",
        ] {
            assert!(
                requires_transfer(&source.replace("return buf;", replacement)),
                "{replacement}"
            );
        }
    }
}
