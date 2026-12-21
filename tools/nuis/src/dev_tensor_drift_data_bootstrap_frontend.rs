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
            "type_lists 58",
            "tuple_types 34",
            "for stage in ast nir",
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
];
