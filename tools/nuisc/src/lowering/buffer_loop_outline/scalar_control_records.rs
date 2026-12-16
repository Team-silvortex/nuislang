use super::*;
use crate::lowering::core_exprs::eager_logical_rhs as ready;

type Workers = BTreeMap<String, Vec<NirTypeRef>>;

// A checked worker may match a Result and fall outside the pure catalog.
// Record only signatures here. Calls must stay inside the selected arm.
pub(super) fn workers(
    module: &NirModule,
    checked: &BTreeSet<String>,
    layouts: &impl control_values::ValueLayouts,
) -> Workers {
    let mut workers = Workers::new();
    for function in &module.functions {
        let Some(input) = function.params.first() else {
            continue;
        };
        if !function.is_async
            && function.generic_params.is_empty()
            && function.where_bounds.is_empty()
            && checked.contains(&function.name)
            && function.return_type.as_ref() == Some(&input.ty)
            && layouts.fields(&input.ty.name).is_some()
            && function
                .params
                .iter()
                .all(|p| control_values::supported_type(&p.ty, layouts))
        {
            workers.insert(
                function.name.clone(),
                function.params.iter().map(|p| p.ty.clone()).collect(),
            );
        }
    }
    workers
}

// Validate every binding and every exit before asking the existing control
// builder to move work. No helper receives an unevaluated initializer.
pub(super) fn admitted(
    function: &NirFunction,
    workers: &Workers,
    catalog: &ScalarHelpers,
    layouts: &impl control_values::ValueLayouts,
) -> bool {
    let Some(result) = &function.return_type else {
        return false;
    };
    let Some((NirStmt::Return(Some(tail)), body)) = function.body.split_last() else {
        return false;
    };
    let prefix_len = body
        .iter()
        .take_while(|s| matches!(s, NirStmt::Let { .. }))
        .count();
    let (prefix, guards) = body.split_at(prefix_len);
    // Charge both statements in each guard to the conditional return budget.
    if guards.is_empty()
        || prefix.len() + 2 * guards.len() + 1 > 32
        || function.is_async
        || !function.generic_params.is_empty()
        || !function.where_bounds.is_empty()
        || !control_values::supported_type(result, layouts)
        || layouts.fields(&result.name).is_none()
        || !function
            .params
            .iter()
            .all(|p| control_values::supported_type(&p.ty, layouts))
    {
        return false;
    }
    let mut scope = function
        .params
        .iter()
        .map(|p| (p.name.clone(), p.ty.clone()))
        .collect::<Scope>();
    for binding in prefix {
        let NirStmt::Let {
            name,
            ty: Some(ty),
            value,
        } = binding
        else {
            return false;
        };
        // Unconditional arithmetic remains in the prefix, including div/rem.
        if ty != &scalar_type("i64")
            || !integer_tree(value)
            || control_values::value_type(value, &scope, catalog, layouts).as_ref() != Some(ty)
            || scope.insert(name.clone(), ty.clone()).is_some()
        {
            return false;
        }
    }
    let ty = |expr: &NirExpr| control_values::value_type(expr, &scope, catalog, layouts);
    let worker = |value: &NirExpr, expected: &NirTypeRef| {
        let NirExpr::Call { callee, args } = value else {
            return false;
        };
        let Some(params) = workers.get(callee) else {
            return false;
        };
        params.first() == Some(expected)
            && params.len() == args.len()
            && args
                .iter()
                .zip(params)
                .all(|(arg, p)| ready(arg) && ty(arg).as_ref() == Some(p))
    };
    let selected = |expr: &NirExpr| {
        if worker(expr, result) {
            return true;
        }
        let NirExpr::StructLiteral {
            type_name,
            type_args,
            fields,
        } = expr
        else {
            return false;
        };
        // At most one opaque field call. All siblings must already be total.
        let Some(layout) = layouts.fields(&result.name) else {
            return false;
        };
        let mut calls = 0;
        type_name == &result.name
            && type_args.is_empty()
            && layout.len() == fields.len()
            && fields
                .iter()
                .zip(layout)
                .all(|((name, value), (field, expected))| {
                    if name != field {
                        return false;
                    }
                    if worker(value, &expected) {
                        calls += 1;
                        true
                    } else {
                        ready(value) && ty(value) == Some(expected)
                    }
                })
            && calls == 1
    };
    let fallback = match tail {
        NirExpr::Var(_) => ty(tail).as_ref() == Some(result),
        NirExpr::StructLiteral { fields, .. } => {
            fields.iter().all(|(_, value)| ready(value)) && ty(tail).as_ref() == Some(result)
        }
        _ => worker(tail, result),
    };
    fallback
        && guards.iter().all(|stmt| {
            let NirStmt::If {
                condition,
                then_body,
                else_body,
            } = stmt
            else {
                return false;
            };
            predicate(condition, &scope, catalog, layouts)
                && matches!(then_body.as_slice(), [NirStmt::Return(Some(value))] if selected(value))
                && else_body.is_empty()
        })
}

