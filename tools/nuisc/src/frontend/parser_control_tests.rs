use super::*;
use crate::frontend::lexer::tokenize;

fn parser(source: &str) -> Parser {
    Parser::new(tokenize(source).unwrap())
}

#[test]
fn mixed_if_chain_keeps_the_nearest_else_and_the_trailing_statement() {
    let mut p = parser(
        "if ok { if let true = flag { return 1; } else { return 2; } }
         else /* gap */ if let 3 | 4 = n { return 3; }
         else if ready { return 4; }
         else { return 5; }
         return 6;",
    );
    let AstStmt::If {
        then_body,
        else_body,
        ..
    } = p.parse_stmt().unwrap()
    else {
        panic!("missing outer if");
    };
    let ret = |n| AstStmt::Return(Some(AstExpr::Int(n)));
    let [AstStmt::Match { arms, .. }] = &then_body[..] else {
        panic!("inner binding");
    };
    assert_eq!(arms[0].pattern, AstMatchPattern::Bool(true));
    assert_eq!(arms[0].body, [ret(1)]);
    assert_eq!(arms[1].body, [ret(2)]);
    let [AstStmt::Match { value, arms }] = &else_body[..] else {
        panic!("else if let did not become a single match");
    };
    assert_eq!(value, &AstExpr::Var("n".into()));
    assert_eq!(arms.len(), 2);
    assert!(arms.iter().all(|arm| arm.guard.is_none()));
    assert_eq!(
        arms[0].pattern,
        AstMatchPattern::Or(vec![AstMatchPattern::Int(3), AstMatchPattern::Int(4),])
    );
    assert_eq!(arms[0].body, [ret(3)]);
    assert_eq!(arms[1].pattern, AstMatchPattern::Wildcard);
    let [AstStmt::If {
        then_body,
        else_body,
        ..
    }] = &arms[1].body[..]
    else {
        panic!("missing final conditional");
    };
    assert_eq!(then_body, &[ret(4)]);
    assert_eq!(else_body, &[ret(5)]);
    assert_eq!(p.parse_stmt().unwrap(), ret(6));
    p.expect_eof().unwrap();
}

#[test]
fn loops_never_take_an_else_and_failed_while_let_breaks() {
    let mut p = parser("while let Some(item) = next() { print(item); } else {}");
    let AstStmt::While { condition, body } = p.parse_stmt().unwrap() else {
        panic!("missing loop");
    };
    assert_eq!(condition, AstExpr::Bool(true));
    let [AstStmt::Match { value, arms }] = &body[..] else {
        panic!("match must stay inside loop");
    };
    assert!(matches!(value, AstExpr::Call { callee, .. } if callee == "next"));
    assert_eq!(arms.len(), 2);
    assert!(arms.iter().all(|arm| arm.guard.is_none()));
    assert_eq!(arms[0].body, [AstStmt::Print(AstExpr::Var("item".into()))]);
    assert_eq!(arms[1].pattern, AstMatchPattern::Wildcard);
    assert_eq!(arms[1].body, [AstStmt::Break]);
    assert!(p.peek_word("else"));
    for source in ["while ok { continue; } else {}", "loop { break; } else {}"] {
        let mut p = parser(source);
        assert!(matches!(p.parse_stmt().unwrap(), AstStmt::While { .. }));
        assert!(p.peek_word("else"));
    }
}

#[test]
fn unrelated_heads_do_not_advance_the_cursor() {
    for source in [
        "",
        "else if",
        "match n",
        "ifx",
        "while_let",
        "Loop",
        "{",
        "0",
        "return",
    ] {
        let mut p = parser(source);
        assert_eq!(p.parse_control_stmt(), Ok(None), "{source}");
        assert_eq!(p.cursor, 0);
    }
}

