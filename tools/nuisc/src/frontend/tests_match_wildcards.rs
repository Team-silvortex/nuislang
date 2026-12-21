use super::parse_nuis_module;
use crate::pipeline::compile_source;
use yir_core::Value;

fn result_and_projections(source: &str, expected: i64) -> Vec<(String, String)> {
    let yir = compile_source(source)
        .unwrap_or_else(|err| panic!("{source}: {err}"))
        .yir;
    let trace = yir_exec::execute_module(&yir).unwrap_or_else(|err| panic!("{source}: {err}"));
    let main = yir.functions.iter().find(|f| f.name == "main").unwrap();
    let result = main.result.as_ref().unwrap();
    assert_eq!(trace.values[&result.node], Value::Int(expected), "{source}");
    // Unselected binding nodes in a select must remain unresolved.
    yir.nodes
        .iter()
        .filter(|n| {
            n.op.module == "cpu"
                && n.op.instruction == "variant_field"
                && trace.values.contains_key(&n.name)
        })
        .map(|n| {
            if let Some(Value::Struct(record)) = trace.values.get(&n.op.args[0]) {
                assert_eq!(record.type_name, n.op.args[1], "{source}");
            }
            (n.op.args[1].clone(), n.op.args[2].clone())
        })
        .collect()
}

#[test]
fn guarded_wildcards_and_ignored_slots_do_not_bind() {
    for (n, expected) in [(1, 21), (2, 42), (3, 88)] {
        result_and_projections(
            &format!(
                "mod cpu Main {{
            fn main() -> i64 {{
                let n: i64 = {n};
                let p: (i64, i64) = (n, n + 20);
                match p {{
                    (_, value) if value == 21 => {{ return value; }}
                    _ if n == 2 => {{ return n + 40; }}
                    _ => {{ return 88; }}
                }}
            }}
        }}"
            ),
            expected,
        );
    }
}

#[test]
fn single_match_arm_keeps_empty_blocks_effects_and_terminals() {
    for (body, expected) in [
        ("match x { _ => {} } return x;", 20),
        ("match x { _ => { x = x + 1; x = x + 2; } } return x;", 23),
        ("match x { _ => { let x: i64 = x + 2; return x; } } return 99;", 22),
        ("match x { _ => { let x: i64 = x + 2; } } return x;", 20),
        ("let y: i64 = match x { _ => { let x: i64 = x + 2; x } }; return x + y;", 42),
        ("const y: i64 = match x { _ => { let n: i64 = 2; x + n } }; return y;", 22),
        ("let p: Packet = Packet.Number(x + 2); match p { Packet.Number(x) => { let y: i64 = x; return y; } } return 99;", 22),
        ("let p: Packet = Packet.Number(x + 2); let y: i64 = match p { Packet.Number(x) => { x } }; return x + y;", 42),
    ] {
        result_and_projections(&format!("mod cpu Main {{
            enum Packet {{ Number(i64) }}
            fn main() -> i64 {{ let mut x: i64 = 20; {body} }}
        }}"), expected);
    }
    let err = parse_nuis_module(
        "mod cpu Main { fn main() -> i64 {
        match 1 { _ => { let hidden: i64 = 2; } } return hidden;
    } }",
    )
    .unwrap_err();
    assert!(err.contains("unknown value `hidden`"), "{err}");
}

#[test]
fn private_match_names_stay_out_of_binding_diagnostics() {
    for stmt in [
        "let x: i64 = false;",
        "let x: i64 = 1; const x: i64 = false;",
        "let mut x: i64 = 1; x = false;",
    ] {
        let source = format!(
            "mod cpu Main {{ fn f(x: i64) -> i64 {{
            match x {{ _ => {{ {stmt} return x; }} }} return x;
        }} }}"
        );
        assert_eq!(
            parse_nuis_module(&source).unwrap_err(),
            "binding `x` expected type `i64`, found `bool`"
        );
    }
}

