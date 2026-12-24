use super::parser_nominal_heads::NominalKind;
use super::*;
use crate::frontend::lexer::tokenize;

fn parser(source: &str) -> Parser {
    Parser::new(tokenize(source).unwrap())
}

#[test]
fn nominal_heads_leave_the_brace_to_the_selected_body() {
    for kind in [NominalKind::Struct, NominalKind::Enum] {
        for (suffix, params, bounds) in [
            ("", 0, 0),
            ("<T: A + B, U>", 2, 0),
            (" where T: A", 0, 1),
            ("<T: A, U> where T: Pair<(T, U), T> + B, U: A,", 2, 2),
        ] {
            let mut p = parser(&format!("{} where{suffix} {{}} next", kind.keyword()));
            let head = p.parse_nominal_head(kind).unwrap();
            assert_eq!(head.name, "where");
            assert_eq!(head.generic_params.len(), params);
            assert_eq!(head.where_bounds.len(), bounds);
            assert!(p.peek_symbol('{'));
            match kind {
                NominalKind::Struct => {
                    assert!(p.parse_braced_declaration_fields().unwrap().is_empty())
                }
                NominalKind::Enum => {
                    p.expect_symbol('{').unwrap();
                    assert!(p.parse_enum_variants().unwrap().is_empty());
                    p.expect_symbol('}').unwrap();
                }
            }
            assert!(p.peek_word("next"));
        }
    }
}

#[test]
fn adjacent_nominal_declarations_keep_attributes_bounds_and_payloads() {
    let module = parser(include_str!(
        "../../../../scripts/bootstrap/fixtures/nominal_heads.ns"
    ))
    .parse_module()
    .unwrap();
    let input = &module.structs[0];
    assert_eq!(input.name, "Input");
    assert_eq!(input.visibility, AstVisibility::Public);
    assert_eq!(input.attributes.len(), 2);
    assert_eq!(input.generic_params.len(), 2);
    assert_eq!(input.generic_params[0].bounds.len(), 1);
    assert!(input.generic_params[1].bounds.is_empty());
    assert_eq!(input.where_bounds.len(), 2);
    assert_eq!(input.where_bounds[0].param_name, "T");
    assert_eq!(input.where_bounds[0].bounds.len(), 2);
    assert_eq!(input.where_bounds[1].param_name, "U");
    assert_eq!(input.fields[0].visibility, AstVisibility::Public);
    assert_eq!(input.fields[1].name, "bias");

    let change = &module.enums[0];
    assert_eq!(change.name, "Change");
    assert_eq!(change.visibility, AstVisibility::Public);
    assert_eq!(change.attributes.len(), 1);
    assert_eq!(change.generic_params.len(), 1);
    assert_eq!(change.generic_params[0].bounds.len(), 2);
    assert_eq!(change.where_bounds.len(), 1);
    assert_eq!(change.where_bounds[0].bounds.len(), 1);
    assert_eq!(change.variants[0].kind, AstEnumVariantKind::Unit);
    assert!(
        matches!(&change.variants[1].kind, AstEnumVariantKind::Tuple(types) if types.len() == 1)
    );
    assert!(
        matches!(&change.variants[2].kind, AstEnumVariantKind::Struct(fields) if fields.len() == 2)
    );
    assert_eq!(module.functions[0].name, "select");
}

