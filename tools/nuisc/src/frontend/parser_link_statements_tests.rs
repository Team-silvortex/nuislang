use super::*;
use crate::frontend::lexer::tokenize;

fn parser(source: &str) -> Parser {
    Parser::new(tokenize(source).unwrap())
}

#[test]
fn link_roundtrip_is_the_same_tree_as_explicit_data_calls() {
    let source = include_str!("../../../../scripts/bootstrap/fixtures/link_roundtrip.ns");
    let explicit = r#"
        mod cpu Main {
            fn main() {
                let start: Marker = data_marker("link_start");
                let pipe: Pipe<i64> = data_output_pipe(3 + 4 * 5);
                let value = data_input_pipe(pipe);
                let next = data_marker("link_next");
                let out = data_output_pipe((value + 2) * 2);
                let result: i64 = data_input_pipe(out);
                print(result + 1);
            }
        }
    "#;
    let tree = parser(source).parse_module().unwrap();
    assert_eq!(tree, parser(explicit).parse_module().unwrap());
    #[cfg(nuis_token_hex_native)]
    {
        let mut seed = parser(source);
        seed.reference_control = true;
        seed.reference_blocks = true;
        assert_eq!(tree, seed.parse_module().unwrap());
    }
}

#[test]
fn link_owns_one_payload_and_preserves_the_following_tail() {
    let mut links = parser(
        r#"{
        link output: ref Lib.Box<(T?, V,), U>? = output /* gap */ next()[i]?.field + 1;
        link input = input output;
        link marker: Marker<Tag> = marker "input";
        input
    } after"#,
    );
    let mut calls = parser(
        r#"{
        let output: ref Lib.Box<(T?, V,), U>? = data_output_pipe(next()[i]?.field + 1);
        let input = data_input_pipe(output);
        let marker: Marker<Tag> = data_marker("input");
        input
    }"#,
    );
    assert_eq!(
        links.parse_block_with_tail_expr().unwrap(),
        calls.parse_block_with_tail_expr().unwrap()
    );
    links.expect_word("after").unwrap();
    links.expect_eof().unwrap();
    let mut nested = parser("{ link link = output 3; link item = input link; item }");
    let block = nested.parse_control_expr_block().unwrap();
    assert_eq!(block.len(), 3);
    assert_eq!(
        block.last(),
        Some(&AstStmt::Expr(AstExpr::Var("item".into())))
    );
    nested.expect_eof().unwrap();
}

#[test]
fn non_links_are_not_consumed() {
    for rest in [
        "", "}", ";", "Link", "linker", "input p;", "marker", "output", "return;", "p = 0;",
    ] {
        let mut p = parser(&format!("before {rest}"));
        p.expect_word("before").unwrap();
        assert_eq!(p.parse_link_stmt(), Ok(None), "{rest}");
        assert_eq!(p.cursor, 1);
    }
}

#[test]
fn link_errors_consume_bad_delimiters_but_not_unknown_directions() {
    let unsupported =
        "link statement currently expects `output <expr>`, `input <expr>`, or `marker <expr>`";
    for (input, message, rest) in [
        ("link", "expected identifier, found end of input", ""),
        (
            "link false = input p;",
            "expected identifier, found identifier `false`",
            "= input p;",
        ),
        (
            "link p: = output x;",
            "expected identifier, found symbol `=`",
            "output x;",
        ),
        (
            "link p: Pipe<X = output x;",
            "expected `>`, found symbol `=`",
            "output x;",
        ),
        (
            "link p: X: Y = output x;",
            "expected `=`, found symbol `:`",
            "Y = output x;",
        ),
        (
            "link p marker x;",
            "expected `=`, found identifier `marker`",
            "x;",
        ),
        ("link p: Marker = tag t;", unsupported, "tag t;"),
        ("link p == output x;", unsupported, "= output x;"),
        ("link p =", unsupported, ""),
        (
            "link p = output",
            "minimal nuisc frontend expected value, found end of input",
            "",
        ),
        (
            "link p = input f(1; after",
            "expected `)`, found symbol `;`",
            "after",
        ),
        (
            "link p = marker \"x\" } after",
            "expected `;`, found symbol `}`",
            "after",
        ),
    ] {
        let mut p = parser(input);
        p.allow_struct_literals = false;
        p.expression_depth = 1;
        assert_eq!(p.parse_stmt().unwrap_err(), message, "{input}");
        assert_eq!(p.tokens[p.cursor..], tokenize(rest).unwrap(), "{input}");
        assert_eq!(p.expression_depth, 1);
        assert!(!p.allow_struct_literals);
    }
}

#[test]
fn link_depth_limit_starts_at_the_payload() {
    let mut p = parser("link x: Pipe<i64> = output f();");
    p.expression_depth = 32;
    assert_eq!(
        p.parse_stmt().unwrap_err(),
        "source expression nesting exceeds parser limit of 32"
    );
    assert_eq!(p.expression_depth, 32);
    assert_eq!(p.tokens[p.cursor..], tokenize("f();").unwrap());
}

#[cfg(nuis_token_hex_native)]
#[test]
fn candidate_links_match_seed_at_each_statement_boundary() {
    #[derive(Clone, Copy, Debug)]
    enum Site {
        Link,
        Statement,
        Block,
        Function,
        Control,
    }
    use Site::*;
    let mut cases = 0;
    for name in ["p", "input"] {
        for annotation in [
            "",
            ": Pipe<i64>",
            ": ref Net.Box<(A?, B,), C>?",
            ": (A, B)",
            ": Marker<CpuToShader>",
            ": Pipe<>",
            ": T: U",
            "/* gap */ : T?",
        ] {
            for direction in ["= output", "= input", "= marker", "= unknown", "input", "="] {
                for tail in [
                    "",
                    ";",
                    "} after",
                    "n; }",
                    "\"tag\"; item }",
                    "n + 2 * 3; return n; }",
                    "f(n)[0]?; }",
                    "T { v: n }; }",
                    "f(1, };",
                    "n x; }",
                    "n + ; }",
                    "if ok { link x = input pipe; x } else { 0 }; }",
                ] {
                    let source = format!("before {{ link {name}{annotation} {direction} {tail}");
                    let tokens = tokenize(&source).unwrap();
                    for site in [Link, Statement, Block, Function, Control] {
                        for literals in [false, true] {
                            for depth in [0, 31, 32] {
                                let mut seed = Parser::new(tokens.clone());
                                seed.reference_blocks = true;
                                seed.reference_control = true;
                                let mut candidate = Parser::new(tokens.clone());
                                let read = |p: &mut Parser| {
                                    p.expect_word("before").unwrap();
                                    p.allow_struct_literals = literals;
                                    p.expression_depth = depth;
                                    match site {
                                        Link => {
                                            p.expect_symbol('{').unwrap();
                                            p.parse_link_stmt().map(|s| s.into_iter().collect())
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
    }
    assert_eq!(cases, 34_560);
}
