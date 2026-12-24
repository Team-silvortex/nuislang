use super::*;
use crate::frontend::lexer::tokenize;

fn parser(source: &str) -> Parser {
    Parser::new(tokenize(source).unwrap())
}

#[test]
fn trait_and_method_docs_preserve_the_ordered_signatures_and_defaults() {
    let module = parser(include_str!(
        "../../../../scripts/bootstrap/fixtures/trait_declarations.ns"
    ))
    .parse_module()
    .unwrap();
    assert_eq!(module.traits.len(), 2);
    let marker = &module.traits[0];
    assert_eq!(marker.name, "Marker");
    assert_eq!(marker.visibility, AstVisibility::Private);
    assert!(marker.methods.is_empty() && marker.attributes.is_empty());

    let score = &module.traits[1];
    assert_eq!(score.name, "Score");
    assert_eq!(score.visibility, AstVisibility::Public);
    assert_eq!(score.attributes.len(), 2);
    let methods = &score.methods;
    assert_eq!(
        methods.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(),
        ["step", "score", "observe", "bonus", "finish"]
    );
    assert_eq!(
        methods
            .iter()
            .map(|m| m.attributes.len())
            .collect::<Vec<_>>(),
        [2, 1, 0, 1, 0]
    );
    assert_eq!(methods[0].params[0].ty.name, "Self");
    assert_eq!(methods[0].params[1].name, "offset");
    assert_eq!(methods[0].return_type.as_ref().unwrap().name, "Self");
    assert!(methods[0].default_body.is_none());
    assert!(matches!(
        methods[1].default_body.as_deref(),
        Some([
            AstStmt::Let { .. },
            AstStmt::Return(Some(AstExpr::If { .. }))
        ])
    ));
    assert!(methods[2].return_type.is_none());
    assert!(matches!(methods[2].default_body.as_deref(), Some([])));
    assert!(matches!(
        methods[3].default_body.as_deref(),
        Some([AstStmt::Return(Some(AstExpr::Int(100)))])
    ));
    assert!(methods[4].default_body.is_none());
    assert_eq!(module.impls[0].methods.len(), 3);
    assert_eq!(module.functions[0].name, "main");
}

#[test]
fn trait_headers_keep_nested_types_and_the_next_declaration() {
    let mut p = parser(
        r#"@doc("outside") pub @doc("inside") trait trait {
              fn fn(input: ref Lib.Box<(Self?, ref Node,), T>?) -> (Self,);
              fn ping();
              fn map(value: Self) -> Self {
                match value { _ => { value } }
              }
              fn reset() { return; }
           }
           trait Next {} after"#,
    );
    let def = p.parse_trait_def().unwrap();
    assert_eq!(def.name, "trait");
    let m = &def.methods;
    assert_eq!(m[0].name, "fn");
    let arg = &m[0].params[0].ty;
    assert!(arg.is_optional && arg.is_ref);
    assert_eq!(arg.name, "Lib.Box");
    assert_eq!(arg.generic_args[0].name, "Tuple");
    assert!(arg.generic_args[0].generic_args[1].is_ref);
    assert_eq!(m[0].return_type.as_ref().unwrap().name, "Tuple");
    assert!(m[1].params.is_empty() && m[1].return_type.is_none());
    assert!(m[1].default_body.is_none());
    assert!(matches!(
        m[2].default_body.as_deref(),
        Some([AstStmt::Return(Some(AstExpr::Match { .. }))])
    ));
    assert!(matches!(
        m[3].default_body.as_deref(),
        Some([AstStmt::Return(None)])
    ));
    let next = p.parse_trait_def().unwrap();
    assert_eq!(next.name, "Next");
    assert!(next.attributes.is_empty() && next.methods.is_empty());
    assert!(p.peek_word("after"));
}

#[test]
fn trait_errors_preserve_precedence_and_the_seed_cursor() {
    const TRAIT_DOCS: &str =
        "trait currently only supports doc comments or `@doc(...)` annotations";
    const METHOD_DOCS: &str =
        "trait method currently only supports doc comments or `@doc(...)` annotations";
    const PUBLIC: &str =
        "trait methods do not support independent `pub` visibility in the current frontend";
    for (consumed, rest, error) in [
        ("enum", "E {}", "expected `trait`, found identifier `enum`"),
        (
            "pub",
            "pub trait T {}",
            "duplicate `pub` visibility modifier",
        ),
        ("@bad trait", "", "expected identifier, found end of input"),
        (
            "@bad trait true",
            "{}",
            "expected identifier, found identifier `true`",
        ),
        ("/// A\npub @bad trait T", "<A>", TRAIT_DOCS),
        ("trait T <", "A> {}", "expected `{`, found symbol `<`"),
        ("trait T", "", "expected `{`, found end of input"),
        ("trait T {", "", "expected `fn`, found end of input"),
        ("trait T { @bad pub @doc()", "fn f(); }", PUBLIC),
        ("trait T { pub @bad", "not_fn }", PUBLIC),
        (
            "trait T { pub",
            "pub fn f(); }",
            "duplicate `pub` visibility modifier",
        ),
        ("trait T { @doc() @bad", "not_fn }", METHOD_DOCS),
        (
            "trait T { /// docs\n}",
            "after",
            "expected `fn`, found symbol `}`",
        ),
        (
            "trait T { fn false",
            "() }",
            "expected identifier, found identifier `false`",
        ),
        (
            "trait T { fn f <",
            "T>() }",
            "expected `(`, found symbol `<`",
        ),
        (
            "trait T { fn f(x: T,)",
            "; }",
            "expected identifier, found symbol `)`",
        ),
        (
            "trait T { fn f() -> ;",
            "}",
            "expected identifier, found symbol `;`",
        ),
        (
            "trait T { fn f() ->",
            "",
            "expected identifier, found end of input",
        ),
        (
            "trait T { fn f() -> T }",
            "after",
            "expected `;`, found symbol `}`",
        ),
        (
            "trait T { fn f() fn",
            "g(); }",
            "expected `;`, found identifier `fn`",
        ),
        (
            "trait T { fn f() {} ;",
            "}",
            "expected `fn`, found symbol `;`",
        ),
        (
            "trait T { fn f() { 1 }",
            "",
            "expected `fn`, found end of input",
        ),
    ] {
        let src = format!("skip {consumed} {rest}");
        let mut p = parser(&src);
        p.expect_word("skip").unwrap();
        assert_eq!(p.parse_trait_def().unwrap_err(), error, "{src}");
        assert_eq!(p.cursor, 1 + tokenize(consumed).unwrap().len(), "{src}");
        assert_eq!(p.tokens[p.cursor..], tokenize(rest).unwrap(), "{src}");
    }
}

