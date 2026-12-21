use super::{compiled_project, stmt_contains_host_callee, NirExpr, NirStmt, Path};

#[test]
fn compiles_network_host_handle_runtime_probe_project() {
    let project =
        Path::new("../../examples/projects/domains/network_host_handle_runtime_probe_demo");
    nuisc::pipeline::compile_project(project)
        .expect("network host handle runtime probe project should compile");
}

#[test]
fn compiles_http_client_runtime_probe_project() {
    let project = Path::new("../../examples/projects/domains/net_http_client_runtime_probe_demo");
    nuisc::pipeline::compile_project(project)
        .expect("http client runtime probe project should compile");
}

#[test]
fn compiles_tcp_socket_runtime_probe_project() {
    let project = Path::new("../../examples/projects/domains/net_tcp_socket_runtime_probe_demo");
    nuisc::pipeline::compile_project(project)
        .expect("tcp socket runtime probe project should compile");
}

#[test]
fn compiles_tcp_send_runtime_probe_project() {
    let project = Path::new("../../examples/projects/domains/net_tcp_send_runtime_probe_demo");
    nuisc::pipeline::compile_project(project)
        .expect("tcp send runtime probe project should compile");
}

#[test]
fn compiles_http_status_runtime_probe_project() {
    let project = Path::new("../../examples/projects/domains/net_http_status_runtime_probe_demo");
    nuisc::pipeline::compile_project(project)
        .expect("http status runtime probe project should compile");
}

#[test]
fn compiles_http_roundtrip_summary_demo_project() {
    let project = Path::new("../../examples/projects/domains/net_http_roundtrip_summary_demo");
    nuisc::pipeline::compile_project(project)
        .expect("http roundtrip summary demo project should compile");
}

#[test]
fn compiles_http_roundtrip_runtime_probe_demo_project() {
    let project =
        Path::new("../../examples/projects/domains/net_http_roundtrip_runtime_probe_demo");
    nuisc::pipeline::compile_project(project)
        .expect("http roundtrip runtime probe project should compile");
}

#[test]
fn compiles_network_loopback_runtime_project() {
    let project = Path::new("../../examples/projects/domains/network_loopback_runtime_demo");
    nuisc::pipeline::compile_project(project)
        .expect("network loopback runtime project should compile");
}

#[test]
fn compiles_network_host_open_surface_runtime_project() {
    let project =
        Path::new("../../examples/projects/domains/network_host_open_surface_runtime_demo");
    nuisc::pipeline::compile_project(project)
        .expect("network host open surface runtime project should compile");
}

#[test]
fn lowers_http_roundtrip_summary_demo_with_expected_summary_call() {
    let artifacts =
        compiled_project("../../examples/projects/domains/net_http_roundtrip_summary_demo");

    let capture = artifacts
        .nir
        .functions
        .iter()
        .find(|function| function.name == "capture_net_http_roundtrip_summary")
        .unwrap();
    assert!(matches!(
        capture.return_type.as_ref().map(|ty| ty.render()),
        Some(rendered) if rendered == "String"
    ));
    assert!(capture.body.iter().any(|stmt| matches!(
        stmt,
        NirStmt::Return(Some(NirExpr::CpuExternCall { callee, .. }))
        if callee == "host_parse_http_roundtrip_summary"
    )));

    let summarize = artifacts
        .nir
        .functions
        .iter()
        .find(|function| function.name == "summarize_net_http_roundtrip_summary_demo")
        .unwrap();
    assert!(matches!(
        summarize.return_type.as_ref().map(|ty| ty.render()),
        Some(rendered) if rendered == "i64"
    ));

    let print_display = artifacts
        .nir
        .functions
        .iter()
        .find(|function| function.name == "print_net_http_roundtrip_summary_demo")
        .unwrap();
    for callee in [
        "capture_net_http_request_summary",
        "capture_net_http_response_summary",
        "capture_net_http_roundtrip_summary",
    ] {
        assert!(print_display
            .body
            .iter()
            .any(|stmt| stmt_contains_host_callee(stmt, callee)));
    }
    let print_count = print_display
        .body
        .iter()
        .filter(|stmt| matches!(stmt, NirStmt::Print(_)))
        .count();
    assert!(print_count >= 6);
}

#[test]
fn lowers_http_roundtrip_runtime_probe_demo_with_expected_network_and_summary_shape() {
    let artifacts =
        compiled_project("../../examples/projects/domains/net_http_roundtrip_runtime_probe_demo");

    let capture = artifacts
        .nir
        .functions
        .iter()
        .find(|function| function.name == "capture_net_http_roundtrip_runtime_probe_summary")
        .unwrap();
    assert!(matches!(
        capture.return_type.as_ref().map(|ty| ty.render()),
        Some(rendered) if rendered == "NetHttpRoundtripRuntimeProbeSummary"
    ));
    for callee in [
        "host_network_open_tcp_stream",
        "host_network_send_owned",
        "host_network_recv_http_status_owned",
        "host_network_recv_owned",
        "host_network_close_owned",
        "host_parse_http_request_summary",
        "host_parse_http_response_summary",
        "host_parse_http_roundtrip_summary",
    ] {
        assert!(capture
            .body
            .iter()
            .any(|stmt| stmt_contains_host_callee(stmt, callee)));
    }

    assert!(capture.body.iter().any(|stmt| {
        matches!(
            stmt,
            NirStmt::Return(Some(NirExpr::StructLiteral { fields, .. }))
                if fields.iter().any(|(field, _)| field == "request_summary_len")
                    && fields.iter().any(|(field, _)| field == "response_summary_len")
                    && fields.iter().any(|(field, _)| field == "summary_text_len")
        )
    }));

    let display = artifacts
        .nir
        .functions
        .iter()
        .find(|function| function.name == "print_net_http_roundtrip_runtime_probe_display")
        .unwrap();
    for callee in [
        "host_parse_http_request_summary",
        "host_parse_http_response_summary",
        "host_parse_http_roundtrip_summary",
    ] {
        assert!(display
            .body
            .iter()
            .any(|stmt| stmt_contains_host_callee(stmt, callee)));
    }
    let print_count = display
        .body
        .iter()
        .filter(|stmt| matches!(stmt, NirStmt::Print(_)))
        .count();
    assert!(print_count >= 3);
}
