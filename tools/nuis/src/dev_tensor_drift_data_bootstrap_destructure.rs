use crate::dev_tensor_drift::DevTensorDriftCheckSpec;

pub(super) const CHECKS: &[DevTensorDriftCheckSpec] = &[
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-destructure-component",
        path: "tools/nuisc/components/destructure_fields.ns",
        required_patterns: &[
            "fn destructure_field_step_v1(",
            "if duplicate == 1 { return duplicate_field; }",
            "return duplicate_binding;",
            "let Line { start: Point { x, y: _ }, end: { x: last, y }, }",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-destructure-registration",
        path: "tools/nuisc/build.rs",
        required_patterns: &["\"destructure_fields\", \"nuis_fn_destructure_field_step_v1\""],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-destructure-reference",
        path: "tools/nuisc/src/frontend/parser_destructure.rs",
        required_patterns: &[
            "#[cfg(any(not(nuis_token_hex_native), test))]",
            "fn parse_reference_destructure_fields(",
            "self.parse_reference_type_ref()?",
            "self.parse_reference_destructure_binding()?",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-destructure-adapter",
        path: "tools/nuisc/src/frontend/parser_destructure_native.rs",
        required_patterns: &[
            "invalid native destructuring let transition",
            "nuis_fn_destructure_field_step_v1(",
            "record_names(&binding, &mut names)",
            "native_destructure_actions_cannot_skip_bindings_or_resume_closed_lists",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-destructure-tests",
        path: "tools/nuisc/src/frontend/parser_destructure_tests.rs",
        required_patterns: &[
            "candidate_destructure_fields_match_seed_ast_diagnostic_and_cursor",
            "destructure_field_diagnostics_stop_at_the_seed_boundary",
            "assert_eq!(cases, 20_480);",
            "candidate_destructure_fields_iterate_wide_lists",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-destructure-manufacture",
        path: "scripts/check-frontend-generations.sh",
        required_patterns: &[
            "destructure_field_markers[@]",
            "missing destructuring let action while manufacturing",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-destructure-gate",
        path: "scripts/check-token-hex-bootstrap.sh",
        required_patterns: &[
            "scripts/bootstrap/destructure-fields.sh",
            "check_destructure_fields \"$1\" \"$2\"",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-destructure-differential",
        path: "scripts/bootstrap/destructure-fields.sh",
        required_patterns: &[
            "check_destructure_diagnostics ",
            "destructure_field_marker bad-binding",
            "destructure_field_marker duplicate-field",
            "destructure_field_marker duplicate-binding",
            "destructure_fields 18 25 32",
            "destructure_siblings 21 37 53",
            "p.row.sample.value",
            "edge.end.x",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-destructure-nested-returns",
        path: "tools/nuisc/src/lowering/tests_guard_return_survivor.rs",
        required_patterns: &[
            "partial_nested_returns_keep_both_arms_and_share_the_fallthrough",
            "yir_exec::execute_module(&yir)",
        ],
    },
];
