use super::{compiled_project, NirExpr, NirStmt, Path};

#[test]
fn compiles_net_session_recipe_project() {
    let project = Path::new("../../examples/projects/domains/net_session_recipe_demo");
    nuisc::pipeline::compile_project(project).expect("net session recipe project should compile");
}

#[test]
fn compiles_net_loop_control_recipe_project() {
    let project = Path::new("../../examples/projects/domains/net_loop_control_recipe_demo");
    nuisc::pipeline::compile_project(project)
        .expect("net loop control recipe project should compile");
}

#[test]
fn compiles_net_session_loop_control_recipe_project() {
    let project = Path::new("../../examples/projects/domains/net_session_loop_control_recipe_demo");
    nuisc::pipeline::compile_project(project)
        .expect("net session loop control recipe project should compile");
}

#[test]
fn compiles_net_http_session_loop_bridge_recipe_project() {
    let project =
        Path::new("../../examples/projects/domains/net_http_session_loop_bridge_recipe_demo");
    nuisc::pipeline::compile_project(project)
        .expect("net http session loop bridge recipe project should compile");
}

#[test]
fn lowers_net_session_recipe_project_with_expected_async_task_shape() {
    let artifacts = compiled_project("../../examples/projects/domains/net_session_recipe_demo");

    for function_name in [
        "consume_network_result",
        "plan_control",
        "plan_tx",
        "plan_rx",
        "plan_session",
    ] {
        let function = artifacts
            .nir
            .functions
            .iter()
            .find(|function| function.name == function_name)
            .unwrap_or_else(|| panic!("missing function `{function_name}`"));
        assert!(function.is_async, "`{function_name}` should remain async");
        assert!(matches!(
            function.return_type.as_ref().map(|ty| ty.render()),
            Some(rendered) if rendered == "i64"
        ));
    }

    let consume = artifacts
        .nir
        .functions
        .iter()
        .find(|function| function.name == "consume_network_result")
        .unwrap();
    assert_eq!(
        consume
            .body
            .iter()
            .filter(|stmt| matches!(stmt, NirStmt::If { .. }))
            .count(),
        3
    );
    assert!(matches!(
        consume.body.last(),
        Some(NirStmt::Return(Some(NirExpr::Int(0))))
    ));

    let capture = artifacts
        .nir
        .functions
        .iter()
        .find(|function| function.name == "capture_net_session_summary")
        .unwrap();
    assert!(matches!(
        capture.return_type.as_ref().map(|ty| ty.render()),
        Some(rendered) if rendered == "NetSessionSummary"
    ));
    assert!(capture.body.iter().any(|stmt| {
        matches!(
            stmt,
            NirStmt::Let {
                name,
                value: NirExpr::CpuTimeout { .. },
                ..
            } if name == "session_task"
        )
    }));
    assert!(capture.body.iter().any(|stmt| {
        matches!(
            stmt,
            NirStmt::Let {
                name,
                value: NirExpr::CpuJoinResult(_),
                ..
            } if name == "session_result"
        )
    }));

    let summarize = artifacts
        .nir
        .functions
        .iter()
        .find(|function| function.name == "summarize_net_session_recipe")
        .unwrap();
    assert!(matches!(
        summarize.return_type.as_ref().map(|ty| ty.render()),
        Some(rendered) if rendered == "i64"
    ));
    assert!(matches!(
        summarize.body.first(),
        Some(NirStmt::Let {
            name,
            value: NirExpr::Call { callee, .. },
            ..
        }) if name == "summary" && callee == "capture_net_session_summary"
    ));
}

fn has_branch_exit(stmts: &[NirStmt], exit: &NirStmt) -> bool {
    stmts.iter().any(|stmt| match stmt {
        NirStmt::If {
            then_body,
            else_body,
            ..
        } => has_branch_exit(then_body, exit) || has_branch_exit(else_body, exit),
        _ => stmt == exit,
    })
}

