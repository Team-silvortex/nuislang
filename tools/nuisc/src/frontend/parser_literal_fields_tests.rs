use super::*;
use crate::frontend::lexer::tokenize;

fn parser(source: &str) -> Parser {
    Parser::new(tokenize(source).unwrap())
}

fn expr(source: &str) -> AstExpr {
    let mut p = parser(source);
    let expr = p.parse_expr().unwrap();
    p.expect_eof().unwrap();
    expr
}

#[test]
fn literal_fields_preserve_order_duplicates_and_nested_expression_boundaries() {
    let expected = vec![
        ("b".into(), expr("make<A, B>(x, y)?.data[i + 1]")),
        ("a".into(), expr("Cell<i64> { value: f(1, 2), }")),
        ("b".into(), expr("(x, y)")),
    ];
    for (head, name) in [
        ("Pair", "Pair"),
        ("(Pair)", "Pair"),
        ("Pkg.Pair", "Pkg.Pair"),
        ("(Pkg.Pair)", "Pkg.Pair"),
        ("Pair<Cell<i64>>", "Pair"),
    ] {
        for tail in ["", ", /* after the last field */"] {
            let source = format!(
                "{head} {{ b: make<A, B>(x, y)?.data[i + 1], a: Cell<i64> {{ value: f(1, 2), }}, b: (x, y){tail} }}.a"
            );
            let AstExpr::FieldAccess { base, field } = expr(&source) else {
                panic!("{source}")
            };
            assert_eq!(field, "a");
            let AstExpr::StructLiteral {
                type_name,
                type_args,
                fields,
            } = *base
            else {
                panic!("{source}")
            };
            assert_eq!(type_name, name);
            assert_eq!(type_args.len(), usize::from(head.contains('<')));
            assert_eq!(fields, expected);
        }
    }
}

#[test]
fn literal_fields_leave_the_closer_and_restore_condition_context() {
    for body in ["}", "x: 1}", "x: 1,}", "x: T { a: 1, }, y: U {},}"] {
        let mut p = parser(&format!("{body}.next()"));
        p.parse_struct_field_list().unwrap();
        assert_eq!(&p.tokens[p.cursor..], tokenize("}.next()").unwrap());
    }
    for condition in [
        "flag",
        "Type.Flag",
        "accept(Pair { a: Empty {}, b: Cell<i64> { value: n, }, })",
        "accept((Type.Flag) { on: true, }) && ready",
    ] {
        let mut p = parser(&format!("{condition} {{ return 1; }}"));
        assert_eq!(p.parse_condition_expr().unwrap(), expr(condition));
        assert!(p.peek_symbol('{'));
        assert!(p.allow_struct_literals);
        assert_eq!(p.expression_depth, 0);
    }
    let mut p = parser("accept(Pair { a: Cell { value: }, }) { return 1; }");
    assert!(p.parse_condition_expr().is_err());
    assert!(p.allow_struct_literals);
    assert_eq!(p.expression_depth, 0);
}

#[test]
fn literal_field_errors_use_the_original_token_and_delimiter_owner() {
    for (suffix, expected) in [
        ("", "expected identifier, found end of input"),
        ("x", "expected `:`, found end of input"),
        ("x:", "expected value, found end of input"),
        ("x: 1", "expected `}`, found end of input"),
        ("x: 1,", "expected identifier, found end of input"),
        ("x: 1 y: 2 }", "expected `}`, found identifier `y`"),
        ("x: 1,, }", "expected identifier, found symbol `,`"),
        ("x: f(1,) }", "found symbol `)`"),
        (
            "x: 1, true: 2 }",
            "expected identifier, found identifier `true`",
        ),
        (
            "x: Cell { y: 2, ] }",
            "expected identifier, found symbol `]`",
        ),
    ] {
        for head in ["Cell<i64>", "(Ns.Cell)"] {
            let mut p = parser(&format!("{head} {{ {suffix}"));
            let error = p.parse_expr().unwrap_err();
            assert!(error.contains(expected), "{head}: {suffix}: {error}");
            assert_eq!(p.expression_depth, 0);
            assert!(p.allow_struct_literals);
        }
    }
}

#[test]
fn literal_fields_charge_depth_per_value_not_per_sibling() {
    let wide = "x: T {}, ".repeat(512);
    let AstExpr::StructLiteral { fields, .. } = expr(&format!("T {{ {wide} }}")) else {
        panic!()
    };
    assert_eq!(fields.len(), 512);
    for depth in [31, 32, 128] {
        let mut p = parser(&format!(
            "{}0{}",
            "T { x: ".repeat(depth),
            ", }".repeat(depth)
        ));
        let result = p.parse_expr();
        if depth == 31 {
            result.unwrap();
            p.expect_eof().unwrap();
        } else {
            assert_eq!(
                result.unwrap_err(),
                "source expression nesting exceeds parser limit of 32"
            );
        }
        assert_eq!(p.expression_depth, 0);
    }
}

// The nested value parser is shared here; full cold builds compare independent
// compilers. Check the cursor too, including where a caller would diagnose '}'.
#[cfg(nuis_token_hex_native)]
#[test]
fn candidate_literal_fields_match_the_seed_ast_error_and_cursor() {
    for prefix in ["", "x: 1,", "x: f(a, b), y: 2,", "x: 1 ", "a: (1, 2),", ","] {
        for item in [
            "",
            "x: 1",
            "x: T {}",
            "y: Outer<T> { v: T { a: 1, }, }",
            "f: fnc<A, B>(a, b)?.items[i]",
            "x: a < b && b > c",
            "g: (|n: i64| -> i64 { return n; })(2)",
            "x: if flag { 1 } else { 2 }",
            "a: call(T { x: })",
            "true: 0",
            "a 1",
            "x:",
        ] {
            for end in [
                "", "}", ",}", ", z: 1 }", ",,}", ",", " y: 2 }", "]", ")", "}.f()",
            ] {
                let source = format!("{prefix} {item}{end}");
                let tokens = tokenize(&source).unwrap();
                for mode in [false, true] {
                    let mut seed = Parser::new(tokens.clone());
                    let mut native = Parser::new(tokens.clone());
                    seed.allow_struct_literals = mode;
                    native.allow_struct_literals = mode;
                    let expected = seed.parse_reference_struct_fields();
                    let actual = native.parse_struct_field_list();
                    assert_eq!(actual, expected, "{source}, mode={mode}");
                    assert_eq!(native.cursor, seed.cursor, "{source}, mode={mode}");
                    assert_eq!(native.allow_struct_literals, mode);
                    assert_eq!(native.expression_depth, 0);
                }
            }
        }
    }
}