#[test]
fn rejected_nominal_heads_consume_only_the_offending_token() {
    for kind in [NominalKind::Struct, NominalKind::Enum] {
        let mut wrong = parser("trait Next {}");
        assert_eq!(
            wrong.parse_nominal_head(kind).unwrap_err(),
            format!("expected `{}`, found identifier `trait`", kind.keyword())
        );
        assert!(wrong.peek_word("Next"));
        for (consumed, rest, message) in [
            ("", "", "expected identifier, found end of input"),
            ("true", "{}", "expected identifier, found identifier `true`"),
            (
                "false",
                "{}",
                "expected identifier, found identifier `false`",
            ),
            ("{", "}", "expected identifier, found symbol `{`"),
            ("Box", "", "expected `{`, found end of input"),
            ("Box<T,>", "{}", "expected identifier, found symbol `>`"),
            ("Box<T><", "U> {}", "expected `{`, found symbol `<`"),
            (
                "Box<T> where T: A,",
                "",
                "expected identifier, found end of input",
            ),
            (
                "Box where T: A + {",
                "}",
                "expected identifier, found symbol `{`",
            ),
            (
                "Box where T: A where",
                "T: B {}",
                "expected `{`, found identifier `where`",
            ),
            (
                "Box<T> where T: A,,",
                "U: B {}",
                "expected identifier, found symbol `,`",
            ),
            (
                "Box<T> whereX",
                "T: A {}",
                "expected `{`, found identifier `whereX`",
            ),
            (
                "Box<T> where T: A fn",
                "next() {}",
                "expected `{`, found identifier `fn`",
            ),
        ] {
            let src = format!("skip {} {consumed} {rest}", kind.keyword());
            let mut p = parser(&src);
            p.expect_word("skip").unwrap();
            assert_eq!(p.parse_nominal_head(kind).unwrap_err(), message, "{src}");
            assert_eq!(p.cursor, 2 + tokenize(consumed).unwrap().len(), "{src}");
            assert_eq!(p.tokens[p.cursor..], tokenize(rest).unwrap(), "{src}");
        }
    }
}

#[cfg(nuis_token_hex_native)]
#[test]
fn candidate_nominal_heads_match_seed_ast_diagnostic_and_cursor() {
    let mut cases = 0;
    for kind in [NominalKind::Struct, NominalKind::Enum] {
        let (payload, broken) = match kind {
            NominalKind::Struct => ("{ pub x: T, y: (U, T,), }", "{ x T }"),
            NominalKind::Enum => ("{ Idle, Add(T), Mix { y: (U, T) }, }", "{ Add(T }"),
        };
        for attrs in [
            "",
            "pub",
            "@doc(\"where {\")",
            "/// Record.\npub @doc(\"hint\")",
        ] {
            let mut compare = |tail: &str| {
                let src = format!("skip {attrs} {} {tail}", kind.keyword());
                let tokens = tokenize(&src).unwrap();
                let read = |reference| {
                    let mut p = Parser::new(tokens.clone());
                    p.reference_control = reference;
                    p.expect_word("skip").unwrap();
                    let result = match kind {
                        NominalKind::Struct => p.parse_struct_def().map(|s| (Some(s), None)),
                        NominalKind::Enum => p.parse_enum_def().map(|e| (None, Some(e))),
                    };
                    (
                        result,
                        p.cursor,
                        p.allow_struct_literals,
                        p.expression_depth,
                    )
                };
                assert_eq!(read(false), read(true), "{src:?}");
                cases += 1;
            };
            for name in ["Box", "where", "struct", "enum", "whereverLong"] {
                for params in ["", "<T>", "<T: A + B, U>", "<T: Pair<(A, B), U>, U: Lib.X>"] {
                    for clause in [
                        "",
                        "where T: A",
                        "where T: A,",
                        "where T: A + B, U: C",
                        "where U: Lib.X<(A, B,), T>, T: B,",
                    ] {
                        for body in ["{}", payload, broken, "{} enum Next {}", "", "; next"] {
                            compare(&format!("{name}{params} {clause} {body}"));
                        }
                    }
                }
            }
            // Malformed headers are checked separately so early failures don't
            // multiply the same diagnostic over every payload.
            for bad in [
                "",
                "false {}",
                "true<T> {}",
                "<T> {}",
                "B<> {}",
                "B<T,> {}",
                "B<T U> {}",
                "B<T: + A> {}",
                "B<T",
                "B<T><U> {}",
                "B where",
                "B where {}",
                "B where true: A {}",
                "B<T> where T A {}",
                "B<T> where T: A +",
                "B<T> where T: A,",
                "B where T: A, U:",
                "B where T: A U: B {}",
                "B where T: A,, {}",
                "B where T: A where U: B {}",
                "B where T: Pair<(A,B> {}",
                "B whereX T: A {}",
                "B<T> /// late\n{}",
                "B<T> where T: A, fn next() {}",
            ] {
                compare(bad);
            }
        }
    }
    assert_eq!(cases, 4992);
}
