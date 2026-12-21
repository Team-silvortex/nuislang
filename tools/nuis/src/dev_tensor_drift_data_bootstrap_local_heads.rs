use crate::dev_tensor_drift::DevTensorDriftCheckSpec;

pub(super) const CHECKS: &[DevTensorDriftCheckSpec] = &[
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-local-head-component",
        path: "tools/nuisc/components/local_heads.ns",
        required_patterns: &[
            "fn local_head_step_v1(",
            "return typed_pattern;",
            "return annotation;",
            "return missing_equal;",
            "let Pair { left, right: name } = p;",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-local-head-registration",
        path: "tools/nuisc/build.rs",
        required_patterns: &["\"local_heads\", \"nuis_fn_local_head_step_v1\""],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-local-head-reference",
        path: "tools/nuisc/src/frontend/parser_local_heads.rs",
        required_patterns: &[
            "#[cfg(any(not(nuis_token_hex_native), test))]",
            "fn parse_reference_local_head(",
            "self.parse_reference_type_ref()?",
            "self.parse_reference_destructure_fields()?",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-local-head-adapter",
        path: "tools/nuisc/src/frontend/parser_local_heads_native.rs",
        required_patterns: &[
            "nuis_fn_local_head_step_v1(",
            "invalid native local declaration transition",
            "self.parse_destructure_fields()?",
            "local_head_replies_cannot_restart_or_repeat_an_annotation",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-local-head-reader",
        path: "tools/nuisc/src/frontend/parser_statements.rs",
        required_patterns: &["self.parse_local_head()?", "head.with_value(value)"],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-local-head-tests",
        path: "tools/nuisc/src/frontend/parser_local_heads_tests.rs",
        required_patterns: &[
            "candidate_local_heads_match_seed_ast_diagnostic_and_cursor",
            "assert_eq!(cases, 12_800);",
            "local_head_preserves_keyword_precedence_and_stops_after_one_equal",
            "local_heads_leave_function_and_control_block_tails_to_their_owner",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-local-head-manufacture",
        path: "scripts/check-frontend-generations.sh",
        required_patterns: &[
            "local_head_markers[@]",
            "missing local declaration action while manufacturing",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-local-head-gate",
        path: "scripts/check-token-hex-bootstrap.sh",
        required_patterns: &[
            "scripts/bootstrap/local-heads.sh",
            "check_local_heads \"$1\" \"$2\"",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-local-head-differential",
        path: "scripts/bootstrap/local-heads.sh",
        required_patterns: &[
            "check_local_head_diagnostics ",
            "local_head_marker missing-equal",
            "module const or conditional let reached the local declaration reader",
            "local_heads 14 22 30",
            "local_blocks 36 18 21",
        ],
    },
];
