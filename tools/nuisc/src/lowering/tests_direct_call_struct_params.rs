use super::lower_nir_to_yir_builtin_cpu;
use crate::frontend::parse_nuis_module;

#[test]
fn guarded_record_workers_keep_their_nested_option_return_boundary() {
    let template = r#"
        mod cpu Main {
          struct Cell { width: i64 }
          enum Option<T> { Some(T), None }
          fn unused(cell: Cell) -> Option<i64> { return Option.Some(cell.width); }
          fn read(cell: Cell) -> Option<i64> {
            if cell.width <= 0 { return Option.None; }
            return Option.Some(42 / cell.width);
          }
          fn update(cell: Cell) -> Cell {
            match read(cell) {
              Option.Some(x) => { return Cell { width: x }; }
              Option.None => { return cell; }
            }
          }
          fn choose(cell: Cell, flag: bool) -> Cell {
            if flag { return update(cell); }
            return cell;
          }
          fn main() -> i64 { return ENTRY; }
        }
    "#;
    // A private branch may be emitted even if main never calls choose.
    // The Option guard may only return from read, never from a Cell frame.
    for (entry, expected) in [
        ("7", 7),
        ("choose(Cell { width: 6 }, true).width", 7),
        ("choose(Cell { width: 0 }, true).width", 0),
        ("choose(Cell { width: 6 }, false).width", 6),
    ] {
        let module = crate::pipeline::compile_source(&template.replace("ENTRY", entry)).unwrap();
        assert!(!module
            .llvm_ir
            .contains("deferred lowering for cpu.guard_return"));
        let yir = &module.yir;
        assert!(!yir.functions.iter().any(|f| f.name == "unused"));
        for guard in yir
            .nodes
            .iter()
            .filter(|node| node.op.instruction == "guard_return" && node.op.args.len() == 3)
        {
            assert_eq!(yir.node_lanes[&guard.name], "fn:read");
        }
        let result = yir.functions.iter().find(|f| f.name == "main").unwrap();
        let trace = yir_exec::execute_module(yir).unwrap();
        assert_eq!(
            trace.values[&result.result.as_ref().unwrap().node],
            yir_core::Value::Int(expected),
            "{entry}"
        );
    }
}

fn check_match_result(source: &str, expected: i64, matched: bool) {
    let yir = crate::pipeline::compile_source(source).unwrap().yir;
    let trace = yir_exec::execute_module(&yir).unwrap();
    let result = yir
        .functions
        .iter()
        .find(|f| f.name == "main")
        .unwrap()
        .result
        .as_ref()
        .unwrap();
    assert_eq!(
        trace.values[&result.node],
        yir_core::Value::Int(expected),
        "{source}"
    );
    let tag = yir
        .nodes
        .iter()
        .find(|n| n.op.instruction == "variant_is" && n.op.args[1] == "Read.Ok")
        .unwrap();
    assert_eq!(trace.values[&tag.name], yir_core::Value::Bool(matched));
    // A union can retain both slots for guarded selects. Only a concrete
    // wrong variant must leave its unselected projection unresolved.
    if let yir_core::Value::Struct(active) = &trace.values[&tag.op.args[0]] {
        for node in &yir.nodes {
            if node.op.instruction == "variant_field" && node.op.args[0] == tag.op.args[0] {
                assert_eq!(
                    trace.values.contains_key(&node.name),
                    node.op.args[1] == active.type_name
                );
            }
        }
    }
    let llvm = yir_lower_llvm::emit_module(&yir).unwrap();
    assert!(!llvm.contains("deferred lowering for cpu.select"), "{llvm}");
}

