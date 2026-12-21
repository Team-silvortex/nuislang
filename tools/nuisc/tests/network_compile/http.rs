use super::{compiled_project, stmt_contains_host_callee, NirExpr, NirStmt, Path};

#[test]
fn compiles_httpish_protocol_recipe_project() {
    let project = Path::new("../../examples/projects/domains/net_httpish_protocol_recipe_demo");
    nuisc::pipeline::compile_project(project).expect("httpish protocol project should compile");
}

#[test]
fn compiles_http_request_recipe_project() {
    let project = Path::new("../../examples/projects/domains/net_http_request_recipe_demo");
    nuisc::pipeline::compile_project(project).expect("http request project should compile");
}

#[test]
fn compiles_http_response_recipe_project() {
    let project = Path::new("../../examples/projects/domains/net_http_response_recipe_demo");
    nuisc::pipeline::compile_project(project).expect("http response project should compile");
}

#[test]
fn compiles_http_client_exchange_recipe_project() {
    let project = Path::new("../../examples/projects/domains/net_http_client_exchange_recipe_demo");
    nuisc::pipeline::compile_project(project).expect("http client exchange project should compile");
}

#[test]
fn compiles_http_client_get_recipe_project() {
    let project = Path::new("../../examples/projects/domains/net_http_client_get_recipe_demo");
    nuisc::pipeline::compile_project(project).expect("http client get project should compile");
}

#[test]
fn compiles_http_client_post_recipe_project() {
    let project = Path::new("../../examples/projects/domains/net_http_client_post_recipe_demo");
    nuisc::pipeline::compile_project(project).expect("http client post project should compile");
}

#[test]
fn lowers_http_client_exchange_recipe_project_with_expected_summary_shape() {
    let artifacts =
        compiled_project("../../examples/projects/domains/net_http_client_exchange_recipe_demo");

    let capture = artifacts
        .nir
        .functions
        .iter()
        .find(|function| function.name == "capture_net_http_client_exchange_summary")
        .unwrap();
    assert!(matches!(
        capture.return_type.as_ref().map(|ty| ty.render()),
        Some(rendered) if rendered == "NetHttpClientExchangeSummary"
    ));

    let summarize = artifacts
        .nir
        .functions
        .iter()
        .find(|function| function.name == "summarize_net_http_client_exchange_recipe")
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
        }) if name == "summary" && callee == "capture_net_http_client_exchange_summary"
    ));
}

#[test]
fn lowers_http_client_get_recipe_project_with_expected_print_shape() {
    let artifacts =
        compiled_project("../../examples/projects/domains/net_http_client_get_recipe_demo");

    let print_display = artifacts
        .nir
        .functions
        .iter()
        .find(|function| function.name == "print_net_http_client_get_recipe")
        .unwrap();
    assert!(print_display
        .body
        .iter()
        .any(|stmt| stmt_contains_host_callee(stmt, "host_parse_http_request_summary")));
    assert!(print_display
        .body
        .iter()
        .any(|stmt| stmt_contains_host_callee(stmt, "host_parse_http_response_summary")));
    let print_count = print_display
        .body
        .iter()
        .filter(|stmt| matches!(stmt, NirStmt::Print(_)))
        .count();
    assert!(print_count >= 4);
}

#[test]
fn lowers_http_client_post_recipe_project_with_expected_print_shape() {
    let artifacts =
        compiled_project("../../examples/projects/domains/net_http_client_post_recipe_demo");

    let print_display = artifacts
        .nir
        .functions
        .iter()
        .find(|function| function.name == "print_net_http_client_post_recipe")
        .unwrap();
    assert!(print_display
        .body
        .iter()
        .any(|stmt| stmt_contains_host_callee(stmt, "host_parse_http_request_summary")));
    assert!(print_display
        .body
        .iter()
        .any(|stmt| stmt_contains_host_callee(stmt, "host_parse_http_response_summary")));
    let print_count = print_display
        .body
        .iter()
        .filter(|stmt| matches!(stmt, NirStmt::Print(_)))
        .count();
    assert!(print_count >= 4);
}

#[test]
fn lowers_http_request_recipe_project_with_expected_request_shape() {
    let artifacts =
        compiled_project("../../examples/projects/domains/net_http_request_recipe_demo");

    let capture = artifacts
        .nir
        .functions
        .iter()
        .find(|function| function.name == "capture_net_http_request_summary")
        .unwrap();
    assert!(matches!(
        capture.return_type.as_ref().map(|ty| ty.render()),
        Some(rendered) if rendered == "NetHttpRequestSummary"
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
    assert!(capture.body.iter().any(|stmt| {
        matches!(
            stmt,
            NirStmt::Let {
                name,
                value: NirExpr::NetworkResult { .. },
                ..
            } if name == "send_result"
        )
    }));
    assert!(capture.body.iter().any(|stmt| {
        matches!(
            stmt,
            NirStmt::Let {
                name: stmt_name,
                value: NirExpr::Call { callee: stmt_callee, .. },
                ..
            } if stmt_name == "send_value" && stmt_callee == "encode_value"
        )
    }));
    for field_name in [
        "method_code",
        "request_line_bytes",
        "request_header_bytes",
        "request_body_bytes",
        "send_ready",
        "request_value",
    ] {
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
        .find(|function| function.name == "summarize_net_http_request_recipe")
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
        }) if name == "summary" && callee == "capture_net_http_request_summary"
    ));

    let print_display = artifacts
        .nir
        .functions
        .iter()
        .find(|function| function.name == "print_net_http_request_recipe")
        .unwrap();
    assert!(print_display
        .body
        .iter()
        .any(|stmt| stmt_contains_host_callee(stmt, "host_parse_http_request_summary")));
    let print_count = print_display
        .body
        .iter()
        .filter(|stmt| matches!(stmt, NirStmt::Print(_)))
        .count();
    assert!(print_count >= 2);
}

#[test]
fn lowers_http_response_recipe_project_with_expected_response_shape() {
    let artifacts =
        compiled_project("../../examples/projects/domains/net_http_response_recipe_demo");

    let capture = artifacts
        .nir
        .functions
        .iter()
        .find(|function| function.name == "capture_net_http_response_summary")
        .unwrap();
    assert!(matches!(
        capture.return_type.as_ref().map(|ty| ty.render()),
        Some(rendered) if rendered == "NetHttpResponseSummary"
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
    for name in ["status_result", "recv_result"] {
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

    let summarize = artifacts
        .nir
        .functions
        .iter()
        .find(|function| function.name == "summarize_net_http_response_recipe")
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
        }) if name == "summary" && callee == "capture_net_http_response_summary"
    ));

    let print_display = artifacts
        .nir
        .functions
        .iter()
        .find(|function| function.name == "print_net_http_response_recipe")
        .unwrap();
    assert!(print_display
        .body
        .iter()
        .any(|stmt| stmt_contains_host_callee(stmt, "host_parse_http_response_summary")));
    let print_count = print_display
        .body
        .iter()
        .filter(|stmt| matches!(stmt, NirStmt::Print(_)))
        .count();
    assert!(print_count >= 2);
}
