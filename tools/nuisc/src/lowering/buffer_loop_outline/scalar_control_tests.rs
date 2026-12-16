use super::*;
use crate::frontend::parse_nuis_module;

#[test]
fn checked_record_dispatch_runs_only_the_selected_opaque_helper() {
    let template = r#"
        mod cpu Main {
          struct BufferValue { code: i64 }
          enum Result<T, E> { Ok(T), Err(E) }
          fn push(b: BufferValue, byte: i64) -> Result<BufferValue, i64> {
            if byte < 0 { return Result.Err(1); }
            return Result.Ok(BufferValue { code: byte + 12 / b.code });
          }
          fn emit(b: BufferValue, byte: i64) -> BufferValue {
            match push(b, byte) {
              Result.Ok(next) => { return next; }
              Result.Err(_) => { return b; }
            }
          }
          fn word(b: BufferValue) -> BufferValue { print(1); return emit(b, 17); }
          fn number(b: BufferValue) -> BufferValue { print(2); return emit(b, 23); }
          fn prefix(b: BufferValue, kind: i64) -> BufferValue {
            if kind == 1 { return word(b); }
            if kind == 2 { return number(b); }
            return b;
          }
          fn main() -> i64 {
            let b: BufferValue = prefix(BufferValue { code: CODE }, KIND);
            return b.code + 4;
          }
        }
    "#;
    for (code, kind, expected, calls) in [
        (0, 3, Some(4), vec![]),
        (3, 1, Some(25), vec!["1"]),
        (3, 2, Some(31), vec!["2"]),
        (0, 1, None, vec![]),
        (0, 2, None, vec![]),
    ] {
        let source = template
            .replace("CODE", &code.to_string())
            .replace("KIND", &kind.to_string());
        let mut yir = crate::pipeline::compile_source(&source).unwrap().yir;
        let llvm = yir_lower_llvm::emit_module(&yir).unwrap();
        assert!(!llvm.contains("deferred lowering"), "{llvm}");
        for _ in 0..2 {
            let trace = yir_exec::execute_module(&yir);
            if let Some(expected) = expected {
                let trace = trace.unwrap();
                let entry = yir.functions.iter().find(|f| f.name == "main").unwrap();
                let result = entry.result.as_ref().unwrap();
                assert_eq!(trace.values[&result.node], yir_core::Value::Int(expected));
                // Local node values are removed on return. Observe the
                // worker itself so a discarded extra call fails the test.
                let executed = trace
                    .events
                    .iter()
                    .filter(|event| event.contains("cpu.print"))
                    .map(|event| event.rsplit_once(' ').unwrap().1)
                    .collect::<Vec<_>>();
                assert_eq!(executed, calls);
            } else {
                let error = trace.err().expect("selected division must fail");
                assert!(error.contains("by zero"), "{error}");
            }
            yir.nodes.reverse();
        }
    }
    let input = template.replace("CODE", "3").replace("KIND", "1");
    let guard = "if kind == 2 { return number(b); }";
    for rejected in [
        input.replace("number(b);", "number(word(b));"),
        input.replace("kind == 2", "12 / kind == 2"),
        input.replace(guard, &guard.repeat(15)),
    ] {
        let error = crate::pipeline::compile_source(&rejected)
            .err()
            .expect("the whole dispatch must match before generating any branches");
        assert!(error.contains("conditional fallible return"), "{error}");
    }
}

