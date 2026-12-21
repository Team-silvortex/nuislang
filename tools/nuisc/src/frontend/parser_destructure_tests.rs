use super::*;
use crate::frontend::lexer::tokenize;
use nuis_semantics::model::{AstDestructureBinding as Binding, AstDestructureField};

fn parser(source: &str) -> Parser {
    Parser::new(tokenize(source).unwrap())
}

fn field(key: &str, binding: Binding) -> AstDestructureField {
    AstDestructureField {
        field: key.into(),
        binding,
    }
}

#[test]
fn destructure_let_preserves_typed_and_inferred_lists_and_rhs() {
    use Binding::*;
    let mut p = parser(
        "let Packet<Row<i64>> {
             id, left: Row<i64> { x, y: _ }, right: { x: last, y: _, }, tag: label,
         } = read(3).packet; let { id: _ } = old; next",
    );
    let AstStmt::DestructureLet {
        type_ref: Some(ty),
        fields,
        value,
    } = p.parse_stmt().unwrap()
    else {
        panic!()
    };
    assert_eq!(ty, parser("Packet<Row<i64>>").parse_type_ref().unwrap());
    assert_eq!(
        fields,
        vec![
            field("id", Bind("id".into())),
            field(
                "left",
                Nested {
                    type_ref: Some(parser("Row<i64>").parse_type_ref().unwrap()),
                    fields: vec![field("x", Bind("x".into())), field("y", Ignore)],
                }
            ),
            field(
                "right",
                Nested {
                    type_ref: None,
                    fields: vec![field("x", Bind("last".into())), field("y", Ignore)],
                }
            ),
            field("tag", Bind("label".into())),
        ]
    );
    assert_eq!(value, parser("read(3).packet").parse_expr().unwrap());
    let AstStmt::DestructureLet {
        type_ref: None,
        fields,
        ..
    } = p.parse_stmt().unwrap()
    else {
        panic!()
    };
    assert_eq!(fields, vec![field("id", Ignore)]);
    p.expect_word("next").unwrap();
}

#[test]
fn destructure_field_keys_and_bound_names_have_separate_scopes() {
    use Binding::*;
    // Only an explicit ': _' ignores a binding. A shorthand '_' is a field name.
    let mut p = parser("{ a: b, b: a, c: _, d: _, _, e: __, } = old;");
    assert_eq!(
        p.parse_destructure_fields().unwrap(),
        vec![
            field("a", Bind("b".into())),
            field("b", Bind("a".into())),
            field("c", Ignore),
            field("d", Ignore),
            field("_", Bind("_".into())),
            field("e", Bind("__".into())),
        ]
    );
    assert_eq!(p.tokens[p.cursor..], tokenize("= old;").unwrap());
    assert!(parser("{}").parse_destructure_fields().unwrap().is_empty());
    assert_eq!(
        parser("let {} = value;").parse_stmt().unwrap_err(),
        "destructuring let pattern requires at least one field"
    );
}

