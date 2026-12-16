use super::*;
use branches::{collect_bindings, fresh_name};

// Forward a ready input only in the private, unselected case. The saved
// predicate controls the outer return, independently of the Result tag.
fn pass_through(result: &NirTypeRef, input: &NirParam) -> NirExpr {
    NirExpr::StructLiteral {
        type_name: format!("{}.Ok", result.name),
        type_args: result.generic_args.clone(),
        fields: vec![("value".into(), NirExpr::Var(input.name.clone()))],
    }
}

fn result_type(ty: &NirTypeRef, input: &NirTypeRef) -> bool {
    !ty.is_optional
        && !ty.is_ref
        && ty.name.rsplit('.').next() == Some("Result")
        && matches!(ty.generic_args.as_slice(),[ok,err] if ok==input && *err==scalar_type("i64"))
}

fn inactive(gate: &str) -> NirExpr {
    NirExpr::Binary {
        op: NirBinaryOp::Eq,
        lhs: Box::new(NirExpr::Var(gate.into())),
        rhs: Box::new(NirExpr::Bool(false)),
    }
}

// An inactive helper returns its unmodified input in the success variant.
// No other expression can be evaluated to prepare this private default.
fn identity<'a>(
    function: &'a NirFunction,
    condition: &NirExpr,
    value: &NirExpr,
) -> Option<&'a NirTypeRef> {
    let [gate, input, scalar] = function.params.as_slice() else {
        return None;
    };
    let result = function.return_type.as_ref()?;
    (function.visibility == NirVisibility::Private
        && !function.is_async
        && function.generic_params.is_empty()
        && function.where_bounds.is_empty()
        && gate.ty == scalar_type("bool")
        && scalar.ty == scalar_type("i64")
        && result_type(result, &input.ty)
        && *condition == inactive(&gate.name)
        && *value == pass_through(result, input))
    .then_some(&input.ty)
}

pub(in crate::lowering) fn verified_seed(
    function: &NirFunction,
    condition: &NirExpr,
    value: &NirExpr,
    state: &LoweringState<'_>,
) -> bool {
    let Some(input) = identity(function, condition, value) else {
        return false;
    };
    state.struct_defs.contains_key(input.name.as_str())
        && scalar_record_shape::Shape::from_definitions(input, &state.struct_defs).is_some()
        && function_owned_struct_layout(function, state)
            .is_some_and(|layout| owned_layout_is_variant_union(&layout))
}

pub(super) fn outline(
    module: &mut NirModule,
    checked: &BTreeSet<String>,
    layouts: &impl control_values::ValueLayouts,
    names: &mut BTreeSet<String>,
    helpers: &mut Vec<NirFunction>,
    guarded: &mut BTreeSet<String>,
) {
    let mut workers = BTreeMap::new();
    for f in &module.functions {
        let ([input, scalar], Some(result)) = (f.params.as_slice(), f.return_type.as_ref()) else {
            continue;
        };
        if !f.is_async
            && f.generic_params.is_empty()
            && f.where_bounds.is_empty()
            && scalar.ty == scalar_type("i64")
            && result_type(result, &input.ty)
            && control_values::supported_type(&input.ty, layouts)
            && layouts.fields(&input.ty.name).is_some()
        {
            workers.insert(f.name.clone(), result.clone());
        }
    }
    for f in &mut module.functions {
        let Some(result) = workers.get(&f.name) else {
            continue;
        };
        if guarded.contains(&f.name) || !checked.contains(&f.name) {
            continue;
        }
        let input = &f.params[0];
        let mut bindings = f.params.iter().map(|p| p.name.clone()).collect();
        collect_bindings(&f.body, &mut bindings);
        let mut body = Vec::new();
        let mut source = std::mem::take(&mut f.body).into_iter();
        // Independent prefix bindings stay in the caller. Stop at any
        // rebinding or continuing branch that might change the captures.
        while let Some(stmt) = source.next() {
            if matches!(&stmt, NirStmt::Let { name, .. }
                if f.params.iter().all(|p| &p.name != name))
            {
                body.push(stmt);
                continue;
            }
            let NirStmt::If {
                condition,
                then_body,
                else_body,
            } = stmt
            else {
                body.push(stmt);
                break;
            };
            let terminal =
                else_body.is_empty() && matches!(then_body.last(), Some(NirStmt::Return(Some(_))));
            if !terminal
                || !core_exprs::eager_logical_rhs(&condition)
                || !speculation::block_has_checked_arithmetic(&then_body, checked)
                || !try_chain(&then_body, &f.params, result, &workers, layouts)
            {
                body.push(NirStmt::If {
                    condition,
                    then_body,
                    else_body,
                });
                if !terminal {
                    break;
                }
                continue;
            }
            let gate = fresh_name("__nuis_result_gate", &mut bindings);
            let saved = fresh_name("__nuis_result_value", &mut bindings);
            let name = fresh_name("__nuis_result_arm", names);
            let mut params = vec![NirParam {
                name: gate.clone(),
                ty: scalar_type("bool"),
            }];
            params.extend(f.params.clone());
            let mut arm = vec![NirStmt::If {
                condition: inactive(&gate),
                then_body: vec![NirStmt::Return(Some(pass_through(result, input)))],
                else_body: vec![],
            }];
            // Keep the entire checked sequence, including every error exit.
            arm.extend(then_body);
            let args = params
                .iter()
                .map(|p| NirExpr::Var(p.name.clone()))
                .collect();
            let mut branch = helper(name.clone(), params, arm);
            branch.return_type = Some(result.clone());
            guarded.insert(name.clone());
            helpers.push(branch);
            body.extend([
                NirStmt::Let {
                    name: gate.clone(),
                    ty: Some(scalar_type("bool")),
                    value: condition,
                },
                NirStmt::Let {
                    name: saved.clone(),
                    ty: Some(result.clone()),
                    value: NirExpr::Call { callee: name, args },
                },
                NirStmt::If {
                    condition: NirExpr::Var(gate),
                    then_body: vec![NirStmt::Return(Some(NirExpr::Var(saved)))],
                    else_body: vec![],
                },
            ]);
        }
        body.extend(source);
        f.body = body;
    }
}

