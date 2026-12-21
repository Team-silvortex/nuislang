use super::{compiled_project, NirExpr, NirStmt, Path};

#[test]
fn compiles_http_client_lane_recipe_project() {
    let project = Path::new("../../examples/projects/domains/net_http_client_lane_recipe_demo");
    nuisc::pipeline::compile_project(project).expect("http client lane project should compile");
}

#[test]
fn compiles_http_service_lane_recipe_project() {
    let project = Path::new("../../examples/projects/domains/net_http_service_lane_recipe_demo");
    nuisc::pipeline::compile_project(project).expect("http service lane project should compile");
}

#[test]
fn lowers_http_client_lane_recipe_project_with_expected_client_lane_shape() {
    let artifacts =
        compiled_project("../../examples/projects/domains/net_http_client_lane_recipe_demo");

    let capture = artifacts
        .nir
        .functions
        .iter()
        .find(|function| function.name == "capture_net_http_client_lane_summary")
        .unwrap();
    assert!(matches!(
        capture.return_type.as_ref().map(|ty| ty.render()),
        Some(rendered) if rendered == "NetHttpClientLaneSummary"
    ));
    for (name, callee) in [
        ("open_handle", "host_network_open_tcp_stream"),
        ("close_value", "host_network_close_owned"),
    ] {
        assert!(capture.body.iter().any(|stmt| {
            matches!(
                stmt,
                NirStmt::Let {
                    name: stmt_name,
                    value: NirExpr::CpuExternCall { callee: stmt_callee, .. },
                    ..
                } if stmt_name == name && stmt_callee == callee
            )
        }));
    }
    for name in ["send_result", "status_result", "recv_result"] {
        assert!(capture.body.iter().any(|stmt| {
            matches!(
                stmt,
                NirStmt::Let {
                    name: stmt_name,
                    value: NirExpr::NetworkResult { .. },
                    ..
                } if stmt_name == name
            )
        }));
    }
    for (name, callee) in [
        ("status_code", "StdNetContracts.result_value"),
        ("send_value", "StdNetContracts.result_value"),
        ("recv_value", "StdNetContracts.result_value"),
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
    assert!(capture.body.iter().any(|stmt| matches!(
        stmt,
        NirStmt::Return(Some(NirExpr::StructLiteral { fields, .. }))
            if ["send_ready", "recv_ready", "lane_value"]
                .iter()
                .all(|field_name| fields.iter().any(|(field, _)| field == field_name))
                && fields.iter().any(|(field, value)| field == "lane_value"
                    && matches!(
                        value,
                        NirExpr::Call { callee, .. }
                            if callee == "StdNetContracts.http_client_lane_total"
                    ))
    )));

    let summarize = artifacts
        .nir
        .functions
        .iter()
        .find(|function| function.name == "summarize_net_http_client_lane_recipe")
        .unwrap();
    assert!(matches!(
        summarize.body.first(),
        Some(NirStmt::Let {
            name,
            value: NirExpr::Call { callee, .. },
            ..
        }) if name == "summary" && callee == "capture_net_http_client_lane_summary"
    ));
}

#[test]
fn lowers_http_service_lane_recipe_project_with_expected_service_lane_shape() {
    let artifacts =
        compiled_project("../../examples/projects/domains/net_http_service_lane_recipe_demo");

    let capture = artifacts
        .nir
        .functions
        .iter()
        .find(|function| function.name == "capture_net_http_service_lane_summary")
        .unwrap();
    assert!(matches!(
        capture.return_type.as_ref().map(|ty| ty.render()),
        Some(rendered) if rendered == "NetHttpServiceLaneSummary"
    ));
    for (name, callee) in [
        ("listener_handle", "host_network_open_tcp_listener"),
        ("accepted_close_value", "host_network_close_owned"),
        ("listener_close_value", "host_network_close_owned"),
    ] {
        assert!(capture.body.iter().any(|stmt| {
            matches!(
                stmt,
                NirStmt::Let {
                    name: stmt_name,
                    value: NirExpr::CpuExternCall { callee: stmt_callee, .. },
                    ..
                } if stmt_name == name && stmt_callee == callee
            )
        }));
    }
    for name in ["accept_result", "recv_result", "send_result"] {
        assert!(capture.body.iter().any(|stmt| {
            matches!(
                stmt,
                NirStmt::Let {
                    name: stmt_name,
                    value: NirExpr::NetworkResult { .. },
                    ..
                } if stmt_name == name
            )
        }));
    }
    assert!(capture.body.iter().any(|stmt| {
        matches!(
            stmt,
            NirStmt::Let {
                name,
                value: NirExpr::Call { callee, .. },
                ..
            } if name == "accepted_handle" && callee == "encode_value"
        )
    }));
    for field_name in ["accept_ready", "recv_ready", "send_ready"] {
        assert!(capture.body.iter().any(|stmt| {
            matches!(
                stmt,
                NirStmt::Return(Some(NirExpr::StructLiteral { fields, .. }))
                    if fields.iter().any(|(field, _)| field == field_name)
            )
        }));
    }

    let summarize = artifacts
        .nir
        .functions
        .iter()
        .find(|function| function.name == "summarize_net_http_service_lane_recipe")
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
        }) if name == "summary" && callee == "capture_net_http_service_lane_summary"
    ));
}
