use crate::dev_tensor_drift::DevTensorDriftCheckSpec;

pub(super) const CHECKS: &[DevTensorDriftCheckSpec] = &[
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-type-alias-heads-component",
        path: "tools/nuisc/components/type_alias_heads.ns",
        required_patterns: &[
            "fn type_alias_head_step_v1(previous: i64, atom: i64)",
            "if atom == kw_doc { return doc; }",
            "return unsupported_attribute;",
            "return generics;",
            "return predicates;",
            "if previous == equals { return target; }",
            "return missing_semicolon;",
            "type Phase<T: Step> where T: Valid = T;",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-type-alias-heads-registration",
        path: "tools/nuisc/build.rs",
        required_patterns: &[
            r#""type_alias_heads", "nuis_fn_type_alias_head_step_v1""#,
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-type-alias-heads-dispatch",
        path: "tools/nuisc/src/frontend/parser_items.rs",
        required_patterns: &[
            "} = self.parse_type_alias_head(&attributes)?;",
            "Ok(AstTypeAlias {",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-type-alias-heads-reference",
        path: "tools/nuisc/src/frontend/parser_type_alias_heads.rs",
        required_patterns: &[
            "self.ensure_doc_only_attributes(CONTEXT, attributes)?;",
            "self.parse_reference_generic_param_decl_list()?",
            "self.parse_reference_where_predicate_list()?",
            "let target = self.parse_reference_type_ref()?;",
            "self.expect_symbol(';')?;",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-type-alias-heads-adapter",
        path: "tools/nuisc/src/frontend/parser_type_alias_heads_native.rs",
        required_patterns: &[
            "nuis_fn_type_alias_head_step_v1(previous as i64, input.atom())",
            "let action = decode(previous, input, tag)?;",
            "Input::Attribute(remaining.next().map(|a| a.name.as_str()))",
            "Generics => generic_params = self.parse_generic_param_decl_list()?",
            "Predicates => where_bounds = self.parse_where_predicate_list()?",
            "Target => target = Some(self.parse_type_ref()?)",
            "UnsupportedAttribute => return Err(doc_only_attribute_error(CONTEXT))",
            "fn replies_cannot_skip_attributes_repeat_lists_or_finish_without_a_target()",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-type-alias-heads-tests",
        path: "tools/nuisc/src/frontend/parser_type_alias_heads_tests.rs",
        required_patterns: &[
            "fn alias_heads_keep_docs_bounds_and_the_unexpanded_target()",
            "fn alias_target_owns_nested_paths_tuples_and_one_optional_suffix()",
            "fn alias_errors_preserve_attribute_order_and_the_seed_cursor()",
            "fn candidate_alias_heads_match_seed_ast_diagnostic_and_cursor()",
            "assert_eq!(cases, 6288);",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-type-alias-heads-generation",
        path: "scripts/check-frontend-generations.sh",
        required_patterns: &[
            r#""${type_alias_head_markers[@]}""#,
            "missing type alias head decision while manufacturing",
            r#"check_declaration_artifacts type_alias_heads "$type_alias_head_marker" 25 41 57"#,
            "parser_type_alias_heads_tests::candidate_alias_heads_match_seed_ast_diagnostic_and_cursor",
            "parser_type_alias_heads_native::tests::replies_cannot_skip_attributes_repeat_lists_or_finish_without_a_target",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-type-alias-heads-showcase",
        path: "scripts/check-token-hex-bootstrap.sh",
        required_patterns: &[
            r#"check_type_alias_heads "$1" "$2""#,
            r#""${type_alias_head_core[@]}""#,
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-type-alias-heads-fixture",
        path: "scripts/bootstrap/fixtures/type_alias_heads.ns",
        required_patterns: &[
            r#"pub @doc("The comma in the tuple is not a predicate separator.")"#,
            "type Reading<T: Read, U> where T: Scale + Stable, U: Stable = Entry<(T, U,), T>;",
            "type Sample = Reading<i64, i64>;",
            "match reading.item {",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-type-alias-heads-gate",
        path: "scripts/bootstrap/type-alias-heads.sh",
        required_patterns: &[
            "check_type_alias_diagnostics",
            r#"compare_rejection "$1" "$2" "$5""#,
            r#"trace_rejected_pattern "$2" "$type_alias_head_marker $3""#,
            r#"check_list_program "$1" "$2" "$stem" 25 41 57 "${type_alias_head_markers[@]}""#,
            r#"check_frontend_dumps "$1" "$2" "$work/$stem.ns" "$stem" "${type_alias_head_markers[@]}""#,
            "type Sample = Reading<i64, i64>",
            "type Sample = Entry<Tuple<i64, i64>, i64>",
            "40 matching syntax diagnostics and 12 matching semantic errors",
        ],
    },
];
