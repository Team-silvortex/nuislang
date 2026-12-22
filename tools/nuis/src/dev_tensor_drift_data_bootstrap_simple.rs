use crate::dev_tensor_drift::DevTensorDriftCheckSpec;

pub(super) const CHECKS: &[DevTensorDriftCheckSpec] = &[
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-simple-statement-component",
        path: "tools/nuisc/components/simple_statements.ns",
        required_patterns: &[
            "fn simple_statement_step_v1(",
            "return empty_return;",
            "return return_value;",
            "return await_value;",
            "return missing_semicolon;",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-simple-statement-registration",
        path: "tools/nuisc/build.rs",
        required_patterns: &[
            "\"simple_statements\", \"nuis_fn_simple_statement_step_v1\"",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-simple-statement-entry",
        path: "tools/nuisc/src/frontend/parser_statements.rs",
        required_patterns: &[
            "if let Some(stmt) = self.parse_simple_stmt()?",
            "fn parse_reference_simple_stmt(",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-simple-statement-adapter",
        path: "tools/nuisc/src/frontend/parser_simple_statements_native.rs",
        required_patterns: &[
            "nuis_fn_simple_statement_step_v1(",
            "invalid native simple statement transition",
            "self.simple_step(Some(ReturnHead))?",
            "Await => AstStmt::Await(self.parse_expr()?)",
            "MissingSemicolon => self.expect_symbol(';')?",
            "replies_cannot_skip_operands_or_consume_an_unrelated_token",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-simple-statement-differential",
        path: "tools/nuisc/src/frontend/parser_simple_statements_tests.rs",
        required_patterns: &[
            "await_statement_takes_the_whole_operand_but_tail_await_is_unary",
            "simple_errors_keep_the_seed_cursor_and_diagnostic",
            "executable_loop_keeps_each_exit_in_its_own_guard",
            "executable_awaits_keep_statement_and_value_positions",
            "candidate_simple_statements_match_seed_in_all_block_modes",
            "assert_eq!(cases, 23_040);",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-simple-statement-manufacture",
        path: "scripts/check-frontend-generations.sh",
        required_patterns: &[
            "simple_markers[@]",
            "missing simple statement action while manufacturing",
            "parser_simple_statements_tests::candidate_simple_statements_match_seed_in_all_block_modes",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-simple-statement-gate",
        path: "scripts/check-token-hex-bootstrap.sh",
        required_patterns: &[
            "scripts/bootstrap/simple-statements.sh",
            "check_simple_statements \"$1\" \"$2\"",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-simple-statement-execution",
        path: "scripts/bootstrap/simple-statements.sh",
        required_patterns: &[
            "$simple_marker missing-semicolon",
            "simple_loop 12 27 32",
            "simple_await 0",
            "simple_tail 34",
            "expression await entered the statement reader",
            "printf BAC",
            "printf BT",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-standalone-pair",
        path: "scripts/bootstrap/standalone.sh",
        required_patterns: &[
            "check_standalone_pair()",
            "check_list_program()",
            "check_standalone_pair \"$seed\" \"$candidate\"",
            "compare_handoffs \"$base\" \"$native\"",
            "for stage in ast nir",
            "dump-$stage",
            "nuis.doc-index.json",
            "native-cpu-llvm",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-simple-statement-loop",
        path: "scripts/bootstrap/fixtures/simple_loop.ns",
        required_patterns: &[
            "if i == 2 { continue; }",
            "if i == 4 { break; }",
            "work(host_argv_count() * 2 - 1)",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-simple-statement-await",
        path: "scripts/bootstrap/fixtures/simple_await.ns",
        required_patterns: &[
            "await signal();",
            "await host_stdout_write(text_handle(\"C\")) + 3;",
            "host_stdout_write(text_handle(\"X\"))",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-simple-statement-tail",
        path: "scripts/bootstrap/fixtures/simple_tail.ns",
        required_patterns: &[
            "return await value() + 1;",
            "await relay() + 2",
        ],
    },
];
