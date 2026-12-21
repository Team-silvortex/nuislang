use super::parser_local_heads::LocalHead;
use super::*;
use crate::frontend::lexer::tokenize;
use nuis_semantics::model::AstDestructureBinding;

fn parser(source: &str) -> Parser {
    Parser::new(tokenize(source).unwrap())
}

#[test]
fn local_heads_keep_the_initializer_out_of_the_head() {
    let mut p = parser(
        "let n = read(3).value;
         let mut total: i64 = n + 1;
         const step: i64 = 5;
         let Packet<Box<i64>> { data: { value: first }, pad: _ } = packet;
         let { data } = packet; next",
    );
    let ty = parser("i64").parse_type_ref().unwrap();
    let expr = parser("read(3).value").parse_expr().unwrap();
    assert_eq!(
        p.parse_stmt().unwrap(),
        AstStmt::Let {
            mutable: false,
            name: "n".into(),
            ty: None,
            value: expr,
        }
    );
    assert_eq!(
        p.parse_stmt().unwrap(),
        AstStmt::Let {
            mutable: true,
            name: "total".into(),
            ty: Some(ty.clone()),
            value: parser("n + 1").parse_expr().unwrap(),
        }
    );
    assert_eq!(
        p.parse_stmt().unwrap(),
        AstStmt::Const {
            name: "step".into(),
            ty: Some(ty),
            value: AstExpr::Int(5),
        }
    );
    let AstStmt::DestructureLet {
        type_ref: Some(head),
        fields,
        value,
    } = p.parse_stmt().unwrap()
    else {
        panic!()
    };
    assert_eq!(head, parser("Packet<Box<i64>>").parse_type_ref().unwrap());
    assert_eq!(fields.len(), 2);
    assert!(
        matches!(&fields[0].binding, AstDestructureBinding::Nested { fields, .. }
        if fields[0].binding == AstDestructureBinding::Bind("first".into()))
    );
    assert_eq!(fields[1].binding, AstDestructureBinding::Ignore);
    assert_eq!(value, AstExpr::Var("packet".into()));
    assert!(matches!(
        p.parse_stmt().unwrap(),
        AstStmt::DestructureLet { type_ref: None, .. }
    ));
    p.expect_word("next").unwrap();
}

#[test]
fn local_head_preserves_keyword_precedence_and_stops_after_one_equal() {
    for head in [
        "let x",
        "let mut y",
        "const mut",
        "let mut mut",
        "const let: bool",
        "let x: ref M.Packet<(T, U?), T>?",
        "let mut /* gap */ { x }",
        "let mut<i64> { x }",
        "let { x }",
        "let Packet { x: name }",
    ] {
        let mut p = parser(&format!("{head} = = rest;"));
        let action = p.parse_local_head().unwrap().unwrap();
        match head {
            "const mut" => {
                assert!(matches!(action, LocalHead::Const { name, .. } if name == "mut"))
            }
            "let mut mut" => assert!(
                matches!(action, LocalHead::Let { mutable: true, name, .. } if name == "mut")
            ),
            "let mut /* gap */ { x }" | "let mut<i64> { x }" => assert!(matches!(action,
                LocalHead::Destructure { type_ref: Some(ty), .. } if ty.name == "mut")),
            _ => {}
        }
        assert_eq!(p.tokens[p.cursor..], tokenize("= rest;").unwrap(), "{head}");
    }
    for source in [
        "",
        "return x;",
        "letx = 1;",
        "consts[i] += x;",
        "mut x",
        "x == y",
        "link x = input v;",
        "if let A = p {}",
        "while let A = p {}",
        "{ x }",
        "42",
    ] {
        let mut p = parser(source);
        assert_eq!(p.parse_local_head().unwrap(), None, "{source}");
        assert_eq!(p.cursor, 0, "{source}");
    }
}