#[test]
fn guarded_record_fields_preserve_the_unconditional_decimal_prefix() {
    let template = r#"
        mod cpu Main {
          struct BufferValue { code: i64 }
          struct Decimal { output: BufferValue, remaining: i64, started: bool }
          enum Result<T, E> { Ok(T), Err(E) }
          fn push(b: BufferValue, byte: i64) -> Result<BufferValue, i64> {
            if byte < 0 { return Result.Err(1); }
            return Result.Ok(BufferValue { code: byte + 12 / b.code });
          }
          fn emit(b: BufferValue, byte: i64) -> BufferValue {
            print(byte);
            match push(b, byte) {
              Result.Ok(next) => { return next; }
              Result.Err(_) => { return b; }
            }
          }
          fn step(state: Decimal, divisor: i64, force: bool) -> Decimal {
            let digit: i64 = -(state.remaining / divisor);
            let remaining: i64 = state.remaining % divisor;
            if state.started || digit != 0 || force {
              return Decimal {
                output: emit(state.output, 48 + digit), remaining: remaining, started: true
              };
            }
            return Decimal { output: state.output, remaining: remaining, started: false };
          }
          fn main() -> i64 {
            let init: Decimal = Decimal {
              output: BufferValue { code: CODE }, remaining: NUMBER, started: false
            };
            let selected: Decimal = step(init, DIVISOR, FORCE);
            if selected.started { return selected.output.code - selected.remaining; }
            return 7 - selected.remaining;
          }
        }
    "#;
    for (code, number, divisor, force, result, bytes) in [
        (0, -3, 10, false, Some(10), vec![]),
        (3, -23, 10, false, Some(57), vec!["50"]),
        (3, -3, 10, true, Some(55), vec!["48"]),
        (0, -3, 10, true, None, vec![]),
        (3, -3, 0, false, None, vec![]),
    ] {
        let source = template
            .replace("CODE", &code.to_string())
            .replace("NUMBER", &number.to_string())
            .replace("DIVISOR", &divisor.to_string())
            .replace("FORCE", if force { "true" } else { "false" });
        let mut yir = crate::pipeline::compile_source(&source).unwrap().yir;
        let llvm = yir_lower_llvm::emit_module(&yir).unwrap();
        assert!(!llvm.contains("deferred lowering"), "{llvm}");
        for _ in 0..2 {
            let trace = yir_exec::execute_module(&yir);
            if let Some(expected) = result {
                let trace = trace.unwrap();
                let entry = yir.functions.iter().find(|f| f.name == "main").unwrap();
                let result = entry.result.as_ref().unwrap();
                assert_eq!(trace.values[&result.node], yir_core::Value::Int(expected));
                let emitted = trace
                    .events
                    .iter()
                    .filter(|event| event.contains("cpu.print"))
                    .map(|event| event.rsplit_once(' ').unwrap().1)
                    .collect::<Vec<_>>();
                assert_eq!(emitted, bytes);
            } else {
                let error = trace.err().expect("checked work must still run");
                assert!(error.contains("by zero"), "{error}");
            }
            yir.nodes.reverse();
            yir.edges.reverse();
            for function in &mut yir.functions {
                function.body_nodes.reverse();
            }
        }
    }
    let input = template
        .replace("CODE", "3")
        .replace("NUMBER", "-3")
        .replace("DIVISOR", "10")
        .replace("FORCE", "false");
    for rejected in [
        input.replace("48 + digit", "48 / digit"),
        input.replace(
            "remaining: remaining, started: true",
            "remaining: 1 / digit, started: true",
        ),
        input.replace("output: state.output,", "output: emit(state.output, 23),"),
    ] {
        let error = crate::pipeline::compile_source(&rejected)
            .err()
            .expect("only the single selected field call was proved");
        assert!(error.contains("conditional fallible return"), "{error}");
    }
}

#[test]
fn scalar_branch_inputs_keep_loop_effects_without_reading_exit_markers() {
    let body = [NirStmt::While {
        condition: NirExpr::Var("header".into()),
        body: vec![
            NirStmt::Expr(NirExpr::Call {
                callee: "helper".into(),
                args: vec![NirExpr::Var("state".into())],
            }),
            NirStmt::If {
                condition: NirExpr::Var("selected".into()),
                then_body: vec![NirStmt::Break],
                else_body: vec![NirStmt::Continue],
            },
        ],
    }];
    let mut inputs = BTreeSet::new();
    collect_inputs(&body, &mut inputs);
    assert_eq!(
        inputs,
        BTreeSet::from(["header".into(), "state".into(), "selected".into()])
    );
}

