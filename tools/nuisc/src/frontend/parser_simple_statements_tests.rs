use super::*;
use crate::frontend::lexer::tokenize;

fn parser(source: &str) -> Parser {
    Parser::new(tokenize(source).unwrap())
}

#[test]
fn simple_statements_stop_at_their_own_semicolon() {
    let mut p = parser(
        "before return /* gap */ ; break; continue /* gap */ ; return 7;
         await next(); after",
    );
    p.expect_word("before").unwrap();
    for stmt in [
        AstStmt::Return(None),
        AstStmt::Break,
        AstStmt::Continue,
        AstStmt::Return(Some(AstExpr::Int(7))),
        AstStmt::Await(next_call()),
    ] {
        assert_eq!(p.parse_stmt(), Ok(stmt));
    }
    p.expect_word("after").unwrap();
    p.expect_eof().unwrap();
}

fn next_call() -> AstExpr {
    AstExpr::Call {
        callee: "next".into(),
        generic_args: vec![],
        args: vec![],
    }
}

// The CLI dump abbreviates nested branches to "if ...". Use the same inputs
// as the native execution check, but compare their unabridged syntax trees.
fn executable_module(source: &str) -> AstModule {
    let module = parser(source).parse_module().unwrap();
    #[cfg(nuis_token_hex_native)]
    {
        let mut seed = parser(source);
        seed.reference_blocks = true;
        seed.reference_control = true;
        assert_eq!(module, seed.parse_module().unwrap());
    }
    module
}

#[test]
fn executable_loop_keeps_each_exit_in_its_own_guard() {
    let module = executable_module(include_str!(
        "../../../../scripts/bootstrap/fixtures/simple_loop.ns"
    ));
    let work = module.functions.iter().find(|f| f.name == "work").unwrap();
    let [_, _, AstStmt::While { body, .. }, AstStmt::Return(Some(_))] = work.body.as_slice() else {
        panic!("expected a loop followed by the result");
    };
    let guard = |index, exit| AstStmt::If {
        condition: AstExpr::Binary {
            op: AstBinaryOp::Eq,
            lhs: Box::new(AstExpr::Var("i".into())),
            rhs: Box::new(AstExpr::Int(index)),
        },
        then_body: vec![exit],
        else_body: vec![],
    };
    assert_eq!(body.len(), 5);
    assert_eq!(body[1], guard(2, AstStmt::Continue));
    assert_eq!(body[3], guard(4, AstStmt::Break));
}

#[test]
fn executable_awaits_keep_statement_and_value_positions() {
    let unit = executable_module(include_str!(
        "../../../../scripts/bootstrap/fixtures/simple_await.ns"
    ));
    let main = unit.functions.iter().find(|f| f.name == "main").unwrap();
    assert!(matches!(
        main.body.as_slice(),
        [
            AstStmt::Expr(_),
            AstStmt::Await(AstExpr::Call { .. }),
            AstStmt::Await(AstExpr::Binary {
                op: AstBinaryOp::Add,
                ..
            }),
            AstStmt::Return(None),
            AstStmt::Expr(_)
        ]
    ));
    let values = executable_module(include_str!(
        "../../../../scripts/bootstrap/fixtures/simple_tail.ns"
    ));
    for name in ["relay", "main"] {
        let f = values.functions.iter().find(|f| f.name == name).unwrap();
        assert!(
            matches!(
                f.body.last(),
                Some(AstStmt::Return(Some(AstExpr::Binary { op: AstBinaryOp::Add, lhs, .. })))
                    if matches!(lhs.as_ref(), AstExpr::Await(_))
            ),
            "{name}"
        );
    }
}

#[test]
fn await_statement_takes_the_whole_operand_but_tail_await_is_unary() {
    let add_one = |lhs| AstExpr::Binary {
        op: AstBinaryOp::Add,
        lhs: Box::new(lhs),
        rhs: Box::new(AstExpr::Int(1)),
    };
    let statement = AstStmt::Await(add_one(next_call()));
    let value = add_one(AstExpr::Await(Box::new(next_call())));
    let mut p = parser(
        "{ await next() + 1; await next() + 1 }
         { await next() + 1; await next() + 1 }
         { await next() + 1; return await next() + 1; } after",
    );
    assert_eq!(
        p.parse_block_with_tail_expr().unwrap(),
        [statement.clone(), AstStmt::Return(Some(value.clone()))]
    );
    assert_eq!(
        p.parse_control_expr_block().unwrap(),
        [statement.clone(), AstStmt::Expr(value.clone())]
    );
    assert_eq!(
        p.parse_stmt_block().unwrap(),
        [statement, AstStmt::Return(Some(value))]
    );
    p.expect_word("after").unwrap();
    p.expect_eof().unwrap();
}

