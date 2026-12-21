use super::{compiled_project, NirExpr, NirStmt, Path};

#[test]
fn compiles_net_result_enum_recipe_project() {
    let project = Path::new("../../examples/projects/domains/net_result_enum_recipe_demo");
    nuisc::pipeline::compile_project(project).expect("net result enum project should compile");
}

#[test]
fn compiles_httpish_client_session_packet_recipe_project() {
    let project =
        Path::new("../../examples/projects/domains/net_httpish_client_session_packet_recipe_demo");
    nuisc::pipeline::compile_project(project)
        .expect("httpish client session packet project should compile");
}

#[test]
fn compiles_httpish_service_session_packet_recipe_project() {
    let project =
        Path::new("../../examples/projects/domains/net_httpish_service_session_packet_recipe_demo");
    nuisc::pipeline::compile_project(project)
        .expect("httpish service session packet project should compile");
}

#[test]
fn compiles_httpish_header_session_recipe_project() {
    let project =
        Path::new("../../examples/projects/domains/net_httpish_header_session_recipe_demo");
    nuisc::pipeline::compile_project(project)
        .expect("httpish header session project should compile");
}

#[test]
fn compiles_httpish_header_service_session_recipe_project() {
    let project =
        Path::new("../../examples/projects/domains/net_httpish_header_service_session_recipe_demo");
    nuisc::pipeline::compile_project(project)
        .expect("httpish header service session project should compile");
}

#[test]
fn compiles_httpish_exchange_contract_project() {
    let project = Path::new("../../examples/projects/domains/net_httpish_exchange_contract_demo");
    nuisc::pipeline::compile_project(project)
        .expect("httpish exchange contract project should compile");
}

#[test]
fn compiles_httpish_exchange_contract_service_project() {
    let project =
        Path::new("../../examples/projects/domains/net_httpish_exchange_contract_service_demo");
    nuisc::pipeline::compile_project(project)
        .expect("httpish exchange contract service project should compile");
}

#[test]
fn compiles_httpish_exchange_blocks_project() {
    let project = Path::new("../../examples/projects/domains/net_httpish_exchange_blocks_demo");
    nuisc::pipeline::compile_project(project)
        .expect("httpish exchange blocks project should compile");
}

#[test]
fn compiles_httpish_exchange_blocks_service_project() {
    let project =
        Path::new("../../examples/projects/domains/net_httpish_exchange_blocks_service_demo");
    nuisc::pipeline::compile_project(project)
        .expect("httpish exchange blocks service project should compile");
}

#[test]
fn lowers_httpish_client_session_packet_recipe_project_with_expected_packet_shape() {
    let artifacts = compiled_project(
        "../../examples/projects/domains/net_httpish_client_session_packet_recipe_demo",
    );

    let capture = artifacts
        .nir
        .functions
        .iter()
        .find(|function| function.name == "capture_net_httpish_client_session_packet_summary")
        .unwrap();
    assert!(matches!(
        capture.return_type.as_ref().map(|ty| ty.render()),
        Some(rendered) if rendered == "NetHttpishClientSessionPacketSummary"
    ));
    for (name, callee) in [
        ("request_plan", "build_request_plan"),
        ("primary_result", "run_primary_fetch"),
        ("fallback_result", "run_fallback_fetch"),
        ("packet", "stage_response_packet"),
    ] {
        assert!(capture.body.iter().any(|stmt| {
            matches!(
                stmt,
                NirStmt::Let {
                    name: stmt_name,
                    value: NirExpr::Call { callee: stmt_callee, .. },
                    ..
                } if stmt_name == name && stmt_callee == callee
            )
        }));
    }
    for field_name in ["status_code", "body_code", "staged_total", "packet_value"] {
        assert!(capture.body.iter().any(|stmt| {
            matches!(
                stmt,
                NirStmt::Return(Some(NirExpr::StructLiteral { fields, .. }))
                    if fields.iter().any(|(field, _)| field == field_name)
            )
        }));
    }

    let stage = artifacts
        .nir
        .functions
        .iter()
        .find(|function| function.name == "stage_response_packet")
        .unwrap();
    assert!(matches!(
        stage.return_type.as_ref().map(|ty| ty.render()),
        Some(rendered) if rendered == "NetHttpishResponsePacket"
    ));
    assert!(stage.body.iter().any(|stmt| {
        matches!(
            stmt,
            NirStmt::Return(Some(NirExpr::StructLiteral { fields, .. }))
                if fields.iter().any(|(field, _)| field == "staged_total")
        )
    }));

    let summarize = artifacts
        .nir
        .functions
        .iter()
        .find(|function| function.name == "summarize_net_httpish_client_session_packet_recipe")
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
        }) if name == "summary"
            && callee == "capture_net_httpish_client_session_packet_summary"
    ));
}

