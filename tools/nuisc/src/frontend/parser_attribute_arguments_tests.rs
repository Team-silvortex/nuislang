use super::*;
use crate::frontend::lexer::tokenize;

fn parser(source: &str) -> Parser {
    Parser::new(tokenize(source).unwrap())
}

#[test]
fn attribute_arguments_preserve_labels_values_and_adjacent_docs() {
    use AstAttributeValue::*;
    let mut p = parser(
        r#"/// leading
        @tag("x,)=(", flag, key = true, key = 42, true = false, false = word, last)
        @empty() @bare
        /// following
        fn rest() {}"#,
    );
    let attributes = p.parse_leading_attribute_list().unwrap();
    assert_eq!(
        attributes
            .iter()
            .map(|a| a.name.as_str())
            .collect::<Vec<_>>(),
        ["doc", "tag", "empty", "bare", "doc"]
    );
    assert_eq!(attributes[0].args[0].value, String("leading".into()));
    assert_eq!(attributes[4].args[0].value, String("following".into()));
    let arg = |name: Option<&str>, value| AstAttributeArg {
        name: name.map(str::to_owned),
        value,
    };
    assert_eq!(
        attributes[1].args,
        [
            arg(None, String("x,)=(".into())),
            arg(None, Ident("flag".into())),
            arg(Some("key"), Bool(true)),
            arg(Some("key"), Int(42)),
            arg(Some("true"), Bool(false)),
            arg(Some("false"), Ident("word".into())),
            arg(None, Ident("last".into())),
        ]
    );
    assert!(attributes[2].args.is_empty() && attributes[3].args.is_empty());
    assert_eq!(p.tokens[p.cursor..], tokenize("fn rest() {}").unwrap());
}

#[test]
fn attribute_argument_errors_keep_the_value_or_closer_cursor() {
    for (source, error, rest) in [
        (
            "(",
            "expected annotation attribute value, found end of file",
            "",
        ),
        (
            "(key =",
            "expected annotation attribute value, found end of file",
            "",
        ),
        (
            "(a,",
            "expected annotation attribute value, found end of file",
            "",
        ),
        ("(a", "expected `)`, found end of input", ""),
        (
            "(,)",
            "expected annotation attribute value, found symbol `,`",
            ",)",
        ),
        (
            "(x,)",
            "expected annotation attribute value, found symbol `)`",
            ")",
        ),
        (
            "(k=,x)",
            "expected annotation attribute value, found symbol `,`",
            ",x)",
        ),
        ("(a b)", "expected `)`, found identifier `b`", ")"),
        ("(a=b=1)", "expected `)`, found symbol `=`", "1)"),
        ("(1=true)", "expected `)`, found symbol `=`", "true)"),
        (
            "(a==true)",
            "expected annotation attribute value, found symbol `=`",
            "=true)",
        ),
    ] {
        let mut p = parser(source);
        assert_eq!(p.parse_attribute_arg_list().unwrap_err(), error, "{source}");
        assert_eq!(p.tokens[p.cursor..], tokenize(rest).unwrap(), "{source}");
    }
}

#[test]
fn wide_attribute_argument_lists_iterate_without_consuming_the_next_attribute() {
    let mut p = parser(&format!("({}last) @next", "key=1, flag, ".repeat(2048)));
    let args = p.parse_attribute_arg_list().unwrap();
    assert_eq!(args.len(), 4097);
    assert!(args
        .chunks_exact(2)
        .all(|pair| pair[0].name.as_deref() == Some("key") && pair[1].name.is_none()));
    assert_eq!(
        args.last().unwrap().value,
        AstAttributeValue::Ident("last".into())
    );
    assert_eq!(p.parse_attribute().unwrap().name, "next");
    p.expect_eof().unwrap();
}

#[cfg(nuis_token_hex_native)]
#[test]
fn candidate_attribute_arguments_match_seed_ast_error_and_cursor() {
    let mut cases = 0;
    for prefix in [
        "(",
        "(first,",
        "(x=true,",
        "(k=",
        "(true=",
        "(false=",
        "(a,b=",
        "(42 ",
        "(\"s\",",
        "(a=1,b,c=",
    ] {
        for value in [
            "",
            "flag",
            "true",
            "false",
            "23",
            "1.5",
            "\"x,)=\"",
            ",",
            "=",
            ")",
            "->",
            "/// note\n",
        ] {
            for middle in [
                "", ",", "=", "=false", "=name", "=1,", ",key=", ",,", " other", ")",
            ] {
                for tail in [
                    "",
                    ")",
                    "1)",
                    "flag)",
                    ",)",
                    "=)",
                    "false, a)",
                    "k=2)",
                    ") @next",
                    "/// doc\n)",
                ] {
                    let source = format!("{prefix} {value} {middle} {tail}");
                    let tokens = tokenize(&source).unwrap();
                    let mut seed = Parser::new(tokens.clone());
                    let mut candidate = Parser::new(tokens);
                    assert_eq!(
                        candidate.parse_attribute_arg_list(),
                        seed.parse_reference_attribute_arg_list(),
                        "{source}"
                    );
                    assert_eq!(candidate.cursor, seed.cursor, "{source}");
                    cases += 1;
                }
            }
        }
    }
    assert_eq!(cases, 12_000);
}
