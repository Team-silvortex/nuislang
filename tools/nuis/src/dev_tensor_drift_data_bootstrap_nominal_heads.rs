use crate::dev_tensor_drift::DevTensorDriftCheckSpec;

pub(super) const CHECKS: &[DevTensorDriftCheckSpec] = &[
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-nominal-heads-component",
        path: "tools/nuisc/components/nominal_heads.ns",
        required_patterns: &[
            "fn nominal_head_step_v1(kind: i64, previous: i64, atom: i64)",
            "return generics;",
            "return predicates;",
            "return fields;",
            "return variants;",
            "return missing_keyword;",
            "return missing_name;",
            "return missing_body;",
            "struct Probe<T> where T: Step,",
            "enum Reply<T> where T: Step",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-nominal-heads-registration",
        path: "tools/nuisc/build.rs",
        required_patterns: &[
            r#""nominal_heads", "nuis_fn_nominal_head_step_v1""#,
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-nominal-heads-dispatch",
        path: "tools/nuisc/src/frontend/parser_items.rs",
        required_patterns: &[
            "self.parse_nominal_head(NominalKind::Struct)?;",
            "self.parse_nominal_head(NominalKind::Enum)?;",
            "let fields = self.parse_braced_declaration_fields()?;",
            "let variants = self.parse_enum_variants()?;",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-nominal-heads-reference",
        path: "tools/nuisc/src/frontend/parser_nominal_heads.rs",
        required_patterns: &[
            "#[cfg(any(not(nuis_token_hex_native), test))]",
            "fn parse_reference_nominal_head(",
            "self.parse_reference_generic_param_decl_list()?",
            "self.parse_reference_where_predicate_list()?",
            "if !self.peek_symbol('{')",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-nominal-heads-adapter",
        path: "tools/nuisc/src/frontend/parser_nominal_heads_native.rs",
        required_patterns: &[
            "nuis_fn_nominal_head_step_v1(kind as i64, previous as i64, atom(token))",
            "decode(kind, previous, token, tag)?",
            "action = step(kind, action, self.tokens.get(self.cursor))?;",
            "Generics => generic_params = self.parse_generic_param_decl_list()?",
            "Predicates => where_bounds = self.parse_where_predicate_list()?",
            "Fields | Variants =>",
            "replies_cannot_repeat_lists_or_cross_body_readers",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-nominal-heads-tests",
        path: "tools/nuisc/src/frontend/parser_nominal_heads_tests.rs",
        required_patterns: &[
            "nominal_heads_leave_the_brace_to_the_selected_body",
            "adjacent_nominal_declarations_keep_attributes_bounds_and_payloads",
            "rejected_nominal_heads_consume_only_the_offending_token",
            "candidate_nominal_heads_match_seed_ast_diagnostic_and_cursor",
            "assert_eq!(cases, 4992)",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-nominal-heads-generation",
        path: "scripts/check-frontend-generations.sh",
        required_patterns: &[
            r#""${nominal_head_markers[@]}""#,
            "missing nominal head decision while manufacturing",
            r#"check_declaration_artifacts nominal_heads "$nominal_head_marker" 13 25 39"#,
            "parser_nominal_heads_tests::candidate_nominal_heads_match_seed_ast_diagnostic_and_cursor",
            "parser_nominal_heads_native::tests::replies_cannot_repeat_lists_or_cross_body_readers",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-nominal-heads-showcase",
        path: "scripts/check-token-hex-bootstrap.sh",
        required_patterns: &[
            r#"check_nominal_heads "$1" "$2""#,
            r#""${nominal_head_core[@]}""#,
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-nominal-heads-fixture",
        path: "scripts/bootstrap/fixtures/nominal_heads.ns",
        required_patterns: &[
            "struct Input<T: Sample, U> where T: Scale + Offset, U: Offset,",
            "pub enum Change<T: Sample + Scale> where T: Offset",
            "Change.Add(x) =>",
            "Change.Multiply { delta: d, factor: f } =>",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-nominal-heads-gate",
        path: "scripts/bootstrap/nominal-heads.sh",
        required_patterns: &[
            "check_nominal_head_diagnostics",
            "check_nominal_bounds",
            r#"compare_rejection "$seed" "$candidate""#,
            r#"trace_rejected_pattern "$candidate" "${markers[@]}""#,
            r#"check_list_program "$1" "$2" "$stem" 13 25 39 "${nominal_head_markers[@]}""#,
            r#"check_frontend_dumps "$1" "$2" "$work/$stem.ns" "$stem" "${nominal_head_markers[@]}""#,
            "pub struct Change.Multiply<T: Sample + Scale> where T: Offset",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-declaration-artifacts",
        path: "scripts/bootstrap/declaration-artifacts.sh",
        required_patterns: &[
            "check_declaration_artifacts()",
            "local -a lanes=(stage0 gen1 gen2)",
            r#"mv "$dir/build" "$dir/retired""#,
            r#""$reader" verify-build-manifest app/nuis.build.manifest.toml"#,
            r#"cmp "$original/$stem" "$binary" || return 1"#,
            r#"declaration_artifact_exit "$binary" 0"#,
            r#"declaration_artifact_exit "$binary" "$6" x y"#,
        ],
    },
];
