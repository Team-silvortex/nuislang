use super::*;
use crate::frontend::lexer::tokenize;

fn parser(source: &str) -> Parser {
    Parser::new(tokenize(source).unwrap())
}

#[test]
fn where_clauses_keep_predicate_and_bound_order_at_every_site() {
    let source = r#"
        mod cpu Main {
          struct S<T, U> where T: Lib.A<ref U?, (T, U,)> + B, U: C, T: D, {}
          enum E<T, U> where T: Lib.A<ref U?, (T, U,)> + B, U: C, T: D { X }
          type Alias<T, U> where T: Lib.A<ref U?, (T, U,)> + B, U: C, T: D = S<T, U>;
          impl<T, U> Trait for S<T, U> where T: Lib.A<ref U?, (T, U,)> + B, U: C, T: D, {}
          fn f<T, U>(x: S<T, U>) -> T where T: Lib.A<ref U?, (T, U,)> + B, U: C, T: D {}
          fn after() {}
        }
    "#;
    let ast = parser(source).parse_module().unwrap();
    let predicates = &ast.structs[0].where_bounds;
    assert_eq!(predicates.len(), 3);
    assert_eq!(predicates[0].param_name, "T");
    assert_eq!(predicates[0].bounds.len(), 2);
    let first = &predicates[0].bounds[0];
    assert_eq!(first.name, "Lib.A");
    assert!(first.generic_args[0].is_ref && first.generic_args[0].is_optional);
    assert_eq!(first.generic_args[1].generic_args.len(), 2);
    assert_eq!(predicates[0].bounds[1].name, "B");
    assert_eq!(predicates[1].param_name, "U");
    assert_eq!(predicates[1].bounds[0].name, "C");
    assert_eq!(predicates[2].param_name, "T");
    assert_eq!(predicates[2].bounds[0].name, "D");
    assert_eq!(&ast.enums[0].where_bounds, predicates);
    assert_eq!(&ast.type_aliases[0].where_bounds, predicates);
    assert_eq!(ast.type_aliases[0].target.name, "S");
    assert_eq!(&ast.impls[0].where_bounds, predicates);
    assert_eq!(&ast.functions[0].where_bounds, predicates);
    assert!(ast.functions[1].where_bounds.is_empty());
}

#[test]
fn named_and_lambda_parameters_share_types_but_keep_their_closers() {
    let ast = parser(
        r#"
        extern "c" fn external(a: ref Box<A, B>?, b: (X, Y,)) -> i64;
        mod cpu Main {
          extern interface Api { fn read(a: ref Box<A, B>?, b: (X, Y,)) -> i64; }
          trait F {
            fn empty();
            fn run(a: ref Box<A, B>?, b: (X, Y,));
          }
          impl F for S {
            fn empty() {}
            fn run(a: ref Box<A, B>?, b: (X, Y,)) {}
          }
          async fn run(a: ref Box<A, B>?, b: (X, Y,)) -> i64 {
            let f = |a: ref Box<A, B>?, b: (X, Y,)| -> i64 { return 1; };
            let g = || -> i64 { return 2; };
            return 0;
          }
        }
    "#,
    )
    .parse_module()
    .unwrap();
    let params = &ast.functions[0].params;
    assert_eq!(params.len(), 2);
    assert_eq!(params[0].name, "a");
    assert!(params[0].ty.is_ref && params[0].ty.is_optional);
    assert_eq!(params[0].ty.generic_args.len(), 2);
    assert_eq!(params[1].ty.name, "Tuple");
    assert_eq!(params[1].ty.generic_args.len(), 2);
    assert_eq!(&ast.externs[0].params, params);
    assert_eq!(&ast.extern_interfaces[0].methods[0].params, params);
    assert!(ast.traits[0].methods[0].params.is_empty());
    assert!(ast.impls[0].methods[0].params.is_empty());
    assert_eq!(&ast.traits[0].methods[1].params, params);
    assert_eq!(&ast.impls[0].methods[1].params, params);
    for (i, expected) in [params.as_slice(), &[]].into_iter().enumerate() {
        let AstStmt::Let {
            value:
                AstExpr::Lambda {
                    params,
                    return_type,
                    ..
                },
            ..
        } = &ast.functions[0].body[i]
        else {
            panic!("expected lambda {i}");
        };
        assert_eq!(params, expected);
        assert_eq!(return_type.as_ref().unwrap().name, "i64");
    }
}