#[test]
fn match_payload_in_logical_guard_preserves_success_and_error_paths() {
    let source = r#"
        mod cpu Main {
          struct Token { start: i64, end: i64 }
          enum Read { Ok(Token), Err(i64) }
          fn read(start: i64, end: i64) -> Read {
            if end == 0 { return Read.Err(37); }
            return Read.Ok(Token { start: start, end: end });
          }
          fn width(result: Read) -> i64 {
            match result {
              Read.Ok(token) => {
                if CHECK { return 21; }
                return token.end - token.start;
              }
              Read.Err(code) => { return code; }
            }
          }
          fn main() -> i64 { return width(INPUT); }
        }
    "#;
    for (input, matched, or_result, and_result) in [
        ("read(0, 4)", true, 4, 4),
        ("read(0, 3)", true, 21, 21),
        ("read(1, 3)", true, 21, 2),
        ("read(1, 4)", true, 21, 3),
        ("read(0, 0)", false, 37, 37),
        ("Read.Err(38)", false, 38, 38),
        ("Read.Ok(Token { start: 0, end: 4 })", true, 4, 4),
    ] {
        for (check, expected) in [
            ("token.start != 0 || token.end != 4", or_result),
            ("token.start == 0 && token.end != 4", and_result),
        ] {
            let source = source.replace("INPUT", input).replace("CHECK", check);
            check_match_result(&source, expected, matched);
        }
    }

    let rhs_only = source
        .replace("width(result: Read)", "width(result: Read, skip: bool)")
        .replace("INPUT", "read(1, 4), true")
        .replace("CHECK", "skip || token.end != 4");
    let error = crate::pipeline::compile_source(&rhs_only)
        .err()
        .expect("the LHS does not establish a ready payload");
    assert!(
        error.contains("short-circuit RHS requires guarded lowering"),
        "{error}"
    );

    for op in ["/", "%"] {
        let source = source.replace("INPUT", "read(1, 4)").replace(
            "CHECK",
            &format!("token.start != 0 || token.end {op} 0 != 4"),
        );
        let error = crate::pipeline::compile_source(&source)
            .err()
            .expect("checked arithmetic must stay guarded");
        assert!(
            error.contains("conditional fallible return requires guarded helper lowering"),
            "{error}"
        );
    }
}

#[test]
fn match_payload_in_logical_guard_only_continues_after_success() {
    let source = r#"
        mod cpu Main {
          struct Token { kind: i64, start: i64, end: i64 }
          enum Read { Ok(Token), Empty }
          fn read(end: i64) -> Read {
            if end == 0 { return Read.Empty; }
            return Read.Ok(Token { kind: 1, start: 0, end: end });
          }
          fn main() -> i64 {
            match read(INPUT) {
              Read.Ok(token) => {
                if token.kind != 1 || token.start != 0 || token.end != 4 { return 21; }
              }
              Read.Empty => { return 37; }
            }
            return 4;
          }
        }
    "#;
    for (input, expected) in [("4", 4), ("3", 21), ("0", 37)] {
        check_match_result(&source.replace("INPUT", input), expected, input != "0");
    }
}

#[test]
fn match_byte_guard_stops_before_the_next_read_on_either_error() {
    let source = r#"
        mod cpu Main {
          enum Option<T> { Some(T), None }
          fn read(value: i64) -> Option<i64> {
            if value < 0 { return Option.None; }
            return Option.Some(value);
          }
          fn main() -> i64 {
            match read(FIRST) {
              Option.Some(byte) => { if byte != 110 { return 25; } }
              Option.None => { return 26; }
            }
            match read(LAST) {
              Option.Some(byte) => { if byte != 10 { return 27; } }
              Option.None => { return 28; }
            }
            return 4;
          }
        }
    "#;
    for (first, last, expected, reads) in [
        ("110", "10", 4, 2),
        ("111", "-1", 25, 1),
        ("-1", "11", 26, 1),
        ("110", "11", 27, 2),
        ("110", "-1", 28, 2),
    ] {
        let source = source.replace("FIRST", first).replace("LAST", last);
        check_ordered_reads(&source, expected, reads);
    }
}

#[test]
fn match_reverse_guard_checks_only_the_error_code_and_continues_in_order() {
    let source = r#"
        mod cpu Main {
          struct Store { length: i64 }
          enum Result<T, E> { Ok(T), Err(E) }
          fn read(code: i64) -> Result<Store, i64> {
            if code == 0 { return Result.Ok(Store { length: 3 }); }
            return Result.Err(code);
          }
          fn main() -> i64 {
            match read(FIRST) {
              Result.Ok(_) => { return 30; }
              Result.Err(code) => { if code != 3 { return 31; } }
            }
            match read(LAST) {
              Result.Ok(_) => { return 42; }
              Result.Err(code) => { if code != 1 { return 43; } }
            }
            return 4;
          }
        }
    "#;
    for (first, last, expected, reads) in [
        ("3", "1", 4, 2),
        ("0", "2", 30, 1),
        ("2", "0", 31, 1),
        ("3", "0", 42, 2),
        ("3", "2", 43, 2),
    ] {
        let source = source.replace("FIRST", first).replace("LAST", last);
        check_ordered_reads(&source, expected, reads);
    }
}

