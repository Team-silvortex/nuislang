use super::name_suffix::{NameSite, NameSuffix};
use super::*;
use crate::frontend::lexer::tokenize;

fn parser(source: &str) -> Parser {
    Parser::new(tokenize(source).unwrap())
}

#[test]
fn modifiers_belong_to_their_own_type_at_every_depth() {
    let mut p = parser(
        "ref Outer /* comment */ . Path.Item<(ref Node?, Lib.Vector<()>,), ref (T?,)?>? -> Next",
    );
    let ty = p.parse_type_ref().unwrap();
    assert_eq!(p.tokens[p.cursor..], tokenize("-> Next").unwrap());
    assert_eq!(ty.name, "Outer.Path.Item");
    assert!(ty.is_ref && ty.is_optional);
    assert_eq!(ty.generic_args.len(), 2);
    let pair = &ty.generic_args[0];
    assert_eq!(pair.name, "Tuple");
    assert!(!pair.is_ref && !pair.is_optional);
    assert_eq!(pair.generic_args.len(), 2);
    let node = &pair.generic_args[0];
    assert_eq!(node.name, "Node");
    assert!(node.is_ref && node.is_optional);
    let vector = &pair.generic_args[1];
    assert_eq!(vector.name, "Lib.Vector");
    assert!(!vector.is_ref && !vector.is_optional);
    assert_eq!(vector.generic_args[0].name, "Tuple");
    assert!(vector.generic_args[0].generic_args.is_empty());
    let single = &ty.generic_args[1];
    assert_eq!(single.name, "Tuple");
    assert!(single.is_ref && single.is_optional);
    assert_eq!(single.generic_args.len(), 1);
    let inner = &single.generic_args[0];
    assert_eq!(inner.name, "T");
    assert!(!inner.is_ref && inner.is_optional);
}

#[test]
fn only_a_leading_ref_and_one_outer_question_mark_are_modifiers() {
    for (ty, rest, name, by_ref, optional) in [
        ("ref ref", "Next", "ref", true, false),
        ("refactor", "where", "refactor", false, false),
        ("A.ref", "=", "A.ref", false, false),
        ("ref A.ref.B?", "?", "A.ref.B", true, true),
        ("T?", ".field", "T", false, true),
        ("A<B>", ".C", "A", false, false),
        ("A<B>?", "<C>", "A", false, true),
        ("()", "<T>", "Tuple", false, false),
        ("ref (A,)?", "-> B", "Tuple", true, true),
        ("(T)?", "?", "Tuple", false, true),
    ] {
        let mut p = parser(&format!("{ty} {rest}"));
        let actual = p.parse_type_ref().unwrap();
        assert_eq!(actual.name, name, "{ty}");
        assert_eq!(
            (actual.is_ref, actual.is_optional),
            (by_ref, optional),
            "{ty}"
        );
        assert_eq!(p.tokens[p.cursor..], tokenize(rest).unwrap(), "{ty}");
    }
}

#[test]
fn missing_type_heads_and_path_segments_consume_exactly_the_offending_token() {
    for (text, found, rest) in [
        ("ref", "end of input", ""),
        ("ref .T", "symbol `.`", "T"),
        ("T.", "end of input", ""),
        ("T..Next", "symbol `.`", "Next"),
        ("A.(B)", "symbol `(`", "B)"),
        ("ref T.true?", "identifier `true`", "?"),
        ("G<ref X.>?", "symbol `>`", "?"),
        ("(ref A.?, B)", "symbol `?`", ", B)"),
        ("G<ref (X, Y.-> Z", "symbol `->`", "Z"),
    ] {
        let mut p = parser(text);
        assert_eq!(
            p.parse_type_ref().unwrap_err(),
            format!("expected identifier, found {found}"),
            "{text}"
        );
        assert_eq!(p.tokens[p.cursor..], tokenize(rest).unwrap(), "{text}");
    }
}

#[test]
fn type_probes_keep_the_type_suffix_separate_from_expression_try() {
    for site in [NameSite::Primary, NameSite::Member] {
        let mut p = parser("<ref Lib.X<(T, U?), ref Node?>?>()?");
        let NameSuffix::Call(args) = p.parse_name_suffix(site).unwrap() else {
            panic!("expected generic call");
        };
        assert_eq!(args.len(), 1);
        assert_eq!(args[0].name, "Lib.X");
        assert!(args[0].is_ref && args[0].is_optional);
        assert_eq!(p.tokens[p.cursor..], tokenize("()?").unwrap());
        for suffix in [
            "<ref A.>",
            "<ref X<Y.>>(",
            "<(T, ref .A)>(",
            "<G<ref (X, Y)??>>(",
            "<ref Lib.X<(T,)>> + value",
            "<a.b?",
        ] {
            let mut p = parser(&format!("head {suffix}"));
            p.expect_ident().unwrap();
            assert_eq!(p.parse_name_suffix(site).unwrap(), NameSuffix::Bare);
            assert_eq!(p.cursor, 1, "{suffix}");
        }
    }
    let mut p = parser("f<ref Lib.X<(T?,)>?>()?");
    assert!(matches!(p.parse_expr().unwrap(), AstExpr::Try(_)));
    p.expect_eof().unwrap();
}

#[test]
fn long_paths_iterate_and_keep_the_final_arguments() {
    let path = (0..1024)
        .map(|n| format!("T{n}"))
        .collect::<Vec<_>>()
        .join(".");
    let mut p = parser(&format!("ref {path}<()>, next"));
    let ty = p.parse_type_ref().unwrap();
    assert!(ty.is_ref && !ty.is_optional);
    assert_eq!(ty.name, path);
    assert_eq!(ty.generic_args[0].name, "Tuple");
    assert!(p.peek_symbol(','));
}

#[cfg(nuis_token_hex_native)]
#[test]
fn candidate_type_references_match_recursive_seed_ast_error_and_cursor() {
    // All 12 * 16 * 16 shapes run directly, in arguments, and in a tuple.
    for prefix in [
        "",
        "ref ",
        "ref ref ",
        "A.",
        "A.ref.",
        "ref Lib.",
        "ref /* gap */ ",
        "()",
        "ref (",
        "G<",
        "ref Lib.Map<ref ",
        "A.B<C, (",
    ] {
        for head in [
            "",
            "T",
            "ref",
            "Lib.Name",
            "T.ref.Member",
            "()",
            "(T,)",
            "ref (A?, B)",
            "G<H<I>>",
            "G<X, ref A.B?>",
            "Lib.X<(U, V,), ()>",
            "true",
            "false",
            ".",
            "?",
            "1",
        ] {
            for tail in [
                "",
                "?",
                "??",
                "?.x",
                ".ref?",
                ".T<(ref A,)>?",
                ".",
                ".(",
                "<>",
                "<T>?",
                ", U,)>?",
                ">",
                ")?",
                "-> X",
                "/* gap */ ,",
                " where",
            ] {
                let text = format!("{prefix}{head}{tail}");
                for ty in [
                    text.clone(),
                    format!("F<{text}>?"),
                    format!("(A, {text}, B)?"),
                ] {
                    let tokens = tokenize(&ty).unwrap();
                    let mut seed = Parser::new(tokens.clone());
                    let mut candidate = Parser::new(tokens);
                    assert_eq!(
                        candidate.parse_native_type_ref(),
                        seed.parse_reference_type_ref(),
                        "{ty}"
                    );
                    assert_eq!(candidate.cursor, seed.cursor, "{ty}");
                }
            }
        }
    }
}
