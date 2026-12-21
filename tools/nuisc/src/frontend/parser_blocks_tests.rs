use super::parser_blocks::BlockKind::{self, *};
use super::*;
use crate::frontend::lexer::tokenize;

fn parser(source: &str) -> Parser {
    Parser::new(tokenize(source).unwrap())
}

fn block(p: &mut Parser, kind: BlockKind) -> Result<Vec<AstStmt>, String> {
    match kind {
        Statements => p.parse_stmt_block(),
        Function => p.parse_block_with_tail_expr(),
        Control => p.parse_control_expr_block(),
    }
}

#[test]
fn block_tails_distinguish_function_exit_control_value_and_statement() {
    for kind in [Statements, Function, Control] {
        let mut p = parser("{} { f(); return 5; } { 7 } next");
        assert_eq!(block(&mut p, kind).unwrap(), []);
        let body = block(&mut p, kind).unwrap();
        assert!(matches!(&body[..], [
            AstStmt::Expr(AstExpr::Call { callee, .. }), AstStmt::Return(Some(AstExpr::Int(5)))
        ] if callee == "f"));
        let result = block(&mut p, kind);
        match kind {
            Function => assert_eq!(result.unwrap(), [AstStmt::Return(Some(AstExpr::Int(7)))]),
            Control => assert_eq!(result.unwrap(), [AstStmt::Expr(AstExpr::Int(7))]),
            Statements => assert_eq!(result.unwrap_err(), "expected `;`, found symbol `}`"),
        }
        p.expect_word("next").unwrap();
        p.expect_eof().unwrap();
    }
}

#[test]
fn block_probes_rewind_to_the_statement_not_the_block_start() {
    for kind in [Function, Control] {
        let mut p = parser(
            "{ let mut x = 0; x = 1; if ok { x += 2; }
             print(x); await f(); match x { _ => { return 3; } } x } next",
        );
        let body = block(&mut p, kind).unwrap();
        assert_eq!(body.len(), 7);
        assert!(matches!(body[0], AstStmt::Let { mutable: true, .. }));
        assert!(matches!(
            body[1],
            AstStmt::AssignLocal {
                value: AstExpr::Int(1),
                ..
            }
        ));
        assert!(matches!(&body[2], AstStmt::If { then_body, else_body, .. }
            if matches!(&then_body[..], [AstStmt::AssignLocal { .. }]) && else_body.is_empty()));
        assert!(matches!(body[3], AstStmt::Print(_)));
        assert!(matches!(body[4], AstStmt::Await(_)));
        assert!(matches!(body[5], AstStmt::Match { .. }));
        let x = AstExpr::Var("x".into());
        assert_eq!(
            body[6],
            if kind == Function {
                AstStmt::Return(Some(x))
            } else {
                AstStmt::Expr(x)
            }
        );
        p.expect_word("next").unwrap();
        assert_eq!(p.expression_depth, 0);
        assert!(p.allow_struct_literals);
    }
}

#[test]
fn nested_tails_keep_lambda_returns_and_explicit_branch_exits() {
    let mut p = parser(
        "{ if ok { match n { _ => { |x: i64| -> i64 { x } } } }
           else { return 4; } } next",
    );
    let body = p.parse_block_with_tail_expr().unwrap();
    let [AstStmt::Return(Some(AstExpr::If {
        then_body,
        else_body,
        ..
    }))] = &body[..]
    else {
        panic!("missing function return");
    };
    assert_eq!(else_body, &[AstStmt::Return(Some(AstExpr::Int(4)))]);
    let [AstStmt::Expr(AstExpr::Match { arms, .. })] = &then_body[..] else {
        panic!("match is the branch value");
    };
    let [AstStmt::Expr(AstExpr::Lambda { body, .. })] = &arms[0].body[..] else {
        panic!("lambda is the arm value");
    };
    assert_eq!(body, &[AstStmt::Return(Some(AstExpr::Var("x".into())))]);
    p.expect_word("next").unwrap();
}

