use crate::frontend::parse_nuis_module;

const TEMPLATE: &str = r#"
        mod cpu Main {
          enum Result<T, E> { Ok(T), Err(E) }
          struct Row { cells: ref Buffer }
          struct Entry { result: Result<Row, i64> }
          @noinline fn position(n: i64) -> i64 {
            print(13);
            return n;
          }
          fn fetch(data: ref Buffer, n: i64) -> Result<Row, i64> {
            print(11);
            if n == 2 { return Result.Err(29); }
            else { return Result.Ok(Row { cells: data }); }
          }
          fn nested(data: ref Buffer, n: i64) -> Result<Result<Row, i64>, i64> {
            print(11);
            if n == 2 { return Result.Err(29); }
            if n == 3 { return Result.Ok(Result.Err(19)); }
            return Result.Ok(Result.Ok(Row { cells: data }));
          }
          fn entry(data: ref Buffer, n: i64) -> Result<Entry, i64> {
            print(11);
            if n == 2 { return Result.Err(29); }
            if n == 3 { return Result.Ok(Entry { result: Result.Err(19) }); }
            return Result.Ok(Entry { result: Result.Ok(Row { cells: data }) });
          }
          fn offset(n: i64) -> Result<Result<i64, i64>, i64> {
            print(11);
            if n == 2 { return Result.Err(29); }
            if n == 3 { return Result.Ok(Result.Err(19)); }
            return Result.Ok(Result.Ok(1));
          }
          @noinline fn argument(n: i64) -> i64 {
            print(14);
            return n;
          }
          trait Refine { fn refine(lhs: Self, n: i64) -> Result<Self, i64>; }
          impl Refine for Row {
            fn refine(lhs: Row, n: i64) -> Result<Row, i64> {
              print(12);
              if n == 3 { return Result.Err(19); }
              return Result.Ok(lhs);
            }
          }
          fn pick(data: ref Buffer, n: i64) -> Result<i64, i64> {
            CONSUMER
          }
          fn main() -> i64 {
            let data: ref Buffer = alloc_buffer(2, 0);
            data[1] = 17;
            match pick(data, OFFSET) {
              Result.Ok(value) => { return value; }
              Result.Err(code) => { return code; }
            }
          }
        }
    "#;

#[test]
fn postfix_try_guards_the_success_projection_index_and_load() {
    for consumer in [
        "let v: i64 = fetch(data, n)?.cells[position(n)]; return Result.Ok(v);",
        "return Result.Ok(fetch(data, n)?.cells[position(n)]);",
        "let first: Row = fetch(data, n)?; return Result.Ok(first.cells[position(n)]);",
        "let r: Result<Row, i64> = fetch(data, n);
         let v: i64 = r?.cells[position(n)]; return Result.Ok(v);",
        "let e: Entry = Entry { result: fetch(data, n) };
         return Result.Ok(e.result?.cells[position(n)]);",
    ] {
        for (index, expected, writes) in [(1, 17, vec!["11", "13"]), (2, 29, vec!["11"])] {
            let source = TEMPLATE
                .replace("CONSUMER", consumer)
                .replace("OFFSET", &index.to_string());
            let yir = crate::pipeline::compile_source(&source).unwrap().yir;
            let pick = yir.functions.iter().find(|f| f.name == "pick").unwrap();
            let nodes = || {
                yir.nodes
                    .iter()
                    .filter(|n| pick.body_nodes.contains(&n.name))
            };
            let failed = nodes()
                .find(|n| n.op.instruction == "variant_is" && n.op.args[1] == "Result.Err")
                .unwrap();
            let guard = nodes()
                .find(|n| n.op.instruction == "guard_return" && n.op.args[0] == failed.name)
                .unwrap();
            for (op, operand) in [
                ("variant_field", "Result.Ok"),
                ("call_i64", "position"),
                ("load_at", ""),
            ] {
                let node = nodes()
                    .find(|n| {
                        n.op.instruction == op
                            && (operand.is_empty() || n.op.args.iter().any(|a| a == operand))
                    })
                    .unwrap();
                assert!(
                    yir.edges
                        .iter()
                        .any(|e| e.kind == yir_core::EdgeKind::Effect
                            && e.from == guard.name
                            && e.to == node.name),
                    "{op}"
                );
            }
            assert_execution(yir, expected, &writes);
        }
    }
}

