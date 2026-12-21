use super::name_suffix::{NameSite, NameSuffix};
use super::parser_types::TypeList;
use super::*;
use crate::frontend::lexer::tokenize;

fn parser(source: &str) -> Parser {
    Parser::new(tokenize(source).unwrap())
}

#[test]
fn parameter_bounds_and_nested_lists_keep_their_own_delimiters() {
    let mut p = parser(
        "struct Table<T: First<ref Lib.K?, (T, U,)> + Second<(U,)>, U, V: Last>
         where U: Extra<T> + Another, {
             data: ref Map<Lib.K, (Pair<T, U>, (), (V,),)>?,
             tag: U,
         } struct Next {}",
    );
    let def = p.parse_struct_def().unwrap();
    let params = &def.generic_params;
    assert_eq!(params.len(), 3);
    assert_eq!(params[0].name, "T");
    assert_eq!(params[0].bounds.len(), 2);
    let first = &params[0].bounds[0];
    assert_eq!(first.name, "First");
    assert_eq!(first.generic_args[0].name, "Lib.K");
    assert!(first.generic_args[0].is_ref && first.generic_args[0].is_optional);
    assert_eq!(first.generic_args[1].generic_args.len(), 2);
    assert_eq!(params[0].bounds[1].name, "Second");
    assert_eq!(
        params[0].bounds[1].generic_args[0].generic_args[0].name,
        "U"
    );
    assert!(params[1].bounds.is_empty());
    assert_eq!(params[2].bounds[0].name, "Last");
    assert_eq!(def.where_bounds[0].bounds.len(), 2);

    let data = &def.fields[0].ty;
    assert!(data.is_ref && data.is_optional);
    assert_eq!(data.name, "Map");
    let tuple = &data.generic_args[1];
    assert_eq!(tuple.name, "Tuple");
    assert_eq!(tuple.generic_args.len(), 3);
    assert_eq!(tuple.generic_args[0].generic_args[1].name, "U");
    assert_eq!(tuple.generic_args[1].name, "Tuple");
    assert!(tuple.generic_args[1].generic_args.is_empty());
    assert_eq!(tuple.generic_args[2].generic_args[0].name, "V");
    assert_eq!(def.fields[1].name, "tag");
    assert_eq!(p.parse_struct_def().unwrap().name, "Next");
    p.expect_eof().unwrap();
}

#[test]
fn tuple_types_and_enum_payloads_preserve_zero_one_and_many_items() {
    let mut p =
        parser("enum E<T> { Bare, Zero(), One(T), Trailing(T,), More((T,), Box<(T, T)>,), End }");
    let variants = p.parse_enum_def().unwrap().variants;
    p.expect_eof().unwrap();
    assert!(matches!(variants[0].kind, AstEnumVariantKind::Unit));
    for (variant, spelling, length) in [
        (1, "()", 0),
        (2, "(T)", 1),
        (3, "(T,)", 1),
        (4, "((T,), Box<(T, T)>,)", 2),
    ] {
        let mut p = parser(&format!("{spelling}?, next"));
        let ty = p.parse_type_ref().unwrap();
        assert_eq!(ty.name, "Tuple");
        assert!(ty.is_optional);
        assert_eq!(ty.generic_args.len(), length);
        assert_eq!(
            variants[variant].kind,
            AstEnumVariantKind::Tuple(ty.generic_args)
        );
        assert_eq!(p.tokens[p.cursor..], tokenize(", next").unwrap());
    }
    assert!(matches!(variants[5].kind, AstEnumVariantKind::Unit));
}

#[test]
fn malformed_parameter_and_type_lists_require_an_item_after_a_generic_comma() {
    for (source, message) in [
        ("<>", "expected identifier, found symbol `>`"),
        ("<T,>", "expected identifier, found symbol `>`"),
        ("<T U>", "expected `>`, found identifier `U`"),
        ("<T: >", "expected identifier, found symbol `>`"),
        ("<T: A + >", "expected identifier, found symbol `>`"),
        ("<T + A>", "expected `>`, found symbol `+`"),
        ("<T: G<A,>>", "expected identifier, found symbol `>`"),
        ("<T: A: B>", "expected `>`, found symbol `:`"),
        ("<T: A +", "expected identifier, found end of input"),
    ] {
        assert_eq!(
            parser(source).parse_generic_param_decl_list().unwrap_err(),
            message,
            "{source}"
        );
    }
    for (source, message) in [
        ("G<>", "expected identifier, found symbol `>`"),
        ("G<T,>", "expected identifier, found symbol `>`"),
        ("G<(T,),>", "expected identifier, found symbol `>`"),
        ("G<(T, U>", "expected `)`, found symbol `>`"),
        ("(G<T)", "expected `>`, found symbol `)`"),
        ("(,)", "expected identifier, found symbol `,`"),
        ("(T,,)", "expected identifier, found symbol `,`"),
        ("(T U)", "expected `)`, found identifier `U`"),
        ("(T,", "expected identifier, found end of input"),
        ("G<T", "expected `>`, found end of input"),
    ] {
        assert_eq!(
            parser(source).parse_type_ref().unwrap_err(),
            message,
            "{source}"
        );
    }
}

