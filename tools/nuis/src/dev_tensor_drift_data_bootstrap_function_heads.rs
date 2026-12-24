use crate::dev_tensor_drift::DevTensorDriftCheckSpec;

pub(super) const CHECKS: &[DevTensorDriftCheckSpec] = &[
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-function-heads-component",
        path: "tools/nuisc/components/function_heads.ns",
        required_patterns: &[
            "fn function_head_step_v1(previous: i64, low: i64, high: i64)",
            "return test_call;",
            "return bench_call;",
            "return test_async;",
            "return bench_async;",
            "return conflict;",
            "return generics;",
            "return parameters;",
            "return missing_name;",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-function-heads-registration",
        path: "tools/nuisc/build.rs",
        required_patterns: &[
            r#""function_heads", "nuis_fn_function_head_step_v1""#,
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-function-heads-dispatch",
        path: "tools/nuisc/src/frontend/parser_items.rs",
        required_patterns: &[
            "self.parse_function_head()?;",
            "self.parse_test_attribute_metadata(&attribute.args)",
            "self.parse_benchmark_attribute_metadata(&attribute.args)",
            "let params = self.parse_function_params()?;",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-function-heads-reference",
        path: "tools/nuisc/src/frontend/parser_function_heads.rs",
        required_patterns: &[
            "#[cfg(any(not(nuis_token_hex_native), test))]",
            "fn parse_reference_function_head(",
            "self.parse_generic_param_decl_list()?",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-function-heads-adapter",
        path: "tools/nuisc/src/frontend/parser_function_heads_native.rs",
        required_patterns: &[
            "nuis_fn_function_head_step_v1(previous as i64, low, high)",
            "decode(previous, head, tag)?",
            "action = step(action, head)?;",
            "self.parse_test_decl_call_syntax()?",
            "self.parse_benchmark_decl_call_syntax()?",
            "self.parse_generic_param_decl_list()?",
            "replies_cannot_skip_prefixes_names_or_delegate_twice",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-function-heads-tests",
        path: "tools/nuisc/src/frontend/parser_function_heads_tests.rs",
        required_patterns: &[
            "function_heads_hand_off_generics_without_consuming_parameters",
            "declaration_metadata_and_attributes_stay_on_their_own_function",
            "rejected_function_heads_keep_the_seed_diagnostic_cursor",
            "candidate_function_heads_match_seed_ast_diagnostic_and_cursor",
            "assert_eq!(cases, 5760)",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-function-heads-generation",
        path: "scripts/check-frontend-generations.sh",
        required_patterns: &[
            r#""${function_head_core[@]}""#,
            r#""${function_head_seed[@]}""#,
            "missing function head decision while manufacturing",
            "parser_function_heads_tests::candidate_function_heads_match_seed_ast_diagnostic_and_cursor",
            "parser_function_heads_native::tests::replies_cannot_skip_prefixes_names_or_delegate_twice",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-function-heads-showcase",
        path: "scripts/check-token-hex-bootstrap.sh",
        required_patterns: &[
            r#"check_function_heads "$1" "$2""#,
            r#""${function_head_core[@]}""#,
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-function-heads-fixture",
        path: "scripts/bootstrap/fixtures/function_heads.ns",
        required_patterns: &[
            "pub fn keep<T>(value: T) -> T",
            "test() async fn async_checked()",
            "benchmark() async fn async_measured()",
            "let left = await async_checked();",
            "let right = await async_measured();",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-function-heads-gate",
        path: "scripts/bootstrap/function-heads.sh",
        required_patterns: &[
            "check_function_head_diagnostics",
            "check_function_inventory",
            r#"cmp "$work/bench.expected" "$work/bench.actual""#,
            r#"check_standalone_pair "$1" "$2" "$stem" 42 "${function_head_markers[@]}""#,
            r#"check_frontend_dumps "$1" "$2" "$work/$stem.ns" "$stem""#,
            "test() async benchmark()",
            "benchmark() async test()",
            r#"cmp "$work/function-heads.expected" "$work/$stem-$lane/stdout""#,
        ],
    },
];