#[test]
fn lowers_httpish_service_session_packet_recipe_project_with_expected_packet_shape() {
    let artifacts = compiled_project(
        "../../examples/projects/domains/net_httpish_service_session_packet_recipe_demo",
    );

    let capture = artifacts
        .nir
        .functions
        .iter()
        .find(|function| function.name == "capture_net_httpish_service_session_packet_summary")
        .unwrap();
    assert!(matches!(
        capture.return_type.as_ref().map(|ty| ty.render()),
        Some(rendered) if rendered == "NetHttpishServiceSessionPacketSummary"
    ));
    for (name, callee) in [
        ("accept_plan", "build_accept_plan"),
        ("primary_result", "run_primary_recv"),
        ("fallback_result", "run_fallback_recv"),
        ("packet", "stage_service_packet"),
    ] {
        assert!(capture.body.iter().any(|stmt| {
            matches!(
                stmt,
                NirStmt::Let {
                    name: stmt_name,
                    value: NirExpr::Call { callee: stmt_callee, .. },
                    ..
                } if stmt_name == name && stmt_callee == callee
            )
        }));
    }
    for field_name in ["status_code", "body_code", "staged_total", "packet_value"] {
        assert!(capture.body.iter().any(|stmt| {
            matches!(
                stmt,
                NirStmt::Return(Some(NirExpr::StructLiteral { fields, .. }))
                    if fields.iter().any(|(field, _)| field == field_name)
            )
        }));
    }

    let stage = artifacts
        .nir
        .functions
        .iter()
        .find(|function| function.name == "stage_service_packet")
        .unwrap();
    assert!(matches!(
        stage.return_type.as_ref().map(|ty| ty.render()),
        Some(rendered) if rendered == "NetHttpishServicePacket"
    ));
    assert!(stage.body.iter().any(|stmt| {
        matches!(
            stmt,
            NirStmt::Return(Some(NirExpr::StructLiteral { fields, .. }))
                if fields.iter().any(|(field, _)| field == "staged_total")
        )
    }));

    let summarize = artifacts
        .nir
        .functions
        .iter()
        .find(|function| function.name == "summarize_net_httpish_service_session_packet_recipe")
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
        }) if name == "summary"
            && callee == "capture_net_httpish_service_session_packet_summary"
    ));
}

#[test]
fn lowers_httpish_header_session_recipe_project_with_expected_session_packet_shape() {
    let artifacts =
        compiled_project("../../examples/projects/domains/net_httpish_header_session_recipe_demo");

    let packet = artifacts
        .nir
        .functions
        .iter()
        .find(|function| function.name == "stage_header_session_packet")
        .unwrap();
    assert!(matches!(
        packet.return_type.as_ref().map(|ty| ty.render()),
        Some(rendered) if rendered == "NetHttpishHeaderSessionPacket"
    ));
    assert!(packet.body.iter().any(|stmt| {
        matches!(
            stmt,
            NirStmt::Let {
                name,
                value: NirExpr::AllocBuffer { .. },
                ..
            } if name == "scratch"
        )
    }));
    assert!(packet
        .body
        .iter()
        .any(|stmt| { matches!(stmt, NirStmt::Expr(NirExpr::StoreAt { .. })) }));
    assert!(packet.body.iter().any(|stmt| {
        matches!(
            stmt,
            NirStmt::Let {
                name,
                value: NirExpr::LoadAt { .. },
                ..
            } if name == "staged_status"
                || name == "staged_request_header"
                || name == "staged_response_header"
                || name == "staged_body"
                || name == "staged_retry"
        )
    }));
    assert!(packet
        .body
        .iter()
        .any(|stmt| matches!(stmt, NirStmt::Expr(NirExpr::Free(_)))));

    let capture = artifacts
        .nir
        .functions
        .iter()
        .find(|function| function.name == "capture_net_httpish_header_session_summary")
        .unwrap();
    assert!(matches!(
        capture.return_type.as_ref().map(|ty| ty.render()),
        Some(rendered) if rendered == "NetHttpishHeaderSessionSummary"
    ));
    for (name, callee) in [
        ("request_plan", "build_request_plan"),
        ("request_headers", "build_request_headers"),
        ("send_result", "send_session_headers"),
        ("status_result", "recv_session_status"),
        ("recv_result", "recv_session_body"),
        ("packet", "stage_header_session_packet"),
    ] {
        assert!(capture.body.iter().any(|stmt| {
            matches!(
                stmt,
                NirStmt::Let {
                    name: stmt_name,
                    value: NirExpr::Call { callee: stmt_callee, .. },
                    ..
                } if stmt_name == name && stmt_callee == callee
            )
        }));
    }

    let summarize = artifacts
        .nir
        .functions
        .iter()
        .find(|function| function.name == "summarize_net_httpish_header_session_recipe")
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
        }) if name == "summary" && callee == "capture_net_httpish_header_session_summary"
    ));
}