fn outlined(source: &str) -> (NirModule, Vec<NirFunction>, BTreeSet<String>) {
    let mut module = parse_nuis_module(source).unwrap();
    let layouts = control_values::layouts(&module);
    let catalog = scalar_helpers::collect_with_layouts(&module, &layouts);
    for function in &module.functions {
        assert!(catalog.contains_key(&function.name), "{}", function.name);
    }
    let retained = catalog.keys().cloned().collect();
    let mut names = module.functions.iter().map(|f| f.name.clone()).collect();
    let mut helpers = Vec::new();
    let mut guarded = BTreeSet::new();
    outline(
        &mut module,
        &retained,
        &mut names,
        &mut helpers,
        &mut guarded,
        &catalog,
        &layouts,
    );
    let mut normalized = module.clone();
    normalized.functions.extend(helpers.clone());
    crate::nir_verify::verify_nir_module(&normalized).unwrap();
    (module, helpers, guarded)
}

#[test]
fn ready_scalar_and_record_returns_need_no_private_branch_or_continuation() {
    let (_, helpers, guarded) = outlined("mod cpu Main {
        struct Pair { a: i64, b: i64 }
        fn integer(flag: bool, value: i64) -> i64 { if flag { return value; } return 3; }
        fn boolean(flag: bool, value: bool) -> bool { if flag { return value; } return false; }
        fn record(flag: bool, a: Pair, b: Pair) -> Pair { if flag { return a; } else { return b; } }
        fn record_fallthrough(flag: bool, a: Pair, b: Pair) -> Pair { if flag { return a; } return b; }
        fn main() -> i64 { return 0; }
    }");
    assert!(helpers.is_empty());
    assert!(guarded.is_empty());
}

#[test]
fn registered_scalar_guards_remain_intact_without_name_prefix_admission() {
    let mut module = parse_nuis_module(
        "mod cpu Main {
        fn user_named_boundary(gate: bool, value: i64, divisor: i64) -> i64 {
            if gate { return 0; } return value / divisor;
        }
        fn ordinary(gate: bool, value: i64, divisor: i64) -> i64 {
            if gate { return 0; } return value / divisor;
        }
        fn main() -> i64 { return 0; }
    }",
    )
    .unwrap();
    let before = module
        .functions
        .iter()
        .find(|f| f.name == "user_named_boundary")
        .unwrap()
        .clone();
    let layouts = control_values::layouts(&module);
    let catalog = scalar_helpers::collect_with_layouts(&module, &layouts);
    assert!(catalog.contains_key("user_named_boundary") && catalog.contains_key("ordinary"));
    let retained = BTreeSet::from(["user_named_boundary".into(), "ordinary".into()]);
    let mut guarded = BTreeSet::from(["user_named_boundary".into()]);
    let mut names = module.functions.iter().map(|f| f.name.clone()).collect();
    let mut helpers = Vec::new();
    outline(
        &mut module,
        &retained,
        &mut names,
        &mut helpers,
        &mut guarded,
        &catalog,
        &layouts,
    );
    assert_eq!(
        module
            .functions
            .iter()
            .find(|f| f.name == "user_named_boundary")
            .unwrap(),
        &before
    );
    assert!(!helpers.is_empty());
    assert!(!matches!(
        module
            .functions
            .iter()
            .find(|f| f.name == "ordinary")
            .unwrap()
            .body
            .first(),
        Some(NirStmt::If { .. })
    ));
    module.functions.extend(helpers);
    crate::nir_verify::verify_nir_module(&module).unwrap();
}

#[test]
fn nontrivial_suffixes_remain_shared_and_branch_work_stays_guarded() {
    let (_, helpers, guarded) = outlined(
        "mod cpu Main {
        fn divide(value: i64, divisor: i64) -> i64 { return value / divisor; }
        fn choose(flag: bool, inner: bool, value: i64, divisor: i64) -> i64 {
            if flag { if inner { return value; } }
            return divide(value, divisor);
        }
        fn main() -> i64 { return 0; }
    }",
    );
    assert_eq!(helpers.len(), 4);
    assert_eq!(guarded.len(), 3);
    assert!(helpers
        .iter()
        .any(|f| f.name.starts_with("__nuis_scalar_continue")));
    assert!(helpers
        .iter()
        .filter(|f| guarded.contains(&f.name))
        .all(|f| matches!(f.body.first(), Some(NirStmt::If { .. }))));
    assert_eq!(
        helpers
            .iter()
            .filter(|f| matches!(f.body.last(),
        Some(NirStmt::Return(Some(NirExpr::Call { callee, .. })))
            if callee.starts_with("__nuis_scalar_continue")))
            .count(),
        2
    );
}

