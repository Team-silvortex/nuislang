use super::*;
use crate::frontend::lexer::tokenize;

fn parser(source: &str) -> Parser {
    Parser::new(tokenize(source).unwrap())
}

fn fixture_main(source: &str) -> Vec<AstStmt> {
    let module = parser(source).parse_module().unwrap();
    #[cfg(nuis_token_hex_native)]
    {
        let mut seed = parser(source);
        seed.reference_control = true;
        seed.reference_blocks = true;
        assert_eq!(module, seed.parse_module().unwrap());
    }
    module
        .functions
        .into_iter()
        .find(|f| f.name == "main")
        .unwrap()
        .body
}

#[test]
fn mixed_entries_preserve_statement_and_value_trees() {
    let native = fixture_main(include_str!(
        "../../../../scripts/bootstrap/fixtures/statement_entry.ns"
    ));
    let [AstStmt::Const { .. }, AstStmt::Let { .. }, AstStmt::Let { mutable: true, .. }, AstStmt::AssignLocal { .. }, AstStmt::Let {
        value: AstExpr::Match { .. },
        ..
    }, AstStmt::Expr(AstExpr::Call { .. }), AstStmt::If { .. }, AstStmt::Match { arms, .. }, AstStmt::Return(Some(_))] =
        native.as_slice()
    else {
        panic!("unexpected statement order: {native:?}");
    };
    assert_eq!(arms.len(), 2);
    assert!(matches!(
        arms[0].body.as_slice(),
        [AstStmt::Return(Some(_))]
    ));
    assert!(arms[1].body.is_empty());

    let graph = fixture_main(include_str!(
        "../../../../scripts/bootstrap/fixtures/statement_links.ns"
    ));
    let [AstStmt::Const { .. }, AstStmt::Let { mutable: true, .. }, AstStmt::AssignLocal { .. }, links @ .., AstStmt::If { .. }, AstStmt::Let {
        value: AstExpr::If { .. },
        ..
    }, AstStmt::Match { .. }, AstStmt::Return(None)] = graph.as_slice()
    else {
        panic!("unexpected Data graph: {graph:?}");
    };
    assert_eq!(links.len(), 3);
    for (stmt, expected) in links
        .iter()
        .zip(["data_marker", "data_output_pipe", "data_input_pipe"])
    {
        let AstStmt::Let {
            value: AstExpr::Call { callee, .. },
            ..
        } = stmt
        else {
            panic!("link lost its binding: {stmt:?}");
        };
        assert_eq!(callee, expected);
    }
}

#[test]
fn block_tails_win_before_statement_entry() {
    for (source, stmt) in [
        ("if ok { return 1; } else { return 2; }", "if"),
        ("match n { _ => { return 1; } }", "match"),
        ("await next() + 1", "await"),
    ] {
        let full = format!("{{ {source} }} after");
        let mut p = parser(&full);
        let value = p.parse_block_with_tail_expr().unwrap();
        p.expect_word("after").unwrap();
        let [AstStmt::Return(Some(expr))] = value.as_slice() else {
            panic!("not an implicit return: {value:?}");
        };
        let mut branch = parser(&full);
        assert_eq!(
            branch.parse_control_expr_block().unwrap(),
            [AstStmt::Expr(expr.clone())]
        );
        branch.expect_word("after").unwrap();
        let terminator = if stmt == "await" { ";" } else { "" };
        let mut p = parser(&format!("{{ {source}{terminator} 42 }} after"));
        let statements = p.parse_block_with_tail_expr().unwrap();
        p.expect_word("after").unwrap();
        let [first, AstStmt::Return(Some(AstExpr::Int(42)))] = statements.as_slice() else {
            panic!("statement consumed the next tail: {statements:?}");
        };
        assert!(matches!(
            (stmt, first),
            ("if", AstStmt::If { .. })
                | ("match", AstStmt::Match { .. })
                | ("await", AstStmt::Await(AstExpr::Binary { .. }))
        ));
    }
}

#[test]
fn rejected_entries_leave_the_original_cursor_and_no_partial_binding() {
    for (input, error, rest) in [
        (
            "mod cpu Other {}",
            "nested mod definitions",
            "mod cpu Other {}",
        ),
        ("let n = ; next", "found symbol `;`", "next"),
        (
            "link x = send n; next",
            "link statement currently expects",
            "send n; next",
        ),
        ("if true ; next", "expected `{`", "next"),
        ("match n { _ = x next", "expected `>`", "next"),
        ("continue next end", "expected `;`", "end"),
        ("view()[slot(n)] += ; next", "found symbol `;`", "next"),
        (
            "print(1, 2); next",
            "print requires exactly one argument",
            "next",
        ),
    ] {
        let mut p = parser(&format!("before {input}"));
        p.expect_word("before").unwrap();
        let mut body = vec![AstStmt::Continue];
        let diagnostic = p.parse_stmt_into(&mut body).unwrap_err();
        assert!(diagnostic.contains(error), "{input}: {diagnostic}");
        assert_eq!(p.tokens[p.cursor..], tokenize(rest).unwrap(), "{input}");
        assert_eq!(body, [AstStmt::Continue]);
    }
}

#[cfg(nuis_token_hex_native)]
#[test]
fn candidate_entry_matches_seed_across_block_modes_and_probes() {
    #[derive(Clone, Copy, Debug)]
    enum Site {
        Direct,
        Block,
        Function,
        Control,
    }
    use Site::*;

    let mut count = 0;
    for head in [
        "let",
        "let mut",
        "const",
        "link",
        "if",
        "if let",
        "while",
        "while let",
        "loop",
        "match",
        "return",
        "break",
        "continue",
        "await",
        "mod",
        "n",
        "buf[slot(n)]",
        "f()",
        "print",
        "!",
        "(",
        "continueX",
        "match_value",
        "linker",
        "Return",
        "mut",
        "1",
        "",
    ] {
        for tail in [
            "",
            "}",
            "; }",
            "n }",
            "n; }",
            "n = 1; }",
            "n: i64 = 1; n }",
            "{ x } = n; n }",
            "p = output n; }",
            "p: i64 = input pipe; n }",
            "m = marker \"m\"; }",
            "p = bad n; }",
            "true { break; } }",
            "true {} else {} }",
            "{ continue; } }",
            "_ = n { return; } }",
            "n { _ => { return n; } } }",
            "n { _ => { 3 } } }",
            "n { _ => {} } return 0; }",
            "n { _ = }",
            "f(n) + 1; }",
            "f(n) + 1 }",
            "= n; }",
            "+= n; }",
            "+= ; }",
            "== n; }",
            "(n); }",
            "(n, n); }",
            "n); }",
            "cpu M {} }",
            "n + ; }",
            "n; 7 }",
        ] {
            let source = format!("before {{ {head} {tail}");
            let tokens = tokenize(&source).unwrap();
            for site in [Direct, Block, Function, Control] {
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
                                Direct => {
                                    p.expect_symbol('{').unwrap();
                                    let mut body = Vec::new();
                                    let result = p.parse_stmt_into(&mut body);
                                    if result.is_err() {
                                        assert!(body.is_empty(), "{source}");
                                    }
                                    result.map(|()| body)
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
                        assert_eq!(candidate.allow_struct_literals, literals, "{source}");
                        assert_eq!(candidate.expression_depth, depth, "{source}");
                        count += 1;
                    }
                }
            }
        }
    }
    assert_eq!(count, 21_504);
}
