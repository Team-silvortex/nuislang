use super::parser_match_patterns::Position;
use super::*;
use crate::frontend::lexer::tokenize;

fn parser(source: &str) -> Parser {
    Parser::new(tokenize(source).unwrap())
}

#[test]
fn pattern_preserves_nested_paths_field_alternatives_and_untouched_guard() {
    use AstMatchPattern::*;
    let mut p = parser(
        "Packet<Inner> { meta: { tag: 1 | 2..=4, ok: true }, data: Event.Code((_, n)), }
         | Event.Idle if n == 1 || n == 2 => {}",
    );
    let Or(arms) = p.parse_match_pattern().unwrap() else {
        panic!()
    };
    assert_eq!(arms.len(), 2);
    let StructFields {
        type_ref: Some(ty),
        fields,
    } = &arms[0]
    else {
        panic!()
    };
    assert_eq!(ty.name, "Packet");
    assert_eq!(ty.generic_args.len(), 1);
    assert_eq!(ty.generic_args[0].name, "Inner");
    assert_eq!(fields.len(), 2);
    assert_eq!(
        fields[0],
        (
            "meta".to_owned(),
            StructFields {
                type_ref: None,
                fields: vec![
                    ("tag".to_owned(), Or(vec![Int(1), IntRangeInclusive(2, 4)])),
                    ("ok".to_owned(), Bool(true)),
                ],
            }
        )
    );
    assert_eq!(fields[1].0, "data");
    let PayloadStruct { type_ref, payload } = &fields[1].1 else {
        panic!()
    };
    assert_eq!(type_ref.name, "Event.Code");
    assert_eq!(**payload, Tuple(vec![Wildcard, Bind("n".into())]));
    assert!(matches!(
        &arms[1], StructFields { type_ref: Some(ty), fields }
        if ty.name == "Event.Idle" && fields.is_empty()
    ));
    assert_eq!(
        p.tokens[p.cursor..],
        tokenize("if n == 1 || n == 2 => {}").unwrap()
    );
}

#[test]
fn pattern_boundaries_preserve_groups_tuple_tails_and_double_pipe() {
    use AstMatchPattern::*;
    for (source, expected, tail) in [
        ("(x) || y", Bind("x".into()), "|| y"),
        ("(1,) = p", Tuple(vec![Int(1)]), "= p"),
        (
            "(_, (false),) if ok",
            Tuple(vec![Wildcard, Bool(false)]),
            "if ok",
        ),
        ("1 | 2 || 3", Or(vec![Int(1), Int(2)]), "|| 3"),
        ("x | 2 =>", Or(vec![Bind("x".into()), Int(2)]), "=>"),
        ("1 . next", Int(1), ". next"),
        ("_ {", Wildcard, "{"),
        ("true (", Bool(true), "("),
    ] {
        let mut p = parser(source);
        assert_eq!(p.parse_match_pattern().unwrap(), expected, "{source}");
        assert_eq!(p.tokens[p.cursor..], tokenize(tail).unwrap(), "{source}");
    }
    let mut p = parser("{ x: (name) y: _ z: false, } =>");
    assert_eq!(
        p.parse_match_pattern().unwrap(),
        StructFields {
            type_ref: None,
            fields: vec![
                ("x".into(), Bind("name".into())),
                ("y".into(), Wildcard),
                ("z".into(), Bool(false))
            ],
        }
    );
    assert!(p.peek_symbol('='));
}

#[test]
fn alternatives_defer_member_errors_until_the_list_is_complete() {
    for (source, expected, tail) in [
        (
            "1 | (_) | false if x",
            Position::Arm.invalid_alternatives(),
            "if x",
        ),
        (
            "{ x: 1 | (binding) | 3 }",
            Position::Field.invalid_alternatives(),
            "}",
        ),
        (
            "Event.Code(_ | 2)",
            Position::Field.invalid_alternatives(),
            ")",
        ),
        (
            "_ | 1 | ) =>",
            Position::Arm.invalid_atom(Some(Token::Symbol(')'))),
            "=>",
        ),
        (
            "{ x: n | 1 | , y: _ }",
            Position::Field.invalid_atom(Some(Token::Symbol(','))),
            "y: _ }",
        ),
        (
            "1 | _ | 9..=2 =>",
            "inclusive match range `9..=2` must have start <= end".into(),
            "=>",
        ),
        ("{ x: Box<T> }", Position::Field.invalid_type(), "}"),
        (
            "{ x: (1, ,) }",
            Position::Arm.invalid_atom(Some(Token::Symbol(','))),
            ") }",
        ),
        ("Thing<i64> =>", Position::Arm.invalid_type(), "=>"),
        ("Some(_ | 3 |", Position::Field.invalid_atom(None), ""),
    ] {
        let mut p = parser(source);
        assert_eq!(p.parse_match_pattern().unwrap_err(), expected, "{source}");
        assert_eq!(p.tokens[p.cursor..], tokenize(tail).unwrap(), "{source}");
    }
}

