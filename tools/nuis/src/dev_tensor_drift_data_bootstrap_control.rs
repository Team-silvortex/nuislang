use crate::dev_tensor_drift::DevTensorDriftCheckSpec;

pub(super) const CHECKS: &[DevTensorDriftCheckSpec] = &[
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-control-flow-component",
        path: "tools/nuisc/components/control_flow.ns",
        required_patterns: &[
            "fn control_statement_step_v1(",
            "return bound_if;",
            "return bound_while;",
            "return unbounded;",
            "fn if_expression_step_v1(",
            "return missing_let_else;",
            "return missing_else;",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-control-flow-registration",
        path: "tools/nuisc/build.rs",
        required_patterns: &[
            "\"control_flow\"",
            "nuis_fn_control_statement_step_v1,nuis_fn_if_expression_step_v1",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-control-statement-entry",
        path: "tools/nuisc/src/frontend/parser_statements.rs",
        required_patterns: &[
            "if let Some(stmt) = self.parse_control_stmt()?",
            "fn parse_reference_control_stmt(",
            "fn parse_control_binding(",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-control-expression-entry",
        path: "tools/nuisc/src/frontend/parser_exprs.rs",
        required_patterns: &[
            "fn parse_reference_primary(",
            "self.parse_if_expr_after_keyword()",
            "fn parse_if_value_binding(",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-control-statement-adapter",
        path: "tools/nuisc/src/frontend/parser_control_native.rs",
        required_patterns: &[
            "nuis_fn_control_statement_step_v1(",
            "invalid native control statement transition",
            "self.control_step(Some(ElseIf))?",
            "parent.with_else(vec![stmt])",
            "control_replies_cannot_skip_a_binding_or_attach_else_to_a_loop",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-control-expression-adapter",
        path: "tools/nuisc/src/frontend/parser_control_value_native.rs",
        required_patterns: &[
            "nuis_fn_if_expression_step_v1(",
            "invalid native if expression transition",
            "self.if_value_step(Some(ElseIf))?",
            "parent.with_value_else(vec![AstStmt::Expr(expr)])",
            "value_replies_cannot_finish_without_else_or_change_the_missing_head",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-control-flow-tests",
        path: "tools/nuisc/src/frontend/parser_control_tests.rs",
        required_patterns: &[
            "seed.reference_control = true;",
            "assert_eq!(cases, 10_240);",
            "assert_eq!(cases, 5_760);",
            "long_statement_chain_reads_and_folds_without_recursive_dispatch",
            "long_if_value_chain_keeps_only_one_function_return",
            "if_value_requires_else_for_the_last_head_only",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-control-flow-manufacture",
        path: "scripts/check-frontend-generations.sh",
        required_patterns: &[
            "control_markers[@]",
            "missing control flow action while manufacturing",
            "check_parser_tests stage0",
            "check_parser_tests gen1",
            "check_parser_tests gen2",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-control-flow-gate",
        path: "scripts/check-token-hex-bootstrap.sh",
        required_patterns: &[
            "scripts/bootstrap/control-flow.sh",
            "check_control_flow \"$1\" \"$2\"",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-control-flow-differential",
        path: "scripts/bootstrap/control-flow.sh",
        required_patterns: &[
            "check_control_diagnostics ",
            "if_value_marker missing-let-else",
            "a successful if expression entered the statement reader",
            "control_branches 11 24 43",
            "control_loops 11 23 36",
            "control_values 12 26 46",
        ],
    },
];