#[test]
fn rewind_preserves_the_statement_error_and_cursor_even_at_a_closing_brace() {
    for (source, message, rest) in [
        (
            "{ if ok { x } } next",
            "expected `;`, found symbol `}`",
            "} next",
        ),
        ("{ if ok {} } next", "", "next"),
        ("{ if ok {} else {} x } next", "", "next"),
        (
            "{ if let _ = v {} } next",
            "`if let _ = ...` is irrefutable; use the body directly",
            "= v {} } next",
        ),
        ("{ f(1 } next", "expected `)`, found symbol `}`", "next"),
        (
            "{ x y } next",
            "expected `;`, found identifier `y`",
            "} next",
        ),
        ("{ x", "expected `;`, found end of input", ""),
        (
            "{ let x = 4 } next",
            "expected `;`, found symbol `}`",
            "next",
        ),
        (
            "{ return 4 } next",
            "expected `;`, found symbol `}`",
            "next",
        ),
        (
            "{ x; ",
            "minimal nuisc frontend expected value, found end of input",
            "",
        ),
        ("{ x = 1 } next", "expected `;`, found symbol `}`", "next"),
        (
            "{ if ok {",
            "minimal nuisc frontend expected value, found end of input",
            "",
        ),
        ("x {}", "expected `{`, found identifier `x`", "{}"),
    ] {
        for kind in [Function, Control] {
            let mut p = parser(source);
            p.allow_struct_literals = false;
            p.expression_depth = 1;
            let result = block(&mut p, kind);
            if message.is_empty() {
                assert!(matches!(&result.unwrap()[0], AstStmt::If { .. }));
            } else {
                assert_eq!(result.unwrap_err(), message, "{source}");
            }
            assert_eq!(p.tokens[p.cursor..], tokenize(rest).unwrap(), "{source}");
            assert_eq!(p.expression_depth, 1);
            assert!(!p.allow_struct_literals);
        }
    }
}

#[test]
fn wide_block_does_not_spend_expression_depth_on_sibling_statements() {
    let mut p = parser(&format!("{{ {} x }} after", "x = f(x); ".repeat(4096)));
    let body = p.parse_block_with_tail_expr().unwrap();
    assert_eq!(body.len(), 4097);
    assert!(body[..4096]
        .iter()
        .all(|s| matches!(s, AstStmt::AssignLocal { .. })));
    assert_eq!(body[4096], AstStmt::Return(Some(AstExpr::Var("x".into()))));
    assert_eq!(p.expression_depth, 0);
    p.expect_word("after").unwrap();
}

#[cfg(nuis_token_hex_native)]
#[test]
fn candidate_blocks_match_recursive_seed_ast_diagnostic_and_checkpoint() {
    let mut cases = 0;
    for prefix in [
        "",
        "let a = 1;",
        "const n: i64 = 3;",
        "f(1);",
        "x += 1;",
        "if ok { return 2; }",
        "match n { _ => {} }",
        "let { x, y: _ } = p;",
    ] {
        for item in [
            "",
            "x",
            "1",
            "x = n",
            "x += 1",
            "print(n)",
            "await f()",
            "if ok { return 1; }",
            "if ok { f() } else { 0 }",
            "if let Some(v) = s { v } else { 0 }",
            "match n { _ => { 2 } }",
            "while ok { break; }",
            "loop { continue; }",
            "link i = input p",
            "return f(2)",
            "break",
            "continue",
            "mod cpu M {}",
            "obj(x).v[0]?",
            "|x: i64| -> i64 { x }",
            "P { n: 1 }",
            "f(1,",
            "let x =",
            "const k: T",
        ] {
            for suffix in [
                "", "}", "; }", "; n }", " next }", " + }", ") }", " } end }",
            ] {
                let source = format!("before {{ {prefix} {item} {suffix}");
                let tokens = tokenize(&source).unwrap();
                for kind in [Statements, Function, Control] {
                    for literals in [false, true] {
                        for depth in [0, 31] {
                            let mut seed = Parser::new(tokens.clone());
                            seed.reference_blocks = true;
                            let mut candidate = Parser::new(tokens.clone());
                            for p in [&mut seed, &mut candidate] {
                                p.expect_word("before").unwrap();
                                p.allow_struct_literals = literals;
                                p.expression_depth = depth;
                            }
                            assert_eq!(
                                block(&mut candidate, kind),
                                block(&mut seed, kind),
                                "{kind:?} {literals} {depth} {source}"
                            );
                            assert_eq!(candidate.cursor, seed.cursor, "{source}");
                            assert_eq!(candidate.allow_struct_literals, literals, "{source}");
                            assert_eq!(candidate.expression_depth, depth, "{source}");
                            cases += 1;
                        }
                    }
                }
            }
        }
    }
    assert_eq!(cases, 18_432);
}
