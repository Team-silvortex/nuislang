use crate::dev_tensor_drift::DevTensorDriftCheckSpec;

pub(super) const CHECKS: &[DevTensorDriftCheckSpec] = &[
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-assignment-component",
        path: "tools/nuisc/components/assignment_statements.ns",
        required_patterns: &[
            "fn assignment_statement_step_v1(",
            "return rewind_error;",
            "return rewind_prefix;",
            "return store_index;",
            "return update_index;",
            "return late_assign;",
            "return emit;",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-assignment-registration",
        path: "tools/nuisc/build.rs",
        required_patterns: &[
            "\"assignment_statements\"",
            "\"nuis_fn_assignment_statement_step_v1\"",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-assignment-entry",
        path: "tools/nuisc/src/frontend/parser_statements.rs",
        required_patterns: &[
            "self.parse_assignment_or_expr_stmt(prefix)",
            "fn parse_reference_assignment_or_expr_stmt(",
            "fn try_reference_assignment_stmt(",
            "fn finish_assignment(",
            "capture_place(prefix, args, self.cursor)",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-indexed-update-capture",
        path: "tools/nuisc/src/frontend/indexed_update.rs",
        required_patterns: &[
            "fn capture_place(",
            "index_capture_preserves_context_without_changing_declared_locals",
            "index_errors_keep_the_original_expression_context",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-indexed-update-borrow",
        path: "tools/nuisc/src/lowering/direct_calls/kinds.rs",
        required_patterns: &[
            "fn forwards_buffer_param(",
            "only_a_captured_borrowed_parameter_skips_owned_transfer",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-assignment-lookahead",
        path: "tools/nuisc/src/frontend/parser_assignment_op.rs",
        required_patterns: &[
            "fn assignment_pick(&self)",
            "nuis_fn_assignment_op_v1",
            "assignment_tags_cannot_split_equality_or_consume_an_incomplete_pair",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-assignment-adapter",
        path: "tools/nuisc/src/frontend/parser_assignment_statements_native.rs",
        required_patterns: &[
            "nuis_fn_assignment_statement_step_v1(",
            "invalid native assignment statement transition",
            "step(Site::Postfix",
            "step(Site::Full",
            "self.try_assignment_with_prefix(prefix)?",
            "self.cursor = checkpoint;",
            "replies_cannot_commit_failed_probes_or_change_the_write_kind",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-assignment-differential",
        path: "tools/nuisc/src/frontend/parser_assignment_statements_tests.rs",
        required_patterns: &[
            "indexed_updates_capture_receiver_then_index_once_per_statement",
            "index_bindings_stay_inside_their_block_and_never_escape_a_failed_probe",
            "incomplete_probes_restore_the_checkpoint_but_committed_writes_never_retry",
            "full_expression_and_print_diagnostics_keep_delimiter_priority",
            "candidate_assignments_match_reference_for_targets_errors_and_cursors",
            "assert_eq!(count, 60_480);",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-assignment-manufacture",
        path: "scripts/check-frontend-generations.sh",
        required_patterns: &[
            "$name == assignment_statements",
            "assignment_statement_markers[@]",
            "missing assignment action while manufacturing",
            "parser_assignment_statements_tests::candidate_assignments_match_reference_for_targets_errors_and_cursors",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-assignment-showcase",
        path: "scripts/check-token-hex-bootstrap.sh",
        required_patterns: &[
            "check_assignment_statements \"$1\" \"$2\"",
            "\"$assignment_statement_marker store-index\" \"$assignment_statement_marker call\"",
            "\"$assignment_statement_marker rewind-prefix\"",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-assignment-fixture",
        path: "scripts/bootstrap/fixtures/assignment_effects.ns",
        required_patterns: &[
            "total + /* gap */ = n * 2;",
            "buf[slot(n)] = payload(total);",
            "buf[slot(n)] += payload(n);",
            "n = /* gap */ = bump(n);",
            "!gate(n);",
            "print(123);",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-indexed-update-writeback",
        path: "scripts/bootstrap/fixtures/assignment_writeback.ns",
        required_patterns: &[
            "buf[0] += 1;",
            "buf[1] = 90;",
            "buf[slot(buf)] += payload(buf);",
            "if buf[2] != 40",
            "return buf[1];",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-indexed-update-places",
        path: "scripts/bootstrap/fixtures/assignment_places.ns",
        required_patterns: &[
            "base(buf)[slot()] += rhs(7);",
            "if buf[5] != 20",
            "slice(buf, start(), 3)[slot()] -= rhs(3);",
            "view[slot()] *= rhs(5);",
            "view[slot()] /= rhs(4);",
            "view[slot()] %= rhs(7);",
            "buf[slot()] = buf[slot()] + rhs(1);",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-assignment-gate",
        path: "scripts/bootstrap/assignment-statements.sh",
        required_patterns: &[
            "\"$stmt_marker rewind-error\" \"$stmt_marker late-assign\"",
            "\"$stmt_marker rewind-prefix\" \"$stmt_marker late-assign\"",
            "check_standalone_pair \"$1\" \"$2\" \"$stem\" 30",
            "AIVCIV123\\nGBZ",
            "exits 30/38/18",
            "assignment_writeback 17",
            "printf 'IV'",
            "assignment_places 0",
            "BIVSIVIVIVIVIIV",
        ],
    },
];