#[test]
fn atomic_return_elision_never_moves_predicates_projections_or_constructors() {
    let (module, helpers, guarded) = outlined("mod cpu Main {
        struct Pair { a: i64, b: i64 }
        fn predicate(value: i64) -> bool { return 9 / value > 0; }
        fn choose(value: i64) -> i64 { if predicate(value) { return 7; } return 7; }
        fn project(flag: bool, a: Pair) -> i64 { if flag { return a.a; } return 4; }
        fn create(flag: bool, value: i64) -> Pair { if flag { return Pair { a: value, b: 0 }; } return Pair { a: 0, b: value }; }
        fn main() -> i64 { return 0; }
    }");
    let choose = module
        .functions
        .iter()
        .find(|f| f.name == "choose")
        .unwrap();
    assert!(
        matches!(&choose.body[0], NirStmt::Let { value: NirExpr::Call { callee, .. }, .. } if callee == "predicate")
    );
    assert_eq!(helpers.len(), 3);
    assert_eq!(guarded.len(), 3);
    assert!(helpers.iter().any(|f| f
        .body
        .iter()
        .any(|s| matches!(s, NirStmt::Return(Some(NirExpr::FieldAccess { .. }))))));
}

#[test]
fn single_use_terminal_values_stay_inside_guards_without_forwarders() {
    let (_, helpers, guarded) = outlined(
        "mod cpu Main {
        struct Pair { a: i64, b: i64 }
        fn divide(value: i64, divisor: i64) -> i64 { return value / divisor; }
        fn integer(flag: bool, value: i64, divisor: i64) -> i64 {
            if flag { return value; } return divide(value, divisor);
        }
        fn boolean(flag: bool, value: i64, divisor: i64) -> bool {
            if flag { return true; } return divide(value, divisor) > 0;
        }
        fn record(flag: bool, saved: Pair, divisor: i64) -> Pair {
            if flag { return saved; }
            return Pair { a: divide(saved.a, divisor), b: saved.b };
        }
        fn project(flag: bool, saved: Pair) -> i64 {
            if flag { return 7; } return saved.a;
        }
        fn main() -> i64 { return 0; }
    }",
    );
    assert_eq!(helpers.len(), 4);
    assert_eq!(guarded.len(), 4);
    assert!(helpers.iter().all(|f| guarded.contains(&f.name)));
    assert!(helpers
        .iter()
        .all(|f| matches!(f.body.first(), Some(NirStmt::If { .. }))));
}

#[test]
fn terminal_fallthroughs_count_generated_uses_not_runtime_branch_paths() {
    let (_, helpers, guarded) = outlined(
        "mod cpu Main {
        fn divide(value: i64, divisor: i64) -> i64 { return value / divisor; }
        fn choose(flag: bool, inner: bool, value: i64, divisor: i64) -> i64 {
            if flag { return value; } else {
                if inner { let ignored = divide(value, divisor); }
                let local = value + 1;
            }
            return divide(value, divisor);
        }
        fn main() -> i64 { return 0; }
    }",
    );
    // Both inner paths share the suffix containing `local`, so the terminal
    // expression has one generated use even though two runtime paths reach it.
    assert_eq!(helpers.len(), 4);
    assert_eq!(guarded.len(), 3);
    assert_eq!(
        helpers
            .iter()
            .filter(|f| f.name.starts_with("__nuis_scalar_continue"))
            .count(),
        1
    );
}

