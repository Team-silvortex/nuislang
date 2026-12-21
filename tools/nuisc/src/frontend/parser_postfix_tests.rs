use super::*;
use crate::frontend::lexer::tokenize;

fn expr(source: &str) -> AstExpr {
    let mut parser = Parser::new(tokenize(source).unwrap());
    let value = parser.parse_expr().unwrap();
    parser.expect_eof().unwrap();
    value
}

// Exercise the outer postfix loop independently of name and infix parsing.
// Compare the stopping point even on errors: assignment probes may rewind it.
#[cfg(nuis_token_hex_native)]
#[test]
fn candidate_postfix_chains_match_the_seed_ast_error_and_cursor() {
    let primaries = [
        "a",
        "Z",
        "(a.f)",
        "(T.unit)",
        "f(0)",
        "(a)",
        "(|x: i64| -> i64 { return x; })",
        "1",
        "T.Item { value: x }",
    ];
    let suffixes = [
        "",
        "()",
        "(a, b)",
        ".next",
        ".next()",
        ".read<i64>(a)",
        ".pick<Box<i64>>()",
        "[a + 1]",
        "[g(1)?]",
        "?",
        "??",
        ".Upper(1)",
        ".item { value: 1 }",
    ];
    let endings = [
        "",
        " + 1",
        " == ok && b",
        " < t > x",
        ".f<T> < k",
        "?.ready()",
        "?[1].x",
        ".bad<T,>(1)",
        "(",
        "[x",
        "[]",
        ".",
        "?.",
        ".f(, )",
        " < a <= b",
        "(T { a: 1 })",
    ];
    for primary in primaries {
        for first in suffixes {
            for second in suffixes {
                for tail in endings {
                    let source = format!("{primary}{first}{second}{tail}");
                    let tokens = tokenize(&source).unwrap();
                    for literals in [false, true] {
                        let mut seed = Parser::new(tokens.clone());
                        let mut native = Parser::new(tokens.clone());
                        seed.allow_struct_literals = literals;
                        native.allow_struct_literals = literals;
                        let expected = seed.parse_reference_postfix();
                        let actual = native.parse_postfix();
                        assert_eq!(actual, expected, "{source}, literals={literals}");
                        assert_eq!(native.cursor, seed.cursor, "{source}, literals={literals}");
                        assert_eq!(native.allow_struct_literals, literals);
                        assert_eq!(native.expression_depth, 0);
                    }
                }
            }
        }
    }
}

#[cfg(nuis_token_hex_native)]
#[test]
fn candidate_arguments_match_the_seed_including_the_unconsumed_closer() {
    for prefix in ["", "value", "value,", "wrap(a, b),", "value,,"] {
        for item in [
            "",
            "next()",
            "make<T>(x)?.cells[i].read()",
            "Packet { value: 1 }",
            "(|x: i64| -> i64 { return x; })(3)",
            "accept(Packet { value: })",
        ] {
            for end in ["", ")", ",)", ", end)", "]", " other)", " {"] {
                let source = format!("{prefix} {item}{end}");
                let tokens = tokenize(&source).unwrap();
                let mut seed = Parser::new(tokens.clone());
                let mut candidate = Parser::new(tokens);
                candidate.allow_struct_literals = false;
                let expected = seed.parse_reference_argument_list(')');
                let actual = candidate.parse_argument_list(')');
                assert_eq!(actual, expected, "{source}");
                assert_eq!(candidate.cursor, seed.cursor, "{source}");
                assert_eq!(candidate.expression_depth, 0);
                assert!(!candidate.allow_struct_literals);
            }
        }
    }
}

#[test]
fn postfix_reduces_left_to_right_before_unary_and_infix() {
    let source = "factory()(x).read<Box<i64>>(k)?.items[i + 1]?.value";
    let explicit = "((((((factory())(x)).read<Box<i64>>(k))?).items[i + 1])?).value";
    assert_eq!(expr(source), expr(explicit));
    assert_eq!(
        expr(&format!("!{source} && b")),
        expr(&format!("(!({source})) && b"))
    );

    let AstExpr::FieldAccess { base, field } = expr(source) else {
        panic!()
    };
    assert_eq!(field, "value");
    let AstExpr::Try(index) = *base else { panic!() };
    let AstExpr::Call {
        callee,
        generic_args,
        args,
    } = *index
    else {
        panic!()
    };
    assert_eq!(callee, "load_at");
    assert!(generic_args.is_empty());
    let [AstExpr::FieldAccess { base, field }, offset] = args.as_slice() else {
        panic!()
    };
    assert_eq!(field, "items");
    assert_eq!(offset, &expr("i + 1"));
    let AstExpr::Try(method) = base.as_ref() else {
        panic!()
    };
    let AstExpr::MethodCall {
        receiver,
        method,
        generic_args,
        args,
    } = method.as_ref()
    else {
        panic!()
    };
    assert_eq!(method, "read");
    assert_eq!(generic_args[0].name, "Box");
    assert_eq!(generic_args[0].generic_args[0].name, "i64");
    assert_eq!(args, &[expr("k")]);
    assert!(matches!(receiver.as_ref(), AstExpr::Invoke { callee, args }
        if callee.as_ref() == &expr("factory()") && args == &[expr("x")]));
    assert!(matches!(expr("next()??"), AstExpr::Try(inner) if *inner == expr("next()?")));
}