// A logical tree can already be a guarded call by this point. Require
// ready arguments and look up its exact bool type in the value catalog.
fn predicate(
    condition: &NirExpr,
    scope: &Scope,
    catalog: &ScalarHelpers,
    layouts: &impl control_values::ValueLayouts,
) -> bool {
    (ready(condition) || matches!(condition, NirExpr::Call { args, .. } if args.iter().all(ready)))
        && control_values::value_type(condition, scope, catalog, layouts)
            == Some(scalar_type("bool"))
}

fn integer_tree(value: &NirExpr) -> bool {
    let mut pending = vec![value];
    let mut visited = 0;
    while let Some(expr) = pending.pop() {
        visited += 1;
        if visited > 4096 {
            return false;
        }
        match expr {
            NirExpr::Binary {
                op:
                    NirBinaryOp::Add
                    | NirBinaryOp::Sub
                    | NirBinaryOp::Mul
                    | NirBinaryOp::Div
                    | NirBinaryOp::Rem,
                lhs,
                rhs,
            } => pending.extend([lhs.as_ref(), rhs.as_ref()]),
            _ if ready(expr) => {}
            _ => return false,
        }
    }
    true
}

// Keep earlier exits and local decoding in the caller. Move only the
// selected worker(input, integer, ...) or worker(saved_record) call.
pub(super) fn selected_calls(
    function: &NirFunction,
    workers: &Workers,
    catalog: &ScalarHelpers,
    layouts: &impl control_values::ValueLayouts,
) -> Option<BTreeSet<usize>> {
    let params = workers.get(&function.name)?;
    let input = function.params.first()?;
    let (NirStmt::Return(Some(_)), prefix) = function.body.split_last()? else {
        return None;
    };
    let mut scope = function
        .params
        .iter()
        .map(|p| (p.name.clone(), p.ty.clone()))
        .collect::<Scope>();
    let mut sites = BTreeSet::new();
    let mut saved = BTreeSet::new();
    let mut cost = 1;
    for (index, stmt) in prefix.iter().enumerate() {
        if let NirStmt::Let {
            name,
            ty: Some(ty),
            value,
        } = stmt
        {
            if ty == &input.ty {
                // The initializer can trap. Keep it at its original site
                // and let the branch capture only the resulting value.
                let NirExpr::Call { callee, args } = value else {
                    return None;
                };
                if catalog.get(callee)?.may_loop
                    || !args.iter().all(ready)
                    || control_values::value_type(value, &scope, catalog, layouts).as_ref()
                        != Some(ty)
                {
                    return None;
                }
                saved.insert(name.clone());
            } else if *ty != scalar_type("i64") {
                return None;
            }
            if scope.insert(name.clone(), ty.clone()).is_some() {
                return None;
            }
            cost += 1;
            continue;
        }
        let NirStmt::If {
            condition,
            then_body,
            else_body,
        } = stmt
        else {
            return None;
        };
        let [NirStmt::Return(Some(exit))] = then_body.as_slice() else {
            return None;
        };
        if !else_body.is_empty() {
            return None;
        }
        let NirExpr::Call { callee, args } = exit else {
            continue;
        };
        let Some(signature) = workers.get(callee) else {
            continue;
        };
        let Some(NirExpr::Var(first)) = args.first() else {
            return None;
        };
        let valid_input = if args.len() == 1 {
            saved.contains(first)
        } else {
            first == &input.name
        };
        let ty = |value| control_values::value_type(value, &scope, catalog, layouts);
        if !valid_input
            || !predicate(condition, &scope, catalog, layouts)
            || signature.len() != args.len()
            || signature.first() != params.first()
            || !args[1..].iter().zip(&signature[1..]).all(|(arg, param)| {
                param == &scalar_type("i64")
                    && integer_argument(arg, catalog)
                    && ty(arg).as_ref() == Some(param)
            })
        {
            return None;
        }
        sites.insert(index);
        cost += 2;
    }
    // Only the selected calls are outlined. No suffix or unselected exit
    // is copied, and the same 32-statement bound applies to the plan.
    (!sites.is_empty() && cost <= 32).then_some(sites)
}