#[test]
fn nontrivial_terminal_expression_is_never_duplicated_by_return_chains() {
    let mut source = String::from(
        "mod cpu Main {
        fn divide(value: i64, divisor: i64) -> i64 { return value / divisor; }
        fn choose(value: i64, divisor: i64) -> i64 {",
    );
    for i in 0..32 {
        source.push_str(&format!("if value == {i} {{ return value; }}"));
    }
    source.push_str("return divide(value, divisor); } fn main() -> i64 { return 0; } }");
    let (_, helpers, guarded) = outlined(&source);
    assert_eq!(helpers.len(), 32);
    assert_eq!(guarded.len(), 32);
    assert_eq!(
        helpers
            .iter()
            .filter(|f| matches!(f.body.last(),
        Some(NirStmt::Return(Some(NirExpr::Call { callee, .. }))) if callee == "divide"))
            .count(),
        1
    );
}

#[test]
fn single_use_statement_suffixes_stay_guarded_and_keep_unused_calls() {
    let (_, helpers, guarded) = outlined(
        "mod cpu Main {
        struct Pair { a: i64, b: i64 }
        fn divide(value: i64, divisor: i64) -> i64 { return value / divisor; }
        fn integer(flag: bool, value: i64, divisor: i64) -> i64 {
            if flag { return value; }
            let unused = divide(value, divisor); return value;
        }
        fn boolean(flag: bool, value: i64, divisor: i64) -> bool {
            if flag { return true; }
            let next = divide(value, divisor); return next > 0;
        }
        fn record(flag: bool, saved: Pair, divisor: i64) -> Pair {
            if flag { return saved; }
            let next = divide(saved.a, divisor);
            return Pair { a: next, b: saved.b };
        }
        fn main() -> i64 { return 0; }
    }",
    );
    assert_eq!(helpers.len(), 3);
    assert_eq!(guarded.len(), 3);
    assert!(helpers.iter().all(|f| guarded.contains(&f.name)));
    assert!(helpers
        .iter()
        .all(|f| matches!(f.body.first(), Some(NirStmt::If { .. }))));
    assert_eq!(
        helpers
            .iter()
            .filter(|f| f.body.iter().any(|stmt| matches!(stmt,
                NirStmt::Let { value: NirExpr::Call { callee, .. }, .. } if callee == "divide"
            )))
            .count(),
        3
    );
}

#[test]
fn single_use_statement_suffix_merges_into_shared_inner_tail_once() {
    let (_, helpers, guarded) = outlined(
        "mod cpu Main {
        fn divide(value: i64, divisor: i64) -> i64 { return value / divisor; }
        fn choose(flag: bool, inner: bool, value: i64, divisor: i64) -> i64 {
            if flag { return value; } else {
                if inner { let ignored = value + 1; }
                let local = value + 2;
            }
            let result = divide(value, divisor); return result;
        }
        fn main() -> i64 { return 0; }
    }",
    );
    assert_eq!(helpers.len(), 4);
    assert_eq!(guarded.len(), 3);
    let suffixes = helpers
        .iter()
        .filter(|f| !guarded.contains(&f.name))
        .collect::<Vec<_>>();
    assert_eq!(suffixes.len(), 1);
    assert!(suffixes[0]
        .body
        .iter()
        .any(|stmt| matches!(stmt, NirStmt::Let { name, .. } if name == "local")));
    assert!(suffixes[0]
        .body
        .iter()
        .any(|stmt| matches!(stmt, NirStmt::Let { name, .. } if name == "result")));
}

#[test]
fn statement_suffixes_keep_boundaries_for_multiple_uses() {
    for body in [
        "if flag { if inner { return value; } }",
        "if flag { let result = true; } else { let result = false; }",
        "if flag { return value; } else { if inner { let result = true; } }",
    ] {
        let (_, helpers, guarded) = outlined(&format!(
            "mod cpu Main {{
            fn divide(value: i64, divisor: i64) -> i64 {{ return value / divisor; }}
            fn choose(flag: bool, inner: bool, value: i64, divisor: i64) -> i64 {{
                {body}
                let result = divide(value, divisor); return result;
            }}
            fn main() -> i64 {{ return 0; }}
        }}"
        ));
        let suffixes = helpers
            .iter()
            .filter(|f| !guarded.contains(&f.name))
            .collect::<Vec<_>>();
        assert_eq!(suffixes.len(), 1, "{body}");
        assert!(matches!(&suffixes[0].body[0], NirStmt::Let { name, .. } if name == "result"));
    }
}

