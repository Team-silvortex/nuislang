use super::lower_nir_to_yir_builtin_cpu;
use crate::frontend::parse_nuis_module;
use std::collections::BTreeMap;

#[test]
fn partial_nested_returns_keep_both_arms_and_share_the_fallthrough() {
    for (n, expected) in [(1, 41), (2, 12), (3, 43), (4, 14), (5, 51)] {
        let source = format!(
            "mod cpu Main {{
                fn score(n: i64) -> i64 {{
                    if n < 5 {{
                        if n < 3 {{
                            if n == 1 {{ return 41; }}
                        }} else {{
                            if n == 3 {{ return 43; }}
                        }}
                        return 10 + n;
                    }}
                    return 51;
                }}
                fn main() -> i64 {{ return score({n}); }}
            }}"
        );
        let yir = crate::pipeline::compile_source(&source).unwrap().yir;
        let trace = yir_exec::execute_module(&yir).unwrap();
        let main = yir.functions.iter().find(|f| f.name == "main").unwrap();
        let result = main.result.as_ref().unwrap();
        assert_eq!(
            trace.values[&result.node],
            yir_core::Value::Int(expected),
            "{source}"
        );
        assert_eq!(
            yir.nodes
                .iter()
                .filter(|node| node.op.module == "cpu" && node.op.instruction == "add")
                .count(),
            1,
            "the shared continuation must only be lowered once"
        );
    }
}

#[test]
fn empty_match_and_if_success_arms_return_from_the_helper_not_the_caller() {
    for branch in [
        "match n { 1 | 2 if n < 2 => {} _ => { return 20 + n; } }",
        "if n == 1 {} else { return 20 + n; }",
    ] {
        for (n, expected) in [(1, 13), (2, 24), (3, 25)] {
            let source = format!(
                "mod cpu Main {{
                    fn score(n: i64) -> i64 {{ {branch} return 10 + n; }}
                    fn main() -> i64 {{ return score({n}) + 2; }}
                }}"
            );
            let yir = crate::pipeline::compile_source(&source).unwrap().yir;
            let trace = yir_exec::execute_module(&yir).unwrap();
            let main = yir.functions.iter().find(|f| f.name == "main").unwrap();
            let result = main.result.as_ref().unwrap();
            assert_eq!(
                trace.values[&result.node],
                yir_core::Value::Int(expected),
                "{source}"
            );
        }
    }
}

#[test]
fn lowers_guard_return_with_async_survivor_binding_once() {
    let module = parse_nuis_module(
        r#"
        mod cpu Main {
          enum Error {
            InvalidInput,
          }

          enum Result<T, E> {
            Ok(T),
            Err(E),
          }

          async fn work(seed: i64) -> i64 {
            return seed + 10;
          }

          fn fetch(seed: i64) -> Result<Task<i64>, Error> {
            let task: Task<i64> = spawn(work(seed));
            if seed > 0 {
              return Result.Ok(task);
            }
            return Result.Err(Error.InvalidInput);
          }

          async fn choose(seed: i64) -> Result<i64, Error> {
            let selected: Result<Task<i64>, Error> = fetch(seed);
            let value: i64 = await selected?;
            return Result.Ok(value + 1);
          }

          async fn main() -> Result<i64, Error> {
            return await choose(2);
          }
        }
        "#,
    )
    .unwrap();

    let yir = lower_nir_to_yir_builtin_cpu(&module).unwrap();

    let guard_returns = yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "guard_return")
        .count();
    let await_count = yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "await")
        .count();
    let spawn_count = yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "spawn_task")
        .count();

    assert!(guard_returns >= 1, "expected Err path to stay guarded");
    assert_eq!(
        await_count, 2,
        "expected choose survivor task plus main helper call to await once each"
    );
    assert_eq!(spawn_count, 1, "expected fetch to spawn one task");
}