#[test]
fn long_trait_lists_advance_iteratively_without_leaking_method_state() {
    let mut source = String::from("trait Long {");
    for n in 0..4097 {
        let tail = if n % 2 == 0 { ";" } else { " {}" };
        source.push_str(&format!("/// doc{n}\nfn method{n}(){tail}\n"));
    }
    source.push_str("} after");
    let mut p = parser(&source);
    let def = p.parse_trait_def().unwrap();
    assert_eq!(def.methods.len(), 4097);
    for (n, m) in def.methods.iter().enumerate() {
        assert_eq!(m.name, format!("method{n}"));
        assert_eq!(m.attributes.len(), 1);
        assert_eq!(
            m.attributes[0].args[0].value,
            AstAttributeValue::String(format!("doc{n}"))
        );
        assert_eq!(m.default_body.is_some(), n % 2 == 1);
    }
    assert!(p.peek_word("after"));
}

#[cfg(nuis_token_hex_native)]
#[test]
fn candidate_traits_match_seed_ast_diagnostic_and_cursor() {
    let mut cases = 0;
    let mut compare = |source: &str| {
        let tokens = tokenize(&format!("skip {source}")).unwrap();
        let read = |reference| {
            let mut p = Parser::new(tokens.clone());
            p.reference_control = reference;
            p.reference_blocks = reference;
            p.expect_word("skip").unwrap();
            (
                p.parse_trait_def(),
                p.cursor,
                p.allow_struct_literals,
                p.expression_depth,
            )
        };
        assert_eq!(read(false), read(true), "{source:?}");
        cases += 1;
    };
    for head in [
        "trait T",
        "pub trait trait",
        "@doc(\"} pub (\") pub trait fn",
        "/// Trait.\npub @doc(\"after\") trait LongerThanEight",
    ] {
        for before in [
            "",
            "fn ready();",
            "fn previous() -> Self { return x; }",
            "fn first(); fn second() {}",
        ] {
            for docs in ["", "/// method\n", "@doc(\"a\") @doc(\"b\")"] {
                for name in ["compute", "where"] {
                    for params in [
                        "()",
                        "(value: Self)",
                        "(a: ref Lib.A?, b: (T, U,))",
                        "(input: Outer<Box<(Self, T)>, ref U>?)",
                    ] {
                        for result in ["", "-> Self", "-> ref Lib.Pair<(T?, U), V>?", "-> (T,)"] {
                            for end in [
                                ";",
                                "{}",
                                "{ let y = f(x); y }",
                                "{ if a { x } else { y } }",
                                "{ match x { _ => { y } } }",
                                "fn broken();",
                            ] {
                                compare(&format!(
                                    "{head} {{ {before} {docs} fn {name}{params} {result} {end} fn next(); }} trait After {{}}"
                                ));
                            }
                        }
                    }
                }
            }
        }
        for tail in [
            "",
            "}",
            "{",
            "{ /// orphan\n}",
            "{ @doc( }",
            "{ @other fn x(); }",
            "{ pub fn x(); }",
            "{ @bad pub fn x(); }",
            "{ pub @bad ; }",
            "{ pub pub fn x(); }",
            "{ fn",
            "{ fn true() {} }",
            "{ fn false(); }",
            "{ fn f",
            "{ fn f<Z>() -> Z; }",
            "{ fn f(x) }",
            "{ fn f(x: T,) }",
            "{ fn f(x: ref .T); }",
            "{ fn f() ->",
            "{ fn f() -> ; }",
            "{ fn f() -> ref T.; }",
            "{ fn f() -> (); }",
            "{ fn f() -> A -> B; }",
            "{ fn f() -> T? ?; }",
            "{ fn f() -> Box<(Self, T>; }",
            "{ fn f() where T: X; }",
            "{ fn f() -> T",
            "{ fn f() -> T fn g(); }",
            "{ fn f();",
            "{ fn f() {",
            "{ fn f() { 1 }",
            "{ fn f() {} ; }",
            "{ fn f() { let x = ; } }",
            "{ fn f() { if ok { x } else { } } }",
            "{ fn f() { return 1 } }",
            "{ fn f() { match x { _ => } } }",
            "{ fn f(); /// misplaced\n}",
            "{ fn f() {} @bad fn b(); }",
            "{ fn f(); pub fn b() {} }",
            "{ fn f() { 2 } fn bad(a: ref Pair<X,>) {} }",
        ] {
            compare(&format!("{head} {tail}"));
        }
    }
    for attrs in ["@bad", "@docx()", "pub @bad", "/// ok\n@bad @doc()"] {
        for tail in ["", "true {}", "T<A>", "T { pub }"] {
            compare(&format!("{attrs} trait {tail}"));
        }
    }
    assert_eq!(cases, 9392);
}
