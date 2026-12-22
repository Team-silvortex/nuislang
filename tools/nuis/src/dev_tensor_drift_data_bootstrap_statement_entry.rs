use crate::dev_tensor_drift::DevTensorDriftCheckSpec;

pub(super) const CHECKS: &[DevTensorDriftCheckSpec] = &[
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-statement-entry-component",
        path: "tools/nuisc/components/statement_entry.ns",
        required_patterns: &[
            "fn statement_entry_v1(word: i64)",
            "return local;",
            "return data_link;",
            "return control;",
            "return match_statement;",
            "return simple;",
            "return nested_module;",
            "return assignment_or_expression;",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-statement-entry-registration",
        path: "tools/nuisc/build.rs",
        required_patterns: &["\"statement_entry\", \"nuis_fn_statement_entry_v1\""],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-statement-entry-seed",
        path: "tools/nuisc/src/frontend/parser_statements.rs",
        required_patterns: &[
            "fn parse_reference_stmt_with_prefix(",
            "fn finish_local_stmt(",
            "fn parse_match_stmt(",
            "nested mod definitions are not allowed in function bodies",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-statement-entry-adapter",
        path: "tools/nuisc/src/frontend/parser_statement_entry_native.rs",
        required_patterns: &[
            "nuis_fn_statement_entry_v1(packed_word(word))",
            "decode(word, tag)?",
            "match select(self.tokens.get(self.cursor))?",
            "AssignmentOrExpr => self.parse_assignment_or_expr_stmt(prefix)",
            "NestedModule => Err(NESTED_MODULE.into())",
            "replies_cannot_redirect_keywords_or_truncate_identifiers",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-statement-entry-tests",
        path: "tools/nuisc/src/frontend/parser_statement_entry_tests.rs",
        required_patterns: &[
            "mixed_entries_preserve_statement_and_value_trees",
            "block_tails_win_before_statement_entry",
            "rejected_entries_leave_the_original_cursor_and_no_partial_binding",
            "candidate_entry_matches_seed_across_block_modes_and_probes",
            "assert_eq!(count, 21_504)",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-statement-entry-generations",
        path: "scripts/check-frontend-generations.sh",
        required_patterns: &[
            "check_no_unselected_readers \"$native/log\"",
            "missing statement entry while manufacturing",
            "parser_statement_entry_tests::candidate_entry_matches_seed_across_block_modes_and_probes",
            "parser_statement_entry_native::tests::replies_cannot_redirect_keywords_or_truncate_identifiers",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-statement-entry-showcase",
        path: "scripts/check-token-hex-bootstrap.sh",
        required_patterns: &[
            "check_statement_entry \"$1\" \"$2\"",
            "check_no_unselected_readers \"$1/log\"",
            "\"$statement_entry_marker link\" \"$statement_entry_marker assignment-or-expr\"",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-statement-entry-fixture",
        path: "scripts/bootstrap/fixtures/statement_entry.ns",
        required_patterns: &[
            "total += mark(n);",
            "let bonus: i64 = match n",
            "if n > 2",
            "match n {",
            "return total + bonus + 10;",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-statement-entry-graph",
        path: "scripts/bootstrap/fixtures/statement_links.ns",
        required_patterns: &[
            "link ready: Marker = marker \"statement_entry\";",
            "link pipe: Pipe<i64> = output value * 2;",
            "link received: i64 = input pipe;",
            "if received == 16",
            "match received",
            "print(received + bonus)",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-statement-entry-gate",
        path: "scripts/bootstrap/statement-entry.sh",
        required_patterns: &[
            "check_no_unselected_readers()",
            "nested-mod",
            "value-only tail was dispatched as a statement",
            "expected=(9 25 40)",
            "printf MA",
            "check_frontend_dumps \"$1\" \"$2\" \"$graph\" graph",
            "statement_entry_markers[@]",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-statement-entry-execution",
        path: "scripts/bootstrap/check-link-execution.sh",
        required_patterns: &[
            "check_graph \"$dir\" statement_links",
            "data.output_pipe pipe[output 16]",
            "data.input_pipe 16",
            "cpu.print 8",
            "cpu.print 19",
            "marker[statement_entry]",
        ],
    },
];