#[test]
fn postfix_distinguishes_names_methods_qualified_paths_and_values() {
    assert_eq!(expr("(f)(a)"), expr("f(a)"));
    assert!(matches!(expr("(x.f)(1)"), AstExpr::Invoke { callee, .. } if *callee == expr("x.f")));
    assert!(
        matches!(expr("(Type.part)(1)"), AstExpr::Call { callee, .. } if callee == "Type.part")
    );
    assert!(matches!(expr("Type.new()"), AstExpr::Call { callee, .. } if callee == "Type.new"));
    assert!(
        matches!(expr("Type.part.new<i64>()"), AstExpr::MethodCall { receiver, method, generic_args, .. }
        if *receiver == expr("Type.part") && method == "new" && generic_args[0].name == "i64")
    );
    assert!(
        matches!(expr("(Type.part).new<i64>(1)"), AstExpr::Call { callee, generic_args, .. }
        if callee == "Type.part.new" && generic_args[0].name == "i64")
    );
    for source in [
        "Type.new().next(1)",
        "Type[0].next(1)",
        "Type?.next(1)",
        "Type.part { a: 1 }.next(1)",
        "lower.Upper.next(1)",
    ] {
        assert!(
            matches!(expr(source), AstExpr::MethodCall { method, .. } if method == "next"),
            "{source}"
        );
    }
    assert!(
        matches!(expr("(Type.part) { a: 1 }.a"), AstExpr::FieldAccess { base, .. }
        if matches!(base.as_ref(), AstExpr::StructLiteral { type_name, .. } if type_name == "Type.part"))
    );
}

#[test]
fn postfix_stops_at_delimiters_and_preserves_assignment_probes() {
    for tail in [
        ";",
        ")",
        ",",
        "]",
        "}",
        "=",
        "< T > limit",
        "< Box<T,>(x)",
        "&& y",
        "->",
        "word",
    ] {
        let mut parser = Parser::new(tokenize(&format!("row()?.cell {tail}")).unwrap());
        assert_eq!(parser.parse_postfix().unwrap(), expr("row()?.cell"));
        assert_eq!(
            &parser.tokens[parser.cursor..],
            tokenize(tail).unwrap(),
            "{tail}"
        );
    }
    let mut parser = Parser::new(tokenize("Type.part { return 1; }").unwrap());
    parser.allow_struct_literals = false;
    assert_eq!(parser.parse_expr().unwrap(), expr("Type.part"));
    assert!(parser.peek_symbol('{'));
    let mut parser = Parser::new(tokenize("source()?.rows[i].cells[j] = value;").unwrap());
    let Some(AstStmt::Expr(store)) = parser.try_parse_assignment_stmt().unwrap() else {
        panic!()
    };
    assert_eq!(store, expr("store_at(source()?.rows[i].cells, j, value)"));
    parser.expect_eof().unwrap();
    let mut parser = Parser::new(tokenize("read()?.cells[i] == 1;").unwrap());
    assert!(parser.try_parse_assignment_stmt().unwrap().is_none());
    assert_eq!(parser.cursor, 0);
}

#[test]
fn postfix_errors_restore_argument_mode_and_expression_budget() {
    for (source, expected) in [
        ("fetch()?.", "expected identifier, found end of input"),
        ("fetch()?.items[]", "found symbol `]`"),
        ("fetch()?.items[0", "expected `]`, found end of input"),
        ("fetch()?.read<T>(row[1], )", "found symbol `)`"),
        ("factory()(arg", "expected `)`, found end of input"),
    ] {
        let mut parser = Parser::new(tokenize(source).unwrap());
        parser.allow_struct_literals = false;
        let error = parser.parse_expr().unwrap_err();
        assert!(error.contains(expected), "{source}: {error}");
        assert_eq!(parser.expression_depth, 0);
        assert!(!parser.allow_struct_literals);
    }
}