#[test]
fn lowers_try_result_variant_payload_guard_return_survivor() {
    let module = parse_nuis_module(
        r#"
        mod cpu Main {
          enum Error {
            Missing,
          }

          enum Result<T, E> {
            Ok(T),
            Err(E),
          }

          fn fetch(seed: i64) -> Result<i64, Error> {
            if seed > 0 {
              return Result.Ok(seed);
            }
            return Result.Err(Error.Missing);
          }

          fn combine(lhs: Result<i64, Error>, rhs: Result<i64, Error>) -> Result<i64, Error> {
            let lhs_value: i64 = lhs?;
            let rhs_value: i64 = rhs?;
            return Result.Ok(lhs_value + rhs_value);
          }

          fn main() -> Result<i64, Error> {
            return combine(fetch(3), fetch(5));
          }
        }
        "#,
    )
    .unwrap();

    let yir = lower_nir_to_yir_builtin_cpu(&module).unwrap();
    let guard_returns = yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "guard_return")
        .count();
    let selects = yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "select")
        .count();
    let variant_fields = yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "variant_field")
        .count();

    assert!(
        selects >= 2,
        "expected both `?` error paths to select between Err return and Ok survivor"
    );
    assert!(
        guard_returns <= 1,
        "expected pure Result `?` survivor paths to avoid whole-lane guard_return nodes"
    );
    assert!(
        variant_fields >= 2,
        "expected Result payload access to lower through variant fields"
    );
}

