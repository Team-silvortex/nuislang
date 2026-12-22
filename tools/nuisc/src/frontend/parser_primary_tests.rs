use super::*;
use crate::frontend::lexer::tokenize;

fn parser(source: &str) -> Parser {
    Parser::new(tokenize(source).unwrap())
}

fn expr(source: &str) -> AstExpr {
    let mut p = parser(source);
    let value = p.parse_expr().unwrap();
    p.expect_eof().unwrap();
    value
}

fn tuple(items: Vec<AstExpr>) -> AstExpr {
    AstExpr::StructLiteral {
        type_name: "Tuple".into(),
        type_args: Vec::new(),
        fields: items
            .into_iter()
            .enumerate()
            .map(|(i, e)| (i.to_string(), e))
            .collect(),
    }
}

#[test]
fn groups_tuples_and_name_suffixes_keep_distinct_boundaries() {
    use AstExpr::*;
    assert_eq!(expr("((item))"), Var("item".into()));
    assert_eq!(expr("(item,)"), tuple(vec![Var("item".into())]));
    let fields = tuple(vec![
        Int(1),
        tuple(vec![Bool(false)]),
        Float("2.500".into()),
    ]);
    for text in [
        "(1, (false,), 2.500)",
        "(1, (false,), 2.500,)",
        "((1), (false,), (2.500))",
    ] {
        assert_eq!(expr(text), fields, "{text}");
    }
    assert_eq!(
        expr(r#"("if\nmatch", true)"#),
        tuple(vec![Text("if\nmatch".into()), Bool(true)])
    );
    assert_eq!(expr("(f)(x).result[0]?"), expr("f(x).result[0]?"));
    assert!(matches!(expr("((|n: i64| { n }))(1)"), Invoke { .. }));
    assert!(
        matches!(expr("(Box<i64> { value: 1 })"), StructLiteral { type_args, .. } if type_args.len() == 1)
    );
    assert!(matches!(expr("(open<T>(x))"), Call { generic_args, .. } if generic_args.len() == 1));
    let mut p = parser("item < x > y");
    assert_eq!(p.parse_primary().unwrap(), Var("item".into()));
    assert!(p.peek_symbol('<'));
    let mut p = parser("Packet { field: 1 }");
    assert_eq!(p.parse_condition_expr().unwrap(), Var("Packet".into()));
    assert!(p.peek_symbol('{') && p.allow_struct_literals);
}

#[test]
fn mixed_values_keep_the_lambdas_and_control_tails_in_their_own_nodes() {
    let source = include_str!("../../../../scripts/bootstrap/fixtures/primary_values.ns");
    let module = parser(source).parse_module().unwrap();
    #[cfg(nuis_token_hex_native)]
    {
        let mut seed = parser(source);
        seed.reference_control = true;
        seed.reference_blocks = true;
        assert_eq!(module, seed.parse_module().unwrap());
    }
    let body = &module
        .functions
        .iter()
        .find(|f| f.name == "main")
        .unwrap()
        .body;
    let binding = |key: &str| {
        body.iter()
            .find_map(|s| match s {
                AstStmt::Let { name, value, .. } if name == key => Some(value),
                _ => None,
            })
            .unwrap()
    };
    assert_eq!(
        binding("unit"),
        &AstExpr::Instantiate {
            domain: "cpu".into(),
            unit: "CpuWorker".into()
        }
    );
    assert_eq!(binding("scale"), &AstExpr::Float("1.25".into()));
    let AstExpr::Lambda { params, body, .. } = binding("count") else {
        panic!("missing count lambda")
    };
    assert!(params.is_empty());
    assert!(
        matches!(&body[..], [AstStmt::Return(Some(AstExpr::Call { callee, .. }))] if callee == "host_argv_count")
    );
    let invoke = expr("(|x: i64| -> i64 { return (x * 3) + 1; })(n)");
    assert_eq!(
        binding("pair"),
        &tuple(vec![invoke, tuple(vec![expr("n + 2")])])
    );
    let AstExpr::If {
        then_body,
        else_body,
        ..
    } = binding("bonus")
    else {
        panic!("missing if value")
    };
    assert_eq!(then_body, &[AstStmt::Expr(AstExpr::Int(2))]);
    let [AstStmt::Expr(AstExpr::Match { arms, .. })] = &else_body[..] else {
        panic!("missing value match")
    };
    assert_eq!(arms.len(), 2);
    assert_eq!(arms[0].body, [AstStmt::Expr(AstExpr::Int(4))]);
    assert_eq!(arms[1].body, [AstStmt::Expr(AstExpr::Int(6))]);
}

#[test]
fn primary_errors_consume_only_the_offending_token() {
    for (input, error, rest) in [
        ("", "expected value, found end of input", ""),
        ("-> rest", "found symbol `->`", "rest"),
        ("() rest", "found symbol `)`", "rest"),
        ("(1", "expected `)`, found end of input", ""),
        ("(1,", "expected value, found end of input", ""),
        ("(1 2) rest", "expected `)`, found integer `2`", ") rest"),
        ("(1,,2) rest", "found symbol `,`", "2) rest"),
        ("(1, 2] rest", "expected `)`, found symbol `]`", "rest"),
        (
            "instantiate true Host",
            "expected identifier, found identifier `true`",
            "Host",
        ),
        (
            "instantiate cpu ; rest",
            "expected identifier, found symbol `;`",
            "rest",
        ),
        (
            "|x: i64| -> i64 ; rest",
            "expected `{`, found symbol `;`",
            "rest",
        ),
        (
            "if ok { 1 } rest",
            "`if` expression currently requires `else`",
            "rest",
        ),
        (
            "match n { _ = n } rest",
            "expected `>`, found identifier `n`",
            "} rest",
        ),
    ] {
        let mut p = parser(&format!("before {input}"));
        p.expect_word("before").unwrap();
        p.allow_struct_literals = false;
        let diagnostic = p.parse_primary().unwrap_err();
        assert!(diagnostic.contains(error), "{input}: {diagnostic}");
        assert_eq!(p.tokens[p.cursor..], tokenize(rest).unwrap(), "{input}");
        assert!(!p.allow_struct_literals);
        assert_eq!(p.expression_depth, 0);
    }
}

#[test]
fn tuple_width_is_not_expression_depth() {
    let elements = (0..4097)
        .map(|i| i.to_string())
        .collect::<Vec<_>>()
        .join(",");
    let mut p = parser(&format!("({elements},) after"));
    let value = p.parse_expr().unwrap();
    assert_eq!(value, tuple((0..4097).map(AstExpr::Int).collect()));
    p.expect_word("after").unwrap();
    assert_eq!(p.expression_depth, 0);
    for depth in [31, 32] {
        let mut p = parser(&format!("{}0{}", "(".repeat(depth), ",)".repeat(depth)));
        assert_eq!(p.parse_expr().is_ok(), depth == 31);
        assert_eq!(p.expression_depth, 0);
    }
}

#[cfg(nuis_token_hex_native)]
#[test]
fn candidate_primaries_match_the_seed_ast_diagnostic_and_cursor() {
    #[derive(Clone, Copy, Debug)]
    enum Site {
        Primary,
        Postfix,
        Expression,
        Condition,
    }
    use Site::*;

    let mut cases = 0;
    for head in [
        "",
        "9223372036854775807",
        "0.01250",
        "\"match\\n\"",
        "true",
        "false",
        "ifx",
        "instantiate_more",
        "instantiate",
        "instantiate cpu",
        "instantiate cpu CpuWorker",
        "instantiate cpu true",
        "x",
        "f<i64>",
        "x < y",
        "Packet { value: x }",
        "()",
        "(x)",
        "(x,)",
        "(x, y)",
        "((x,y), (z,),)",
        "(",
        "(x",
        "(x,",
        "(x, y",
        "|| { 2 }",
        "|x: i64| -> i64 { x }",
        "|x: i64",
        "|x: i64| ->",
        "if",
        "if true { 2 }",
        "if true { 2 } else { 3 }",
        "if let 1 = n { 1 } else { 0 }",
        "match",
        "match n { _ => { 4 } }",
        "match n { 0 => { f() } _ => { g() } }",
        "match n { _ =>",
        "await",
        "->",
        "/// doc\n",
    ] {
        for suffix in [
            "",
            "next",
            ";",
            ")",
            "]",
            "}",
            "(a, b)",
            "<T>(x)",
            "{ x: 1 }",
            ".read<i64>(0)?.item",
            "[slot()]?",
            "+ 1",
            "|| x",
            ", y)",
            ",)",
            ",, y)",
            "| { x }",
            "else { x }",
            "_ => { 1 } }",
            "{ _ => { x } }",
        ] {
            let input = format!("prefix {head} {suffix}");
            let tokens = tokenize(&input).unwrap();
            for site in [Primary, Postfix, Expression, Condition] {
                for literals in [false, true] {
                    for depth in [0, 30, 31, 32] {
                        let mut seed = Parser::new(tokens.clone());
                        seed.reference_control = true;
                        seed.reference_blocks = true;
                        let mut native = Parser::new(tokens.clone());
                        let read = |p: &mut Parser| {
                            p.expect_word("prefix").unwrap();
                            p.allow_struct_literals = literals;
                            p.expression_depth = depth;
                            let result = match site {
                                Primary => p.parse_primary(),
                                Postfix => p.parse_postfix(),
                                Expression => p.parse_expr(),
                                Condition => p.parse_condition_expr(),
                            };
                            assert_eq!(p.allow_struct_literals, literals);
                            assert_eq!(p.expression_depth, depth);
                            (result, p.cursor)
                        };
                        assert_eq!(
                            read(&mut native),
                            read(&mut seed),
                            "{site:?}: {input} literals={literals} depth={depth}"
                        );
                        cases += 1;
                    }
                }
            }
        }
    }
    assert_eq!(cases, 25_600);
}
