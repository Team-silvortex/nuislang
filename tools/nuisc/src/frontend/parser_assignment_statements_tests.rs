use super::*;
use crate::frontend::lexer::tokenize;

fn parser(source: &str) -> Parser {
    Parser::new(tokenize(source).unwrap())
}

fn statement(source: &str) -> AstStmt {
    let mut p = parser(source);
    let stmt = p.parse_stmt().unwrap();
    p.expect_eof().unwrap();
    stmt
}

fn expr(source: &str) -> AstExpr {
    let mut p = parser(source);
    let value = p.parse_expr().unwrap();
    p.expect_eof().unwrap();
    value
}

fn assert_pinned_update(body: &[AstStmt], base: AstExpr, op: AstBinaryOp) -> &str {
    let [AstStmt::Let {
        mutable: false,
        name,
        ty: None,
        value,
    }, AstStmt::Expr(AstExpr::Call { callee, args, .. })] = body
    else {
        panic!("expected an index binding and a single store: {body:?}");
    };
    assert!(name.contains('$'));
    assert_eq!(value, &expr("slot(n)"));
    assert_eq!(callee, "store_at");
    let index = AstExpr::Var(name.clone());
    let load = AstExpr::Call {
        callee: "load_at".into(),
        generic_args: vec![],
        args: vec![base.clone(), index.clone()],
    };
    let update = AstExpr::Binary {
        op,
        lhs: Box::new(load),
        rhs: Box::new(expr("payload(n)")),
    };
    assert_eq!(args, &[base, index, update]);
    name
}

#[test]
fn indexed_updates_capture_receiver_then_index_once_per_statement() {
    for (symbol, op) in [
        ("+", AstBinaryOp::Add),
        ("-", AstBinaryOp::Sub),
        ("*", AstBinaryOp::Mul),
        ("/", AstBinaryOp::Div),
        ("%", AstBinaryOp::Rem),
    ] {
        let mut p = parser(&format!(
            "{{ make_view()[slot(n)] {symbol}= payload(n); buf[slot(n)] {symbol} /* gap */ = payload(n); buf[0] }}"
        ));
        let body = p.parse_block_with_tail_expr().unwrap();
        p.expect_eof().unwrap();
        let AstStmt::Let {
            mutable: false,
            name,
            value,
            ty: None,
        } = &body[0]
        else {
            panic!("receiver not bound first: {body:?}");
        };
        assert_eq!(value, &expr("make_view()"));
        let first = assert_pinned_update(&body[1..3], AstExpr::Var(name.clone()), op);
        let second = assert_pinned_update(&body[3..5], expr("buf"), op);
        assert_ne!(name, first);
        assert_ne!(first, second);
        assert_eq!(body[5..], [statement("return buf[0];")]);
    }
    // Explicit repeated calls do not express a shared place.
    assert_eq!(
        statement("buf[slot(n)] = buf[slot(n)] + payload(n);"),
        statement("store_at(buf, slot(n), load_at(buf, slot(n)) + payload(n));"),
    );
}

#[test]
fn index_bindings_stay_inside_their_block_and_never_escape_a_failed_probe() {
    let mut body = vec![statement("before();")];
    let original = body.clone();
    for input in ["buf[slot(n)] += ;", "make_view()[slot(n)] += payload(n) }"] {
        assert!(parser(input).parse_stmt_into(&mut body).is_err());
        assert_eq!(body, original);
    }
    let mut p = parser("buf[slot(n)] == payload(n);");
    assert_eq!(p.try_assignment_with_prefix(&mut body), Ok(None));
    assert_eq!(p.cursor, 0);
    assert_eq!(body, original);
    let mut p = parser("{ if ready { buf[slot(n)] += payload(n); } after(); }");
    let body = p.parse_stmt_block().unwrap();
    let [AstStmt::If {
        then_body,
        else_body,
        ..
    }, after] = body.as_slice()
    else {
        panic!("binding outside the branch: {body:?}");
    };
    assert!(else_body.is_empty());
    assert_pinned_update(then_body, expr("buf"), AstBinaryOp::Add);
    assert_eq!(after, &statement("after();"));
}

