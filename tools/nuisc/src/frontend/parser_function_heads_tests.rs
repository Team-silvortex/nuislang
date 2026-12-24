use super::*;
use crate::frontend::lexer::tokenize;

fn parser(source: &str) -> Parser {
    Parser::new(tokenize(source).unwrap())
}

#[test]
fn function_heads_hand_off_generics_without_consuming_parameters() {
    for (prefix, name, asynchronous) in [
        ("", "test", false),
        ("async", "benchmark", true),
        ("test()", "async", false),
        ("benchmark()", "fn", false),
        (
            "test(\"case\") async",
            "identifierLongerThanSixteenBytes",
            true,
        ),
        ("benchmark(name=\"run\") async", "benchmar", true),
    ] {
        let mut p = parser(&format!("{prefix} fn {name}<T: A + B, V>(arg: T) -> V"));
        let head = p.parse_function_head().unwrap();
        assert_eq!(head.is_async, asynchronous);
        assert_eq!(head.name, name);
        assert_eq!(head.generic_params.len(), 2);
        assert_eq!(head.generic_params[0].bounds.len(), 2);
        assert_eq!(head.generic_params[1].name, "V");
        assert!(p.peek_symbol('('));
        assert_eq!(p.parse_function_params().unwrap().len(), 1);
        assert!(p.peek_arrow());
    }
}

#[test]
fn declaration_metadata_and_attributes_stay_on_their_own_function() {
    let src = include_str!("../../../../scripts/bootstrap/fixtures/function_heads.ns");
    let functions = parser(src).parse_module().unwrap().functions;
    assert_eq!(functions.len(), 8);
    assert_eq!(functions[0].visibility, AstVisibility::Public);
    assert_eq!(functions[0].generic_params[0].name, "T");
    assert_eq!(functions[1].test_name.as_deref(), Some("declared test"));
    assert_eq!(functions[1].test_timeout_ms, Some(3000));
    assert_eq!(
        functions[2].benchmark_name.as_deref(),
        Some("declared bench")
    );
    assert_eq!(functions[2].benchmark_warmup_iters, Some(1));
    assert_eq!(functions[2].benchmark_measure_iters, Some(3));
    assert_eq!(functions[3].test_name.as_deref(), Some("async_checked"));
    assert_eq!(
        functions[4].benchmark_name.as_deref(),
        Some("async_measured")
    );
    assert_eq!(functions[5].test_name.as_deref(), Some("attribute test"));
    assert_eq!(
        functions[6].benchmark_name.as_deref(),
        Some("attribute bench")
    );
    for (i, f) in functions.iter().enumerate() {
        assert_eq!(f.is_async, matches!(i, 3 | 4 | 7));
        assert_eq!(f.test_name.is_some(), matches!(i, 1 | 3 | 5));
        assert_eq!(f.benchmark_name.is_some(), matches!(i, 2 | 4 | 6));
        assert_eq!(f.attributes.len(), usize::from(i != 7));
    }

    let src = r#"/// Before pub.
        pub @doc("After pub.") test(ignored, should_fail, reason="later", clock_domain="global", clock_policy="bridge")
        async fn f() {} benchmark(timeout_ms=7, clock_domain="wall", clock_policy="bridge") fn g() {}"#;
    let mut p = parser(src);
    let f = p.parse_function().unwrap();
    assert!(f.test_ignored && f.test_should_fail && f.is_async);
    assert_eq!(f.test_reason.as_deref(), Some("later"));
    assert_eq!(f.test_clock_domain, Some(TestClockDomain::Global));
    assert_eq!(f.test_clock_policy, Some(TestClockPolicy::Bridge));
    assert_eq!(
        f.attributes
            .iter()
            .map(|a| a.name.as_str())
            .collect::<Vec<_>>(),
        ["doc", "doc", "test"]
    );
    let g = p.parse_function().unwrap();
    assert_eq!(g.benchmark_timeout_ms, Some(7));
    assert_eq!(g.benchmark_clock_domain, Some(TestClockDomain::Wall));
    assert_eq!(g.benchmark_clock_policy, Some(TestClockPolicy::Bridge));
    assert!(!g.is_async && !g.test_ignored);
}