// A checked byte expression stays inside its original arm. Only its
// scalar parameter and literals may occur in the expression.
fn byte(value: &NirExpr, scalar: &str) -> bool {
    let mut pending = vec![value];
    let mut visited = 0;
    while let Some(expr) = pending.pop() {
        visited += 1;
        if visited > 4096 {
            return false;
        }
        match expr {
            NirExpr::Int(_) => {}
            NirExpr::Var(name) if name == scalar => {}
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
            _ => return false,
        }
    }
    true
}

// Validate captures again from just the two parameters. Earlier local
// bindings in the caller cannot be read in the extracted arm.
fn try_chain(
    body: &[NirStmt],
    params: &[NirParam],
    result: &NirTypeRef,
    workers: &BTreeMap<String, NirTypeRef>,
    layouts: &impl control_values::ValueLayouts,
) -> bool {
    let Some((NirStmt::Return(Some(exit)), steps)) = body.split_last() else {
        return false;
    };
    if steps.len() % 2 != 0 || steps.len() / 2 * 6 + 1 > 32 {
        return false;
    }
    let [input, scalar] = params else {
        return false;
    };
    let mut scope: Scope = params
        .iter()
        .map(|p| (p.name.clone(), p.ty.clone()))
        .collect();
    let worker = |expr: &NirExpr, scope: &Scope| {
        let NirExpr::Call { callee, args } = expr else {
            return false;
        };
        workers.get(callee) == Some(result)
            && matches!(args.as_slice(), [NirExpr::Var(name), value]
                if scope.get(name) == Some(&input.ty) && byte(value, &scalar.name))
    };
    for pair in steps.chunks_exact(2) {
        let [binding @ NirStmt::Let { value, .. }, branch @ NirStmt::If { else_body, .. }] = pair
        else {
            return false;
        };
        let [_, NirStmt::Let {
            name, ty: Some(ty), ..
        }] = else_body.as_slice()
        else {
            return false;
        };
        if record_try::forwarded(result, binding, branch).is_none()
            || !worker(value, &scope)
            || ty != &input.ty
            || scope.insert(name.clone(), ty.clone()).is_some()
        {
            return false;
        }
    }
    if worker(exit, &scope) {
        return true;
    }
    let NirExpr::StructLiteral {
        type_name,
        type_args,
        fields,
    } = exit
    else {
        return false;
    };
    let [(key, payload)] = fields.as_slice() else {
        return false;
    };
    !steps.is_empty()
        && type_name.strip_suffix(".Ok") == Some(result.name.as_str())
        && *type_args == result.generic_args
        && key == "value"
        && match payload {
            NirExpr::StructLiteral { fields, .. } => fields
                .iter()
                .all(|(_, field)| core_exprs::eager_logical_rhs(field)),
            NirExpr::Var(_) => true,
            _ => false,
        }
        && control_values::value_type(payload, &scope, &ScalarHelpers::new(), layouts).as_ref()
            == Some(&input.ty)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checked_result_seed_requires_the_exact_inactive_input() {
        let module = crate::frontend::parse_nuis_module(
            r#"
            mod cpu Main {
              struct Text { n: i64 }
              enum Result<T, E> { Ok(T), Err(E) }
              fn arm(active: bool, text: Text, byte: i64) -> Result<Text, i64> {
                if active == false { return Result.Ok(text); }
                return Result.Err(3);
              }
              fn main() -> i64 { return 0; }
            }
        "#,
        )
        .unwrap();
        let f = module.functions.iter().find(|f| f.name == "arm").unwrap();
        let NirStmt::If {
            condition,
            then_body,
            ..
        } = &f.body[0]
        else {
            panic!()
        };
        let NirStmt::Return(Some(seed)) = &then_body[0] else {
            panic!()
        };
        assert!(identity(f, condition, seed).is_some());
        assert!(identity(f, &inactive("other"), seed).is_none());
        assert!(identity(f, &NirExpr::Var("active".into()), seed).is_none());
        for change in [
            "tag",
            "type",
            "variable",
            "call",
            "field",
            "public",
            "signature",
        ] {
            let mut f = f.clone();
            let mut value = seed.clone();
            let NirExpr::StructLiteral {
                type_name,
                type_args,
                fields,
            } = &mut value
            else {
                panic!()
            };
            match change {
                "tag" => *type_name = "Result.Err".into(),
                "type" => type_args.clear(),
                "variable" => fields[0].1 = NirExpr::Var("alias".into()),
                "call" => {
                    fields[0].1 = NirExpr::Call {
                        callee: "work".into(),
                        args: vec![],
                    }
                }
                "field" => {
                    fields[0].1 = NirExpr::FieldAccess {
                        base: Box::new(NirExpr::Var("text".into())),
                        field: "n".into(),
                    }
                }
                "public" => f.visibility = NirVisibility::Public,
                "signature" => f.params[1].ty = scalar_type("Other"),
                _ => unreachable!(),
            }
            assert!(identity(&f, condition, &value).is_none(), "{change}");
        }
    }
}