#[test]
fn committed_control_errors_keep_the_correct_cursor_and_literal_mode() {
    for (source, error, rest) in [
        (
            "if let _ = v {}",
            "`if let _ = ...` is irrefutable; use the body directly",
            "= v {}",
        ),
        (
            "while let _ = v {}",
            "`while let _ = ...` is irrefutable; use `loop` instead",
            "= v {}",
        ),
        (
            "if ok {} else if let true n {}",
            "expected `=`, found identifier `n`",
            "{}",
        ),
        (
            "if ok {} else while n {}",
            "expected `{`, found identifier `while`",
            "n {}",
        ),
        (
            "if ok {} else if",
            "minimal nuisc frontend expected value, found end of input",
            "",
        ),
        (
            "while let true = flag",
            "expected `{`, found end of input",
            "",
        ),
        (
            "if let 1 = f(n } tail",
            "expected `)`, found symbol `}`",
            "tail",
        ),
        (
            "loop { break } tail",
            "expected `;`, found symbol `}`",
            "tail",
        ),
    ] {
        for literals in [false, true] {
            let mut p = parser(source);
            p.allow_struct_literals = literals;
            p.expression_depth = 1;
            assert_eq!(p.parse_stmt().unwrap_err(), error, "{source}");
            assert_eq!(p.tokens[p.cursor..], tokenize(rest).unwrap(), "{source}");
            assert_eq!(p.allow_struct_literals, literals);
            assert_eq!(p.expression_depth, 1);
        }
    }
}

