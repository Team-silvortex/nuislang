use crate::dev_tensor_drift::DevTensorDriftCheckSpec;

pub(super) const CHECKS: &[DevTensorDriftCheckSpec] = &[
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-link-component",
        path: "tools/nuisc/components/link_statements.ns",
        required_patterns: &[
            "fn link_statement_step_v1(",
            "return annotation;",
            "return send;",
            "return receive;",
            "return mark;",
            "return missing_direction;",
            "return missing_semicolon;",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-link-registration",
        path: "tools/nuisc/build.rs",
        required_patterns: &["\"link_statements\", \"nuis_fn_link_statement_step_v1\""],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-link-entry",
        path: "tools/nuisc/src/frontend/parser_statements.rs",
        required_patterns: &[
            "if let Some(stmt) = self.parse_link_stmt()?",
            "fn parse_reference_link_stmt(",
            "fn link_binding(",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-link-adapter",
        path: "tools/nuisc/src/frontend/parser_link_statements_native.rs",
        required_patterns: &[
            "nuis_fn_link_statement_step_v1(",
            "invalid native link statement transition",
            "self.link_step(Some(Annotation))?",
            "self.link_step(Some(direction))?",
            "replies_cannot_change_direction_or_skip_a_boundary",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-link-differential",
        path: "tools/nuisc/src/frontend/parser_link_statements_tests.rs",
        required_patterns: &[
            "link_roundtrip_is_the_same_tree_as_explicit_data_calls",
            "link_errors_consume_bad_delimiters_but_not_unknown_directions",
            "candidate_links_match_seed_at_each_statement_boundary",
            "assert_eq!(cases, 34_560);",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-link-manufacture",
        path: "scripts/check-frontend-generations.sh",
        required_patterns: &[
            "link_markers[@]",
            "missing link action while manufacturing",
            "parser_link_statements_tests::candidate_links_match_seed_at_each_statement_boundary",
            "scripts/bootstrap/check-link-execution.sh",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-link-gate",
        path: "scripts/check-token-hex-bootstrap.sh",
        required_patterns: &[
            "check_link_statements \"$1\" \"$2\"",
            "\"$link_marker marker\" \"$link_marker finish\"",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-link-diagnostics",
        path: "scripts/bootstrap/link-statements.sh",
        required_patterns: &[
            "$link_marker missing-equal",
            "$link_marker missing-direction",
            "$link_marker missing-semicolon",
            "check_frontend_dumps \"$seed\" \"$candidate\" \"$src\" link",
            "link-seed.nir",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-frontend-dumps",
        path: "scripts/bootstrap/standalone.sh",
        required_patterns: &[
            "check_frontend_dumps()",
            "for stage in ast nir yir",
            "check_no_unselected_readers \"$log\"",
            "cmp \"$work/$stem-seed.$stage\" \"$work/$stem-candidate.$stage\"",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-link-fixture",
        path: "scripts/bootstrap/fixtures/link_roundtrip.ns",
        required_patterns: &[
            "link start: Marker = marker",
            "link pipe: Pipe<i64> = output 3 + 4 * 5;",
            "link value = input pipe;",
            "link next = marker",
            "link out = output (value + 2) * 2;",
            "link result: i64 = input out;",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-link-execution",
        path: "scripts/bootstrap/check-link-execution.sh",
        required_patterns: &[
            "check_graph \"$dir\" link_roundtrip",
            "\"$runner\" \"$dir/$stem.yir\"",
            "data.input_pipe 50",
            "cpu.print 51",
            "cmp \"$work/0/image/app.nsb\"",
            "--invoke-yir --nsb app.nsb",
            "for input in 0 6 -2",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-link-device",
        path: "examples/device_chain.ns",
        required_patterns: &[
            "link uplink: Pipe<i64> = output coefficient;",
            "link returned: i64 = input downlink;",
            "link adjusted = input final_pipe;",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-link-packet",
        path: "examples/projects/domains/ns_nova_packet_storage/main.ns",
        required_patterns: &[
            "link pipe: Pipe<Window<TintPacket>> = output window;",
            "link received: Window<TintPacket> = input pipe;",
            "link downlink: Pipe<Window<Frame>> = output frame;",
            "link host_frame: Window<Frame> = input downlink;",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "bootstrap-seeded-link-profile",
        path: "examples/projects/domains/ns_nova_image_showcase/fabric_plane.ns",
        required_patterns: &[
            "link cpu_to_shader: Marker<CpuToShader> = marker",
            "link shader_to_cpu: Marker<ShaderToCpu> = marker",
        ],
    },
];
