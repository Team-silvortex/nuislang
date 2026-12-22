use crate::dev_tensor_drift::DevTensorDriftCheckSpec;

pub(super) const CHECKS: &[DevTensorDriftCheckSpec] = &[
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-infix-decisions",
        path: "tools/nuisc/components/comparison_op.ns",
        required_patterns: &[
            "fn infix_step_v1(",
            "binding_power(pending)",
            "binding_power(incoming)",
            "if left < right { return 1; }",
            "if left == right { return 2; }",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-infix-stack",
        path: "tools/nuisc/src/frontend/parser_infix_stack.rs",
        required_patterns: &[
            "nuis_fn_infix_step_v1(",
            "decide(top.symbol, symbol)?",
            "every_infix_pair_matches_explicit_grouping",
            "stack_rejects_invalid_decisions_and_cannot_grow_with_source_length",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-infix-manufacture",
        path: "scripts/check-frontend-generations.sh",
        required_patterns: &[
            "shift reduce-tie reduce-tighter",
            "expression-parse: selected nuis/infix_step_v1",
            "member_v1 field",
            "expression-parse: selected nuis/postfix_",
            "check-entry-snapshot.sh",
            "check-token-hex-bootstrap.sh",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-postfix-decisions",
        path: "tools/nuisc/components/postfix.ns",
        required_patterns: &[
            "fn postfix_step_v1(",
            "fn postfix_member_v1(",
            "fn postfix_argument_v1(",
            "constructor_head(head)",
            "bare == 1 || arity > 0",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-postfix-adapter",
        path: "tools/nuisc/src/frontend/parser_postfix.rs",
        required_patterns: &[
            "nuis_fn_postfix_step_v1(",
            "nuis_fn_postfix_member_v1(",
            "nuis_fn_postfix_argument_v1(",
            "invalid_replies_cannot_eat_a_delimiter_or_discard_arguments",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-postfix-differential",
        path: "scripts/check-token-hex-bootstrap.sh",
        required_patterns: &[
            "fixtures/postfix_chain.ns",
            "reject_postfix",
            "postfix_chain.ast.txt",
            "postfix_chain.ll",
            "postfix.err",
            "postfix.inner-err",
            "FRI returned 17, F returned 29 and FR returned 19",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-literal-fields",
        path: "tools/nuisc/components/literal_fields.ns",
        required_patterns: &[
            "fn literal_field_step_v1(",
            "Empty {}",
            "Field { previous: 4, symbol: 125, }",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-literal-field-adapter",
        path: "tools/nuisc/src/frontend/parser_literal_fields.rs",
        required_patterns: &[
            "nuis_fn_literal_field_step_v1(",
            "parse_struct_field_list(",
            "only_one_legal_field_action_can_follow_each_nonterminal",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-literal-field-tests",
        path: "tools/nuisc/src/frontend/parser_literal_fields_tests.rs",
        required_patterns: &[
            "candidate_literal_fields_match_the_seed_ast_error_and_cursor",
            "literal_fields_leave_the_closer_and_restore_condition_context",
            "literal_fields_charge_depth_per_value_not_per_sibling",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-literal-field-manufacture",
        path: "scripts/check-frontend-generations.sh",
        required_patterns: &[
            "name colon value comma empty finish trailing",
            "expression-parse: selected nuis/literal_field_step_v1",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-literal-field-differential",
        path: "scripts/check-token-hex-bootstrap.sh",
        required_patterns: &[
            "fixtures/literal_fields.ns",
            "reject_literal_fields",
            "literal_fields.ast.txt",
            "literal_fields.ll",
            "dump-ast dump-nir dump-yir bindings",
            "BA returned 47, skip returned 13 without evaluating fields",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-declaration-fields",
        path: "tools/nuisc/components/declaration_fields.ns",
        required_patterns: &[
            "fn declaration_field_step_v1(",
            "pub @packet_field action:",
            "declaration_field_step_v1(1, -3, 1) != 11",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-declaration-field-registration",
        path: "tools/nuisc/build.rs",
        required_patterns: &["nuis_fn_declaration_field_step_v1"],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-declaration-field-sites",
        path: "tools/nuisc/src/frontend/parser_items.rs",
        required_patterns: &[
            "let fields = self.parse_braced_declaration_fields()?",
            "parse_reference_declaration_fields(",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-declaration-field-adapter",
        path: "tools/nuisc/src/frontend/parser_declaration_fields.rs",
        required_patterns: &[
            "nuis_fn_declaration_field_step_v1(",
            "fn parse_declaration_fields(",
            "only_valid_declaration_replies_can_consume_a_prefix_or_close",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-declaration-field-tests",
        path: "tools/nuisc/src/frontend/parser_declaration_fields_tests.rs",
        required_patterns: &[
            "candidate_declaration_fields_match_the_seed_ast_error_and_cursor",
            "declaration_fields_preserve_prefixes_types_and_sibling_boundaries",
            "declaration_fields_leave_the_closer_and_do_not_recurse_per_field",
            "declaration_field_errors_do_not_swallow_incomplete_prefixes_or_types",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-declaration-field-manufacture",
        path: "scripts/check-frontend-generations.sh",
        required_patterns: &[
            "doc attribute pub name colon type comma empty finish trailing",
            "declaration-parse: selected nuis/declaration_field_step_v1",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-declaration-field-gate",
        path: "scripts/check-token-hex-bootstrap.sh",
        required_patterns: &[
            "scripts/bootstrap/declaration-fields.sh",
            "check_declaration_fields ",
            "declaration-parse: selected nuis/declaration_field_step_v1 type",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-declaration-field-differential",
        path: "scripts/bootstrap/declaration-fields.sh",
        required_patterns: &[
            "fixtures/declaration_fields.ns",
            "variant-fields.ns",
            "reject_declaration_fields",
            "declaration_field_step_v1 duplicate-pub",
            "declaration_fields.ll nuis.doc-index.json",
            "nested fields and named variant returned 55, 68 and 81",
            "check_imported_declaration_fields ",
            "imported record and payload returned 50, 66 and 84",
            "private access, construction and matching rejected",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-declaration-field-layout",
        path: "tools/nuisc/src/frontend/tests_frontend_core/visibility_const_destructure.rs",
        required_patterns: &[
            "imported_record_layout_is_complete_but_private_fields_stay_inaccessible",
            "NirEnumVariantKind::Struct(payload)",
            "NirVisibility::Private",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-type-lists",
        path: "tools/nuisc/components/type_lists.ns",
        required_patterns: &[
            "fn generic_parameter_step_v1(",
            "fn type_list_step_v1(",
            "Pair<A: First + Second, B>",
            "Idle(), Data(T, i64,), End(T)",
            "Pair<i64, (i64, i64,)>",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-type-list-registration",
        path: "tools/nuisc/build.rs",
        required_patterns: &["nuis_fn_generic_parameter_step_v1,nuis_fn_type_list_step_v1"],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-type-list-adapter",
        path: "tools/nuisc/src/frontend/parser_type_lists.rs",
        required_patterns: &[
            "nuis_fn_generic_parameter_step_v1(",
            "nuis_fn_type_list_step_v1(",
            "fn parse_generic_param_decl_list(",
            "self.parse_native_type_ref()",
            "native_parameter_and_type_actions_are_unique_and_fail_closed",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-type-list-oracle",
        path: "tools/nuisc/src/frontend/parser_types.rs",
        required_patterns: &[
            "self.parse_reference_type_list(TypeList::Tuple)?",
            "self.parse_reference_type_list(TypeList::Arguments)?",
            "self.parse_reference_type_ref()",
            "parse_reference_generic_param_decl_list(",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-type-list-probe",
        path: "tools/nuisc/src/frontend/parser_name_suffix.rs",
        required_patterns: &[
            "self.parse_type_list(TypeList::Arguments)",
            "Err(TypeParseError::Syntax(_)) => Phase::Failed",
            "self.cursor = checkpoint;",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-type-list-variants",
        path: "tools/nuisc/src/frontend/parser_enum_variants.rs",
        required_patterns: &["AstEnumVariantKind::Tuple(self.parse_type_list("],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-type-list-tests",
        path: "tools/nuisc/src/frontend/parser_type_lists_tests.rs",
        required_patterns: &[
            "candidate_type_lists_match_recursive_seed_ast_error_and_cursor",
            "nested_type_probes_commit_or_rewind_the_entire_suffix",
            "tuple_types_and_enum_payloads_preserve_zero_one_and_many_items",
            "parameter_bounds_and_nested_lists_keep_their_own_delimiters",
            "type_lists_iterate_across_wide_siblings",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-type-list-manufacture",
        path: "scripts/check-frontend-generations.sh",
        required_patterns: &[
            "scripts/bootstrap/type-lists.sh",
            "type_list_markers[@]",
            "missing type list action while manufacturing",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-type-list-gate",
        path: "scripts/check-token-hex-bootstrap.sh",
        required_patterns: &[
            "check_type_lists ",
            "type-parse: selected nuis/generic_parameter_step_v1 bound",
            "type-parse: selected nuis/type_list_step_v1 arguments type",
            "type-parse: selected nuis/type_list_step_v1 tuple finish",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-type-list-differential",
        path: "scripts/bootstrap/type-lists.sh",
        required_patterns: &[
            "name colon bound plus comma finish",
            "type comma finish empty trailing",
            "tuple-variants.ns",
            "check_type_list_diagnostics ",
            "check_list_program \"$1\" \"$2\" type_lists 58",
            "check_list_program \"$1\" \"$2\" tuple_types 34",
            "head<i64, Tuple<i64, i64>>(value)",
            "keep<Tuple<Pair<i64, i64>, Tuple<i64>>>(p)",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-signature-lists",
        path: "tools/nuisc/components/signature_lists.ns",
        required_patterns: &[
            "fn signature_step_v1(",
            "if token == end { return empty; }",
            "if end == 0 && token == 123 { return trailing; }",
            "where T: First + Second, U: Second,",
            "let pipe = ||",
            "|previous: i64, token: i64|",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-signature-registration",
        path: "tools/nuisc/build.rs",
        required_patterns: &["nuis_fn_signature_step_v1"],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-signature-adapter",
        path: "tools/nuisc/src/frontend/parser_signature_lists.rs",
        required_patterns: &[
            "nuis_fn_signature_step_v1(",
            "self.parse_signature_entries(Site::Predicates",
            "Type => emit(name.take(), self.parse_type_ref()?)?",
            "signature_actions_are_unique_and_reject_foreign_or_terminal_states",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-signature-oracle",
        path: "tools/nuisc/src/frontend/parser_types.rs",
        required_patterns: &[
            "parse_reference_where_predicate_list(",
            "parse_reference_param_list(",
            "let params = self.parse_param_list(')')?",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-signature-tests",
        path: "tools/nuisc/src/frontend/parser_signature_lists_tests.rs",
        required_patterns: &[
            "candidate_signatures_match_recursive_seed_ast_error_and_cursor",
            "where_clauses_keep_predicate_and_bound_order_at_every_site",
            "named_and_lambda_parameters_share_types_but_keep_their_closers",
            "signature_lists_leave_delimiters_for_their_owners",
            "wide_signatures_iterate_without_losing_sibling_state",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-signature-lambda-owner",
        path: "tools/nuisc/src/frontend/lambda_expansion_synth.rs",
        required_patterns: &[
            "generic_params: owner.generic_params.clone()",
            "where_bounds: owner.where_bounds.clone()",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-signature-lambda-isolation",
        path: "tools/nuisc/src/frontend/tests_higher_order/bounds.rs",
        required_patterns: &[
            "lifted_lambdas_keep_only_their_owners_generic_environment",
            "lambda_method_needs_the_receivers_own_where_bound",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-signature-manufacture",
        path: "scripts/check-frontend-generations.sh",
        required_patterns: &[
            "scripts/bootstrap/signature-lists.sh",
            "where_markers[@]",
            "function_param_markers[@]",
            "lambda_param_markers[@]",
            "missing signature action while manufacturing",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-signature-gate",
        path: "scripts/check-token-hex-bootstrap.sh",
        required_patterns: &["check_signature_lists ", "function_param_markers[@]"],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-signature-differential",
        path: "scripts/bootstrap/signature-lists.sh",
        required_patterns: &[
            "absent keyword name colon type plus comma finish trailing",
            "name colon type comma finish empty",
            "check_signature_diagnostics ",
            "where_clauses 48 61 74",
            "parameter_lists 48 57 66",
            "return impl.Combine.for.i64.combine(a, b)",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-type-reference",
        path: "tools/nuisc/components/type_reference.ns",
        required_patterns: &[
            "fn type_reference_step_v1(",
            "if previous == dot { return segment; }",
            "if token == 63 { return optional; }",
            "ref Step.Input<(i64, ref Node?,)>?",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-type-reference-registration",
        path: "tools/nuisc/build.rs",
        required_patterns: &["nuis_fn_type_reference_step_v1"],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-type-reference-adapter",
        path: "tools/nuisc/src/frontend/parser_type_reference.rs",
        required_patterns: &[
            "nuis_fn_type_reference_step_v1(",
            "self.parse_type_list(TypeList::Arguments)?",
            "self.parse_type_list(TypeList::Tuple)?",
            "TypeParseError::InvalidReferenceAction",
            "type_reference_replies_are_unique_and_terminal_actions_cannot_resume",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-type-reference-selection",
        path: "tools/nuisc/src/frontend/parser_types.rs",
        required_patterns: &[
            "let result = self.parse_native_type_ref();",
            "let result = self.parse_reference_type_ref();",
            "fn parse_reference_type_ref(",
            "invalid native type reference transition",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-type-reference-tests",
        path: "tools/nuisc/src/frontend/parser_type_reference_tests.rs",
        required_patterns: &[
            "modifiers_belong_to_their_own_type_at_every_depth",
            "only_a_leading_ref_and_one_outer_question_mark_are_modifiers",
            "missing_type_heads_and_path_segments_consume_exactly_the_offending_token",
            "type_probes_keep_the_type_suffix_separate_from_expression_try",
            "candidate_type_references_match_recursive_seed_ast_error_and_cursor",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-type-reference-manufacture",
        path: "scripts/check-frontend-generations.sh",
        required_patterns: &[
            "scripts/bootstrap/type-reference.sh",
            "type_reference_markers[@]",
            "missing type reference action while manufacturing",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-type-reference-gate",
        path: "scripts/check-token-hex-bootstrap.sh",
        required_patterns: &["check_type_references ", "$type_reference_marker ref"],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-type-reference-differential",
        path: "scripts/bootstrap/type-reference.sh",
        required_patterns: &[
            "ref name dot segment arguments tuple optional finish",
            "check_type_reference_diagnostics ",
            "type_reference 49 60 71",
            "type_reference_try 12 73 26",
            "load_value(head)",
            "fetch<ref Tuple<ref Node?, Packet.Item<Tuple<i64, i64>>>?>(nil, n)?",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-enum-variants",
        path: "tools/nuisc/components/enum_variants.ns",
        required_patterns: &[
            "fn enum_variant_step_v1(",
            "if token == 40 { return tuple; }",
            "if token == 123 { return named; }",
            "enum Form { Bare, Positional(), Named {} }",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-enum-variant-registration",
        path: "tools/nuisc/build.rs",
        required_patterns: &["nuis_fn_enum_variant_step_v1"],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-enum-variant-selection",
        path: "tools/nuisc/src/frontend/parser_items.rs",
        required_patterns: &[
            "let variants = self.parse_enum_variants()?",
            "fn parse_reference_enum_variants(",
            "self.parse_reference_type_list(",
            "let fields = self.parse_reference_declaration_fields()?",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-enum-variant-adapter",
        path: "tools/nuisc/src/frontend/parser_enum_variants.rs",
        required_patterns: &[
            "nuis_fn_enum_variant_step_v1(",
            "invalid native enum variant transition",
            "Unit => AstEnumVariantKind::Unit",
            "AstEnumVariantKind::Struct(self.parse_braced_declaration_fields()?)",
            "only_one_enum_reply_is_valid_and_terminal_actions_cannot_resume",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-enum-variant-tests",
        path: "tools/nuisc/src/frontend/parser_enum_variants_tests.rs",
        required_patterns: &[
            "enum_variants_keep_payload_forms_nested_types_and_docs_separate",
            "enum_variants_leave_the_closer_and_iterate_over_wide_lists",
            "enum_variant_errors_preserve_name_attribute_and_delimiter_precedence",
            "candidate_enum_variants_match_recursive_seed_ast_error_and_cursor",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-enum-variant-manufacture",
        path: "scripts/check-frontend-generations.sh",
        required_patterns: &[
            "scripts/bootstrap/enum-variants.sh",
            "enum_variant_markers[@]",
            "missing enum variant action while manufacturing",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-enum-variant-gate",
        path: "scripts/check-token-hex-bootstrap.sh",
        required_patterns: &["check_enum_variants ", "$enum_variant_marker unit"],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-enum-variant-differential",
        path: "scripts/bootstrap/enum-variants.sh",
        required_patterns: &[
            "doc attribute name unit tuple named comma empty finish trailing",
            "check_enum_variant_diagnostics ",
            "enum_variants 17 63 87",
            "variant Tuple()",
            "variant Named {",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-attribute-arguments",
        path: "tools/nuisc/components/attribute_arguments.ns",
        required_patterns: &[
            "fn attribute_argument_step_v1(",
            "if previous == label { return named; }",
            "if previous == 0 && token == 41 { return empty; }",
            "if token == -2 && following == 61 { return label; }",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-attribute-registration",
        path: "tools/nuisc/build.rs",
        required_patterns: &["(\"attribute_arguments\", \"nuis_fn_attribute_argument_step_v1\")"],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-attribute-selection",
        path: "tools/nuisc/src/frontend/parser_attributes.rs",
        required_patterns: &[
            "self.parse_attribute_arg_list()?",
            "fn parse_reference_attribute_arg_list(",
            "#[cfg(any(not(nuis_token_hex_native), test))]",
            "fn parse_attribute_value(",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-attribute-adapter",
        path: "tools/nuisc/src/frontend/parser_attribute_arguments.rs",
        required_patterns: &[
            "nuis_fn_attribute_argument_step_v1(",
            "invalid native attribute argument transition",
            "value: self.parse_attribute_value()?",
            "only_one_attribute_argument_reply_is_valid_and_closers_are_terminal",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-attribute-tests",
        path: "tools/nuisc/src/frontend/parser_attribute_arguments_tests.rs",
        required_patterns: &[
            "attribute_arguments_preserve_labels_values_and_adjacent_docs",
            "attribute_argument_errors_keep_the_value_or_closer_cursor",
            "wide_attribute_argument_lists_iterate_without_consuming_the_next_attribute",
            "candidate_attribute_arguments_match_seed_ast_error_and_cursor",
            "assert_eq!(cases, 12_000);",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-attribute-manufacture",
        path: "scripts/check-frontend-generations.sh",
        required_patterns: &[
            "scripts/bootstrap/attribute-arguments.sh",
            "attribute_argument_markers[@]",
            "missing attribute argument action while manufacturing",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-attribute-gate",
        path: "scripts/check-token-hex-bootstrap.sh",
        required_patterns: &[
            "scripts/bootstrap/attribute-arguments.sh",
            "check_attribute_arguments \"$1\" \"$2\"",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-attribute-differential",
        path: "scripts/bootstrap/attribute-arguments.sh",
        required_patterns: &[
            "label positional named comma empty finish",
            "check_attribute_argument_diagnostics ",
            "attribute_arguments 18 31 44",
            "attribute_arguments_shim.c",
            "score, sample",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-attribute-fixture",
        path: "scripts/bootstrap/fixtures/attribute_arguments.ns",
        required_patterns: &[
            "@export(name = \"nuis_attribute_score\")",
            "@noinline()",
            "@test(timeout_ms = 37, \"score, sample\", ignored, should_fail = false)",
            "clock_policy = \"bridge\"",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-match-arms",
        path: "tools/nuisc/components/match_arms.ns",
        required_patterns: &[
            "fn match_arm_step_v1(",
            "if previous == pattern && token == -2 { return guard; }",
            "let body: i64 = match match_arm_step_v1(",
            "match body {",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-match-registration",
        path: "tools/nuisc/build.rs",
        required_patterns: &["(\"match_arms\", \"nuis_fn_match_arm_step_v1\")"],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-match-selection",
        path: "tools/nuisc/src/frontend/parser_statements.rs",
        required_patterns: &[
            "self.parse_match_arms(allow_tail_expr_in_arm)?",
            "fn parse_reference_match_arms(",
            "#[cfg(any(not(nuis_token_hex_native), test))]",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-match-adapter",
        path: "tools/nuisc/src/frontend/parser_match_arms.rs",
        required_patterns: &[
            "nuis_fn_match_arm_step_v1(",
            "invalid native match arm transition",
            "guard: guard.take()",
            "native_arm_actions_cannot_resume_or_switch_block_grammar",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-match-tests",
        path: "tools/nuisc/src/frontend/parser_match_arms_tests.rs",
        required_patterns: &[
            "match_arms_keep_guards_local_and_leave_the_closing_brace",
            "statement_dump_preserves_guarded_and_unguarded_empty_arms_in_order",
            "match_arms_respect_the_callers_block_grammar_and_empty_lists",
            "malformed_match_arms_report_the_offending_reader_and_stop_at_the_same_token",
            "long_match_lists_keep_pattern_and_guard_state_per_arm",
            "candidate_match_arms_match_seed_ast_error_and_cursor",
            "assert_eq!(cases, 12_800);",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-match-manufacture",
        path: "scripts/check-frontend-generations.sh",
        required_patterns: &[
            "scripts/bootstrap/match-arms.sh",
            "match_arm_markers[@]",
            "missing match arm action while manufacturing",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-match-gate",
        path: "scripts/check-token-hex-bootstrap.sh",
        required_patterns: &[
            "scripts/bootstrap/match-arms.sh",
            "check_match_arms \"$1\" \"$2\"",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-match-differential",
        path: "scripts/bootstrap/match-arms.sh",
        required_patterns: &[
            "pattern guard arrow statement expression comma finish",
            "check_match_arm_diagnostics ",
            "match_arms 14 27 50",
            "arm 1..=3 if (bonus < 10) {}",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-match-fixture",
        path: "scripts/bootstrap/fixtures/match_arms.ns",
        required_patterns: &[
            "let bonus: i64 = match n",
            "2 => { match n { 2 => { 7 } _ => { 99 } } }",
            "1..=3 if bonus < 10 => {}",
            "return n * 10 + bonus;",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-match-fallthrough",
        path: "tools/nuisc/src/lowering/body_linear.rs",
        required_patterns: &[
            "can_join_scalar_returns(condition, tail, else_body, state, bindings)",
            "scalar_fallthrough_never_speculates_reads_calls_or_checked_arithmetic",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-match-patterns",
        path: "tools/nuisc/components/match_patterns.ns",
        required_patterns: &[
            "fn match_pattern_step_v1(",
            "fn match_alternative_v1(",
            "if token == 124 && next != 124",
            "if forbidden { return pending_error; }",
            "Packet { tag: 1 | 2, value: bound, ready: true }",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-pattern-registration",
        path: "tools/nuisc/build.rs",
        required_patterns: &["nuis_fn_match_pattern_step_v1,nuis_fn_match_alternative_v1"],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-pattern-reference",
        path: "tools/nuisc/src/frontend/parser_match_patterns.rs",
        required_patterns: &[
            "#[cfg(any(not(nuis_token_hex_native), test))]",
            "fn parse_reference_match_pattern(",
            "fn parse_reference_field_pattern(",
            "self.parse_reference_type_ref()?",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-pattern-adapter",
        path: "tools/nuisc/src/frontend/parser_match_pattern_native.rs",
        required_patterns: &[
            "self.parse_native_pattern(Position::Arm)",
            "self.parse_native_pattern(Position::Field)",
            "Alternative::More | Alternative::PendingError",
            "Alternative::Reject",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-pattern-protocol",
        path: "tools/nuisc/src/frontend/parser_match_pattern_steps.rs",
        required_patterns: &[
            "invalid native match pattern transition",
            "each_pattern_window_has_one_admissible_native_reply",
            "only_a_single_pipe_can_continue_a_live_alternative_list",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-pattern-variant-proof",
        path: "tools/nuisc/src/lowering/core_exprs_variants.rs",
        required_patterns: &[
            "constructed_variant(base, state, bindings)",
            "known_tag(head, state, bindings) == Some(false)",
            "fn skips_payload(",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-pattern-tests",
        path: "tools/nuisc/src/frontend/parser_match_patterns_tests.rs",
        required_patterns: &[
            "candidate_patterns_match_seed_ast_diagnostic_and_cursor",
            "conditional_let_callers_consume_one_pattern_and_own_their_diagnostics",
            "assert_eq!(cases, 16_384);",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-pattern-manufacture",
        path: "scripts/check-frontend-generations.sh",
        required_patterns: &[
            "match_pattern_markers[@]",
            "missing match pattern action while manufacturing",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-pattern-gate",
        path: "scripts/check-token-hex-bootstrap.sh",
        required_patterns: &[
            "scripts/bootstrap/match-patterns.sh",
            "check_match_patterns \"$1\" \"$2\"",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-pattern-differential",
        path: "scripts/bootstrap/match-patterns.sh",
        required_patterns: &[
            "check_match_pattern_diagnostics ",
            "match_patterns 24 25 43",
            "match_wildcards 21 42 88",
            "match_variants 41 42 43",
            "match_payloads 41 42 70",
            "match_single_field 41 42 9",
            "match_scope 63 68 73",
        ],
    },
];
