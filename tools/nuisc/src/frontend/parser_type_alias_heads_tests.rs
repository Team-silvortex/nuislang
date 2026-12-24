use super::*;
use crate::frontend::lexer::tokenize;

fn parser(source: &str) -> Parser {
    Parser::new(tokenize(source).unwrap())
}

#[test]
fn alias_heads_keep_docs_bounds_and_the_unexpanded_target() {
    let module = parser(include_str!(
        "../../../../scripts/bootstrap/fixtures/type_alias_heads.ns"
    ))
    .parse_module()
    .unwrap();
    assert_eq!(module.type_aliases.len(), 3);
    let scalar = &module.type_aliases[0];
    assert_eq!(scalar.visibility, AstVisibility::Private);
    assert!(scalar.attributes.is_empty());
    assert_eq!(scalar.target.name, "i64");

    let reading = &module.type_aliases[1];
    assert_eq!(reading.name, "Reading");
    assert_eq!(reading.visibility, AstVisibility::Public);
    assert_eq!(reading.attributes.len(), 2);
    assert!(reading.attributes.iter().all(|attr| attr.name == "doc"));
    assert_eq!(reading.generic_params.len(), 2);
    assert_eq!(reading.generic_params[0].bounds[0].name, "Read");
    assert!(reading.generic_params[1].bounds.is_empty());
    assert_eq!(reading.where_bounds.len(), 2);
    assert_eq!(reading.where_bounds[0].param_name, "T");
    assert_eq!(reading.where_bounds[0].bounds[0].name, "Scale");
    assert_eq!(reading.where_bounds[0].bounds[1].name, "Stable");
    assert_eq!(reading.where_bounds[1].param_name, "U");
    assert_eq!(reading.target.name, "Entry");
    assert_eq!(reading.target.generic_args[0].name, "Tuple");
    assert_eq!(reading.target.generic_args[0].generic_args[1].name, "U");
    assert_eq!(reading.target.generic_args[1].name, "T");

    let sample = &module.type_aliases[2];
    assert_eq!(sample.name, "Sample");
    assert_eq!(sample.target.name, "Reading");
    assert!(sample.attributes.is_empty());
    assert!(sample.where_bounds.is_empty());
    assert_eq!(module.functions[0].name, "main");
}

#[test]
fn alias_target_owns_nested_paths_tuples_and_one_optional_suffix() {
    let mut p = parser(
        r#"@doc("first") pub @doc("second") type where<T> where T: A =
             ref Lib.Box<(T?, ref Node?,), Other<T>>?;
           type Next = (); after"#,
    );
    let alias = p.parse_type_alias_item().unwrap();
    assert_eq!(alias.attributes.len(), 2);
    assert_eq!(alias.name, "where");
    assert_eq!(alias.where_bounds[0].param_name, "T");
    assert_eq!(alias.target.name, "Lib.Box");
    assert!(alias.target.is_ref && alias.target.is_optional);
    let tuple = &alias.target.generic_args[0];
    assert_eq!(tuple.name, "Tuple");
    assert!(tuple.generic_args[0].is_optional);
    assert!(tuple.generic_args[1].is_ref && tuple.generic_args[1].is_optional);
    assert_eq!(alias.target.generic_args[1].generic_args[0].name, "T");
    assert!(p.peek_word("type"));
    let next = p.parse_type_alias_item().unwrap();
    assert_eq!(next.name, "Next");
    assert_eq!(next.target.name, "Tuple");
    assert!(next.target.generic_args.is_empty());
    assert!(p.peek_word("after"));
}