#[test]
fn match_reverse_guard_requires_an_unambiguous_last_variant() {
    let source = r#"
        mod cpu Main {
          enum Status { Ready(i64), Rejected(i64) }
          fn main() -> i64 {
            let status: Status = INPUT;
            match status {
              Status.Ready(_) => { return 30; }
              Status.Rejected(code) => { if code != 3 { return 31; } }
            }
            return 4;
          }
        }
    "#;
    for (input, expected) in [
        ("Status.Ready(3)", 30),
        ("Status.Rejected(3)", 4),
        ("Status.Rejected(2)", 31),
    ] {
        check_ordered_reads(&source.replace("INPUT", input), expected, 0);
    }

    // At the NIR boundary a failed Ready test alone must not authorize
    // extracting Rejected if the enum can also represent a third state.
    let mut module = parse_nuis_module(&source.replace("INPUT", "Status.Ready(3)")).unwrap();
    lower_nir_to_yir_builtin_cpu(&module).unwrap();
    module.enums[0]
        .variants
        .push(nuis_semantics::model::NirEnumVariant {
            name: "Pending".into(),
            kind: nuis_semantics::model::NirEnumVariantKind::Unit,
        });
    let error = lower_nir_to_yir_builtin_cpu(&module).unwrap_err();
    assert!(error.contains("then=[return]; else=[let,if]"), "{error}");
}

fn check_ordered_reads(source: &str, expected: i64, reads: usize) {
    let mut yir = crate::pipeline::compile_source(source).unwrap().yir;
    let llvm = yir_lower_llvm::emit_module(&yir).unwrap();
    assert!(
        !llvm.contains("deferred lowering for cpu.guard_return"),
        "{llvm}"
    );
    // Return order must come from dependencies, not node declaration order.
    for _ in 0..2 {
        let trace = yir_exec::execute_module(&yir).unwrap();
        let result = yir
            .functions
            .iter()
            .find(|f| f.name == "main")
            .unwrap()
            .result
            .as_ref()
            .unwrap();
        assert_eq!(
            trace.values[&result.node],
            yir_core::Value::Int(expected),
            "{source}"
        );
        let executed = yir
            .nodes
            .iter()
            .filter(|node| {
                node.op.instruction == "call_owned_struct"
                    && node.op.args[0] == "read"
                    && trace.values.contains_key(&node.name)
            })
            .count();
        assert_eq!(executed, reads, "{source}");
        yir.nodes.reverse();
    }
}

#[test]
fn nested_match_guard_keeps_checked_calls_behind_the_outer_exit() {
    let source = r#"
        mod cpu Main {
          struct Store { length: i64 }
          enum Result<T, E> { Ok(T), Err(E) }
          fn begin(n: i64) -> Result<Store, i64> {
            if n < 0 { return Result.Err(3); }
            return Result.Ok(Store { length: n });
          }
          fn finish(store: Store) -> Result<Store, i64> {
            let code: i64 = 6 / store.length;
            if code == 6 { return Result.Ok(store); }
            return Result.Err(code);
          }
          fn main() -> i64 {
            match begin(INPUT) {
              Result.Ok(store) => {
                match finish(store) {
                  Result.Ok(_) => { return 32; }
                  Result.Err(code) => { if code != 3 { return 33; } }
                }
              }
              Result.Err(_) => { return 39; }
            }
            return 4;
          }
        }
    "#;
    for (input, expected) in [
        ("-1", Some(39)),
        ("1", Some(32)),
        ("2", Some(4)),
        ("3", Some(33)),
        ("0", None),
    ] {
        let source = source.replace("INPUT", input);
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
                let executed = |op: &str, arg: usize, value: &str| {
                    yir.nodes
                        .iter()
                        .filter(|n| {
                            n.op.instruction == op
                                && n.op.args[arg] == value
                                && trace.values.contains_key(&n.name)
                        })
                        .count()
                };
                assert_eq!(executed("call_owned_struct", 0, "begin"), 1);
                let selected = usize::from(input != "-1");
                assert_eq!(executed("variant_field", 1, "Result.Ok"), selected);
                assert_eq!(executed("call_owned_struct", 0, "finish"), selected);
            } else {
                let error = trace.err().expect("the selected division must fail");
                assert!(error.contains("by zero"), "{error}");
            }
            yir.nodes.reverse();
        }
    }

    // Guarding the call does not make its arguments, the fallback or a
    // checked expression in the next match safe to evaluate speculatively.
    let source = source.replace("INPUT", "2");
    for (from, to) in [
        (
            "finish(store)",
            "finish(Store { length: 6 / store.length })",
        ),
        ("return 39;", "return 9 / 0;"),
        ("code != 3", "code / 0 != 3"),
    ] {
        let error = crate::pipeline::compile_source(&source.replace(from, to))
            .err()
            .expect("unsupported checked work must remain guarded");
        assert!(
            error.contains("conditional fallible return requires guarded helper lowering"),
            "{error}"
        );
    }
}