#[test]
fn assignment_targets_and_calls_keep_the_original_tree() {
    assert_eq!(
        statement("x = 2;"),
        AstStmt::AssignLocal {
            name: "x".into(),
            value: AstExpr::Int(2)
        }
    );
    assert_eq!(
        statement("buf[i] = rhs(n);"),
        statement("store_at(buf, i, rhs(n));")
    );
    assert_eq!(
        statement("node.value = 7;"),
        statement("store_value(node, 7);")
    );
    assert_eq!(
        statement("node.next = other;"),
        statement("store_next(node, other);")
    );
    for op in ["+", "-", "*", "/", "%"] {
        assert_eq!(
            statement(&format!("x {op} /* gap */ = y + 3;")),
            statement(&format!("x = x {op} (y + 3);"))
        );
        assert_eq!(
            statement(&format!("buf[i] {op}= f(n);")),
            statement(&format!("store_at(buf, i, load_at(buf, i) {op} f(n));"))
        );
    }
    assert_eq!(
        statement("node.value += n;"),
        statement("store_value(node, node.value + n);")
    );
    assert_eq!(statement("print(2);"), AstStmt::Print(AstExpr::Int(2)));
    assert!(matches!(
        statement("s.print(n);"),
        AstStmt::Expr(AstExpr::MethodCall { .. })
    ));
    assert!(matches!(
        statement("f(n);"),
        AstStmt::Expr(AstExpr::Call { .. })
    ));
    assert!(matches!(
        statement("get()(n);"),
        AstStmt::Expr(AstExpr::Invoke { .. })
    ));
    assert!(matches!(
        statement("x = /* gap */ = n;"),
        AstStmt::Expr(AstExpr::Binary {
            op: AstBinaryOp::Eq,
            ..
        })
    ));
}

#[test]
fn incomplete_probes_restore_the_checkpoint_but_committed_writes_never_retry() {
    for source in [
        "f(n);",
        "n == 1;",
        "!false;",
        "-n;",
        "*p;",
        "x.y(1)[i]?.field;",
        "f(1, );",
        "buf[i = 3;",
        "buf[",
        "obj.",
        "(",
        "",
    ] {
        let mut p = parser(&format!("before {source}"));
        p.expect_word("before").unwrap();
        p.allow_struct_literals = false;
        p.expression_depth = 5;
        assert_eq!(p.try_parse_assignment_stmt(), Ok(None), "{source}");
        assert_eq!(p.cursor, 1, "{source}");
        assert!(!p.allow_struct_literals);
        assert_eq!(p.expression_depth, 5);
        let mut fresh = parser(source);
        fresh.allow_struct_literals = false;
        fresh.expression_depth = 5;
        assert_eq!(p.parse_stmt(), fresh.parse_stmt(), "{source}");
        assert_eq!(p.cursor, fresh.cursor + 1, "{source}");
    }

    for (source, expected, rest) in [
        ("x = ; after", "found symbol `;`", "after"),
        ("x += 1 } after", "expected `;`, found symbol `}`", "after"),
        ("x[0] = f(n; next", "expected `)`, found symbol `;`", "next"),
        ("x[i] %= ; after", "found symbol `;`", "after"),
        (
            "f(n) = 1; next",
            "assignment target is not supported",
            "next",
        ),
        ("node.len *= 1; next", "`.len` is read-only", "next"),
    ] {
        let mut p = parser(&format!("before {source}"));
        p.expect_word("before").unwrap();
        let err = p.try_parse_assignment_stmt().unwrap_err();
        assert!(err.contains(expected), "{source}: {err}");
        assert_eq!(p.tokens[p.cursor..], tokenize(rest).unwrap(), "{source}");
    }
}

#[test]
fn full_expression_and_print_diagnostics_keep_delimiter_priority() {
    for (source, expected, rest) in [
        ("f(1, ); next", "found symbol `)`", "; next"),
        (
            "buf[i = 4; next",
            "expected `]`, found symbol `=`",
            "4; next",
        ),
        (
            "n + 1 = 4; next",
            "assignment target is not supported",
            "next",
        ),
        ("!n = 4; next", "assignment target is not supported", "next"),
        ("n + 1 = ; next", "found symbol `;`", "next"),
        ("n + 1 = 4 } next", "expected `;`, found symbol `}`", "next"),
        ("n + 1 += 4;", "found symbol `=`", "4;"),
        (
            "print<i64>(); next",
            "print does not accept explicit generic arguments",
            "next",
        ),
        (
            "print(); next",
            "print requires exactly one argument",
            "next",
        ),
        ("print() } next", "expected `;`, found symbol `}`", "next"),
        (
            "print(1, 2) = n; next",
            "assignment target is not supported",
            "next",
        ),
    ] {
        let mut p = parser(source);
        let err = p.parse_stmt().unwrap_err();
        assert!(err.contains(expected), "{source}: {err}");
        assert_eq!(p.tokens[p.cursor..], tokenize(rest).unwrap(), "{source}");
    }
}