#[test]
fn unrelated_words_and_symbols_leave_the_cursor_untouched() {
    for input in [
        "",
        ";",
        "}",
        "0",
        "returning",
        "breakfast",
        "continued",
        "awaited",
        "Return",
        "if",
        "mod",
        "x += 1;",
    ] {
        let mut p = parser(&format!("before {input}"));
        p.expect_word("before").unwrap();
        assert_eq!(p.parse_simple_stmt(), Ok(None), "{input}");
        assert_eq!(p.cursor, 1);
    }
}

#[test]
fn simple_errors_keep_the_seed_cursor_and_diagnostic() {
    for (input, expected, rest) in [
        ("return", "minimal nuisc frontend expected value, found end of input", ""),
        ("return 4", "expected `;`, found end of input", ""),
        ("return 4 x; after", "expected `;`, found identifier `x`", "; after"),
        ("await ; after", "minimal nuisc frontend expected instantiate, string, integer, identifier, or grouped expression, found symbol `;`", "after"),
        ("await f( } after", "minimal nuisc frontend expected instantiate, string, integer, identifier, or grouped expression, found symbol `}`", "after"),
        ("await f() } after", "expected `;`, found symbol `}`", "after"),
        ("break 7; after", "expected `;`, found integer `7`", "; after"),
        ("continue } after", "expected `;`, found symbol `}`", "after"),
    ] {
        let mut p = parser(input);
        p.allow_struct_literals = false;
        p.expression_depth = 1;
        assert_eq!(p.parse_stmt().unwrap_err(), expected, "{input}");
        assert_eq!(p.tokens[p.cursor..], tokenize(rest).unwrap(), "{input}");
        assert_eq!(p.expression_depth, 1);
        assert!(!p.allow_struct_literals);
    }
}

#[test]
fn empty_exits_do_not_spend_expression_depth() {
    let mut p = parser("return; break; continue; return 1;");
    p.expression_depth = 32;
    for stmt in [AstStmt::Return(None), AstStmt::Break, AstStmt::Continue] {
        assert_eq!(p.parse_stmt(), Ok(stmt));
    }
    assert_eq!(
        p.parse_stmt().unwrap_err(),
        "source expression nesting exceeds parser limit of 32"
    );
    assert_eq!(p.tokens[p.cursor..], tokenize("1;").unwrap());
    assert_eq!(p.expression_depth, 32);
}

#[cfg(nuis_token_hex_native)]
#[test]
fn candidate_simple_statements_match_seed_in_all_block_modes() {
    #[derive(Clone, Copy, Debug)]
    enum Site {
        Dispatch,
        Statement,
        Block,
        Function,
        Control,
    }
    use Site::*;
    let mut cases = 0;
    for keyword in [
        "return",
        "break",
        "continue",
        "await",
        "returning",
        "awaited",
    ] {
        for operand in [
            "",
            "/* gap */",
            "n",
            "1 + n * 2",
            "f(n)",
            "next()[i]?",
            "T { n: 2 }",
            "await next()",
            "await next() + 1",
            "if ok { 1 } else { 2 }",
            "match n { _ => { 2 } }",
            "await",
            "(n",
            "n +",
            "f(1,",
            "!",
        ] {
            for suffix in [
                "",
                ";",
                "} after",
                "; } after",
                "; return 9; }",
                "; n }",
                " x; }",
                ") }",
            ] {
                let source = format!("before {{ {keyword} {operand} {suffix}");
                let tokens = tokenize(&source).unwrap();
                for site in [Dispatch, Statement, Block, Function, Control] {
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
                                    Dispatch => {
                                        p.expect_symbol('{').unwrap();
                                        p.parse_simple_stmt().map(|s| s.into_iter().collect())
                                    }
                                    Statement => {
                                        p.expect_symbol('{').unwrap();
                                        p.parse_stmt().map(|s| vec![s])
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
                            cases += 1;
                        }
                    }
                }
            }
        }
    }
    assert_eq!(cases, 23_040);
}