#[test]
fn rejected_function_heads_keep_the_seed_diagnostic_cursor() {
    // The separator marks the first token that must remain unconsumed.
    for (consumed, remaining, error) in [
        ("test", "fn f() {}", "test declarations now require"),
        (
            "benchmark",
            "async fn f() {}",
            "benchmark declarations now require",
        ),
        ("test()", "benchmark() fn f()", "cannot be both"),
        ("benchmark() async", "test() fn f()", "cannot be both"),
        ("test() async benchmarkx", "() fn f()", "expected `fn`"),
        ("test() test", "() fn f()", "expected `fn`"),
        ("async async", "fn f() {}", "expected `fn`"),
        ("async", "", "expected `fn`, found end of input"),
        ("fn", "", "expected identifier, found end of input"),
        (
            "fn false",
            "() {}",
            "expected identifier, found identifier `false`",
        ),
        ("fn (", ") {}", "expected identifier, found symbol `(`"),
        (
            "@test() test() fn f<T>",
            "(wrong) {}",
            "choose one test declaration style",
        ),
        (
            "@benchmark() benchmark() fn f",
            "(wrong) {}",
            "choose one benchmark declaration style",
        ),
        (
            "@test() benchmark() fn f",
            "(wrong) {}",
            "function `f` cannot be both",
        ),
        ("@test() test() fn f<true", ">() {}", "expected identifier"),
        ("test(bad=", "2) fn f()", "unknown test metadata key"),
        (
            "benchmark(bad",
            ") fn f()",
            "unknown benchmark metadata flag",
        ),
    ] {
        let mut p = parser(&format!("prior {consumed} {remaining}"));
        p.expect_word("prior").unwrap();
        let message = p.parse_function().unwrap_err();
        assert!(message.contains(error), "{consumed}: {message}");
        assert_eq!(
            p.cursor,
            1 + tokenize(consumed).unwrap().len(),
            "{consumed}"
        );
    }
}

#[cfg(nuis_token_hex_native)]
#[test]
fn candidate_function_heads_match_seed_ast_diagnostic_and_cursor() {
    let mut cases = 0;
    for attrs in [
        "",
        "pub",
        "/// Docs.\npub @doc(\"x\")",
        "@test()",
        "@benchmark()",
        "@test() @benchmark()",
    ] {
        for prefix in [
            "",
            "test()",
            "test(\"name\", ignored)",
            "benchmark()",
            "benchmark(warmup_iters=2)",
            "benchmark",
            "test",
            "benchmar",
            "benchmarking",
            "test(bad)",
            "benchmark(bad)",
            "test() benchmark()",
        ] {
            for modifier in [
                "",
                "async",
                "async async",
                "async test()",
                "async benchmark()",
            ] {
                for tail in [
                    "",
                    "fn",
                    "fn true()",
                    "fn false()",
                    "fn ()",
                    "fn benchmark() {}",
                    "fn test() {}",
                    "fn async() {}",
                    "fn f<T: A, U>(x: T) -> U where U: B { return x; }",
                    "fn f<true>() {}",
                    "fn f<T,>() {}",
                    "fn f(a:) {}",
                    "fn f() { 17 } fn next() {}",
                    "fn longerThanSixteenBytes() {}",
                    "fn f<",
                    "notfn f() {}",
                ] {
                    let src = format!("skip {attrs} {prefix} {modifier} {tail}");
                    let tokens = tokenize(&src).unwrap();
                    let parse = |reference| {
                        let mut p = Parser::new(tokens.clone());
                        p.reference_control = reference;
                        p.reference_blocks = reference;
                        p.expect_word("skip").unwrap();
                        let result = p.parse_function();
                        (
                            result,
                            p.cursor,
                            p.allow_struct_literals,
                            p.expression_depth,
                        )
                    };
                    assert_eq!(parse(false), parse(true), "{src:?}");
                    cases += 1;
                }
            }
        }
    }
    assert_eq!(cases, 5760);
}
