use crate::dev_tensor_drift::DevTensorDriftCheckSpec;

pub(super) const CHECKS: &[DevTensorDriftCheckSpec] = &[
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-module-headers-component",
        path: "tools/nuisc/components/module_headers.ns",
        required_patterns: &[
            "fn module_header_step_v1(previous: i64, atom: i64)",
            "return use_keyword;",
            "return after_use_doc;",
            "return leading_extern;",
            "return trailing_doc;",
            "return missing_mod;",
            "return open_body;",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-module-headers-registration",
        path: "tools/nuisc/build.rs",
        required_patterns: &[
            "\"module_headers\", \"nuis_fn_module_header_step_v1\"",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-module-headers-dispatch",
        path: "tools/nuisc/src/frontend/parser.rs",
        required_patterns: &[
            "fn parse_reference_module_header(",
            "self.parse_module_header()?;",
            "modules.push(self.parse_module_item()?);",
            "self.expect_eof()?;",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-module-headers-adapter",
        path: "tools/nuisc/src/frontend/parser_module_headers_native.rs",
        required_patterns: &[
            "nuis_fn_module_header_step_v1(previous as i64, head.atom())",
            "decode(previous, head, tag)?",
            "self.module_member(ModuleSite::Preamble)?",
            "step(action, self.module_header_head(action)?)?",
            "uses.push(AstUse {",
            "self.parse_module_extern(&mut externs, &mut extern_interfaces)?",
            "replies_cannot_skip_imports_steal_docs_or_reenter_preview",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-module-headers-tests",
        path: "tools/nuisc/src/frontend/parser_module_headers_tests.rs",
        required_patterns: &[
            "header_preserves_import_order_docs_and_the_first_body_token",
            "adjacent_headers_have_independent_imports_and_preambles",
            "rejected_headers_consume_only_the_original_offending_token",
            "long_preambles_are_iterative_and_keep_source_order",
            "candidate_headers_match_seed_ast_diagnostic_and_cursor",
            "assert_eq!(cases, 3_840)",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-module-headers-generations",
        path: "scripts/check-frontend-generations.sh",
        required_patterns: &[
            "\"${module_header_core[@]}\"",
            "\"${module_header_seed[@]}\"",
            "missing module header decision while manufacturing",
            "parser_module_headers_tests::candidate_headers_match_seed_ast_diagnostic_and_cursor",
            "parser_module_headers_native::tests::replies_cannot_skip_imports_steal_docs_or_reenter_preview",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-module-headers-showcase",
        path: "scripts/check-token-hex-bootstrap.sh",
        required_patterns: &[
            "check_module_headers \"$1\" \"$2\"",
            "\"${module_header_imports[@]}\"",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-module-headers-device",
        path: "scripts/bootstrap/check-link-execution.sh",
        required_patterns: &[
            "for action in \"${module_header_imports[@]}\"; do",
            "reject_device_update \"$dir\" missing-semi",
            "reject_device_update \"$dir\" split-imports",
            "reject_device_update \"$dir\" duplicate",
            "cmp \"$dir/committed.nsb\" \"$dir/app.nsb\"",
            "cmp \"$work/0/image/app.nsb\" \"$dir/image/app.nsb\"",
            "\"$host\" --invoke-yir --nsb app.nsb",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-module-headers-fixture",
        path: "scripts/bootstrap/fixtures/module_headers.ns",
        required_patterns: &[
            "use data FabricPlane;",
            "use cpu CpuWorker;",
            "/// After imports.",
            "@host_symbol(\"argv.count\")",
            "@host_symbol(\"stdout.write\")",
            "/// After externs.",
            "mod cffi Main {",
            "return n * 10 + written;",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-module-headers-gate",
        path: "scripts/bootstrap/module-headers.sh",
        required_patterns: &[
            "check_module_header_diagnostics",
            "check_frontend_dumps \"$1\" \"$2\" \"$work/$stem.ns\" \"$stem\"",
            "\"${module_header_markers[@]}\"",
            "expected=(11 21 31)",
            "cmp \"$work/imports.expected\" \"$work/imports.observed\"",
            "[\"Before imports.\",\"After imports.\",\"After externs.\"]",
            "cmp \"$work/header.expected\" \"$dir/args.stdout\"",
        ],
    },
];