#[test]
fn signature_lists_leave_delimiters_for_their_owners() {
    for (prefix, rest, count) in [
        ("", "{", 0),
        ("", "wherever", 0),
        ("where T: A", "= Alias;", 1),
        ("where T: A, U: B,", "{", 2),
        ("where T: A", "U: B {", 1),
    ] {
        let mut p = parser(&format!("{prefix} {rest}"));
        assert_eq!(p.parse_where_predicate_list().unwrap().len(), count);
        assert_eq!(p.tokens[p.cursor..], tokenize(rest).unwrap());
    }
    for close in [')', '|'] {
        for (prefix, count) in [("", 0), ("where: T", 1), ("x: Box<(A,), B>, y: ()", 2)] {
            let rest = format!("{close} -> T");
            let mut p = parser(&format!("{prefix}{rest}"));
            assert_eq!(p.parse_param_list(close).unwrap().len(), count);
            assert_eq!(p.tokens[p.cursor..], tokenize(&rest).unwrap());
        }
        let mut p = parser(&format!("x: A, {close} -> T"));
        assert_eq!(
            p.parse_param_list(close).unwrap_err(),
            format!("expected identifier, found symbol `{close}`")
        );
        assert_eq!(p.tokens[p.cursor..], tokenize("-> T").unwrap());
    }
    for (source, error) in [
        ("where {", "expected identifier, found symbol `{`"),
        ("where T: A, =", "expected identifier, found symbol `=`"),
        ("where T: A + {", "expected identifier, found symbol `{`"),
        ("where T +", "expected `:`, found symbol `+`"),
        ("where T: A +", "expected identifier, found end of input"),
    ] {
        assert_eq!(
            parser(source).parse_where_predicate_list().unwrap_err(),
            error
        );
    }
}

#[test]
fn wide_signatures_iterate_without_losing_sibling_state() {
    let names = (0..512)
        .map(|i| format!("p{i}: F<A, (B, C)>"))
        .collect::<Vec<_>>();
    for close in [')', '|'] {
        let mut p = parser(&format!("{}{close}", names.join(",")));
        let params = p.parse_param_list(close).unwrap();
        assert_eq!(params.len(), 512);
        assert_eq!(params[511].name, "p511");
        assert!(p.peek_symbol(close));
    }
    let mut p = parser(&format!(
        "where T: First{}, {}, {{",
        " + Second".repeat(511),
        names.join(",")
    ));
    let predicates = p.parse_where_predicate_list().unwrap();
    assert_eq!(predicates.len(), 513);
    assert_eq!(predicates[0].bounds.len(), 512);
    assert_eq!(predicates[512].param_name, "p511");
    assert!(p.peek_symbol('{'));
}

#[cfg(nuis_token_hex_native)]
#[test]
fn candidate_signatures_match_recursive_seed_ast_error_and_cursor() {
    // Cross product of 12 prefixes, 12 entries and 10 tails for each owner.
    for prefix in [
        "",
        ",",
        "T:",
        "T: A,",
        "T: A +",
        "T: F<A,B> +",
        "T: (,",
        "T: (A,),",
        "P: ref ",
        "where:",
        "T: A, T:",
        "T: A, U: C,",
    ] {
        for entry in [
            "",
            "B",
            "T: B",
            "x: ref Lib.T?",
            "x: ()",
            "X: F<G<H>>",
            "y: (X, Y,)",
            "where",
            "true",
            "x: T + Lib.U",
            "x: F<(X,),>",
            "a: (X, F<A, B>,), b: B",
        ] {
            for tail in [
                "", ",", ",,", "+", "+ C", ", T", " T: A", "/*gap*/", ", {", ", =",
            ] {
                let body = format!("{prefix} {entry}{tail}");
                for close in [')', '|'] {
                    let input = format!("{body}{close} -> i64");
                    let mut seed = parser(&input);
                    let mut candidate = parser(&input);
                    assert_eq!(
                        candidate.parse_param_list(close),
                        seed.parse_reference_param_list(close),
                        "{input}"
                    );
                    assert_eq!(candidate.cursor, seed.cursor, "{input}");
                }
                let input = format!("where {body} {{");
                let mut seed = parser(&input);
                let mut candidate = parser(&input);
                assert_eq!(
                    candidate.parse_where_predicate_list(),
                    seed.parse_reference_where_predicate_list(),
                    "{input}"
                );
                assert_eq!(candidate.cursor, seed.cursor, "{input}");
            }
        }
    }
}