#[test]
fn nested_type_probes_commit_or_rewind_the_entire_suffix() {
    for site in [NameSite::Primary, NameSite::Member] {
        for suffix in ["<A, (B,)>(", "<G<A, (B, C)>, ref D?>("] {
            let mut p = parser(suffix);
            let NameSuffix::Call(args) = p.parse_name_suffix(site).unwrap() else {
                panic!("expected a committed call: {suffix}");
            };
            assert_eq!(args.len(), 2);
            assert!(p.peek_symbol('('));
        }
        for suffix in [
            "<(T,),>(",
            "<G<T,>>(",
            "<G<(T,)>> word",
            "<(n + 1)",
            "<G<(A, B>",
        ] {
            let mut p = parser(&format!("head {suffix}"));
            p.expect_ident().unwrap();
            assert_eq!(p.parse_name_suffix(site).unwrap(), NameSuffix::Bare);
            assert_eq!(p.cursor, 1, "{suffix}");
        }
    }
    let mut p = parser("n < (m + 1)");
    assert!(matches!(
        p.parse_expr().unwrap(),
        AstExpr::Binary {
            op: AstBinaryOp::Lt,
            ..
        }
    ));
    p.expect_eof().unwrap();
}

#[test]
fn type_lists_iterate_across_wide_siblings() {
    let params = (0..512)
        .map(|i| format!("T{i}: A + B"))
        .collect::<Vec<_>>()
        .join(",");
    let mut p = parser(&format!("<{params}> where"));
    let names = p.parse_generic_param_decl_list().unwrap();
    assert_eq!(names.len(), 512);
    assert_eq!(names[511].name, "T511");
    assert!(names.iter().all(|param| param.bounds.len() == 2));
    assert!(p.peek_word("where"));
    let mut p = parser(&format!("<{}()>?", "(A, Box<B, C>,),".repeat(512)));
    let args = p.parse_type_list(TypeList::Arguments).unwrap();
    assert_eq!(args.len(), 513);
    assert!(args.last().unwrap().generic_args.is_empty());
    assert!(p.peek_symbol('?'));
}

#[cfg(nuis_token_hex_native)]
#[test]
fn candidate_type_lists_match_recursive_seed_ast_error_and_cursor() {
    // 10 * 12 * 10 prefixes, entries and tails, in three distinct grammars.
    for prefix in [
        "",
        ",",
        "X,",
        "T: ",
        "T: A + ",
        "T: A + B, ",
        "(P,),",
        "ref ",
        "X ",
        "P<X, Y>,",
    ] {
        for entry in [
            "",
            "X",
            "X: I + J",
            "X: Box<T, (P, Q)>",
            "ref A.B?",
            "()",
            "(T,)",
            "(A, B<C>)",
            "F<G<H>>",
            "G<(A,),>",
            "true",
            "P<T, (U, V>",
        ] {
            for tail in [
                "", ",", ",,", ", T", ", T,", " T", " +", ":", "?", "/* ok */",
            ] {
                let body = format!("{prefix} {entry}{tail}");
                for kind in [TypeList::Arguments, TypeList::Tuple] {
                    let (open, close) = kind.delimiters();
                    let source = format!("{open}{body}{close}?, outer");
                    let tokens = tokenize(&source).unwrap();
                    let mut seed = Parser::new(tokens.clone());
                    let mut candidate = Parser::new(tokens);
                    assert_eq!(
                        candidate.parse_type_list(kind),
                        seed.parse_reference_type_list(kind),
                        "{source}"
                    );
                    assert_eq!(candidate.cursor, seed.cursor, "{source}");
                }
                let source = format!("<{body}> where");
                let tokens = tokenize(&source).unwrap();
                let mut seed = Parser::new(tokens.clone());
                let mut candidate = Parser::new(tokens);
                assert_eq!(
                    candidate.parse_generic_param_decl_list(),
                    seed.parse_reference_generic_param_decl_list(),
                    "{source}"
                );
                assert_eq!(candidate.cursor, seed.cursor, "{source}");
            }
        }
    }
}