fn check_fold_loops(artifacts: &nuisc::pipeline::PipelineArtifacts, flow: &str, post_flow: &str) {
    use yir_core::Value;

    let module = &artifacts.yir;
    for (name, exit, action) in [
        (flow, NirStmt::Continue, "scoped_call_i64_carry"),
        (post_flow, NirStmt::Break, "scoped_call_i64_carries_break"),
    ] {
        let fold = artifacts
            .nir
            .functions
            .iter()
            .find(|f| f.name == name)
            .unwrap();
        assert!(
            fold.body.iter().any(|stmt| {
                matches!(stmt, NirStmt::While { body, .. } if has_branch_exit(body, &exit))
            }),
            "missing {exit:?} in {name}"
        );
        let function = module.functions.iter().find(|f| f.name == name).unwrap();
        let mut loops = module.nodes.iter().filter(|node| {
            node.op.module == "cpu"
                && node.op.instruction == "loop_while_i64_effect"
                && function.body_nodes.contains(&node.name)
        });
        let node = loops.next().expect("fold must contain a scoped loop");
        assert!(loops.next().is_none(), "extra loop in {name}");
        assert_eq!(node.op.args[3], "lt");
        assert_eq!(node.op.args[6], action);
    }

    // Execute just the two folds, without starting the network entrypoint.
    let registry = yir_verify::default_registry();
    let mut session =
        yir_exec::FunctionSession::new_rooted_budgeted(module, &registry, &[flow, post_flow], 4096)
            .unwrap();
    // The first fold skips step one and adds steps above three. The second
    // adds from step three, then breaks after the sum passes six.
    for (limit, sum, stopped) in [(0, 0, 0), (1, 0, 0), (3, 0, 3), (4, 4, 7), (7, 22, 7)] {
        for (name, expected) in [(flow, sum), (post_flow, stopped)] {
            let call = session
                .invoke_budgeted(name, vec![Value::Int(limit)], 4096)
                .unwrap();
            assert_eq!(call.value, Value::Int(expected), "{name}({limit})");
        }
    }
}

#[test]
fn lowers_net_loop_control_recipe_project_with_expected_loop_nodes() {
    let artifacts =
        compiled_project("../../examples/projects/domains/net_loop_control_recipe_demo");

    let flow = artifacts
        .nir
        .functions
        .iter()
        .find(|function| function.name == "fold_flow")
        .unwrap();
    assert!(matches!(
        flow.body.as_slice(),
        [
            NirStmt::Let { .. },
            NirStmt::Let { .. },
            NirStmt::While { .. },
            NirStmt::Return(Some(_))
        ]
    ));

    let post_flow = artifacts
        .nir
        .functions
        .iter()
        .find(|function| function.name == "fold_post_flow")
        .unwrap();
    assert!(matches!(
        post_flow.body.as_slice(),
        [
            NirStmt::Let { .. },
            NirStmt::Let { .. },
            NirStmt::While { .. },
            NirStmt::Return(Some(_))
        ]
    ));

    check_fold_loops(&artifacts, "fold_flow", "fold_post_flow");
}

#[test]
fn lowers_net_session_loop_control_recipe_project_with_expected_summary_and_loop_nodes() {
    let artifacts =
        compiled_project("../../examples/projects/domains/net_session_loop_control_recipe_demo");

    let capture = artifacts
        .nir
        .functions
        .iter()
        .find(|function| function.name == "capture_net_session_loop_control_summary")
        .unwrap();
    assert!(matches!(
        capture.return_type.as_ref().map(|ty| ty.render()),
        Some(rendered) if rendered == "NetSessionLoopControlSummary"
    ));
    assert!(capture.body.iter().any(|stmt| {
        matches!(
            stmt,
            NirStmt::Let {
                name,
                value: NirExpr::Call { callee, .. },
                ..
            } if name == "control_summary" && callee == "capture_net_control_session_summary"
        )
    }));
    assert!(capture.body.iter().any(|stmt| {
        matches!(
            stmt,
            NirStmt::Let {
                name,
                value: NirExpr::CpuJoin(_),
                ..
            } if name == "primary_value" || name == "secondary_value"
        )
    }));

    let summarize = artifacts
        .nir
        .functions
        .iter()
        .find(|function| function.name == "summarize_net_session_loop_control_recipe")
        .unwrap();
    assert!(matches!(
        summarize.body.first(),
        Some(NirStmt::Let {
            name,
            value: NirExpr::Call { callee, .. },
            ..
        }) if name == "summary" && callee == "capture_net_session_loop_control_summary"
    ));

    check_fold_loops(&artifacts, "fold_session_flow", "fold_session_post_flow");
}

