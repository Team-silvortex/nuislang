use super::nir_contains_host_callee;

#[test]
fn compiles_text_slice_predicate_intrinsics() {
    let artifacts = nuisc::pipeline::compile_source(
        r#"
        mod cpu Main {
          fn main() -> i64 {
            let buffer: ref Buffer = alloc_buffer(32, 0);
            let written: i64 = serialize_text_into("hello-world", buffer, 3);
            let exact: bool = deserialize_text_equals(buffer, 3, written, "hello-world");
            let prefix: bool = deserialize_text_starts_with(buffer, 3, written, "hello");
            return if exact && prefix { 1 } else { 0 };
          }
        }
        "#,
    )
    .expect("text slice predicate intrinsics source should compile");

    assert!(nir_contains_host_callee(
        &artifacts.nir,
        "host_deserialize_text_equals"
    ));
    assert!(nir_contains_host_callee(
        &artifacts.nir,
        "host_deserialize_text_starts_with"
    ));
}

#[test]
fn compiles_buffer_search_and_text_contains_intrinsics() {
    let artifacts = nuisc::pipeline::compile_source(
        r#"
        mod cpu Main {
          fn main() -> i64 {
            let buffer: ref Buffer = alloc_buffer(64, 0);
            let written: i64 = serialize_text_into("header:value", buffer, 5);
            let colon: i64 = buffer_find_byte(buffer, 5, written, 58);
            let value_at: i64 = buffer_find_text(buffer, 5, written, "value");
            let has_value: bool = deserialize_text_contains(buffer, 5, written, "value");
            return if colon > 0 && value_at > colon && has_value { 1 } else { 0 };
          }
        }
        "#,
    )
    .expect("buffer search and text contains intrinsics source should compile");

    assert!(nir_contains_host_callee(
        &artifacts.nir,
        "host_buffer_find_byte"
    ));
    assert!(nir_contains_host_callee(
        &artifacts.nir,
        "host_deserialize_text_contains"
    ));
    assert!(nir_contains_host_callee(
        &artifacts.nir,
        "host_buffer_find_text"
    ));
}

#[test]
fn compiles_text_slice_suffix_intrinsic() {
    let artifacts = nuisc::pipeline::compile_source(
        r#"
        mod cpu Main {
          fn main() -> i64 {
            let buffer: ref Buffer = alloc_buffer(64, 0);
            let written: i64 = serialize_text_into("content-type: text/plain", buffer, 0);
            let suffix: bool = deserialize_text_ends_with(buffer, 0, written, "plain");
            return if suffix { 1 } else { 0 };
          }
        }
        "#,
    )
    .expect("text slice suffix intrinsic source should compile");

    assert!(nir_contains_host_callee(
        &artifacts.nir,
        "host_deserialize_text_ends_with"
    ));
}

#[test]
fn compiles_buffer_line_end_search_intrinsic() {
    let artifacts = nuisc::pipeline::compile_source(
        r#"
        mod cpu Main {
          fn main() -> i64 {
            let buffer: ref Buffer = alloc_buffer(128, 0);
            let written: i64 = serialize_text_into("Host: example.com\r\nAccept: */*\n", buffer, 0);
            let line_end: i64 = buffer_find_line_end(buffer, 0, written);
            let colon: i64 = buffer_find_byte(buffer, 0, line_end, 58);
            return if line_end > colon && colon > 0 { 1 } else { 0 };
          }
        }
        "#,
    )
    .expect("buffer line end search intrinsic source should compile");

    assert!(nir_contains_host_callee(
        &artifacts.nir,
        "host_buffer_find_line_end"
    ));
    assert!(nir_contains_host_callee(
        &artifacts.nir,
        "host_buffer_find_byte"
    ));
}

#[test]
fn compiles_buffer_trim_line_end_intrinsic() {
    let artifacts = nuisc::pipeline::compile_source(
        r#"
        mod cpu Main {
          fn main() -> i64 {
            let buffer: ref Buffer = alloc_buffer(128, 0);
            let written: i64 = serialize_text_into("Host: example.com\r\n", buffer, 0);
            let trimmed: i64 = buffer_trim_line_end(buffer, 0, written);
            let header: String = deserialize_text_from(buffer, 0, trimmed);
            return if text_len(header) == trimmed { 1 } else { 0 };
          }
        }
        "#,
    )
    .expect("buffer trim line end intrinsic source should compile");

    assert!(nir_contains_host_callee(
        &artifacts.nir,
        "host_buffer_trim_line_end"
    ));
    assert!(nir_contains_host_callee(
        &artifacts.nir,
        "host_deserialize_text_from"
    ));
}