#[test]
fn disjunctive_return_guard_stops_after_the_first_failed_record_read() {
    let source = r#"
        mod cpu Main {
          struct Arena { width: i64 }
          enum Option<T> { Some(T), None }
          fn lookup(a: Arena, slot: i64) -> Option<i64> {
            if slot > 2 { return Option.None; }
            return Option.Some(12 / (a.width - slot));
          }
          fn read(a: Arena, slot: i64) -> i64 {
            match lookup(a, slot) {
              Option.Some(n) => { return n; }
              Option.None => { return -1; }
            }
          }
          fn main() -> i64 {
            let a: Arena = Arena { width: WIDTH };
            if read(a, 0) != FIRST || MIDDLE read(a, 1) != 6 || read(a, 2) != 12 {
              return 70;
            }
            return 4;
          }
        }
    "#;
    // Widths one and two would divide by zero on the next read.
    for (width, first, middle, expected, reads) in [
        ("1", "4", "", Some(70), 1),
        ("2", "6", "", Some(70), 2),
        ("3", "4", "", Some(4), 3),
        ("1", "12", "", None, 2),
        ("1", "12", "a.width == 1 ||", Some(70), 1),
        ("3", "4", "a.width == 1 ||", Some(4), 3),
    ] {
        let source = source
            .replace("WIDTH", width)
            .replace("FIRST", first)
            .replace("MIDDLE", middle);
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
                let count = yir
                    .nodes
                    .iter()
                    .filter(|node| {
                        node.op.instruction == "call_i64"
                            && node.op.args[0] == "read"
                            && trace.values.contains_key(&node.name)
                    })
                    .count();
                assert_eq!(count, reads);
            } else {
                let error = trace
                    .err()
                    .expect("a selected read must keep division errors");
                assert!(error.contains("by zero"), "{error}");
            }
            yir.nodes.reverse();
        }
    }
    let source = source
        .replace("WIDTH", "3")
        .replace("FIRST", "4")
        .replace("MIDDLE", "");
    for unsupported in [
        source.replace("read(a, 1)", "read(a, 12 / a.width)"),
        source.replace("read(a, 2)", "6 / a.width"),
    ] {
        let error = crate::pipeline::compile_source(&unsupported)
            .err()
            .expect("checked operands still need their own guard");
        assert!(error.contains("short-circuit RHS"), "{error}");
    }
}

