use super::*;
use crate::frontend::lexer::tokenize;

fn parser(source: &str) -> Parser {
    Parser::new(tokenize(source).unwrap())
}

#[test]
fn enum_variants_keep_payload_forms_nested_types_and_docs_separate() {
    let mut p = parser(
        r#"
        pub enum Event<T> where T: Shape, {
            /// first
            @doc("second, with punctuation }")
            Idle,
            Tuple(),
            Named {},
            @doc("tuple")
            Pair(ref Lib.X<(T, U,), T>?, (A, B),),
            /// named
            Paint { /// private
                x: ref T?, pub y: G<T, (T, T)>, },
            Idle,
        }
        enum Empty {}
    "#,
    );
    let def = p.parse_enum_def().unwrap();
    assert_eq!(def.visibility, AstVisibility::Public);
    assert_eq!(def.generic_params.len(), 1);
    assert_eq!(def.where_bounds.len(), 1);
    let variants = def.variants;
    assert_eq!(
        variants.iter().map(|v| v.name.as_str()).collect::<Vec<_>>(),
        ["Idle", "Tuple", "Named", "Pair", "Paint", "Idle"]
    );
    let docs = |i: usize| {
        variants[i]
            .attributes
            .iter()
            .map(|a| {
                assert_eq!(a.name, "doc");
                match &a.args[0].value {
                    AstAttributeValue::String(text) => text.as_str(),
                    other => panic!("unexpected doc {other:?}"),
                }
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(docs(0), ["first", "second, with punctuation }"]);
    assert!(docs(1).is_empty() && docs(2).is_empty());
    assert_eq!(docs(3), ["tuple"]);
    assert_eq!(docs(4), ["named"]);
    assert!(docs(5).is_empty());
    assert_eq!(variants[0].kind, AstEnumVariantKind::Unit);
    assert_eq!(variants[1].kind, AstEnumVariantKind::Tuple(Vec::new()));
    assert_eq!(variants[2].kind, AstEnumVariantKind::Struct(Vec::new()));
    let AstEnumVariantKind::Tuple(types) = &variants[3].kind else {
        panic!("tuple")
    };
    assert_eq!(types.len(), 2);
    assert_eq!(types[0].name, "Lib.X");
    assert!(types[0].is_ref && types[0].is_optional);
    assert_eq!(types[0].generic_args[0].generic_args.len(), 2);
    assert_eq!(types[1].generic_args.len(), 2);
    let AstEnumVariantKind::Struct(fields) = &variants[4].kind else {
        panic!("named")
    };
    assert_eq!(fields.len(), 2);
    assert!(fields[0].ty.is_optional && fields[0].ty.is_ref);
    assert_eq!(fields[0].attributes.len(), 1);
    assert_eq!(fields[1].visibility, AstVisibility::Public);
    assert_eq!(fields[1].ty.generic_args[1].generic_args.len(), 2);
    assert_eq!(variants[5].kind, AstEnumVariantKind::Unit);
    assert!(p.parse_enum_def().unwrap().variants.is_empty());
    p.expect_eof().unwrap();
}

#[test]
fn enum_variants_leave_the_closer_and_iterate_over_wide_lists() {
    for body in ["", "A", "A(),", "B { x: T, }", "C(T,) , D {},"] {
        let mut p = parser(&format!("{body} }} fn next() {{}}"));
        p.parse_enum_variants().unwrap();
        assert_eq!(p.tokens[p.cursor..], tokenize("} fn next() {}").unwrap());
    }
    let mut p = parser("A() B }");
    assert_eq!(p.parse_enum_variants().unwrap().len(), 1);
    assert!(p.peek_word("B"));
    let mut p = parser(&format!(
        "{} }}",
        "A, /// b\nB(T,), C { x: T, }, ".repeat(512)
    ));
    let variants = p.parse_enum_variants().unwrap();
    assert_eq!(variants.len(), 1536);
    assert!(variants
        .chunks_exact(3)
        .all(|group| group[0].attributes.is_empty()
            && group[1].attributes.len() == 1
            && group[2].attributes.is_empty()));
    assert!(p.peek_symbol('}'));
}

#[test]
fn enum_variant_errors_preserve_name_attribute_and_delimiter_precedence() {
    for (body, error) in [
        ("", "expected identifier, found end of input"),
        ("A", "expected `}`, found end of input"),
        ("A,", "expected identifier, found end of input"),
        ("A,, }", "expected identifier, found symbol `,`"),
        (
            "A /// next\n B }",
            "expected `}`, found doc comment \"next\"",
        ),
        ("A, /// doc\n}", "expected identifier, found symbol `}`"),
        ("A, @doc(\"x\") }", "expected identifier, found symbol `}`"),
        ("@bad }", "expected identifier, found symbol `}`"),
        ("A(T) B }", "expected `}`, found identifier `B`"),
        ("A { x: T } () }", "expected `}`, found symbol `(`"),
        ("A(ref Lib.,)", "expected identifier, found symbol `,`"),
        ("A { x: G<T,> }", "expected identifier, found symbol `>`"),
    ] {
        let mut p = parser(&format!("enum E {{ {body}"));
        assert_eq!(p.parse_enum_def().unwrap_err(), error, "{body}");
    }
    let mut p = parser("@bad(key=1) Item(ref .) }");
    assert_eq!(
        p.parse_enum_variants().unwrap_err(),
        "enum variant currently only supports doc comments or `@doc(...)` annotations"
    );
    assert!(p.peek_symbol('('));
}

#[cfg(nuis_token_hex_native)]
#[test]
fn candidate_enum_variants_match_recursive_seed_ast_error_and_cursor() {
    for prefix in ["", "A,", "A(T,),", "A { pub a: T },", "A ", ","] {
        for attrs in [
            "",
            "/// doc\n",
            "@doc ",
            "@doc(\"x,y\") ",
            "@doc(\"first\") /// second\n",
            "/// doc\n@doc(\"x\") ",
            "@bad ",
            "@",
            "@doc(",
            "@doc(\"a\", ",
        ] {
            for item in [
                "",
                "A",
                "pub",
                "true",
                "A()",
                "A {}",
                "A(T,)",
                "A((T,), ref P.K<T>?,)",
                "A(T,,)",
                "A(ref X.",
                "A(T){}",
                "A { pub x: T, y: (T, U), }",
                "A { /// field\npub x: G<T, U> }",
                "A { x: G<T,> }",
                "A { x:",
                "A { x: T",
            ] {
                for tail in [
                    "",
                    "}",
                    ",}",
                    ",,}",
                    " B }",
                    ", B(T) }",
                    ", /// d\n}",
                    ")",
                    "}, Next",
                    " @bad X",
                ] {
                    let source = format!("{prefix} {attrs}{item}{tail}");
                    let tokens = tokenize(&source).unwrap();
                    let mut seed = Parser::new(tokens.clone());
                    let mut candidate = Parser::new(tokens);
                    assert_eq!(
                        candidate.parse_enum_variants(),
                        seed.parse_reference_enum_variants(),
                        "{source}"
                    );
                    assert_eq!(candidate.cursor, seed.cursor, "{source}");
                }
            }
        }
    }
}