#[test]
fn checked_try_continuation_stops_before_the_next_record_call() {
    let template = r#"
        mod cpu Main {
          struct Text { hash: i64, length: i64 }
          enum Result<T, E> { Ok(T), Err(E) }
          fn append(value: Text, byte: i64) -> Result<Text, i64> {
            print(byte);
            if value.length == 2 { return Result.Err(7); }
            return Result.Ok(Text { hash: value.hash + 48 / byte, length: value.length + 1 });
          }
          fn encode(value: Text, byte: i64) -> Result<Text, i64> {
            let first: Text = append(value, 3)?;
            let second: Text = append(first, byte)?;
            return Result.Ok(second);
          }
          fn main() -> i64 {
            match encode(Text { hash: 10, length: LENGTH }, BYTE) {
              Result.Ok(value) => { return value.hash + value.length; }
              Result.Err(code) => { return code; }
            }
          }
        }
    "#;
    for (length, byte, expected, calls) in [
        (2, 6, Some(7), vec!["3"]),
        (2, 0, Some(7), vec!["3"]),
        (0, 6, Some(36), vec!["3", "6"]),
        (1, 6, Some(7), vec!["3", "6"]),
        (0, 0, None, vec![]),
    ] {
        let source = template
            .replace("LENGTH", &length.to_string())
            .replace("BYTE", &byte.to_string());
        let mut yir = crate::pipeline::compile_source(&source).unwrap().yir;
        let llvm = yir_lower_llvm::emit_module(&yir).unwrap();
        assert!(!llvm.contains("deferred lowering"), "{llvm}");
        for _ in 0..2 {
            let trace = yir_exec::execute_module(&yir);
            if let Some(expected) = expected {
                let trace = trace.unwrap();
                let main = yir.functions.iter().find(|f| f.name == "main").unwrap();
                let result = main.result.as_ref().unwrap();
                assert_eq!(trace.values[&result.node], yir_core::Value::Int(expected));
                let bytes = trace
                    .events
                    .iter()
                    .filter(|event| event.contains("cpu.print"))
                    .map(|event| event.rsplit_once(' ').unwrap().1)
                    .collect::<Vec<_>>();
                assert_eq!(bytes, calls);
            } else {
                let error = trace
                    .err()
                    .expect("the second call must still run on success");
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
fn try_in_an_unselected_continuation_cannot_exit_the_callers_frame() {
    let source = r#"
        mod cpu Main {
          struct Text { hash: i64, length: i64 }
          enum Result<T, E> { Ok(T), Err(E) }
          fn append(value: Text, byte: i64) -> Result<Text, i64> {
            if value.length == 2 { return Result.Err(7); }
            return Result.Ok(Text { hash: value.hash + 48 / byte, length: value.length + 1 });
          }
          fn read(n: i64) -> Result<i64, i64> {
            if n == 6 { return Result.Err(23); }
            return Result.Ok(n);
          }
          fn encode(value: Text, byte: i64) -> Result<Text, i64> {
            let checked: i64 = read(byte)?;
            let first: Text = append(value, 3)?;
            return append(first, checked);
          }
          fn main() -> i64 {
            match encode(Text { hash: 10, length: 2 }, 6) {
              Result.Ok(value) => { return value.hash + value.length; }
              Result.Err(code) => { return code; }
            }
          }
        }
    "#;
    // The outer scalar Result still uses a select. A guard in the
    // continuation would return 7 even though read already returned 23.
    let yir = crate::pipeline::compile_source(source).unwrap().yir;
    let encode = yir.functions.iter().find(|f| f.name == "encode").unwrap();
    assert!(!yir.nodes.iter().any(
        |node| encode.body_nodes.contains(&node.name) && node.op.instruction == "guard_return"
    ));
}

#[test]
fn try_forwarding_requires_the_original_variant_and_unchanged_error() {
    use super::{record_try, NirExpr, NirStmt};
    let module = parse_nuis_module(
        r#"
        mod cpu Main {
          struct Text { n: i64 }
          enum Result<T, E> { Ok(T), Err(E) }
          fn read(t: Text) -> Result<Text, i64> { return Result.Ok(t); }
          fn twice(t: Text) -> Result<Text, i64> {
            let first: Text = read(t)?;
            return read(first);
          }
          fn main() -> i64 { return 0; }
        }
    "#,
    )
    .unwrap();
    let f = module.functions.iter().find(|f| f.name == "twice").unwrap();
    let result = f.return_type.as_ref().unwrap();
    let check = |stmt: &NirStmt| record_try::forwarded(result, &f.body[0], stmt).is_some();
    assert!(check(&f.body[1]));
    for mutation in ["error", "variant", "source", "alias", "compute", "extra"] {
        let mut stmt = f.body[1].clone();
        let NirStmt::If {
            then_body,
            else_body,
            ..
        } = &mut stmt
        else {
            panic!()
        };
        let NirStmt::Return(Some(NirExpr::StructLiteral { fields, .. })) = &mut then_body[1] else {
            panic!()
        };
        let NirStmt::Let {
            value: NirExpr::VariantFieldAccess { base, variant, .. },
            ..
        } = &mut else_body[0]
        else {
            panic!()
        };
        match mutation {
            "error" => fields[0].1 = NirExpr::Int(17),
            "variant" => *variant = "Result.Err".into(),
            "source" => **base = NirExpr::Var("unrelated".into()),
            "alias" => {
                else_body.pop();
            }
            "compute" => {
                let NirStmt::Let { value, .. } = &mut else_body[1] else {
                    panic!()
                };
                *value = NirExpr::Call {
                    callee: "read".into(),
                    args: vec![value.clone()],
                };
            }
            "extra" => then_body.insert(0, NirStmt::Print(NirExpr::Int(3))),
            _ => unreachable!(),
        }
        assert!(!check(&stmt), "{mutation}");
    }
}

#[test]
fn lowers_dynamic_try_result_continuation_as_result_level_select() {
    let module = parse_nuis_module(
        r#"
        mod cffi Main {
          extern "c" fn host_argv_count() -> i64;

          enum Error {
            Missing,
          }

          enum Result<T, E> {
            Ok(T),
            Err(E),
          }

          fn fetch(seed: i64) -> Result<i64, Error> {
            if seed > 0 {
              return Result.Ok(seed);
            }
            return Result.Err(Error.Missing);
          }

          fn combine(lhs: Result<i64, Error>, rhs: Result<i64, Error>) -> Result<i64, Error> {
            let lhs_value: i64 = lhs?;
            let rhs_value: i64 = rhs?;
            return Result.Ok(lhs_value + rhs_value);
          }

          fn main() -> i64 {
            let seed: i64 = host_argv_count() - 1;
            let result: Result<i64, Error> = combine(fetch(seed), fetch(3));
            match result {
              Result.Ok(_) => {
                return 1;
              }
              Result.Err(_) => {
                return 0;
              }
            }
          }
        }
        "#,
    )
    .unwrap();

    let yir = lower_nir_to_yir_builtin_cpu(&module).unwrap();
    let nodes = yir
        .nodes
        .iter()
        .map(|node| (node.name.as_str(), node))
        .collect::<BTreeMap<_, _>>();
    let struct_vs_payload_selects = yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "select")
        .filter(|node| {
            let Some(then_node) = nodes.get(node.op.args[1].as_str()) else {
                return false;
            };
            let Some(else_node) = nodes.get(node.op.args[2].as_str()) else {
                return false;
            };
            matches!(
                (
                    then_node.op.instruction.as_str(),
                    else_node.op.instruction.as_str()
                ),
                ("struct", "variant_field") | ("variant_field", "struct")
            )
        })
        .count();
    let result_level_selects = yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "select")
        .filter(|node| {
            let then_is_result = nodes.get(node.op.args[1].as_str()).is_some_and(|branch| {
                branch.op.args.first().is_some_and(|arg| {
                    arg.starts_with("Result.Err") || arg.starts_with("Result.Ok")
                })
            });
            let else_is_result = nodes.get(node.op.args[2].as_str()).is_some_and(|branch| {
                branch.op.args.first().is_some_and(|arg| {
                    arg.starts_with("Result.Err") || arg.starts_with("Result.Ok")
                }) || branch.op.instruction == "select"
            });
            then_is_result && else_is_result
        })
        .count();

    assert_eq!(
        struct_vs_payload_selects, 0,
        "dynamic `?` continuation must not select between an Err struct and Ok payload"
    );
    assert!(
        result_level_selects >= 1,
        "expected dynamic `?` continuation to select whole Result variants"
    );
}

#[test]
fn empty_ok_arms_continue_when_success_is_first() {
    check_empty_success_arms(false);
}

#[test]
fn empty_ok_arms_continue_when_error_is_first() {
    check_empty_success_arms(true);
}

fn check_empty_success_arms(error_first: bool) {
    let arms = |offset| {
        let ok = "Result.Ok(_) => {}";
        let err = format!("Result.Err(error) => {{ return {offset} + error; }}");
        if error_first {
            format!("{err} {ok}")
        } else {
            format!("{ok} {err}")
        }
    };
    let template = r#"
        mod cpu Main {
          struct Summary { status: i64, hash: i64 }
          enum Result<T, E> { Ok(T), Err(E) }
          fn finish(input: Summary) -> Result<i64, i64> {
            print(input.hash);
            if input.status != 0 { return Result.Err(input.status); }
            return Result.Ok(input.hash);
          }
          fn main() -> i64 {
            let ast: Summary = Summary { status: FIRST, hash: 2 };
            let nir: Summary = Summary { status: SECOND, hash: 3 };
            match finish(ast) { AST_ARMS }
            match finish(nir) { NIR_ARMS }
            print(99);
            return 0;
          }
        }
    "#;
    let template = template
        .replace("AST_ARMS", &arms(40))
        .replace("NIR_ARMS", &arms(50));
    for (first, second, exit, expected, prints) in [
        (0, 0, "40 + error", 0, vec!["2", "3", "99"]),
        (0, 4, "40 + error", 54, vec!["2", "3"]),
        (3, 4, "40 + error", 43, vec!["2"]),
        (3, 0, "error", 3, vec!["2"]),
        (3, 0, "error + 40", 43, vec!["2"]),
        (-1, 0, "40 + error", 39, vec!["2"]),
    ] {
        let source = template
            .replace("40 + error", exit)
            .replace("FIRST", &first.to_string())
            .replace("SECOND", &second.to_string());
        let mut yir = crate::pipeline::compile_source(&source).unwrap().yir;
        for _ in 0..2 {
            let trace = yir_exec::execute_module(&yir).unwrap();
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
            yir.nodes.reverse();
            yir.edges.reverse();
            for function in &mut yir.functions {
                function.body_nodes.reverse();
            }
        }
    }
    let checked = template
        .replace("FIRST", "0")
        .replace("SECOND", "0")
        .replace("40 + error", "40 / error");
    let error = crate::pipeline::compile_source(&checked)
        .err()
        .expect("a checked expression still needs guarded helper lowering");
    assert!(
        error.contains("conditional fallible return requires guarded helper lowering"),
        "{error}"
    );
}

#[test]
fn scalar_try_preserves_the_first_error_before_a_record_guard() {
    let template = r#"
        mod cpu Main {
          struct Page { key: i64 }
          enum Result<T, E> { Ok(T), Err(E) }
          fn identity(page: Page) -> Result<INPUT, i64> {
            if page.key == 0 { return Result.Err(19); }
            return Result.Ok(COMPUTED);
          }
          fn forward(page: Page) -> Result<OUTPUT, i64> {
            let saved: INPUT = identity(page)?;
            if READ != page.key || READ != 7 { return Result.Err(3); }
            return Result.Ok(SUCCESS);
          }
          fn main() -> i64 {
            match forward(Page { key: KEY }) {
              Result.Ok(value) => { return PAYLOAD; }
              Result.Err(code) => { return code; }
            }
          }
        }
    "#;
    for (input, computed, read) in [
        ("i64", "49 / page.key", "saved"),
        ("Page", "Page { key: 49 / page.key }", "saved.key"),
    ] {
        for (output, success, payload) in
            [("Page", "page", "value.key"), ("i64", "page.key", "value")]
        {
            let program = template
                .replace("INPUT", input)
                .replace("COMPUTED", computed)
                .replace("READ", read)
                .replace("OUTPUT", output)
                .replace("SUCCESS", success)
                .replace("PAYLOAD", payload);
            for (key, expected) in [(0, 19), (1, 3), (7, 7)] {
                let source = program.replace("KEY", &key.to_string());
                let module = crate::pipeline::compile_source(&source).unwrap();
                assert!(!module.llvm_ir.contains("deferred lowering"));
                let trace = yir_exec::execute_module(&module.yir).unwrap();
                let main = module
                    .yir
                    .functions
                    .iter()
                    .find(|f| f.name == "main")
                    .unwrap();
                let result = main.result.as_ref().unwrap();
                assert_eq!(trace.values[&result.node], yir_core::Value::Int(expected));
            }
        }
    }
}

#[test]
fn scalar_try_only_runs_the_selected_record_continuation() {
    let template = r#"
        mod cpu Main {
          struct Page { key: i64 }
          enum Result<T, E> { Ok(T), Err(E) }
          fn read(page: Page, divisor: i64) -> Result<i64, i64> {
            print(divisor);
            if divisor == 13 { return Result.Err(23); }
            if page.key == 0 { return Result.Err(19); }
            return Result.Ok(49 / divisor);
          }
          fn forward(page: Page) -> Result<Page, i64> {
            let first: i64 = read(page, 7)?;
            let second: i64 = read(Page { key: 7 }, DIVISOR)?;
            if first != page.key || first != second { return Result.Err(3); }
            return Result.Ok(page);
          }
          fn main() -> i64 {
            match forward(Page { key: KEY }) {
              Result.Ok(value) => { return value.key; }
              Result.Err(code) => { return code; }
            }
          }
        }
    "#;
    for (key, divisor, expected, effects) in [
        (0, 13, Some(19), vec!["7"]),
        (0, 0, Some(19), vec!["7"]),
        (7, 13, Some(23), vec!["7", "13"]),
        (7, 1, Some(3), vec!["7", "1"]),
        (7, 7, Some(7), vec!["7", "7"]),
        (7, 0, None, vec![]),
    ] {
        let source = template
            .replace("KEY", &key.to_string())
            .replace("DIVISOR", &divisor.to_string());
        let module = crate::pipeline::compile_source(&source).unwrap();
        assert!(!module.llvm_ir.contains("deferred lowering"));
        let mut yir = module.yir;
        for _ in 0..2 {
            let trace = yir_exec::execute_module(&yir);
            if let Some(expected) = expected {
                let trace = trace.unwrap();
                let main = yir.functions.iter().find(|f| f.name == "main").unwrap();
                assert_eq!(
                    trace.values[&main.result.as_ref().unwrap().node],
                    yir_core::Value::Int(expected)
                );
                let calls = trace
                    .events
                    .iter()
                    .filter(|s| s.contains("effect cpu.print "))
                    .map(|s| s.rsplit_once(' ').unwrap().1)
                    .collect::<Vec<_>>();
                assert_eq!(calls, effects);
            } else {
                let error = trace.err().expect("selected division must still run");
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