#[test]
fn result_error_guard_preserves_record_tests_and_fallible_continuation() {
    let source = r#"
        mod cpu Main {
          struct Store { count: i64, open: bool }
          enum Option<T> { Some(T), None }
          enum Result<T, E> { Ok(T), Err(E) }
          fn count(store: Store) -> Option<i64> {
            if store.count < 0 { return Option.None; }
            return Option.Some(store.count);
          }
          fn valid(store: Store) -> bool {
            match count(store) {
              Option.Some(n) => { return n <= 4; }
              Option.None => { return false; }
            }
          }
          fn kind_valid(kind: i64) -> bool { return kind >= 1 && kind <= 7; }
          fn occupied(store: Store) -> bool { return 12 / store.count == 12; }
          fn push(store: Store) -> Result<Store, i64> {
            if store.count == 3 { return Result.Err(8); }
            return Result.Ok(Store { count: store.count + 1, open: true });
          }
          fn begin(store: Store, kind: i64) -> Result<Store, i64> {
            if valid(store) == false || store.open || MIDDLE kind_valid(kind) == false {
              return Result.Err(3);
            }
            if store.count >= 4 { return Result.Err(1); }
            let next: Store = push(store)?;
            return Result.Ok(next);
          }
          fn main() -> i64 {
            match begin(Store { count: COUNT, open: OPEN }, KIND) {
              Result.Ok(value) => { return value.count + 10; }
              Result.Err(code) => { return code; }
            }
          }
        }
    "#;
    for (count, open, kind, middle, expected) in [
        (2, false, 1, "", Some(13)),
        (2, false, 8, "", Some(3)),
        (4, false, 7, "", Some(1)),
        (3, false, 1, "", Some(8)),
        (0, true, 1, "occupied(store) ||", Some(3)),
        (1, false, 1, "occupied(store) ||", Some(3)),
        (2, false, 1, "occupied(store) ||", Some(13)),
        (0, false, 1, "occupied(store) ||", None),
    ] {
        let source = source
            .replace("COUNT", &count.to_string())
            .replace("OPEN", if open { "true" } else { "false" })
            .replace("KIND", &kind.to_string())
            .replace("MIDDLE", middle);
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
            } else {
                let error = trace.err().expect("selected record check must run");
                assert!(error.contains("by zero"), "{error}");
            }
            yir.nodes.reverse();
        }
    }
    let source = source
        .replace("COUNT", "2")
        .replace("OPEN", "false")
        .replace("KIND", "1")
        .replace("MIDDLE", "");
    for unsupported in [
        source.replace("Result.Err(3)", "Result.Err(12 / kind)"),
        source.replace("kind_valid(kind)", "kind_valid(12 / kind)"),
        source.replace("kind >= 1 && kind <= 7", "12 / kind > 1"),
    ] {
        let error = crate::pipeline::compile_source(&unsupported)
            .err()
            .expect("a checked expression needs a separate proof");
        assert!(error.contains("short-circuit RHS"), "{error}");
    }
}

