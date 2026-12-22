use crate::dev_tensor_drift::DevTensorDriftCheckSpec;

pub(super) const CHECKS: &[DevTensorDriftCheckSpec] = &[
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-primary-component",
        path: "tools/nuisc/components/primary.ns",
        required_patterns: &[
            "fn primary_step_v1(token: i64, lo: i64, hi: i64)",
            "return instance;",
            "return name;",
            "return unexpected;",
            "fn primary_paren_v1(previous: i64, symbol: i64)",
            "return trailing;",
            "return group;",
            "return finish;",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-primary-registration",
        path: "tools/nuisc/build.rs",
        required_patterns: &[
            "\"primary\", \"nuis_fn_primary_step_v1,nuis_fn_primary_paren_v1\"",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-primary-seed",
        path: "tools/nuisc/src/frontend/parser_exprs.rs",
        required_patterns: &[
            "fn parse_reference_primary(",
            "fn parse_primary_name(",
            "fn parse_lambda_after_pipe(",
            "fn parse_tuple_expr_from_first(",
            "fn expected_primary(",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-primary-words",
        path: "tools/nuisc/src/frontend/parser_tokens.rs",
        required_patterns: &[
            "fn packed_ascii<const N: usize>",
            "i64::from_le_bytes",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-primary-adapter",
        path: "tools/nuisc/src/frontend/parser_primary_native.rs",
        required_patterns: &[
            "nuis_fn_primary_step_v1(kind, lo, hi)",
            "decode_head(tag, token)?",
            "nuis_fn_primary_paren_v1(previous as i64",
            "decode_paren(previous, symbol, tag)?",
            "let head = select(token)?",
            "self.parse_native_if_value()",
            "self.parse_match_value()",
            "self.parse_primary_name(name)",
            "self.parse_lambda_after_pipe()",
            "paren_step(First, self.current_symbol())?",
            "head_replies_cannot_change_a_token_or_truncate_a_name",
            "paren_replies_cannot_drop_an_element_or_reopen_a_finished_group",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-primary-tests",
        path: "tools/nuisc/src/frontend/parser_primary_tests.rs",
        required_patterns: &[
            "groups_tuples_and_name_suffixes_keep_distinct_boundaries",
            "mixed_values_keep_the_lambdas_and_control_tails_in_their_own_nodes",
            "primary_errors_consume_only_the_offending_token",
            "tuple_width_is_not_expression_depth",
            "candidate_primaries_match_the_seed_ast_diagnostic_and_cursor",
            "assert_eq!(cases, 25_600)",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-primary-generations",
        path: "scripts/check-frontend-generations.sh",
        required_patterns: &[
            "missing primary decision while manufacturing",
            "parser_primary_tests::candidate_primaries_match_the_seed_ast_diagnostic_and_cursor",
            "parser_primary_native::tests::paren_replies_cannot_drop_an_element_or_reopen_a_finished_group",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-primary-showcase",
        path: "scripts/check-token-hex-bootstrap.sh",
        required_patterns: &[
            "check_primaries \"$1\" \"$2\"",
            "\"${primary_showcase[@]}\"",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-primary-fixture",
        path: "scripts/bootstrap/fixtures/primary_values.ns",
        required_patterns: &[
            "instantiate cpu CpuWorker;",
            "let count = || -> i64",
            "let scale: f64 = 1.25;",
            "(|x: i64| -> i64",
            "(n + 2,)",
            "let score: i64 = match pair",
            "let bonus: i64 = if first",
            "host_stdout_write(label);",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-primary-gate",
        path: "scripts/bootstrap/primary.sh",
        required_patterns: &[
            "check_primary_diagnostics",
            "check_no_unselected_readers",
            "primary_function_graph",
            "expected=(45 78 111) labels=(A B C)",
            "check_frontend_dumps \"$1\" \"$2\" \"$work/$stem.ns\" \"$stem\"",
            "\"${primary_markers[@]}\"",
            "cmp \"$work/primary.expected\" \"$dir/stdout\"",
        ],
    },
];