#[cfg(nuis_token_hex_native)]
#[test]
fn candidate_control_matches_recursive_seed_tree_errors_and_cursor() {
    let mut cases = 0;
    for head in [
        "if ok",
        "if a && !b || c",
        "if let true = flag",
        "if let 1 | 2 = n",
        "if let T.Tag { x: v } = get()",
        "if let Some(v) = item",
        "if let _ = value",
        "if let true",
        "if",
        "while ok",
        "while let false = done",
        "while let Some(value) = f(n)",
        "while let _ = n",
        "while let true =",
        "while",
        "loop",
    ] {
        for body in [
            "",
            "{",
            "{}",
            "{ x += 1; }",
            "{ n }",
            "{ if let false = flag { break; } else { continue; } }",
            "{ while let 1 = n { break; } return 3; }",
            "{ let y = if ok { n } else { 2 }; }",
        ] {
            for tail in [
                "",
                "} end",
                "return 9; } end",
                "else",
                "else {} } end",
                "else { 4 } } end",
                "else if ready { return 8; } } end",
                "else if let Some(y) = v {} else if ready {} else {} } end",
                "else if let _ = n {} } end",
                "else while true {} } end",
            ] {
                let source = format!("before {{ {head} {body} {tail}");
                let tokens = tokenize(&source).unwrap();
                for function in [false, true] {
                    for literals in [false, true] {
                        for depth in [0, 31] {
                            let mut seed = Parser::new(tokens.clone());
                            seed.reference_control = true;
                            seed.reference_blocks = true;
                            let mut candidate = Parser::new(tokens.clone());
                            let read = |p: &mut Parser| {
                                p.expect_word("before").unwrap();
                                p.allow_struct_literals = literals;
                                p.expression_depth = depth;
                                if function {
                                    p.parse_block_with_tail_expr()
                                } else {
                                    p.expect_symbol('{').unwrap();
                                    p.parse_stmt().map(|s| vec![s])
                                }
                            };
                            assert_eq!(
                                read(&mut candidate),
                                read(&mut seed),
                                "{function} {source}"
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
    assert_eq!(cases, 10_240);
}

#[cfg(nuis_token_hex_native)]
#[test]
fn long_statement_chain_reads_and_folds_without_recursive_dispatch() {
    let mut p = parser(&format!(
        "{{ {}if last {{}} return 9; }} after",
        "if ok {} else if let 1 = n {} else ".repeat(2048)
    ));
    // The final missing else must rewind the entire speculative value.
    let mut body = p.parse_block_with_tail_expr().unwrap().into_iter();
    let mut stmt = body.next().unwrap();
    assert_eq!(body.next(), Some(AstStmt::Return(Some(AstExpr::Int(9)))));
    assert!(body.next().is_none());
    // Dismantle iteratively too: this checks the reader, not recursive AST drop.
    for _ in 0..2048 {
        let AstStmt::If { mut else_body, .. } = stmt else {
            panic!("missing if")
        };
        let AstStmt::Match { mut arms, .. } = else_body.pop().unwrap() else {
            panic!("missing binding");
        };
        stmt = arms[1].body.pop().unwrap();
    }
    assert!(
        matches!(stmt, AstStmt::If { condition: AstExpr::Var(name), else_body, .. }
        if name == "last" && else_body.is_empty())
    );
    p.expect_word("after").unwrap();
    p.expect_eof().unwrap();
}

#[cfg(nuis_token_hex_native)]
#[test]
fn long_if_value_chain_keeps_only_one_function_return() {
    let mut p = parser(&format!(
        "{{ {}if last {{ 2 }} else {{ 3 }} }} after",
        "if ok { 0 } else if let 1 = n { 1 } else ".repeat(2048)
    ));
    let mut body = p.parse_block_with_tail_expr().unwrap();
    assert_eq!(body.len(), 1);
    let AstStmt::Return(Some(mut value)) = body.pop().unwrap() else {
        panic!("expected a tail return");
    };
    for _ in 0..2048 {
        let AstExpr::If { mut else_body, .. } = value else {
            panic!("missing if expression");
        };
        let AstStmt::Expr(AstExpr::Match { mut arms, .. }) = else_body.pop().unwrap() else {
            panic!("missing binding expression");
        };
        let AstStmt::Expr(next) = arms[1].body.pop().unwrap() else {
            panic!("unexpected function exit");
        };
        value = next;
    }
    assert!(matches!(value, AstExpr::If { else_body, .. }
        if else_body == [AstStmt::Expr(AstExpr::Int(3))]));
    p.expect_word("after").unwrap();
    p.expect_eof().unwrap();
}

#[test]
fn if_value_requires_else_for_the_last_head_only() {
    for (source, message) in [
        (
            "if ready { 1 } else if let 2 = n { 2 }",
            "`if let` expression currently requires `else`",
        ),
        (
            "if let 2 = n { 2 } else if ok { 3 }",
            "`if` expression currently requires `else`",
        ),
    ] {
        let mut p = parser(&format!("{source}; next"));
        assert_eq!(p.parse_expr().unwrap_err(), message);
        p.expect_symbol(';').unwrap();
        p.expect_word("next").unwrap();
        assert_eq!(p.expression_depth, 0);
        assert!(p.allow_struct_literals);
    }
}

#[cfg(nuis_token_hex_native)]
#[test]
fn candidate_if_values_match_recursive_seed_at_expression_boundaries() {
    let mut cases = 0;
    for head in [
        "if ok",
        "if !ready || flag",
        "if x < f(n)",
        "if name.field",
        "if let false = flag",
        "if let 1 | 2 = n",
        "if let Some(v) = read()",
        "if let P { x: y } = item",
        "if let _ = n",
        "if let 1 n",
        "if let",
        "if",
    ] {
        for body in [
            "",
            "{",
            "{}",
            "{ 1 }",
            "{ let x = f(n); x }",
            "{ return n; }",
            "{ if let 1 = n { 2 } else { 3 } }",
            "{ match n { _ => { n } } }",
        ] {
            for tail in [
                "",
                ";",
                "else",
                "else while true {}",
                "else { n } next",
                "else { 7 } + 1",
                "else if flag { 4 }",
                "else if let 3 = n { 5 }",
                "else if let 3 = n { 5 } else if ready { 6 } else { 7 };",
                "else if let _ = n { 3 } else { 4 }",
            ] {
                let source = format!("prefix {head} {body} {tail}");
                let tokens = tokenize(&source).unwrap();
                for literals in [false, true] {
                    for depth in [0, 30, 31] {
                        let mut seed = Parser::new(tokens.clone());
                        seed.reference_control = true;
                        seed.reference_blocks = true;
                        let mut candidate = Parser::new(tokens.clone());
                        for p in [&mut seed, &mut candidate] {
                            p.expect_word("prefix").unwrap();
                            p.allow_struct_literals = literals;
                            p.expression_depth = depth;
                        }
                        assert_eq!(
                            candidate.parse_expr(),
                            seed.parse_expr(),
                            "{depth} {source}"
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
    assert_eq!(cases, 5_760);
}
