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

// A schema identifier can be spelled as a nullary literal function. Check
// the complete callee and leave the call in the guarded argument list.
fn literal_integer_call(value: &NirExpr, state: &LoweringState<'_>) -> bool {
    let NirExpr::Call { callee, args } = value else {
        return false;
    };
    let Some(function) = state.function_map.get(callee.as_str()) else {
        return false;
    };
    args.is_empty()
        && function.params.is_empty()
        && function.generic_params.is_empty()
        && function.where_bounds.is_empty()
        && function.annotations.is_empty()
        && !function.is_async
        && function.return_type.as_ref().is_some_and(|ty| {
            !ty.is_optional
                && !ty.is_ref
                && ty.generic_args.is_empty()
                && ty.scalar_kind() == Some(NirScalarKind::I64)
        })
        && matches!(
            function.body.as_slice(),
            [NirStmt::Return(Some(NirExpr::Int(_)))]
        )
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
                // The status can be compared with an already available
                // record field. A call or checked projection is not ready.
                NirExpr::FieldAccess { .. } if tagged && core_exprs::eager_logical_rhs(rhs) => {
                    NirScalarKind::I64
                }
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
    {
        return None;
    }
    if tagged
        && expected == NirScalarKind::Bool
        && args.iter().all(core_exprs::eager_logical_rhs)
        && matches!(function.params.as_slice(), [p] if !p.ty.is_optional && p.ty.scalar_kind() == Some(NirScalarKind::I64))
        && matches!(function.body.as_slice(), [NirStmt::Return(Some(value))] if core_exprs::eager_logical_rhs(value))
    {
        return Some(Test::ScalarCheck);
    }
    (state.direct_call_functions.contains(callee)
        && args.iter().all(|arg| {
            core_exprs::eager_logical_rhs(arg) || (tagged && literal_integer_call(arg, state))
        })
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

#[cfg(test)]
mod tests {
    #[test]
    fn checked_registry_argument_keeps_the_second_read_lazy() {
        let template = r#"
            mod cpu Main {
              struct Store { width: i64 }
              enum Option<T> { Some(T), None }
              enum Result<T, E> { Ok(T), Err(E) }
              fn schema() -> i64 { return 103; }
              fn read(value: Store) -> Option<i64> {
                if value.width < 0 { return Option.None; }
                return Option.Some(12 / value.width);
              }
              fn valid(value: Store, code: i64) -> bool {
                print(code);
                match read(value) {
                  Option.Some(number) => { return number == 4; }
                  Option.None => { return false; }
                }
              }
              fn store(value: Store, registry: Store) -> Result<Store, i64> {
                if valid(value, 1) == false || valid(registry, schema()) == false {
                  return Result.Err(3);
                }
                return Result.Ok(value);
              }
              fn main() -> i64 {
                match store(Store { width: WIDTH }, Store { width: REG }) {
                  Result.Ok(value) => { return value.width + 10; }
                  Result.Err(code) => { return code; }
                }
              }
            }
        "#;
        for (width, registry, expected, codes) in [
            (2, 0, Some(3), vec!["1"]),
            (3, 3, Some(13), vec!["1", "103"]),
            (3, 2, Some(3), vec!["1", "103"]),
            (3, 0, None, vec![]),
        ] {
            let source = template
                .replace("WIDTH", &width.to_string())
                .replace("REG", &registry.to_string());
            let yir = crate::pipeline::compile_source(&source).unwrap().yir;
            let trace = yir_exec::execute_module(&yir);
            if let Some(expected) = expected {
                let trace = trace.unwrap();
                let entry = yir.functions.iter().find(|f| f.name == "main").unwrap();
                let result = entry.result.as_ref().unwrap();
                assert_eq!(trace.values[&result.node], yir_core::Value::Int(expected));
                let emitted = trace
                    .events
                    .iter()
                    .filter(|e| e.contains("cpu.print"))
                    .map(|e| e.rsplit_once(' ').unwrap().1)
                    .collect::<Vec<_>>();
                assert_eq!(emitted, codes);
            } else {
                let error = trace.err().expect("the selected registry divides by zero");
                assert!(error.contains("by zero"), "{error}");
            }
        }
        for body in ["print(2); return 103;", "return 3 / 0;"] {
            let source = template
                .replace("WIDTH", "2")
                .replace("REG", "0")
                .replace("return 103;", body);
            let error = crate::pipeline::compile_source(&source)
                .err()
                .expect("nonliteral schema");
            assert!(
                error.contains("short-circuit RHS requires guarded lowering"),
                "{error}"
            );
        }
    }

    #[test]
    fn tagged_registration_errors_keep_integer_calls_and_field_comparisons_lazy() {
        let template = r#"
            mod cpu Main {
              struct Store { width: i64 }
              enum Result<T, E> { Ok(T), Err(E) }
              fn schema() -> i64 { return 103; }
              fn register(value: Store, tag: i64) -> Result<Store, i64> {
                if tag != 103 { return Result.Err(5); }
                if value.width < 0 { return Result.Ok(value); }
                return Result.Err(12 / value.width);
              }
              fn code(value: Store, tag: i64) -> i64 {
                print(value.width);
                match register(value, tag) {
                  Result.Ok(_) => { return -1; }
                  Result.Err(n) => { return n; }
                }
              }
              fn check(a: Store, b: Store) -> Result<i64, i64> {
                if CONDITION { return Result.Err(2); }
                return Result.Ok(13);
              }
              fn main() -> i64 {
                match check(Store { width: FIRST }, Store { width: SECOND }) {
                  Result.Ok(n) => { return n; }
                  Result.Err(error) => { return error; }
                }
              }
            }
        "#;
        let registration = "code(a, schema()) != 4 || code(b, schema()) != 3";
        let field = "a.width < 0 || code(b, 103) != a.width";
        for (condition, first, second, expected, counts) in [
            (registration, 2, 0, Some(2), vec!["2"]),
            (registration, 3, 4, Some(13), vec!["3", "4"]),
            (registration, 3, 0, None, vec![]),
            (field, -1, 0, Some(2), vec![]),
            (field, 3, 4, Some(13), vec!["4"]),
            (field, 1, 4, Some(2), vec!["4"]),
            (field, 1, 0, None, vec![]),
        ] {
            let source = template
                .replace("CONDITION", condition)
                .replace("FIRST", &first.to_string())
                .replace("SECOND", &second.to_string());
            let yir = crate::pipeline::compile_source(&source).unwrap().yir;
            let trace = yir_exec::execute_module(&yir);
            if let Some(expected) = expected {
                let trace = trace.unwrap();
                let entry = yir.functions.iter().find(|f| f.name == "main").unwrap();
                let result = entry.result.as_ref().unwrap();
                assert_eq!(trace.values[&result.node], yir_core::Value::Int(expected));
                let emitted = trace
                    .events
                    .iter()
                    .filter(|e| e.contains("cpu.print"))
                    .map(|e| e.rsplit_once(' ').unwrap().1)
                    .collect::<Vec<_>>();
                assert_eq!(emitted, counts);
            } else {
                let error = trace.err().expect("the active lookup must divide by zero");
                assert!(error.contains("by zero"), "{error}");
            }
        }
    }
}