#[test]
fn conditional_let_callers_consume_one_pattern_and_own_their_diagnostics() {
    let source = "Packet { tag: 1 | 2, data: value }";
    let pattern = parser(source).parse_match_pattern().unwrap();
    let check = |arms: &[AstMatchArm]| {
        assert_eq!(arms.len(), 2);
        assert_eq!(arms[0].pattern, pattern);
        assert_eq!(arms[1].pattern, AstMatchPattern::Wildcard);
    };
    let mut p = parser(&format!("if let {source} = p {{ return value; }} next"));
    let AstStmt::Match { arms, .. } = p.parse_stmt().unwrap() else {
        panic!()
    };
    check(&arms);
    p.expect_word("next").unwrap();
    let mut p = parser(&format!("while let {source} = p {{ break; }} next"));
    let AstStmt::While { body, .. } = p.parse_stmt().unwrap() else {
        panic!()
    };
    let [AstStmt::Match { arms, .. }] = body.as_slice() else {
        panic!()
    };
    check(arms);
    p.expect_word("next").unwrap();
    let mut p = parser(&format!("if let {source} = p {{ value }} else {{ 0 }};"));
    let AstExpr::Match { arms, .. } = p.parse_expr().unwrap() else {
        panic!()
    };
    check(&arms);
    p.expect_symbol(';').unwrap();

    assert_eq!(
        parser("if let _ = x {}").parse_stmt().unwrap_err(),
        "`if let _ = ...` is irrefutable; use the body directly"
    );
    assert_eq!(
        parser("if let _ = x {}").parse_expr().unwrap_err(),
        "`if let _ = ...` is irrefutable; use the value directly"
    );
    assert_eq!(
        parser("while let _ = x {}").parse_stmt().unwrap_err(),
        "`while let _ = ...` is irrefutable; use `loop` instead"
    );
}

#[test]
fn alternatives_are_flat_and_keep_the_last_delimiter() {
    let source = "1 | ".repeat(4096) + "2 =>";
    let mut p = parser(&source);
    let AstMatchPattern::Or(items) = p.parse_match_pattern().unwrap() else {
        panic!()
    };
    assert_eq!(items.len(), 4097);
    assert!(items[..4096]
        .iter()
        .all(|item| *item == AstMatchPattern::Int(1)));
    assert_eq!(items[4096], AstMatchPattern::Int(2));
    assert!(p.peek_symbol('='));
}

#[cfg(nuis_token_hex_native)]
#[test]
fn candidate_patterns_match_seed_ast_diagnostic_and_cursor() {
    let mut cases = 0;
    for position in [Position::Arm, Position::Field] {
        for first in [
            "",
            "_",
            "x",
            "true",
            "1",
            "3..=4",
            "(1,)",
            "(x, _)",
            "(x | 1)",
            "Some(1 | 2)",
            "Event.Idle",
            "M.Tag<T> { x: n }",
            "{ x: _ }",
            "{ x: 3 | false y: v }",
            "T<U>",
            "{",
        ] {
            for join in ["", "|", "||", "| _ |", "| n |", "| 1 | 2 |", ",", ":"] {
                for next in ["", "1", "x", "_", "2..=1", "(_,)", "A.B(n)", "{ x: }"] {
                    for suffix in ["", "=>", "|| abc", "if a || b", ", }", ")", "=", "| 2"] {
                        let source = format!("{first} {join} {next} {suffix}");
                        let tokens = tokenize(&source).unwrap();
                        let mut seed = Parser::new(tokens.clone());
                        let mut candidate = Parser::new(tokens);
                        let expected = match position {
                            Position::Arm => seed.parse_reference_match_pattern(),
                            Position::Field => seed.parse_reference_field_pattern(),
                        };
                        assert_eq!(
                            candidate.parse_native_pattern(position),
                            expected,
                            "{position:?} {source}"
                        );
                        assert_eq!(candidate.cursor, seed.cursor, "{position:?} {source}");
                        assert_eq!(candidate.allow_struct_literals, seed.allow_struct_literals);
                        cases += 1;
                    }
                }
            }
        }
    }
    assert_eq!(cases, 16_384);
}
