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
            // Only an already catalogued predicate can supply a bool call.
            let simple = ready(condition)
                || matches!(condition, NirExpr::Call { args, .. } if args.iter().all(ready));
            simple
                && ty(condition) == Some(scalar_type("bool"))
                && matches!(then_body.as_slice(), [NirStmt::Return(Some(value))] if selected(value))
                && else_body.is_empty()
        })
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