#[test]
fn destructure_field_diagnostics_stop_at_the_seed_boundary() {
    for (source, error, tail) in [
        (
            "{ a: _, a: }",
            "duplicate field `a` in destructuring let pattern",
            ": }",
        ),
        (
            "{ a, b: a c }",
            "duplicate binding `a` in destructuring let pattern",
            "c }",
        ),
        (
            "{ b, a, p: { a, b } }",
            "duplicate binding `a` in destructuring let pattern",
            "}",
        ),
        (
            "{ a, p: P { x: a, y: z, z } }",
            "duplicate binding `z` in destructuring let pattern",
            "} }",
        ),
        (
            "{ a, p: { x: a, x } }",
            "duplicate field `x` in destructuring let pattern",
            "} }",
        ),
        (
            "{ a, p: { x: a y } }",
            "expected `}`, found identifier `y`",
            "} }",
        ),
        (
            "{ a: { y: x }, b: B<i64> { x } , c }",
            "duplicate binding `x` in destructuring let pattern",
            ", c }",
        ),
        (
            "{ a: {} }",
            "nested destructuring let pattern requires at least one field",
            "}",
        ),
        (
            "{ a: P<i64> {}, b }",
            "nested destructuring let pattern requires at least one field",
            ", b }",
        ),
        ("{ a b, c }", "expected `}`, found identifier `b`", ", c }"),
        ("{ a, , b }", "expected identifier, found symbol `,`", "b }"),
        ("{ a: _ { b } }", "expected `}`, found symbol `{`", "b } }"),
        (
            "{ a: true { b } }",
            "expected identifier, found identifier `true`",
            "{ b } }",
        ),
        (
            "{ a: true, b }",
            "expected identifier, `_`, or nested destructuring pattern, found identifier `true`",
            ", b }",
        ),
        (
            "{ a: 1 }",
            "expected identifier, `_`, or nested destructuring pattern, found integer `1`",
            "}",
        ),
        (
            "{ a:",
            "expected identifier, `_`, or nested destructuring pattern, found end of input",
            "",
        ),
        ("{ a,", "expected identifier, found end of input", ""),
        ("{ a", "expected `}`, found end of input", ""),
    ] {
        let mut p = parser(source);
        assert_eq!(p.parse_destructure_fields().unwrap_err(), error, "{source}");
        assert_eq!(p.tokens[p.cursor..], tokenize(tail).unwrap(), "{source}");
    }
}

#[cfg(nuis_token_hex_native)]
#[test]
fn candidate_destructure_fields_match_seed_ast_diagnostic_and_cursor() {
    let mut cases = 0;
    for prefix in [
        "{",
        "{ a,",
        "{ a: _,",
        "{ a: n,",
        "{ b: a,",
        "{ p: { a },",
        "{ p: P { x: n },",
        "{ a, b,",
        "{ p: {",
        "{ a, p: {",
        "{ p: Pair<T> {",
        "{ p: P { x: _,",
        "{ a, p: P { q: {",
        "{ a:",
        "{ a: P<T>",
        "{ a",
    ] {
        for member in [
            "",
            "a",
            "b: _",
            "a: n",
            "x: a",
            "y: n",
            "p: { x }",
            "q: P<T> { a, }",
            "p: { x: _, y: { a } }",
            "b: {}",
            "b: P<> { a }",
            "b: M.P { x }",
            "a: false",
            "a: true { x }",
            "a: _ { x }",
            "_",
            "a:",
            "27",
            "true",
            "b: P<i64,>",
        ] {
            for separator in ["", ",", ", a", ", a: n", "b", ":", ", ,", " | n"] {
                for suffix in [
                    "",
                    "}",
                    "} }",
                    "}, } = v;",
                    "} } } = v;",
                    "a, }",
                    "= v;",
                    ")",
                ] {
                    let source = format!("let {prefix} {member} {separator} {suffix}");
                    let tokens = tokenize(&source).unwrap();
                    let mut seed = Parser::new(tokens.clone());
                    let mut candidate = Parser::new(tokens);
                    seed.expect_word("let").unwrap();
                    candidate.expect_word("let").unwrap();
                    assert_eq!(
                        candidate.parse_destructure_fields(),
                        seed.parse_reference_destructure_fields(),
                        "{source}"
                    );
                    assert_eq!(candidate.cursor, seed.cursor, "{source}");
                    assert_eq!(candidate.allow_struct_literals, seed.allow_struct_literals);
                    cases += 1;
                }
            }
        }
    }
    assert_eq!(cases, 20_480);
}

#[cfg(nuis_token_hex_native)]
#[test]
fn candidate_destructure_fields_iterate_wide_lists() {
    let fields: String = (0..4096).map(|i| format!("x{i},")).collect();
    let mut p = parser(&format!("{{ {fields} last: tail, }} = input;"));
    let items = p.parse_destructure_fields().unwrap();
    assert_eq!(items.len(), 4097);
    assert_eq!(items[4096], field("last", Binding::Bind("tail".into())));
    assert!(p.peek_symbol('='));

    let mut p = parser(&format!("{{ {fields} last: {{ inner: x0 }} }} = input;"));
    assert_eq!(
        p.parse_destructure_fields().unwrap_err(),
        "duplicate binding `x0` in destructuring let pattern"
    );
    assert!(p.peek_symbol('}'));
}