#[test]
fn chained_receivers_stop_before_the_next_method_or_index() {
    for consumer in [
        "let v: i64 = fetch(data, n)?.refine(n)?.cells[position(n)]; return Result.Ok(v);",
        "return Result.Ok(fetch(data, n)?.refine(n)?.cells[position(n)]);",
        "let row: Row = fetch(data, n)?.refine(n)?; return Result.Ok(row.cells[position(n)]);",
        "let row: Row = fetch(data, n)?; return Result.Ok(row.refine(n)?.cells[position(n)]);",
    ] {
        check_chain(consumer, &["11", "12"]);
    }
    check_chain(
        "return Result.Ok(fetch(data, n)?.refine(0)?.refine(n)?.cells[position(n)]);",
        &["11", "12", "12"],
    );
    check_chain(
        "return Result.Ok(fetch(data, n)?.refine(argument(n))?.cells[position(n)]);",
        &["11", "14", "12"],
    );
}

fn check_chain(consumer: &str, before_index: &[&str]) {
    let mut success = before_index.to_vec();
    success.push("13");
    for (index, expected, writes) in [
        (1, 17, success.as_slice()),
        (2, 29, &["11"][..]),
        (3, 19, before_index),
    ] {
        let source = TEMPLATE
            .replace("CONSUMER", consumer)
            .replace("OFFSET", &index.to_string());
        let yir = crate::pipeline::compile_source(&source).unwrap().yir;
        assert_execution(yir, expected, writes);
    }
}

#[test]
fn consecutive_try_and_a_result_field_preserve_the_first_error() {
    for consumer in [
        "let i: i64 = offset(n)??; return Result.Ok(data[position(i)]);",
        "return Result.Ok(nested(data, n)??.cells[position(n)]);",
        "return Result.Ok(entry(data, n)?.result?.cells[position(n)]);",
        "let e: Entry = entry(data, n)?; return Result.Ok(e.result?.cells[position(n)]);",
    ] {
        check_chain(consumer, &["11"]);
    }
}

#[test]
fn a_later_try_still_checks_operand_payload_and_error_types() {
    for (ty, expected) in [
        ("i64", "operand, found `i64`"),
        (
            "Result<bool, i64>",
            "payload type `bool` does not match declared type `i64`",
        ),
        (
            "Result<i64, bool>",
            "error type `bool` does not match enclosing function error type `i64`",
        ),
    ] {
        let source = format!(
            r#"
            mod cpu Main {{
              enum Result<T, E> {{ Ok(T), Err(E) }}
              fn pick(r: Result<{ty}, i64>) -> Result<i64, i64> {{
                let value: i64 = r??;
                return Result.Ok(value);
              }}
              fn main() -> i64 {{ return 0; }}
            }}"#
        );
        let err = parse_nuis_module(&source).unwrap_err();
        assert!(err.contains(expected), "{ty}: {err}");
    }
}

fn assert_execution(mut yir: yir_core::YirModule, expected: i64, writes: &[&str]) {
    let llvm = yir_lower_llvm::emit_module(&yir).unwrap();
    assert!(!llvm.contains("deferred lowering"));
    for _ in 0..2 {
        let trace = yir_exec::execute_module(&yir).unwrap();
        let main = yir.functions.iter().find(|f| f.name == "main").unwrap();
        let result = main.result.as_ref().unwrap();
        assert_eq!(trace.values[&result.node], yir_core::Value::Int(expected));
        let printed = trace
            .events
            .iter()
            .filter(|s| s.contains("cpu.print"))
            .map(|s| s.rsplit_once(' ').unwrap().1)
            .collect::<Vec<_>>();
        assert_eq!(printed, writes);
        yir.nodes.reverse();
        yir.edges.reverse();
        for f in &mut yir.functions {
            f.body_nodes.reverse();
        }
    }
}
