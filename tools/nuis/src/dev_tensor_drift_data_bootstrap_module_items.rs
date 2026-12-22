use crate::dev_tensor_drift::DevTensorDriftCheckSpec;

pub(super) const CHECKS: &[DevTensorDriftCheckSpec] = &[
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-module-items-component",
        path: "tools/nuisc/components/module_items.ns",
        required_patterns: &[
            "fn module_item_step_v1(site: i64, prefix: i64, atom: i64)",
            "module_item_step_v1(1, BARE,",
            "return public_prefix;",
            "return leading_extern;",
            "return nested_module;",
            "return body_extern;",
            "return function;",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-module-items-registration",
        path: "tools/nuisc/build.rs",
        required_patterns: &[
            "\"module_items\", \"nuis_fn_module_item_step_v1\"",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-module-items-dispatch",
        path: "tools/nuisc/src/frontend/parser.rs",
        required_patterns: &[
            "fn reference_module_member(",
            "self.module_member(ModuleSite::Preamble)?",
            "match self.module_member(ModuleSite::Body)?",
            "ModuleMember::Impl => impls.push(self.parse_impl_def()?)",
            "ModuleMember::Function => functions.push(self.parse_function()?)",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-module-items-attributes",
        path: "tools/nuisc/src/frontend/parser_attributes.rs",
        required_patterns: &[
            "fn item_attribute_end(",
            "fn peek_item_keyword_after_attributes(",
            "fn parse_visibility_and_attribute_list(",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-module-items-extern",
        path: "tools/nuisc/src/frontend/parser_externs.rs",
        required_patterns: &[
            "fn parse_module_extern(",
            "only support `pub` before `extern`",
            "self.parse_extern_interface(visibility, abi)?",
            "self.parse_extern_function_with_abi(visibility, abi, None)?",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-module-items-adapter",
        path: "tools/nuisc/src/frontend/parser_module_items_native.rs",
        required_patterns: &[
            "packed_ascii::<1>(word)",
            "nuis_fn_module_item_step_v1(site as i64, prefix as i64, head.atom())",
            "decode(site, prefix, head, tag)?",
            "let mut index = self.cursor;",
            "Step::Select(member) => return Ok(member)",
            "replies_cannot_skip_prefixes_close_early_or_redirect_members",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-module-items-tests",
        path: "tools/nuisc/src/frontend/parser_module_items_tests.rs",
        required_patterns: &[
            "mixed_members_keep_metadata_visibility_and_abi",
            "preamble_and_body_end_at_their_own_boundaries",
            "rejected_prefixes_leave_the_diagnostic_at_the_original_token",
            "preview_does_not_consume_or_recurse_through_attributes",
            "candidate_module_items_match_seed_selection_ast_error_and_cursor",
            "assert_eq!(cases, 7_680)",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-module-items-generations",
        path: "scripts/check-frontend-generations.sh",
        required_patterns: &[
            "missing module member decision while manufacturing",
            "parser_module_items_tests::candidate_module_items_match_seed_selection_ast_error_and_cursor",
            "parser_module_items_native::tests::replies_cannot_skip_prefixes_close_early_or_redirect_members",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-module-items-showcase",
        path: "scripts/check-token-hex-bootstrap.sh",
        required_patterns: &[
            "check_module_items \"$1\" \"$2\"",
            "check_module_constants \"$1\" \"$2\"",
            "\"${module_item_showcase[@]}\"",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-module-items-fixture",
        path: "scripts/bootstrap/fixtures/module_items.ns",
        required_patterns: &[
            "@host_symbol(\"argv.count\")",
            "@host_symbol(\"stdout.write\")",
            "struct Sample",
            "pub enum Mode",
            "pub trait Combine",
            "impl Combine for i64",
            "pub const OFFSET",
            "type Input = Sample",
            "pub fn score<T: Combine>",
            "return score<i64>(input.value, bonus);",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-module-items-gate",
        path: "scripts/bootstrap/module-items.sh",
        required_patterns: &[
            "check_module_item_diagnostics",
            "check_frontend_dumps \"$1\" \"$2\" \"$work/$stem.ns\" \"$stem\"",
            "\"${module_item_markers[@]}\"",
            "expected=(52 63 74)",
            "nested-mod",
            "\"documented_item_count\":7,",
            "return impl.Combine.for.i64.combine(left, right)",
            "cmp \"$work/module.expected\" \"$dir/args.stdout\"",
            "check_list_program \"$1\" \"$2\" \"$stem\" 7 3 5",
            "then return keep(7)",
            "matching shadow, unknown and arity errors",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-module-constants-fixture",
        path: "scripts/bootstrap/fixtures/module_constants.ns",
        required_patterns: &[
            "const LIMIT: i64 = 7;",
            "fn parameter(LIMIT: i64)",
            "let LIMIT: i64 = keep(LIMIT) - n + 1;",
            "keep(keep(NEXT) + LIMIT)",
            "return keep(LIMIT);",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-module-constants-scope",
        path: "tools/nuisc/src/frontend/tests_consts_aliases.rs",
        required_patterns: &[
            "named_arguments_inline_visible_constants_without_exposing_private_ones",
            "module_constant_is_visible_before_local_binding_and_after_branch",
            "parameter_and_local_bindings_shadow_module_constants_in_value_position",
            "named_calls_check_arity_and_shadowing_before_argument_coercion",
        ],
    },
];