#[test]
fn local_heads_leave_function_and_control_block_tails_to_their_owner() {
    let block = "{ const k = 3; let mut i = k; i += 1; i }";
    let function = parser(block).parse_block_with_tail_expr().unwrap();
    let control = parser(block).parse_control_expr_block().unwrap();
    assert_eq!(function.len(), 4);
    assert_eq!(function[..3], control[..3]);
    assert_eq!(function[3], AstStmt::Return(Some(AstExpr::Var("i".into()))));
    assert_eq!(control[3], AstStmt::Expr(AstExpr::Var("i".into())));
    for block in ["{ let x = 1 }", "{ const x: i64 = 1 }", "{ let {x} = p }"] {
        assert_eq!(
            parser(block).parse_control_expr_block().unwrap_err(),
            "expected `;`, found symbol `}`"
        );
    }
}

#[test]
fn local_head_errors_consume_only_the_original_offending_token() {
    for (source, message, rest) in [
        (
            "let mut = 4;",
            "expected identifier, found symbol `=`",
            "4;",
        ),
        (
            "const mut x = 1;",
            "expected `=`, found identifier `x`",
            "= 1;",
        ),
        (
            "let mut Point { x } = p;",
            "expected `=`, found symbol `{`",
            "x } = p;",
        ),
        (
            "let true { x } = p;",
            "expected identifier, found identifier `true`",
            "{ x } = p;",
        ),
        ("let p: = 1;", "expected identifier, found symbol `=`", "1;"),
        (
            "let p: T : U = 1;",
            "expected `=`, found symbol `:`",
            "U = 1;",
        ),
        (
            "let Point<i64> = p;",
            "expected `{`, found symbol `=`",
            "p;",
        ),
        (
            "let {}: T = v;",
            "destructuring let pattern requires at least one field",
            ": T = v;",
        ),
        (
            "let { x }: T = v;",
            "expected `=`, found symbol `:`",
            "T = v;",
        ),
        (
            "let P { x, x: }",
            "duplicate field `x` in destructuring let pattern",
            ": }",
        ),
        ("const x: i64", "expected `=`, found end of input", ""),
        ("let mut", "expected identifier, found end of input", ""),
    ] {
        let mut p = parser(source);
        assert_eq!(p.parse_local_head().unwrap_err(), message, "{source}");
        assert_eq!(p.tokens[p.cursor..], tokenize(rest).unwrap(), "{source}");
    }
}

#[cfg(nuis_token_hex_native)]
#[test]
fn candidate_local_heads_match_seed_ast_diagnostic_and_cursor() {
    let mut cases = 0;
    for prefix in [
        "let",
        "let mut",
        "const",
        "const mut",
        "let /* gap */",
        "let mut mut",
        "if let",
        "x",
    ] {
        for name in [
            "",
            "x",
            "_",
            "mut",
            "true",
            "1",
            "let",
            "const",
            "{ a, b: _ }",
            "{}",
            "P { a: b }",
            "P<T> { a: {x} }",
            "mut<T> { x }",
            "ref",
            "S.T { a }",
            "P<> { x }",
            "P<T>",
            "{ a, a: }",
            "{ a, b: a }",
            "P { a: Q<i64> { v: n }, b: _ }",
        ] {
            for annotation in [
                "",
                ":",
                ": T",
                ": (T, U?)",
                ": ref A.B<T>?",
                ": Box<(T,),>",
                ": T: U",
                "<",
                "{}",
                "{ x }",
            ] {
                for suffix in ["", "=", "== x;", "= 1;", "= f(2)?;", "next", ";", "}"] {
                    let source = format!("before {prefix} {name} {annotation} {suffix}");
                    let tokens = tokenize(&source).unwrap();
                    let mut seed = Parser::new(tokens.clone());
                    let mut candidate = Parser::new(tokens);
                    for p in [&mut seed, &mut candidate] {
                        p.expect_word("before").unwrap();
                        p.allow_struct_literals = cases % 2 == 0;
                    }
                    assert_eq!(
                        candidate.parse_local_head(),
                        seed.parse_reference_local_head(),
                        "{source}"
                    );
                    assert_eq!(candidate.cursor, seed.cursor, "{source}");
                    assert_eq!(
                        candidate.allow_struct_literals, seed.allow_struct_literals,
                        "{source}"
                    );
                    cases += 1;
                }
            }
        }
    }
    assert_eq!(cases, 12_800);
}