#[test]
fn single_use_collisions_rename_locals_without_touching_fields_or_callees() {
    let (_, helpers, guarded) = outlined(
        "mod cpu Main {
        struct Packet { result: i64, marker: i64 }
        fn result(value: i64) -> i64 { return value; }
        fn choose(flag: bool, value: i64) -> i64 {
            let __nuis_scalar_local_0 = value + 3;
            if flag { return value; } else {
                let result = Packet { result: result(value), marker: __nuis_scalar_local_0 };
                let unused = result.result + result.marker;
            }
            let result = result(value + 1); return result + __nuis_scalar_local_0;
        }
        fn main() -> i64 { return 0; }
    }",
    );
    assert_eq!(helpers.len(), 1);
    assert_eq!(guarded.len(), 1);
    let body = &helpers[0].body;
    assert!(body.iter().any(|stmt| matches!(stmt, NirStmt::Let { name, value: NirExpr::StructLiteral { type_name, fields, .. }, .. }
        if name == "__nuis_scalar_local_1" && type_name == "Packet" && fields[0].0 == "result"
        && matches!(&fields[0].1, NirExpr::Call { callee, .. } if callee == "result"))));
    assert!(body.iter().any(
        |stmt| matches!(stmt, NirStmt::Let { name, value: NirExpr::Binary { lhs, .. }, .. }
        if name == "unused" && matches!(lhs.as_ref(), NirExpr::FieldAccess { base, field }
            if field == "result" && base.as_ref() == &NirExpr::Var("__nuis_scalar_local_1".into())))
    ));
    assert!(body.iter().any(
        |stmt| matches!(stmt, NirStmt::Let { name, value: NirExpr::Call { callee, .. }, .. }
        if name == "result" && callee == "result")
    ));
}

#[test]
fn sibling_constants_keep_distinct_bindings_when_the_outer_suffix_folds() {
    let (_, helpers, guarded) = outlined(
        "mod cpu Main {
        fn identity(value: i64) -> i64 { return value; }
        fn choose(flag: bool, inner: bool, value: i64) -> i64 {
            if flag { return value; } else {
                if inner {
                    const result: i64 = 3;
                    if result == value { return identity(result); }
                } else {
                    const result: bool = true;
                    if result { return identity(value); }
                }
                let unused = identity(value);
            }
            let result = identity(value + 1); return result;
        }
        fn main() -> i64 { return 0; }
    }",
    );
    let mut constants = BTreeSet::new();
    for function in &helpers {
        for stmt in &function.body {
            if let NirStmt::Const { name, .. } = stmt {
                assert!(name.starts_with("__nuis_scalar_local_"));
                assert!(constants.insert(name.clone()));
            }
        }
    }
    assert_eq!(constants.len(), 2);
    assert_eq!(helpers.len() - guarded.len(), 1);
}