#[test]
fn alias_errors_preserve_attribute_order_and_the_seed_cursor() {
    const DOCS: &str =
        "top-level type alias currently only supports doc comments or `@doc(...)` annotations";
    for (consumed, rest, error) in [
        (
            "struct",
            "After {}",
            "expected `type`, found identifier `struct`",
        ),
        (
            "pub",
            "pub type X = i64;",
            "duplicate `pub` visibility modifier",
        ),
        ("@tag type", "", "expected identifier, found end of input"),
        (
            "@tag type true",
            "= X;",
            "expected identifier, found identifier `true`",
        ),
        ("@tag type X", "<T,> = T;", DOCS),
        ("/// D\npub @other @doc(\"ok\") type X", "where =", DOCS),
        ("@docx type X", "", DOCS),
        ("type X<>", "= X;", "expected identifier, found symbol `>`"),
        ("type X<T><", "U> = U;", "expected `=`, found symbol `<`"),
        (
            "type X where T: A, =",
            "T;",
            "expected identifier, found symbol `=`",
        ),
        (
            "type X where T: A where",
            "U: B = X;",
            "expected `=`, found identifier `where`",
        ),
        ("type X<T>", "", "expected `=`, found end of input"),
        ("type X =", "", "expected identifier, found end of input"),
        (
            "type X = ;",
            "next",
            "expected identifier, found symbol `;`",
        ),
        (
            "type X = ref A.;",
            "next",
            "expected identifier, found symbol `;`",
        ),
        (
            "type X = G<(T, U>",
            "; next",
            "expected `)`, found symbol `>`",
        ),
        ("type X = T??", "; next", "expected `;`, found symbol `?`"),
        (
            "type X = T type",
            "Y = U;",
            "expected `;`, found identifier `type`",
        ),
        ("type X = ref (Y,)?", "", "expected `;`, found end of input"),
    ] {
        let src = format!("skip {consumed} {rest}");
        let mut p = parser(&src);
        p.expect_word("skip").unwrap();
        assert_eq!(p.parse_type_alias_item().unwrap_err(), error, "{src}");
        assert_eq!(p.cursor, 1 + tokenize(consumed).unwrap().len(), "{src}");
        assert_eq!(p.tokens[p.cursor..], tokenize(rest).unwrap(), "{src}");
    }
}

#[cfg(nuis_token_hex_native)]
#[test]
fn candidate_alias_heads_match_seed_ast_diagnostic_and_cursor() {
    let mut cases = 0;
    let mut compare = |attrs: &str, tail: &str| {
        let src = format!("skip {attrs} type {tail}");
        let tokens = tokenize(&src).unwrap();
        let read = |reference| {
            let mut p = Parser::new(tokens.clone());
            p.reference_control = reference;
            p.expect_word("skip").unwrap();
            (
                p.parse_type_alias_item(),
                p.cursor,
                p.allow_struct_literals,
                p.expression_depth,
            )
        };
        assert_eq!(read(false), read(true), "{src:?}");
        cases += 1;
    };
    for attrs in [
        "",
        "pub",
        "@doc(\"where = ;\") pub",
        "/// Alias.\npub @doc(\"hint\")",
    ] {
        for name in ["Key", "where", "type", "LongAliasName"] {
            for params in ["", "<T>", "<T: A + B, U>", "<T: Lib.Pair<(A, B), U>, U: X>"] {
                for predicates in [
                    "",
                    "where T: A",
                    "where T: A + B, U: C",
                    "where U: Lib.X<(A, B,), T>",
                ] {
                    for target in [
                        "T",
                        "ref Node?",
                        "Lib.X<T>",
                        "(U,)",
                        "()",
                        "ref Lib.Box<(T?, ref U,), Y<T>>?",
                        "ref (T?, ref U)?",
                        "X<Y<Z<T>>>",
                    ] {
                        for end in ["; type Next = i64;", "", " fn next() {}"] {
                            compare(
                                attrs,
                                &format!("{name}{params} {predicates} = {target}{end}"),
                            );
                        }
                    }
                }
            }
        }
        for tail in [
            "",
            "true = T;",
            "false = T;",
            "<T> = T;",
            "B<> = T;",
            "B<T,> = T;",
            "B<T U> = T;",
            "B<T: + A> = T;",
            "B<T",
            "B<T><U> = T;",
            "B where",
            "B where T: A, = T;",
            "B<T> where U A = T;",
            "B<T> where T: A + = T;",
            "B<T> where T: A,, U: B = T;",
            "B<T> where T: A where T: B = T;",
            "B<T> where T: Pair<(A,B> = T;",
            "B whereX T: A = T;",
            "B =",
            "B = ;",
            "B == T;",
            "B = ref ;",
            "B = ref A..B;",
            "B = A.false;",
            "B = Box<T,>;",
            "B = Box<(A,B>;",
            "B = (T,;",
            "B = ref (T, )??;",
            "B = T? where T: A;",
            "B = Box<U>.Tail;",
        ] {
            compare(attrs, tail);
        }
    }
    // Unsupported annotations stop immediately after the name, not at a
    // later broken type. A malformed name must still win.
    for attrs in [
        "@other",
        "pub @docx()",
        "@doc(\"ok\") @where",
        "/// D\npub @bad @doc()",
    ] {
        for tail in [
            "false =",
            "=",
            "B",
            "B<T,>",
            "B where U = T;",
            "B = ref A.;",
        ] {
            compare(attrs, tail);
        }
    }
    assert_eq!(cases, 6288);
}
