use super::lower_nir_to_yir_builtin_cpu;
use crate::frontend::parse_nuis_module;
use std::collections::BTreeMap;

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
    for mutation in ["error", "variant", "source", "alias", "extra"] {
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