#[test]
fn tagged_page_bounds_only_read_the_selected_record_count() {
    let source = r#"
        mod cpu Main {
          struct Pages { width: i64, size: i64 }
          enum Result<T, E> { Ok(T), Err(E) }
          enum Option<T> { Some(T), None }
          fn pages(value: Pages) -> Option<i64> {
            if value.size < 0 { return Option.None; }
            return Option.Some(value.size / value.width);
          }
          fn count(value: Pages) -> i64 {
            print(value.size);
            match pages(value) {
              Option.Some(number) => { return number; }
              Option.None => { return -1; }
            }
          }
          fn identity(value: Pages, index: i64) -> Result<i64, i64> {
            if value.size < 0 { return Result.Err(3); }
            if index < 0 || BOUNDS { return Result.Err(2); }
            return Result.Ok(10 + index);
          }
          fn main() -> i64 {
            match identity(Pages { width: WIDTH, size: SIZE }, INDEX) {
              Result.Ok(number) => { return number; }
              Result.Err(code) => { return code; }
            }
          }
        }
    "#;
    for bound in ["index >= count(value)", "count(value) <= index"] {
        for (width, size, index, expected, reads) in [
            (0, 48, -1, Some(2), 0),
            (0, -1, 0, Some(3), 0),
            (12, 48, 3, Some(13), 1),
            (12, 48, 4, Some(2), 1),
            (0, 48, 3, None, 1),
        ] {
            let input = source
                .replace("BOUNDS", bound)
                .replace("WIDTH", &width.to_string())
                .replace("SIZE", &size.to_string())
                .replace("INDEX", &index.to_string());
            let mut yir = crate::pipeline::compile_source(&input).unwrap().yir;
            for _ in 0..2 {
                let trace = yir_exec::execute_module(&yir);
                if let Some(expected) = expected {
                    let trace = trace.unwrap();
                    let main = yir.functions.iter().find(|f| f.name == "main").unwrap();
                    let result = main.result.as_ref().unwrap();
                    assert_eq!(trace.values[&result.node], yir_core::Value::Int(expected));
                    assert_eq!(
                        trace
                            .events
                            .iter()
                            .filter(|e| e.contains("cpu.print"))
                            .count(),
                        reads
                    );
                } else {
                    let error = trace.err().expect("the selected count divides by zero");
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
}

#[test]
fn checked_result_arms_keep_direct_tails_and_prefix_bindings() {
    let template = r#"
        mod cpu Main {
          struct Text { length: i64 }
          enum Result<T, E> { Ok(T), Err(E) }
          fn append(text: Text, byte: i64) -> Result<Text, i64> {
            if text.length == 2 { return Result.Err(7); }
            return Result.Ok(Text { length: text.length + 1 + 48 / byte });
          }
          fn encode(text: Text, scalar: i64) -> Result<Text, i64> {
            let kind: i64 = scalar + 1;
            if kind <= 0 { return Result.Err(3); }
            if scalar <= 127 { return append(text, scalar % 200); }
            if scalar <= 2047 {
              let first: Text = append(text, 192 + scalar / 64)?;
              return append(first, 128 + scalar % 64);
            }
            return Result.Err(5);
          }
          fn main() -> i64 {
            match encode(Text { length: LENGTH }, SCALAR) {
              Result.Ok(value) => { return value.length; }
              Result.Err(code) => { return code; }
            }
          }
        }
    "#;
    for (length, scalar, expected) in [
        (0, -1, 3),
        (0, 3, 17),
        (0, 200, 2),
        (1, 200, 7),
        (2, 200, 7),
        (0, 2048, 5),
    ] {
        let source = template
            .replace("LENGTH", &length.to_string())
            .replace("SCALAR", &scalar.to_string());
        let yir = crate::pipeline::compile_source(&source).unwrap().yir;
        let trace = yir_exec::execute_module(&yir).unwrap();
        let main = yir.functions.iter().find(|f| f.name == "main").unwrap();
        let result = main.result.as_ref().unwrap();
        assert_eq!(trace.values[&result.node], yir_core::Value::Int(expected));
    }
}

#[test]
fn checked_result_arms_stop_on_the_first_error_and_keep_bytes_selected() {
    let template = r#"
        mod cpu Main {
          struct Text { hash: i64, length: i64 }
          enum Result<T, E> { Ok(T), Err(E) }
          fn append(value: Text, byte: i64) -> Result<Text, i64> {
            print(byte);
            if value.length == 2 { return Result.Err(7); }
            return Result.Ok(Text { hash: value.hash + 48 / byte, length: value.length + 1 });
          }
          fn encode(value: Text, scalar: i64) -> Result<Text, i64> {
            if scalar < 0 { return Result.Err(3); }
            if scalar <= 127 {
              let encoded: Text = append(value, scalar % 200)?;
              return Result.Ok(Text { hash: encoded.hash, length: value.length + 1 });
            }
            if scalar <= 2047 {
              let first: Text = append(value, 192 + scalar / 64)?;
              let second: Text = append(first, 128 + scalar % 64)?;
              return Result.Ok(Text { hash: second.hash, length: value.length + 1 });
            }
            return Result.Err(5);
          }
          fn main() -> i64 {
            match encode(Text { hash: 10, length: LENGTH }, SCALAR) {
              Result.Ok(value) => { return value.hash + value.length; }
              Result.Err(code) => { return code; }
            }
          }
        }
    "#;
    // Scalar 200 makes the first arm's byte zero. It must never be appended.
    for (length, scalar, expected, bytes) in [
        (0, -1, Some(3), vec![]),
        (0, 3, Some(27), vec![3]),
        (0, 200, Some(11), vec![195, 136]),
        (1, 200, Some(7), vec![195, 136]),
        (2, 200, Some(7), vec![195]),
        (0, 2048, Some(5), vec![]),
        (0, 0, None, vec![]),
    ] {
        let source = template
            .replace("LENGTH", &length.to_string())
            .replace("SCALAR", &scalar.to_string());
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
                let emitted = trace
                    .events
                    .iter()
                    .filter(|event| event.contains("cpu.print"))
                    .map(|event| event.rsplit_once(' ').unwrap().1.parse::<i64>().unwrap())
                    .collect::<Vec<_>>();
                assert_eq!(emitted, bytes);
            } else {
                let error = trace.err().expect("the selected byte is zero");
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
fn lowers_nested_value_struct_parameters_through_flattened_helper_abi() {
    let module = parse_nuis_module(
        r#"
        mod cpu Main {
          struct Pair {
            left: i64,
            right: i64
          }

          struct Envelope {
            ready: bool,
            pair: Pair
          }

          fn shift(value: Envelope, delta: i64) -> Envelope {
            return Envelope {
              ready: value.ready,
              pair: Pair {
                left: value.pair.left + delta,
                right: value.pair.right + delta
              }
            };
          }

          fn unused_shift(value: Envelope) -> Envelope {
            return value;
          }

          fn main() -> i64 {
            let source: Envelope = Envelope {
              ready: true,
              pair: Pair { left: 4, right: 7 }
            };
            let shifted: Envelope = shift(source, 3);
            if shifted.ready {
              return shifted.pair.left + shifted.pair.right;
            }
            return 0;
          }
        }
        "#,
    )
    .unwrap();

    let yir = lower_nir_to_yir_builtin_cpu(&module).unwrap();
    let helper = yir
        .functions
        .iter()
        .find(|function| function.name == "shift")
        .expect("aggregate helper boundary");
    assert_eq!(helper.parameters.len(), 4);
    assert_eq!(
        helper
            .parameters
            .iter()
            .map(|parameter| parameter.name.as_str())
            .collect::<Vec<_>>(),
        [
            "value.ready",
            "value.pair.left",
            "value.pair.right",
            "delta"
        ]
    );
    assert!(yir.nodes.iter().any(|node| {
        node.op.instruction == "call_owned_struct"
            && node.op.args.first().is_some_and(|callee| callee == "shift")
            && node.op.args.len() == 6
    }));
    assert!(yir.node_lanes.values().any(|lane| lane == "fn:shift"));
    assert!(yir
        .functions
        .iter()
        .all(|function| function.name != "unused_shift"));
}

#[test]
fn lowers_result_of_owned_struct_through_variant_union_helper_abi() {
    let module = parse_nuis_module(
        r#"
        mod cpu Main {
          enum Result<T, E> {
            Ok(T),
            Err(E)
          }

          struct Packet {
            value: i64,
            ready: bool
          }

          fn checked(packet: Packet, accept: bool) -> Result<Packet, i64> {
            if accept {
              return Result.Ok(packet);
            }
            return Result.Err(9);
          }

          fn main() -> i64 {
            let packet: Packet = Packet { value: 33, ready: true };
            match checked(packet, true) {
              Result.Ok(value) => {
                if value.ready { return value.value; }
                return 0;
              }
              Result.Err(error) => { return error; }
            }
          }
        }
        "#,
    )
    .unwrap();

    let yir = lower_nir_to_yir_builtin_cpu(&module).unwrap();
    let returned = yir
        .nodes
        .iter()
        .find(|node| {
            node.op.instruction == "return_owned_struct"
                && yir
                    .node_lanes
                    .get(&node.name)
                    .is_some_and(|lane| lane == "fn:checked")
        })
        .expect("owned Result helper return");
    assert_eq!(returned.op.args.len(), 2);
    assert!(returned.op.args[1].starts_with("__nuis_variant_union__Result{"));
    assert!(yir.nodes.iter().any(|node| {
        node.op.instruction == "call_owned_struct"
            && node
                .op
                .args
                .first()
                .is_some_and(|callee| callee == "checked")
            && node.op.args[1].starts_with("__nuis_variant_union__Result{")
    }));
    let llvm_ir = yir_lower_llvm::emit_module(&yir).expect("owned Result ABI LLVM lowering");
    assert!(llvm_ir.contains("define i64 @nuis_fn_checked("));
    assert!(llvm_ir.contains("call ptr @nuis_scheduler_owned_aggregate_alloc_v1"));
    assert!(!llvm_ir.contains("deferred lowering for cpu.return_owned_struct"));
}

#[test]
fn lowers_bootstrap_scanner_unit_enum_guard_through_variant_union_abi() {
    let module = parse_nuis_module(include_str!(
        "../../../../tests/fixtures/bootstrap/accepted/compiler_scanner.ns"
    ))
    .unwrap();

    let yir = lower_nir_to_yir_builtin_cpu(&module).unwrap();
    let guarded = yir
        .nodes
        .iter()
        .find(|node| {
            node.op.instruction == "guard_return"
                && node
                    .op
                    .args
                    .get(2)
                    .is_some_and(|layout| layout.contains("__nuis_variant_union__ScanError{"))
        })
        .expect("guarded Result return with nested ScanError layout");
    assert_eq!(guarded.op.args.len(), 3);
    assert!(guarded.op.args[2].contains("__nuis_variant_union__ScanError{"));
    assert!(guarded.op.args[2].contains("ScanError.InvalidRange{}"));

    let llvm_ir = yir_lower_llvm::emit_module(&yir).expect("bootstrap scanner ABI lowering");
    assert!(llvm_ir.contains("call ptr @nuis_scheduler_owned_aggregate_alloc_v1"));
    assert!(!llvm_ir.contains("deferred lowering for cpu.guard_return"));
}