#[test]
fn a_partial_payload_does_not_make_a_match_exhaustive() {
    for (decl, value, pattern) in [
        ("Code(i64)", "Code(3)", "Code(1 | 2)"),
        ("Code(i64)", "Code(3)", "Code(1..=2)"),
        (
            "Code { tag: i64 }",
            "Code { tag: 3 }",
            "Code { tag: 1 | 2 }",
        ),
    ] {
        let source = format!(
            "mod cpu Main {{
            enum E {{ {decl} }}
            fn main() -> i64 {{
                let event: E = E.{value};
                match event {{ E.{pattern} => {{ return 10; }} }}
            }}
        }}"
        );
        let err = parse_nuis_module(&source).unwrap_err();
        assert!(
            err.contains("requires a final unguarded `_` arm"),
            "{source}: {err}"
        );
    }
}

#[test]
fn skipped_variant_never_projects_its_payload_even_in_nested_fallbacks() {
    for arms in [
        "E.Code(n) => { n } _ => { 42 }",
        "E.Code(n) if n == 1 || n == 2 => { n } _ => { 42 }",
        "E.Pair { tag: 1 | 2, value: n } => { n } _ => { 42 }",
        "E.Idle => { 42 } E.Code(v) => { v } E.Pair { tag: t, value: v } => { v + t }",
        "E.Code(1 | 2) | E.Idle => { 42 } _ => { 0 }",
        "E.Idle | E.Code(1 | 2) => { 42 } _ => { 0 }",
    ] {
        let source = format!(
            "mod cpu Main {{
            enum E {{ Idle, Code(i64), Pair {{ tag: i64, value: i64 }} }}
            fn main() -> i64 {{
                let event: E = E.Idle;
                let answer: i64 = match event {{ {arms} }};
                return answer;
            }}
        }}"
        );
        assert_eq!(result_and_projections(&source, 42), vec![], "{source}");
    }
}

#[test]
fn single_field_struct_payloads_use_ordinary_fields_even_through_aliases() {
    for (decl, ty) in [
        ("struct Just { value: i64 }", "Just"),
        ("struct Just<T> { value: T }", "Just<i64>"),
        (
            "type Alias<T> = Just<T>; struct Just<T> { value: T }",
            "Alias<i64>",
        ),
    ] {
        for (n, expected) in [(1, 41), (2, 41), (7, 7), (8, 9)] {
            let source = format!(
                "mod cpu Main {{
                {decl}
                fn main() -> i64 {{
                    let p = {ty}({n});
                    match p {{
                        {ty}(1 | 2) => {{ return 41; }}
                        {ty}(payload) if payload == 7 => {{ return payload; }}
                        _ => {{ return 9; }}
                    }}
                }}
            }}"
            );
            assert_eq!(
                result_and_projections(&source, expected),
                vec![],
                "{source}"
            );
        }
    }
}

#[test]
fn proven_enum_window_accepts_field_alternatives_but_not_foreign_projections() {
    for (value, expected) in [
        ("Code(1)", 11),
        ("Code(3)", 20),
        ("Pair { tag: 2, value: 42 }", 42),
    ] {
        let source = format!(
            "mod cpu Main {{
            enum E {{ Idle, Code(i64), Pair {{ tag: i64, value: i64 }} }}
            fn main() -> i64 {{
                let e: E = E.{value};
                match e {{
                    E.Idle | E.Code(1 | 2) => {{ return 11; }}
                    E.Pair {{ tag: 1 | 2, value: v }} => {{ return v; }}
                    _ => {{ return 20; }}
                }}
            }}
        }}"
        );
        let reads = result_and_projections(&source, expected);
        assert!(!reads.is_empty());
        for (tag, _) in reads {
            assert!(
                value.starts_with(tag.strip_prefix("E.").unwrap()),
                "{source} read {tag}"
            );
        }
    }
}
