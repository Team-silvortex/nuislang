use super::*;
use crate::frontend::lexer::tokenize;

fn parser(source: &str) -> Parser {
    Parser::new(tokenize(source).unwrap())
}

#[test]
fn declaration_fields_preserve_prefixes_types_and_sibling_boundaries() {
    let body = r#"
        /// first
        @meta(key = "a,b", enabled = true)
        pub /// second
        @tag x: ref Lib.Pair<A, (B, C?,)>?,
        x: B,
        pub y: (A, B),
    "#;
    let mut p = parser(&format!(
        "pub struct Pair<A, B> where A: Shape, {{ {body} }} struct Empty {{}}"
    ));
    let def = p.parse_struct_def().unwrap();
    assert_eq!(def.visibility, AstVisibility::Public);
    assert_eq!(def.generic_params.len(), 2);
    assert_eq!(def.where_bounds.len(), 1);
    assert!(p.parse_struct_def().unwrap().fields.is_empty());
    p.expect_eof().unwrap();
    let fields = &def.fields;
    assert_eq!(fields.len(), 3);
    assert_eq!(fields[0].name, "x");
    assert_eq!(fields[0].visibility, AstVisibility::Public);
    let attrs = &fields[0].attributes;
    assert_eq!(
        attrs.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(),
        ["doc", "meta", "doc", "tag"]
    );
    assert_eq!(
        attrs[0].args[0].value,
        AstAttributeValue::String("first".into())
    );
    assert_eq!(
        attrs[2].args[0].value,
        AstAttributeValue::String("second".into())
    );
    assert_eq!(attrs[1].args.len(), 2);
    assert_eq!(attrs[1].args[0].name.as_deref(), Some("key"));
    assert_eq!(
        attrs[1].args[0].value,
        AstAttributeValue::String("a,b".into())
    );
    assert_eq!(attrs[1].args[1].value, AstAttributeValue::Bool(true));
    let ty = &fields[0].ty;
    assert!(ty.is_ref && ty.is_optional);
    assert_eq!(ty.name, "Lib.Pair");
    assert_eq!(ty.generic_args.len(), 2);
    assert_eq!(ty.generic_args[1].name, "Tuple");
    assert!(ty.generic_args[1].generic_args[1].is_optional);
    assert_eq!(fields[1].name, "x"); // No deduplication during parsing.
    assert_eq!(fields[1].visibility, AstVisibility::Private);
    assert!(fields[1].attributes.is_empty());
    assert_eq!(fields[2].name, "y");
    assert_eq!(fields[2].visibility, AstVisibility::Public);
    assert!(fields[2].attributes.is_empty());

    let mut p = parser(&format!(
        "enum Message<A, B> {{ Start, Record {{ {body} }}, Empty {{}}, Pair(A, B,), End }}"
    ));
    let variants = p.parse_enum_def().unwrap().variants;
    p.expect_eof().unwrap();
    assert_eq!(variants.len(), 5);
    assert_eq!(variants[1].kind, AstEnumVariantKind::Struct(def.fields));
    assert_eq!(variants[2].kind, AstEnumVariantKind::Struct(Vec::new()));
    assert!(matches!(&variants[3].kind, AstEnumVariantKind::Tuple(args) if args.len() == 2));
    assert_eq!(variants[4].kind, AstEnumVariantKind::Unit);
}

#[test]
fn declaration_fields_leave_the_closer_and_do_not_recurse_per_field() {
    for body in ["", "x: T", "pub x: ref T?,", "x: (A, B), y: G<A, B>,"] {
        let mut p = parser(&format!("{body} }}, Next {{}}"));
        p.parse_declaration_fields().unwrap();
        assert_eq!(p.tokens[p.cursor..], tokenize("}, Next {}").unwrap());
    }
    let mut p = parser("x: T y: U }");
    assert_eq!(p.parse_declaration_fields().unwrap().len(), 1);
    assert!(p.peek_word("y")); // The brace owner diagnoses the missing comma.
    let mut p = parser(&format!("{} }}", "/// doc\npub x: (A, B),".repeat(512)));
    let fields = p.parse_declaration_fields().unwrap();
    assert_eq!(fields.len(), 512);
    assert!(fields.iter().all(|field| field.attributes.len() == 1));
    assert!(p.peek_symbol('}'));
}

#[test]
fn declaration_field_errors_do_not_swallow_incomplete_prefixes_or_types() {
    for (suffix, expected) in [
        ("", "expected identifier, found end of input"),
        ("pub }", "expected identifier, found symbol `}`"),
        (
            "x: T, /// dangling\n}",
            "expected identifier, found symbol `}`",
        ),
        ("x: T, @a }", "expected identifier, found symbol `}`"),
        ("pub @tag pub x: T }", "duplicate `pub` visibility modifier"),
        ("x T }", "expected `:`, found identifier `T`"),
        ("x: ref", "expected identifier, found end of input"),
        ("x: Pair<A,> }", "expected identifier, found symbol `>`"),
        ("x: (A, B }", "expected `)`, found symbol `}`"),
        ("x: T,, }", "expected identifier, found symbol `,`"),
        ("x: T y: T }", "expected `}`, found identifier `y`"),
        ("x: T", "expected `}`, found end of input"),
        ("x: T,", "expected identifier, found end of input"),
    ] {
        let mut structure = parser(&format!("struct T {{ {suffix}"));
        let mut variant = parser(&format!("enum E {{ V {{ {suffix}"));
        assert_eq!(
            structure.parse_struct_def().unwrap_err(),
            expected,
            "{suffix}"
        );
        assert_eq!(variant.parse_enum_def().unwrap_err(), expected, "{suffix}");
    }
    let mut p = parser("pub /// first\n@a pub x: T }");
    assert_eq!(
        p.parse_declaration_fields().unwrap_err(),
        "duplicate `pub` visibility modifier"
    );
    assert_eq!(p.tokens[p.cursor..], tokenize("pub x: T }").unwrap());
}

#[cfg(nuis_token_hex_native)]
#[test]
fn candidate_declaration_fields_match_the_seed_ast_error_and_cursor() {
    for prefix in ["", "a: T,", "pub x: T, y: (A, B),", "x: T ", ","] {
        for modifiers in [
            "",
            "pub ",
            "/// first\n",
            "@a(x=1, y=2) ",
            "pub @tag ",
            "@tag pub ",
            "/// a\npub /// b\n",
            "pub pub ",
            "pub @tag pub ",
            "@",
        ] {
            for field in [
                "",
                "x",
                "x:",
                "a: T",
                "y: F<A, B<C>>",
                "y: ref Lib.T?",
                "x: (A, B?,)",
                "true: T",
                "x: F<T,>",
                "a: (T, B",
            ] {
                for end in [
                    "",
                    "}",
                    ",}",
                    ",,}",
                    ", tail: T }",
                    " z: U }",
                    "]",
                    "}, Next",
                ] {
                    let source = format!("{prefix} {modifiers}{field}{end}");
                    let tokens = tokenize(&source).unwrap();
                    let mut seed = Parser::new(tokens.clone());
                    let mut candidate = Parser::new(tokens);
                    let expected = seed.parse_reference_declaration_fields();
                    let actual = candidate.parse_declaration_fields();
                    assert_eq!(actual, expected, "{source}");
                    assert_eq!(candidate.cursor, seed.cursor, "{source}");
                }
            }
        }
    }
}