#[test]
fn checked_record_calls_keep_prefix_reads_predicates_and_arguments_in_order() {
    let template = r#"
        mod cpu Main {
          struct State { mode: i64, value: i64, stopped: bool }
          fn next(mode: i64, byte: i64) -> i64 { print(1000 + mode); return mode + byte; }
          fn digit(byte: i64) -> bool { return byte >= 48 && byte <= 57; }
          fn decode(byte: i64) -> i64 {
            if digit(byte) { return byte - 48; }
            return byte - 87;
          }
          enum Result<T, E> { Ok(T), Err(E) }
          fn push(state: State, mode: i64, code: i64) -> Result<State, i64> {
            if code == 6 { return Result.Err(7); }
            return Result.Ok(State { mode: mode, value: state.value + 48 / code, stopped: false });
          }
          fn consume(state: State, mode: i64, code: i64) -> State {
            print(code);
            match push(state, mode, code) {
              Result.Ok(updated) => { return updated; }
              Result.Err(_) => { return state; }
            }
          }
          fn step(state: State, byte: i64) -> State {
            if state.mode < 0 || state.stopped { return state; }
            let mode: i64 = next(state.mode, byte);
            if state.mode == 1 && byte == 9 { return consume(state, mode, 3); }
            if state.mode == 2 { return consume(state, mode, decode(byte)); }
            if state.mode == 3 && digit(byte) { return consume(state, mode, byte); }
            return state;
          }
          fn main() -> i64 {
            let result: State = step(State { mode: MODE, value: 4, stopped: STOP }, BYTE);
            return result.value + result.mode;
          }
        }
    "#;
    for (mode, byte, stop, expected, reads) in [
        (2, 48, true, Some(6), vec![]),
        (1, 9, false, Some(30), vec![1001, 3]),
        (1, 48, false, Some(5), vec![1001]),
        (2, 49, false, Some(103), vec![1002, 1]),
        (2, 54, false, Some(6), vec![1002, 6]),
        (3, 50, false, Some(57), vec![1003, 50]),
        (3, 58, false, Some(7), vec![1003]),
        (2, 48, false, None, vec![]),
    ] {
        let source = template
            .replace("MODE", &mode.to_string())
            .replace("BYTE", &byte.to_string())
            .replace("STOP", &stop.to_string());
        let mut yir = crate::pipeline::compile_source(&source).unwrap().yir;
        let llvm = yir_lower_llvm::emit_module(&yir).unwrap();
        assert!(!llvm.contains("deferred lowering"), "{llvm}");
        for _ in 0..2 {
            let trace = yir_exec::execute_module(&yir);
            if let Some(expected) = expected {
                let trace = trace.unwrap();
                let result = yir
                    .functions
                    .iter()
                    .find(|f| f.name == "main")
                    .unwrap()
                    .result
                    .as_ref()
                    .unwrap();
                assert_eq!(trace.values[&result.node], yir_core::Value::Int(expected));
                let emitted = trace
                    .events
                    .iter()
                    .filter(|e| e.contains("cpu.print"))
                    .map(|e| e.rsplit_once(' ').unwrap().1.parse::<i64>().unwrap())
                    .collect::<Vec<_>>();
                assert_eq!(emitted, reads);
            } else {
                let error = trace.err().expect("selected zero byte must trap");
                assert!(error.contains("by zero"), "{error}");
            }
            yir.nodes.reverse();
            yir.edges.reverse();
            for function in &mut yir.functions {
                function.body_nodes.reverse();
            }
        }
    }
}

#[test]
fn checked_unary_worker_receives_the_saved_record_only_on_the_matching_line() {
    let template = r#"
        mod cpu Main {
          struct State { used: i64, width: i64, fault: i64 }
          enum Result<T, E> { Ok(T), Err(E) }
          fn advance(used: i64, width: i64) -> State {
            return State { used: used + 1, width: width, fault: 0 };
          }
          fn fail(state: State, code: i64) -> State {
            return State { used: state.used, width: state.width, fault: code };
          }
          fn project(state: State) -> Result<State, i64> {
            if state.width < 0 { return Result.Err(7); }
            return Result.Ok(State { used: state.used + 48 / state.width, width: state.width, fault: 0 });
          }
          fn finish(state: State) -> State {
            print(state.used);
            match project(state) {
              Result.Ok(value) => { return value; }
              Result.Err(code) => { return fail(state, code); }
            }
          }
          fn step(state: State, byte: i64) -> State {
            if state.fault != 0 { return state; }
            if byte <= 0 || byte > 255 || byte == 13 { return fail(state, 3); }
            let advanced: State = advance(state.used, state.width);
            if byte == 10 { return finish(advanced); }
            if byte == 32 { return state; }
            if state.used < 0 && state.used % 2 != 0 { return fail(advanced, 4); }
            if byte < 32 || byte == 127 { return fail(advanced, 3); }
            return advanced;
          }
          fn main() -> i64 {
            let output: State = step(State { used: 4, width: WIDTH, fault: FAULT }, BYTE);
            return output.used + output.fault;
          }
        }
    "#;
    for (width, byte, fault, expected, printed) in [
        (3, 10, 0, Some(21), true),
        (0, 10, 2, Some(6), false),
        (0, 13, 0, Some(7), false),
        (0, 9, 0, Some(8), false),
        (0, 32, 0, Some(4), false),
        (0, 65, 0, Some(5), false),
        (-1, 10, 0, Some(12), true),
        (0, 10, 0, None, false),
    ] {
        let source = template
            .replace("WIDTH", &width.to_string())
            .replace("FAULT", &fault.to_string())
            .replace("BYTE", &byte.to_string());
        let mut yir = crate::pipeline::compile_source(&source).unwrap().yir;
        for _ in 0..2 {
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
                assert_eq!(emitted, if printed { vec!["5"] } else { vec![] });
            } else {
                let error = trace.err().expect("finishing with zero width must trap");
                assert!(error.contains("by zero"), "{error}");
            }
            yir.nodes.reverse();
            yir.edges.reverse();
            for function in &mut yir.functions {
                function.body_nodes.reverse();
            }
        }
    }
}