fn scalar_call(value: &NirExpr, catalog: &ScalarHelpers) -> bool {
    matches!(value, NirExpr::Call {callee,args}
        if matches!(args.as_slice(),[arg] if ready(arg))
            && catalog.get(callee).is_some_and(|helper| !helper.may_loop))
}

fn integer_argument(value: &NirExpr, catalog: &ScalarHelpers) -> bool {
    ready(value)
        || scalar_call(value, catalog)
        || matches!(value,
        NirExpr::Binary {op: NirBinaryOp::Add | NirBinaryOp::Sub | NirBinaryOp::Mul,lhs,rhs }
            if (ready(lhs) && scalar_call(rhs,catalog)) || (scalar_call(lhs,catalog) && ready(rhs)))
}

// A checked, pure record read can follow an opaque decoder. Its result
// may be scaled and offset by ready integers. Only the read and its
// arithmetic move into the branch, never the decoder or earlier exits.
pub(super) fn selected_reads(
    function: &NirFunction,
    checked: &BTreeSet<String>,
    catalog: &ScalarHelpers,
    layouts: &impl control_values::ValueLayouts,
) -> Option<BTreeSet<usize>> {
    if function.return_type.as_ref() != Some(&scalar_type("i64"))
        || !checked.contains(&function.name)
        || function.is_async
        || !function.generic_params.is_empty()
        || !function.where_bounds.is_empty()
        || !function
            .params
            .iter()
            .all(|p| control_values::supported_type(&p.ty, layouts))
    {
        return None;
    }
    let (NirStmt::Return(Some(NirExpr::Int(_))), prefix) = function.body.split_last()? else {
        return None;
    };
    let mut scope = function
        .params
        .iter()
        .map(|p| (p.name.clone(), p.ty.clone()))
        .collect::<Scope>();
    let mut saved = BTreeSet::new();
    let mut sites = BTreeSet::new();
    let mut cost = 1;
    for (index, stmt) in prefix.iter().enumerate() {
        if let NirStmt::Let {
            name,
            ty: Some(ty),
            value: NirExpr::Call { args, .. },
        } = stmt
        {
            if !control_values::supported_type(ty, layouts)
                || layouts.fields(&ty.name).is_none()
                || !args.iter().all(ready)
                || scope.insert(name.clone(), ty.clone()).is_some()
            {
                return None;
            }
            saved.insert(name);
            cost += 1;
            continue;
        }
        let NirStmt::If {
            condition,
            then_body,
            else_body,
        } = stmt
        else {
            return None;
        };
        let [NirStmt::Return(Some(value))] = then_body.as_slice() else {
            return None;
        };
        if !else_body.is_empty() {
            return None;
        }
        cost += 2;
        if !speculation::block_has_checked_arithmetic(then_body, checked) {
            continue;
        }
        let mut read = value;
        for _ in 0..2 {
            let NirExpr::Binary {
                op: NirBinaryOp::Add | NirBinaryOp::Sub | NirBinaryOp::Mul,
                lhs,
                rhs,
            } = read
            else {
                break;
            };
            read = if ready(rhs) {
                lhs
            } else if ready(lhs) {
                rhs
            } else {
                return None;
            };
        }
        let NirExpr::Call { callee, args } = read else {
            return None;
        };
        if !matches!(args.as_slice(), [NirExpr::Var(name)] if saved.contains(name))
            || !checked.contains(callee)
            || catalog.get(callee)?.may_loop
            || !predicate(condition, &scope, catalog, layouts)
            || control_values::value_type(value, &scope, catalog, layouts)
                != Some(scalar_type("i64"))
        {
            return None;
        }
        sites.insert(index);
    }
    (!sites.is_empty() && cost <= 32).then_some(sites)
}