#[test]
fn lowers_net_http_session_loop_bridge_recipe_project_with_expected_bridge_shape() {
    let artifacts = compiled_project(
        "../../examples/projects/domains/net_http_session_loop_bridge_recipe_demo",
    );

    let packet = artifacts
        .nir
        .functions
        .iter()
        .find(|function| function.name == "capture_net_session_loop_bridge_packet")
        .unwrap();
    assert!(matches!(
        packet.return_type.as_ref().map(|ty| ty.render()),
        Some(rendered)
            if rendered
                == "NetBridgePacket<NetBridgeCell<NetSessionLoopBridgeSummary>>"
    ));
    assert!(packet.body.iter().any(|stmt| {
        matches!(
            stmt,
            NirStmt::Let {
                name,
                value: NirExpr::Call { callee, .. },
                ..
            } if name == "http_session" && callee == "capture_net_http_client_session_summary"
        )
    }));
    assert!(packet.body.iter().any(|stmt| {
        matches!(
            stmt,
            NirStmt::Let {
                name,
                value: NirExpr::Call { callee, .. },
                ..
            } if name == "loop_window" && callee == "capture_loop_window"
        )
    }));

    let capture = artifacts
        .nir
        .functions
        .iter()
        .find(|function| function.name == "capture_net_session_loop_bridge_summary")
        .unwrap();
    assert!(matches!(
        capture.return_type.as_ref().map(|ty| ty.render()),
        Some(rendered)
            if rendered
                == "NetBridgeEnvelope<NetBridgePacket<NetBridgeCell<NetSessionLoopBridgeSummary>>>"
    ));
    assert!(capture.body.iter().any(|stmt| {
        matches!(
            stmt,
            NirStmt::Let {
                name,
                value: NirExpr::Call { callee, .. },
                ..
            } if name == "packet" && callee == "capture_net_session_loop_bridge_packet"
        )
    }));
    assert!(artifacts.nir.functions.iter().any(|function| {
        function.name.starts_with("wrap_bridge_cell__") && function.generic_params.is_empty()
    }));
    assert!(artifacts.nir.functions.iter().any(|function| {
        function.name.starts_with("wrap_bridge_packet__") && function.generic_params.is_empty()
    }));
    assert!(artifacts.nir.functions.iter().any(|function| {
        function.name.starts_with("wrap_bridge_envelope__") && function.generic_params.is_empty()
    }));
    assert!(artifacts.nir.functions.iter().any(|function| {
        function.name.starts_with("__hof_apply_bridge_packetized")
            && function.generic_params.is_empty()
    }));
    assert!(artifacts.nir.functions.iter().any(|function| {
        function
            .name
            .starts_with("__lambda_capture_net_session_loop_bridge_summary_")
            && function.generic_params.is_empty()
    }));

    let summarize = artifacts
        .nir
        .functions
        .iter()
        .find(|function| function.name == "summarize_net_http_session_loop_bridge_recipe")
        .unwrap();
    assert!(matches!(
        summarize.body.first(),
        Some(NirStmt::Let {
            name,
            value: NirExpr::Call { callee, .. },
            ..
        }) if name == "summary" && callee == "capture_net_session_loop_bridge_summary"
    ));

    check_fold_loops(&artifacts, "fold_bridge_flow", "fold_bridge_post_flow");
}
