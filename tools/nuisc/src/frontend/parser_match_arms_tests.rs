use super::*;
use crate::frontend::lexer::tokenize;

fn parser(source: &str) -> Parser {
    Parser::new(tokenize(source).unwrap())
}

#[test]
fn statement_dump_preserves_guarded_and_unguarded_empty_arms_in_order() {
    let ast = crate::frontend::parse_nuis_ast(
        "mod cpu Main { fn f(n: i64) -> i64 {
            match n { 1..=3 if n < 3 => {}, 3 => { return 7; } _ => {} }
            return n;
        } }",
    )
    .unwrap();
    let rendered = crate::render::render_ast(&ast);
    let arms: Vec<_> = rendered
        .lines()
        .filter_map(|line| line.trim().strip_prefix("arm "))
        .collect();
    assert_eq!(arms, ["1..=3 if (n < 3) {}", "3 return 7", "_ {}"]);
}

#[test]
fn match_arms_keep_guards_local_and_leave_the_closing_brace() {
    let mut p = parser(
        "1 | 2 if n == 1 => { 4 }, 2 => { match n { 2 => { 7 } _ => { 99 } } }
         _ => { 10 }, } next",
    );
    let arms = p.parse_match_arms(true).unwrap();
    assert_eq!(arms.len(), 3);
    assert!(matches!(arms[0].pattern, AstMatchPattern::Or(_)));
    assert!(arms[0].guard.is_some());
    assert_eq!(arms[0].body, [AstStmt::Expr(AstExpr::Int(4))]);
    assert_eq!(arms[1].pattern, AstMatchPattern::Int(2));
    assert!(arms[1].guard.is_none() && arms[2].guard.is_none());
    assert!(
        matches!(&arms[1].body[..], [AstStmt::Expr(AstExpr::Match { arms, .. })]
        if arms.len() == 2 && arms[1].body == [AstStmt::Expr(AstExpr::Int(99))])
    );
    assert_eq!(arms[2].pattern, AstMatchPattern::Wildcard);
    assert_eq!(p.tokens[p.cursor..], tokenize("} next").unwrap());
}

#[test]
fn match_arms_respect_the_callers_block_grammar_and_empty_lists() {
    let mut p = parser("match x { 1 if true => {} _ => { return 0; }, } return 9;");
    let AstStmt::Match { arms, .. } = p.parse_stmt().unwrap() else {
        panic!("expected match statement");
    };
    assert_eq!(arms.len(), 2);
    assert!(arms[0].body.is_empty());
    assert_eq!(arms[0].guard, Some(AstExpr::Bool(true)));
    assert_eq!(arms[1].guard, None);
    assert_eq!(arms[1].body, [AstStmt::Return(Some(AstExpr::Int(0)))]);
    assert_eq!(
        p.parse_stmt().unwrap(),
        AstStmt::Return(Some(AstExpr::Int(9)))
    );
    p.expect_eof().unwrap();
    for expression in [false, true] {
        let mut empty = parser("} next");
        assert!(empty.parse_match_arms(expression).unwrap().is_empty());
        assert_eq!(empty.cursor, 0);
        let mut tail = parser("_ => { 42 } }");
        let result = tail.parse_match_arms(expression);
        if expression {
            assert_eq!(result.unwrap()[0].body, [AstStmt::Expr(AstExpr::Int(42))]);
        } else {
            assert_eq!(result.unwrap_err(), "expected `;`, found symbol `}`");
        }
    }
}

#[test]
fn malformed_match_arms_report_the_offending_reader_and_stop_at_the_same_token() {
    for (source, error, rest) in [
        ("", "unexpected end of input in match arm pattern", ""),
        (
            "_ => {},",
            "unexpected end of input in match arm pattern",
            "",
        ),
        ("1", "expected `=`, found end of input", ""),
        ("1 if true =", "expected `>`, found end of input", ""),
        ("1 if true } next", "expected `=`, found symbol `}`", "next"),
        ("1 -> {} }", "expected `=`, found symbol `->`", "{} }"),
        ("_ = {} }", "expected `>`, found symbol `{`", "} }"),
        ("_ => 1 }", "expected `{`, found integer `1`", "}"),
        ("_ => {} _ =>", "expected `{`, found end of input", ""),
    ] {
        for expression in [false, true] {
            let mut p = parser(source);
            assert_eq!(
                p.parse_match_arms(expression).unwrap_err(),
                error,
                "{source}"
            );
            assert_eq!(p.tokens[p.cursor..], tokenize(rest).unwrap(), "{source}");
            assert!(p.allow_struct_literals);
        }
    }
}

#[test]
fn long_match_lists_keep_pattern_and_guard_state_per_arm() {
    let mut p = parser(&format!(
        "{}_ => {{}} }}",
        "1 if true => {}, 2 => {} ".repeat(2048)
    ));
    let arms = p.parse_match_arms(false).unwrap();
    assert_eq!(arms.len(), 4097);
    assert!(arms
        .chunks_exact(2)
        .all(|pair| pair[0].guard == Some(AstExpr::Bool(true)) && pair[1].guard.is_none()));
    p.expect_symbol('}').unwrap();
    p.expect_eof().unwrap();
}

#[cfg(nuis_token_hex_native)]
#[test]
fn candidate_match_arms_match_seed_ast_error_and_cursor() {
    let mut cases = 0;
    for expression in [false, true] {
        for pattern in [
            "",
            "}",
            "_",
            "1 | 2",
            "2..=4",
            "(x, y)",
            "Some(x)",
            "{ tag: 1 }",
            "1 | _",
            ",",
        ] {
            for guard in [
                "",
                "if",
                "if true",
                "if a && b",
                "if !check(x, y)",
                "if true if false",
                "if a ||",
                "if 1 < 2",
            ] {
                for body in [
                    "",
                    "=",
                    "-> {}",
                    "=>",
                    "=> {}",
                    "=> { 1 }",
                    "=> { return 1; }",
                    "=> { match x { _ => { 2 } } }",
                ] {
                    for tail in [
                        "",
                        "}",
                        ",",
                        ",}",
                        ",,}",
                        "_ => {} }",
                        ", _ => { 0 } }",
                        "1 if false => {} } next",
                        "; }",
                        "} @next",
                    ] {
                        let source = format!("{pattern} {guard} {body} {tail}");
                        let tokens = tokenize(&source).unwrap();
                        let mut seed = Parser::new(tokens.clone());
                        let mut candidate = Parser::new(tokens);
                        assert_eq!(
                            candidate.parse_match_arms(expression),
                            seed.parse_reference_match_arms(expression),
                            "{expression} {source}"
                        );
                        assert_eq!(candidate.cursor, seed.cursor, "{expression} {source}");
                        assert_eq!(candidate.allow_struct_literals, seed.allow_struct_literals);
                        cases += 1;
                    }
                }
            }
        }
    }
    assert_eq!(cases, 12_800);
}