#[test]
fn checked_record_reads_follow_decode_exits_and_select_only_the_requested_value() {
    let template = r#"
        mod cpu Main {
          struct State { used: i64, width: i64, radix: i64, fault: i64 }
          struct Input { length: i64, width: i64, radix: i64 }
          enum Result<T, E> { Ok(T), Err(E) }
          fn start(cursor: i64) -> State {
            print(100 + cursor);
            if cursor < 0 { return State { used: 0, width: 0, radix: 0, fault: 6 }; }
            return State { used: cursor, width: 0, radix: 0, fault: 0 };
          }
          fn project(state: State, input: Input) -> Result<State, i64> {
            if input.width < 0 { return Result.Err(7); }
            return Result.Ok(State { used: state.used + input.length, width: input.width, radix: input.radix, fault: 0 });
          }
          fn decode(state: State, input: Input) -> State {
            print(200 + input.length);
            match project(state,input) {
              Result.Ok(value) => { return value; }
              Result.Err(code) => { return State { used: 0, width: 0, radix: 0, fault: code }; }
            }
          }
          fn score(state: State) -> i64 { return 48 / state.width; }
          fn lane(state: State, selector: i64) -> i64 { return state.used + selector; }
          fn identity(state: State) -> i64 { return 20 % state.radix; }
          fn resume(selector: i64, cursor: i64, input: Input) -> i64 {
            if input.length < 0 { return 3; }
            let initial: State = start(cursor);
            if initial.fault != 0 { return initial.fault; }
            let state: State = decode(initial, input);
            if state.fault != 0 { return state.fault; }
            if state.used == 0 { return 2; }
            if selector == 0 { return score(state) * 3 + input.length; }
            if selector >= 1 && selector <= 8 { return lane(state, selector); }
            if selector == 9 { return identity(state); }
            return 5;
          }
          fn main() -> i64 {
            return resume(WHICH,CURSOR,Input { length: LENGTH, width: WIDTH, radix: RADIX });
          }
        }
    "#;
    for (selector, cursor, length, width, radix, expected, prints) in [
        (0, 4, 2, 3, 0, Some(50), vec!["104", "202"]),
        (1, 4, 2, 0, 0, Some(7), vec!["104", "202"]),
        (9, 4, 2, 0, 6, Some(2), vec!["104", "202"]),
        (10, 4, 2, 0, 0, Some(5), vec!["104", "202"]),
        (0, -1, -1, 0, 0, Some(3), vec![]),
        (0, -1, 2, 0, 0, Some(6), vec!["99"]),
        (0, 4, 2, -1, 0, Some(7), vec!["104", "202"]),
        (9, 0, 0, 0, 0, Some(2), vec!["100", "200"]),
        (0, 4, 2, 0, 6, None, vec![]),
        (9, 4, 2, 3, 0, None, vec![]),
    ] {
        let source = template
            .replace("WHICH", &selector.to_string())
            .replace("CURSOR", &cursor.to_string())
            .replace("LENGTH", &length.to_string())
            .replace("WIDTH", &width.to_string())
            .replace("RADIX", &radix.to_string());
        let mut yir = crate::pipeline::compile_source(&source).unwrap().yir;
        for _ in 0..2 {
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
                assert_eq!(emitted, prints);
            } else {
                let error = trace
                    .err()
                    .expect("selected read must check its own divisor");
                assert!(error.contains("by zero"), "{error}");
            }
            yir.nodes.reverse();
            yir.edges.reverse();
            for function in &mut yir.functions {
                function.body_nodes.reverse();
            }
        }
    }
}