#[test]
fn compiles_parse_header_line_intrinsic() {
    let artifacts = nuisc::pipeline::compile_source(
        r#"
        mod cpu Main {
          fn main() -> i64 {
            let buffer: ref Buffer = alloc_buffer(128, 0);
            let written: i64 = serialize_text_into("Content-Type: text/plain\r\n", buffer, 0);
            let value: String = parse_header_line(buffer, 0, written, "Content-Type");
            return if text_len(value) > 0 { 1 } else { 0 };
          }
        }
        "#,
    )
    .expect("parse header line intrinsic source should compile");

    assert!(nir_contains_host_callee(
        &artifacts.nir,
        "host_parse_header_line"
    ));
    assert!(artifacts
        .llvm_ir
        .contains("call i64 @host_parse_header_line"));
}

#[test]
fn compiles_find_header_value_intrinsic() {
    let artifacts = nuisc::pipeline::compile_source(
        r#"
        mod cpu Main {
          fn main() -> i64 {
            let buffer: ref Buffer = alloc_buffer(256, 0);
            let written: i64 = serialize_text_into("Host: example.com\r\nContent-Type: text/plain\r\n\r\n", buffer, 0);
            let value: String = find_header_value(buffer, 0, written, "Content-Type");
            return if text_len(value) > 0 { 1 } else { 0 };
          }
        }
        "#,
    )
    .expect("find header value intrinsic source should compile");

    assert!(nir_contains_host_callee(
        &artifacts.nir,
        "host_find_header_value"
    ));
    assert!(artifacts
        .llvm_ir
        .contains("call i64 @host_find_header_value"));
}

#[test]
fn compiles_find_status_line_reason_intrinsic() {
    let artifacts = nuisc::pipeline::compile_source(
        r#"
        mod cpu Main {
          fn main() -> i64 {
            let buffer: ref Buffer = alloc_buffer(256, 0);
            let written: i64 = serialize_text_into("HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\n\r\n", buffer, 0);
            let reason: String = find_status_line_reason(buffer, 0, written);
            return if text_len(reason) > 0 { 1 } else { 0 };
          }
        }
        "#,
    )
    .expect("find status line reason intrinsic source should compile");

    assert!(nir_contains_host_callee(
        &artifacts.nir,
        "host_find_status_line_reason"
    ));
    assert!(artifacts
        .llvm_ir
        .contains("call i64 @host_find_status_line_reason"));
}

#[test]
fn compiles_parse_http_response_summary_intrinsic() {
    let artifacts = nuisc::pipeline::compile_source(
        r#"
        mod cpu Main {
          fn main() -> i64 {
            let buffer: ref Buffer = alloc_buffer(512, 0);
            let written: i64 = serialize_text_into("HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: 12\r\n\r\n", buffer, 0);
            let summary: String = parse_http_response_summary(buffer, 0, written);
            return if text_len(summary) > 0 { 1 } else { 0 };
          }
        }
        "#,
    )
    .expect("parse http response summary intrinsic source should compile");

    assert!(nir_contains_host_callee(
        &artifacts.nir,
        "host_parse_http_response_summary"
    ));
    assert!(artifacts
        .llvm_ir
        .contains("call i64 @host_parse_http_response_summary"));
}

#[test]
fn compiles_parse_http_request_summary_intrinsic() {
    let artifacts = nuisc::pipeline::compile_source(
        r#"
        mod cpu Main {
          fn main() -> i64 {
            let buffer: ref Buffer = alloc_buffer(512, 0);
            let written: i64 = serialize_text_into("GET /hello HTTP/1.1\r\nHost: example.com\r\nConnection: close\r\n\r\n", buffer, 0);
            let summary: String = parse_http_request_summary(buffer, 0, written);
            return if text_len(summary) > 0 { 1 } else { 0 };
          }
        }
        "#,
    )
    .expect("parse http request summary intrinsic source should compile");

    assert!(nir_contains_host_callee(
        &artifacts.nir,
        "host_parse_http_request_summary"
    ));
    assert!(artifacts
        .llvm_ir
        .contains("call i64 @host_parse_http_request_summary"));
}

#[test]
fn compiles_parse_http_roundtrip_summary_intrinsic() {
    let artifacts = nuisc::pipeline::compile_source(
        r#"
        mod cpu Main {
          fn main() -> i64 {
            let request: ref Buffer = alloc_buffer(512, 0);
            let response: ref Buffer = alloc_buffer(512, 0);
            let request_len: i64 = serialize_text_into("GET /hello HTTP/1.1\r\nHost: example.com\r\nConnection: close\r\n\r\n", request, 0);
            let response_len: i64 = serialize_text_into("HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: 12\r\n\r\n", response, 0);
            let summary: String = parse_http_roundtrip_summary(request, 0, request_len, response, 0, response_len);
            return if text_len(summary) > 0 { 1 } else { 0 };
          }
        }
        "#,
    )
    .expect("parse http roundtrip summary intrinsic source should compile");

    assert!(nir_contains_host_callee(
        &artifacts.nir,
        "host_parse_http_roundtrip_summary"
    ));
    assert!(artifacts
        .llvm_ir
        .contains("call i64 @host_parse_http_roundtrip_summary"));
}
