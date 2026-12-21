use crate::dev_tensor_drift::DevTensorDriftCheckSpec;

pub(super) const CHECKS: &[DevTensorDriftCheckSpec] = &[
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-block-component",
        path: "tools/nuisc/components/blocks.ns",
        required_patterns: &[
            "fn block_step_v1(",
            "return rewind_prefix;",
            "return rewind_error;",
            "return implicit_return;",
            "return control_value;",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-block-registration",
        path: "tools/nuisc/build.rs",
        required_patterns: &["\"blocks\", \"nuis_fn_block_step_v1\""],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-block-routing",
        path: "tools/nuisc/src/frontend/parser_blocks.rs",
        required_patterns: &[
            "self.parse_block(BlockKind::Statements)",
            "self.parse_native_block_body(kind)?",
            "#[cfg(any(not(nuis_token_hex_native), test))]",
            "fn parse_reference_block_body(",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-block-adapter",
        path: "tools/nuisc/src/frontend/parser_blocks_native.rs",
        required_patterns: &[
            "nuis_fn_block_step_v1(",
            "invalid native block transition",
            "self.cursor = checkpoint;",
            "body.push(AstStmt::Return(Some(expr)))",
            "body.push(AstStmt::Expr(expr))",
            "block_actions_cannot_promote_a_failed_probe_or_change_the_tail_kind",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-block-tests",
        path: "tools/nuisc/src/frontend/parser_blocks_tests.rs",
        required_patterns: &[
            "candidate_blocks_match_recursive_seed_ast_diagnostic_and_checkpoint",
            "seed.reference_blocks = true;",
            "assert_eq!(cases, 18_432);",
            "nested_tails_keep_lambda_returns_and_explicit_branch_exits",
            "rewind_preserves_the_statement_error_and_cursor_even_at_a_closing_brace",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-block-manufacture",
        path: "scripts/check-frontend-generations.sh",
        required_patterns: &[
            "block_step_markers[@]",
            "missing block action while manufacturing",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-block-gate",
        path: "scripts/check-token-hex-bootstrap.sh",
        required_patterns: &[
            "scripts/bootstrap/blocks.sh",
            "check_blocks \"$1\" \"$2\"",
            "counted-stage0 counted_return_entry 14",
            "counted-candidate counted_return_entry 14",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-block-differential",
        path: "scripts/bootstrap/blocks.sh",
        required_patterns: &[
            "check_block_diagnostics ",
            "block_step_marker rewind-prefix",
            "block_step_marker rewind-error",
            "block_tails 13 28 41",
            "block_rewind 16 34 50",
            "check_block_effects ",
            "cmp \"$work/block-early.expected\"",
            "cmp \"$work/block-tail.expected\"",
        ],
    },
];