#[test]
fn assignment_effects_fixture_preserves_the_tail_and_both_rewinds() {
    let source = include_str!("../../../../scripts/bootstrap/fixtures/assignment_effects.ns");
    let tree = parser(source).parse_module().unwrap();
    let body = &tree
        .functions
        .iter()
        .find(|f| f.name == "main")
        .unwrap()
        .body;
    assert_eq!(body[9], statement("host_stdout_write(text_handle(\"A\"));"));
    assert_eq!(
        body[10],
        statement("store_at(buf, slot(n), payload(total));")
    );
    assert_eq!(
        body[12],
        statement("host_stdout_write(text_handle(\"C\"));")
    );
    assert_pinned_update(&body[13..15], expr("buf"), AstBinaryOp::Add);
    assert_eq!(body[15], AstStmt::Print(AstExpr::Int(123)));
    assert_eq!(body[16], statement("!gate(n);"));
    assert_eq!(body[17], statement("n == bump(n);"));
    assert_eq!(
        body[18],
        statement("host_stdout_write(text_handle(\"Z\"));")
    );
    assert_eq!(body[19], statement("return load_at(buf, i);"));
    assert_eq!(body.len(), 20);
    #[cfg(nuis_token_hex_native)]
    {
        let mut seed = parser(source);
        seed.reference_control = true;
        seed.reference_blocks = true;
        assert_eq!(tree, seed.parse_module().unwrap());
    }
}

#[cfg(nuis_token_hex_native)]
#[test]
fn candidate_assignments_match_reference_for_targets_errors_and_cursors() {
    #[derive(Clone, Copy, Debug)]
    enum Site {
        Probe,
        Statement,
        Block,
        Function,
        Control,
    }
    use Site::*;
    let mut count = 0;
    for target in [
        "x",
        "(x)",
        "buf[i]",
        "buf[f(2)]",
        "load_at(buf, 0)",
        "load_at(buf)",
        "load_at<T>(b, i)",
        "node.value",
        "node.next",
        "node.len",
        "node.data",
        "f(n)",
        "obj.f(n)",
        "f()(1)",
        "f(n)?.x[i]",
        "print(n)",
        "print<T>()",
        "!ok",
        "x + n",
        "(n + x)",
        "x[",
        "f(1,",
        "obj.",
        "Type { x: 1 }",
    ] {
        for op in [
            "",
            "=",
            "+=",
            "-=",
            "*=",
            "/=",
            "%=",
            "==",
            "!=",
            "<=",
            ">=",
            "= /* gap */ =",
            "+ /* gap */ =",
            "^=",
        ] {
            for tail in [
                "",
                "}",
                "; item }",
                "2; }",
                "f(n)[0]; return n; }",
                "n + ; }",
            ] {
                let source = format!("before {{ {target} {op} {tail}");
                let tokens = tokenize(&source).unwrap();
                for site in [Probe, Statement, Block, Function, Control] {
                    for literals in [false, true] {
                        for depth in [0, 31, 32] {
                            let mut seed = Parser::new(tokens.clone());
                            seed.reference_control = true;
                            seed.reference_blocks = true;
                            let mut candidate = Parser::new(tokens.clone());
                            let read = |p: &mut Parser| {
                                p.expect_word("before").unwrap();
                                p.allow_struct_literals = literals;
                                p.expression_depth = depth;
                                match site {
                                    Probe => {
                                        p.expect_symbol('{').unwrap();
                                        let mut body = Vec::new();
                                        let stmt = p.try_assignment_with_prefix(&mut body)?;
                                        body.extend(stmt);
                                        Ok(body)
                                    }
                                    Statement => {
                                        p.expect_symbol('{').unwrap();
                                        let mut body = Vec::new();
                                        p.parse_stmt_into(&mut body)?;
                                        Ok(body)
                                    }
                                    Block => p.parse_stmt_block(),
                                    Function => p.parse_block_with_tail_expr(),
                                    Control => p.parse_control_expr_block(),
                                }
                            };
                            assert_eq!(
                                read(&mut candidate),
                                read(&mut seed),
                                "{source} at {site:?}, literals={literals}, depth={depth}"
                            );
                            assert_eq!(candidate.cursor, seed.cursor, "{source} at {site:?}");
                            assert_eq!(candidate.expression_depth, depth, "{source}");
                            assert_eq!(candidate.allow_struct_literals, literals, "{source}");
                            count += 1;
                        }
                    }
                }
            }
        }
    }
    assert_eq!(count, 60_480);
}
