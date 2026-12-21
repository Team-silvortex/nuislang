use super::support::*;

#[test]
fn byte_intrinsics_require_exact_word_contracts_and_one_declaration_per_symbol() {
    let mut module = module_with_cpu0();
    let mut expected = Vec::new();
    for (symbol, arity) in [
        ("host_deserialize_byte_from", 2),
        ("host_serialize_byte_into", 3),
        ("host_fill_bytes", 4),
        ("host_buffer_find_byte", 4),
        ("host_copy_bytes", 6),
        ("host_compare_bytes", 6),
    ] {
        let mut args = vec!["c", symbol];
        args.extend(vec!["word"; arity]);
        for call in 0..2 {
            push_cpu_node(
                &mut module,
                &format!("{symbol}_{call}"),
                "cpu.extern_call_i64",
                args.clone(),
            );
        }
        let node = module.nodes.last().unwrap();
        assert_eq!(crate::byte_intrinsic_binding(node), Some((symbol, arity)));
        let rejects = |edit: fn(&mut Operation)| {
            let mut other = node.clone();
            edit(&mut other.op);
            assert_eq!(crate::byte_intrinsic_binding(&other), None);
        };
        rejects(|op| op.module = "other".into());
        rejects(|op| op.instruction = "extern_call_i32".into());
        rejects(|op| op.args[0] = "libc".into());
        rejects(|op| op.args[1] = "host_unknown".into());
        rejects(|op| op.args.truncate(op.args.len() - 1));
        rejects(|op| op.args.push("extra".into()));
        expected.push(format!(
            "declare i64 @{symbol}({})",
            vec!["i64"; arity].join(", ")
        ));
    }
    expected.sort();
    assert_eq!(
        crate::extern_abi::render_dynamic_extern_decls(&module),
        expected
    );
}

#[test]
fn lowers_owned_ffi_buffer_header_and_registered_destructor() {
    let mut module = module_with_cpu0();
    push_cpu_const_i64(&mut module, "seed", "7");
    let signature = "ref_Buffer(i64)";
    let signature_hash =
        yir_core::ffi::ffi_symbol_signature_hash("c", "host_owned_buffer_make", signature);
    let destructor_hash = yir_core::ffi::ffi_symbol_signature_hash(
        "c",
        "host_owned_buffer_destroy",
        "i64(ref_Buffer)",
    );
    let descriptor = yir_core::ffi::owned_buffer_return_descriptor(
        "host_owned_buffer_destroy",
        &destructor_hash,
    );
    let capability_hash = yir_core::ffi::ffi_memory_capability_hash(
        "c",
        "host_owned_buffer_make",
        &signature_hash,
        &descriptor,
    );
    module.nodes.push(Node {
        name: "owned".to_owned(),
        resource: "cpu0".to_owned(),
        op: Operation::parse(
            "cpu.extern_call_owned_buffer",
            vec![
                yir_core::ffi::OWNED_BUFFER_RETURN_PROTOCOL.to_owned(),
                "c".to_owned(),
                "host_owned_buffer_make".to_owned(),
                signature.to_owned(),
                signature_hash,
                capability_hash,
                yir_core::ffi::OWNED_BUFFER_RETURN_LENGTH_POLICY.to_owned(),
                "host_owned_buffer_destroy".to_owned(),
                destructor_hash,
                "seed".to_owned(),
            ],
        )
        .unwrap(),
    });
    push_cpu_node(&mut module, "len", "cpu.buffer_len", vec!["owned"]);
    push_cpu_node(&mut module, "release", "cpu.free", vec!["owned"]);
    push_deps(
        &mut module,
        &[("seed", "owned"), ("owned", "len"), ("owned", "release")],
    );
    module.edges.push(Edge {
        kind: EdgeKind::Lifetime,
        from: "owned".to_owned(),
        to: "release".to_owned(),
    });
    module.edges.push(Edge {
        kind: EdgeKind::Effect,
        from: "len".to_owned(),
        to: "release".to_owned(),
    });

    let llvm = emit_module(&module).unwrap();
    assert!(llvm.contains("declare ptr @host_owned_buffer_make(i64)"));
    assert!(llvm.contains("declare i64 @host_owned_buffer_destroy(ptr)"));
    assert!(llvm.contains("call ptr @host_owned_buffer_make(i64"));
    assert!(llvm.contains("getelementptr inbounds i64, ptr"));
    assert!(llvm.contains("load i64, ptr"));
    assert!(llvm.contains("call void @llvm.trap()"));
    assert!(llvm.contains("call i64 @host_owned_buffer_destroy(ptr"));
}

#[test]
fn lowers_owned_ffi_utf8_validation_byte_read_and_registered_destructor() {
    let mut module = module_with_cpu0();
    push_cpu_const_i64(&mut module, "seed", "13");
    let signature = "ref_String(i64)";
    let signature_hash =
        yir_core::ffi::ffi_symbol_signature_hash("c", "host_owned_utf8_make", signature);
    let destructor_hash = yir_core::ffi::ffi_symbol_signature_hash(
        "c",
        "host_owned_utf8_destroy",
        yir_core::ffi::OWNED_UTF8_DESTRUCTOR_SIGNATURE,
    );
    let descriptor =
        yir_core::ffi::owned_utf8_return_descriptor("host_owned_utf8_destroy", &destructor_hash);
    let capability_hash = yir_core::ffi::ffi_memory_capability_hash(
        "c",
        "host_owned_utf8_make",
        &signature_hash,
        &descriptor,
    );
    module.nodes.push(Node {
        name: "owned_text".to_owned(),
        resource: "cpu0".to_owned(),
        op: Operation::parse(
            "cpu.extern_call_owned_utf8",
            vec![
                yir_core::ffi::OWNED_UTF8_RETURN_PROTOCOL.to_owned(),
                "c".to_owned(),
                "host_owned_utf8_make".to_owned(),
                signature.to_owned(),
                signature_hash,
                capability_hash,
                yir_core::ffi::OWNED_UTF8_RETURN_LENGTH_POLICY.to_owned(),
                "host_owned_utf8_destroy".to_owned(),
                destructor_hash,
                "seed".to_owned(),
            ],
        )
        .unwrap(),
    });
    push_cpu_const_i64(&mut module, "index", "5");
    push_cpu_node(
        &mut module,
        "byte",
        "cpu.load_at",
        vec!["owned_text", "index"],
    );
    push_cpu_node(&mut module, "release", "cpu.free", vec!["owned_text"]);
    push_deps(
        &mut module,
        &[
            ("seed", "owned_text"),
            ("owned_text", "byte"),
            ("index", "byte"),
            ("owned_text", "release"),
        ],
    );
    module.edges.push(Edge {
        kind: EdgeKind::Lifetime,
        from: "owned_text".to_owned(),
        to: "release".to_owned(),
    });
    module.edges.push(Edge {
        kind: EdgeKind::Effect,
        from: "byte".to_owned(),
        to: "release".to_owned(),
    });

    let llvm = emit_module(&module).unwrap();
    assert!(llvm.contains("declare ptr @host_owned_utf8_make(i64)"));
    assert!(llvm.contains("call i64 @nuis_host_owned_utf8_validate_v1(ptr"));
    assert!(llvm.contains("getelementptr inbounds i8, ptr"));
    assert!(llvm.contains("load i8, ptr"));
    assert!(llvm.contains("call i64 @host_owned_utf8_destroy(ptr"));
}

#[test]
fn emits_dynamic_declare_for_cpu_extern_calls() {
    let mut module = YirModule::new("0.1");
    module.resources.push(Resource {
        name: "cpu0".to_owned(),
        kind: ResourceKind::parse("cpu.main"),
    });
    module.nodes.push(Node {
        name: "arg0".to_owned(),
        resource: "cpu0".to_owned(),
        op: Operation::parse("cpu.const_i64", vec!["100000".to_owned()]).unwrap(),
    });
    module.nodes.push(Node {
        name: "sleep_call".to_owned(),
        resource: "cpu0".to_owned(),
        op: Operation::parse(
            "cpu.extern_call_i64",
            vec!["c".to_owned(), "usleep".to_owned(), "arg0".to_owned()],
        )
        .unwrap(),
    });
    module.edges.push(Edge {
        kind: EdgeKind::Dep,
        from: "arg0".to_owned(),
        to: "sleep_call".to_owned(),
    });

    let llvm_ir = emit_module(&module).expect("LLVM lowering should succeed");
    assert!(llvm_ir.contains("declare i64 @usleep(i64)"));
    assert!(llvm_ir.contains("call i64 @usleep(i64"));
}

#[test]
fn emits_static_declare_for_builtin_env_host_facades() {
    let mut module = YirModule::new("0.1");
    module.resources.push(Resource {
        name: "cpu0".to_owned(),
        kind: ResourceKind::parse("cpu.main"),
    });
    module.nodes.push(Node {
        name: "key".to_owned(),
        resource: "cpu0".to_owned(),
        op: Operation::parse("cpu.const_i64", vec!["1701".to_owned()]).unwrap(),
    });
    for (name, symbol) in [
        ("env_has_call", "host_env_has"),
        ("env_get_call", "host_env_get"),
    ] {
        module.nodes.push(Node {
            name: name.to_owned(),
            resource: "cpu0".to_owned(),
            op: Operation::parse(
                "cpu.extern_call_i64",
                vec!["c".to_owned(), symbol.to_owned(), "key".to_owned()],
            )
            .unwrap(),
        });
        module.edges.push(Edge {
            kind: EdgeKind::Dep,
            from: "key".to_owned(),
            to: name.to_owned(),
        });
    }

    let llvm_ir = emit_module(&module).expect("LLVM lowering should succeed");
    assert!(llvm_ir.contains("declare i64 @host_env_has(i64)"));
    assert!(llvm_ir.contains("declare i64 @host_env_get(i64)"));
    assert!(llvm_ir.contains("call i64 @host_env_has(i64"));
    assert!(llvm_ir.contains("call i64 @host_env_get(i64"));
}

#[test]
fn emits_dynamic_declare_for_i32_cpu_extern_calls() {
    let mut module = YirModule::new("0.1");
    module.resources.push(Resource {
        name: "cpu0".to_owned(),
        kind: ResourceKind::parse("cpu.main"),
    });
    module.nodes.push(Node {
        name: "arg0".to_owned(),
        resource: "cpu0".to_owned(),
        op: Operation::parse("cpu.const_i32", vec!["7".to_owned()]).unwrap(),
    });
    module.nodes.push(Node {
        name: "curve_call".to_owned(),
        resource: "cpu0".to_owned(),
        op: Operation::parse(
            "cpu.extern_call_i32",
            vec![
                "c".to_owned(),
                "host_i32_curve".to_owned(),
                "arg0".to_owned(),
            ],
        )
        .unwrap(),
    });
    module.edges.push(Edge {
        kind: EdgeKind::Dep,
        from: "arg0".to_owned(),
        to: "curve_call".to_owned(),
    });

    let llvm_ir = emit_module(&module).expect("LLVM lowering should succeed");
    assert!(llvm_ir.contains("declare i32 @host_i32_curve(i32)"));
    assert!(llvm_ir.contains("call i32 @host_i32_curve(i32"));
}

#[test]
fn emits_dynamic_declare_for_libc_i32_cpu_extern_calls() {
    let mut module = YirModule::new("0.1");
    module.resources.push(Resource {
        name: "cpu0".to_owned(),
        kind: ResourceKind::parse("cpu.main"),
    });
    module.nodes.push(Node {
        name: "usec".to_owned(),
        resource: "cpu0".to_owned(),
        op: Operation::parse("cpu.const_i32", vec!["100000".to_owned()]).unwrap(),
    });
    module.nodes.push(Node {
        name: "sleep_call".to_owned(),
        resource: "cpu0".to_owned(),
        op: Operation::parse(
            "cpu.extern_call_i32",
            vec!["libc".to_owned(), "usleep".to_owned(), "usec".to_owned()],
        )
        .unwrap(),
    });
    module.edges.push(Edge {
        kind: EdgeKind::Dep,
        from: "usec".to_owned(),
        to: "sleep_call".to_owned(),
    });

    let llvm_ir = emit_module(&module).expect("LLVM lowering should succeed");
    assert!(llvm_ir.contains("declare i32 @usleep(i32)"));
    assert!(llvm_ir.contains("call i32 @usleep(i32"));
}

#[test]
fn emits_dynamic_declare_for_libc_close_i32_cpu_extern_calls() {
    let mut module = YirModule::new("0.1");
    module.resources.push(Resource {
        name: "cpu0".to_owned(),
        kind: ResourceKind::parse("cpu.main"),
    });
    module.nodes.push(Node {
        name: "fd".to_owned(),
        resource: "cpu0".to_owned(),
        op: Operation::parse("cpu.const_i32", vec!["-1".to_owned()]).unwrap(),
    });
    module.nodes.push(Node {
        name: "close_call".to_owned(),
        resource: "cpu0".to_owned(),
        op: Operation::parse(
            "cpu.extern_call_i32",
            vec!["libc".to_owned(), "close".to_owned(), "fd".to_owned()],
        )
        .unwrap(),
    });
    module.edges.push(Edge {
        kind: EdgeKind::Dep,
        from: "fd".to_owned(),
        to: "close_call".to_owned(),
    });

    let llvm_ir = emit_module(&module).expect("LLVM lowering should succeed");
    assert!(llvm_ir.contains("declare i32 @close(i32)"));
    assert!(llvm_ir.contains("call i32 @close(i32"));
}

#[test]
fn lowers_libc_puts_text_argument_as_ptr() {
    let mut module = YirModule::new("0.1");
    module.resources.push(Resource {
        name: "cpu0".to_owned(),
        kind: ResourceKind::parse("cpu.main"),
    });
    module.nodes.push(Node {
        name: "message".to_owned(),
        resource: "cpu0".to_owned(),
        op: Operation::parse("cpu.text", vec!["hello libc".to_owned()]).unwrap(),
    });
    module.nodes.push(Node {
        name: "puts_call".to_owned(),
        resource: "cpu0".to_owned(),
        op: Operation::parse(
            "cpu.extern_call_i32",
            vec!["libc".to_owned(), "puts".to_owned(), "message".to_owned()],
        )
        .unwrap(),
    });
    module.edges.push(Edge {
        kind: EdgeKind::Dep,
        from: "message".to_owned(),
        to: "puts_call".to_owned(),
    });

    let llvm_ir = emit_module(&module).expect("LLVM lowering should succeed");
    assert!(llvm_ir.contains("declare i32 @puts(ptr)"));
    assert!(llvm_ir.contains("call i32 @puts(ptr"));
    assert!(!llvm_ir.contains("call i32 @puts(i32"));
}

#[test]
fn lowers_libc_strlen_text_argument_as_ptr() {
    let mut module = YirModule::new("0.1");
    module.resources.push(Resource {
        name: "cpu0".to_owned(),
        kind: ResourceKind::parse("cpu.main"),
    });
    module.nodes.push(Node {
        name: "message".to_owned(),
        resource: "cpu0".to_owned(),
        op: Operation::parse("cpu.text", vec!["nuis".to_owned()]).unwrap(),
    });
    module.nodes.push(Node {
        name: "strlen_call".to_owned(),
        resource: "cpu0".to_owned(),
        op: Operation::parse(
            "cpu.extern_call_i64",
            vec!["libc".to_owned(), "strlen".to_owned(), "message".to_owned()],
        )
        .unwrap(),
    });
    module.edges.push(Edge {
        kind: EdgeKind::Dep,
        from: "message".to_owned(),
        to: "strlen_call".to_owned(),
    });

    let llvm_ir = emit_module(&module).expect("LLVM lowering should succeed");
    assert!(llvm_ir.contains("declare i64 @strlen(ptr)"));
    assert!(llvm_ir.contains("call i64 @strlen(ptr"));
    assert!(!llvm_ir.contains("call i64 @strlen(i64"));
}

#[test]
fn lowers_libc_write_mixed_arguments_with_text_as_ptr() {
    let mut module = YirModule::new("0.1");
    module.resources.push(Resource {
        name: "cpu0".to_owned(),
        kind: ResourceKind::parse("cpu.main"),
    });
    module.nodes.push(Node {
        name: "fd".to_owned(),
        resource: "cpu0".to_owned(),
        op: Operation::parse("cpu.const_i32", vec!["1".to_owned()]).unwrap(),
    });
    module.nodes.push(Node {
        name: "message".to_owned(),
        resource: "cpu0".to_owned(),
        op: Operation::parse("cpu.text", vec!["hello write".to_owned()]).unwrap(),
    });
    module.nodes.push(Node {
        name: "len".to_owned(),
        resource: "cpu0".to_owned(),
        op: Operation::parse("cpu.const_i64", vec!["11".to_owned()]).unwrap(),
    });
    module.nodes.push(Node {
        name: "write_call".to_owned(),
        resource: "cpu0".to_owned(),
        op: Operation::parse(
            "cpu.extern_call_i64",
            vec![
                "libc".to_owned(),
                "write".to_owned(),
                "fd".to_owned(),
                "message".to_owned(),
                "len".to_owned(),
            ],
        )
        .unwrap(),
    });
    for from in ["fd", "message", "len"] {
        module.edges.push(Edge {
            kind: EdgeKind::Dep,
            from: from.to_owned(),
            to: "write_call".to_owned(),
        });
    }

    let llvm_ir = emit_module(&module).expect("LLVM lowering should succeed");
    assert!(llvm_ir.contains("declare i64 @write(i32, ptr, i64)"));
    assert!(llvm_ir.contains("call i64 @write(i32"));
    assert!(llvm_ir.contains(", ptr "));
    assert!(!llvm_ir.contains("@write(i32, i64, i64)"));
}

#[test]
fn emits_dynamic_declare_for_libc_no_arg_i32_cpu_extern_calls() {
    let mut module = YirModule::new("0.1");
    module.resources.push(Resource {
        name: "cpu0".to_owned(),
        kind: ResourceKind::parse("cpu.main"),
    });
    module.nodes.push(Node {
        name: "pid_call".to_owned(),
        resource: "cpu0".to_owned(),
        op: Operation::parse(
            "cpu.extern_call_i32",
            vec!["libc".to_owned(), "getpid".to_owned()],
        )
        .unwrap(),
    });

    let llvm_ir = emit_module(&module).expect("LLVM lowering should succeed");
    assert!(llvm_ir.contains("declare i32 @getpid()"));
    assert!(llvm_ir.contains("call i32 @getpid()"));
}

#[test]
fn emits_dynamic_declare_for_text_ptr_cpu_extern_calls() {
    let mut module = YirModule::new("0.1");
    module.resources.push(Resource {
        name: "cpu0".to_owned(),
        kind: ResourceKind::parse("cpu.main"),
    });
    module.nodes.push(Node {
        name: "message".to_owned(),
        resource: "cpu0".to_owned(),
        op: Operation::parse("cpu.text", vec!["hello".to_owned()]).unwrap(),
    });
    module.nodes.push(Node {
        name: "text_call".to_owned(),
        resource: "cpu0".to_owned(),
        op: Operation::parse(
            "cpu.extern_call_i64",
            vec![
                "c".to_owned(),
                "host_accept_text_ptr".to_owned(),
                "message".to_owned(),
            ],
        )
        .unwrap(),
    });
    module.edges.push(Edge {
        kind: EdgeKind::Dep,
        from: "message".to_owned(),
        to: "text_call".to_owned(),
    });

    let llvm_ir = emit_module(&module).expect("LLVM lowering should succeed");
    assert!(llvm_ir.contains("declare i64 @host_accept_text_ptr(ptr)"));
    assert!(llvm_ir.contains("call i64 @host_accept_text_ptr(ptr"));
}

#[test]
fn emits_dynamic_declare_for_buffer_ptr_cpu_extern_calls() {
    let mut module = YirModule::new("0.1");
    module.resources.push(Resource {
        name: "cpu0".to_owned(),
        kind: ResourceKind::parse("cpu.main"),
    });
    module.nodes.push(Node {
        name: "len".to_owned(),
        resource: "cpu0".to_owned(),
        op: Operation::parse("cpu.const_i64", vec!["8".to_owned()]).unwrap(),
    });
    module.nodes.push(Node {
        name: "fill".to_owned(),
        resource: "cpu0".to_owned(),
        op: Operation::parse("cpu.const_i64", vec!["0".to_owned()]).unwrap(),
    });
    module.nodes.push(Node {
        name: "buffer".to_owned(),
        resource: "cpu0".to_owned(),
        op: Operation::parse(
            "cpu.alloc_buffer",
            vec!["len".to_owned(), "fill".to_owned()],
        )
        .unwrap(),
    });
    module.nodes.push(Node {
        name: "buffer_call".to_owned(),
        resource: "cpu0".to_owned(),
        op: Operation::parse(
            "cpu.extern_call_i64",
            vec![
                "c".to_owned(),
                "host_fill_buffer_ptr".to_owned(),
                "buffer".to_owned(),
                "len".to_owned(),
            ],
        )
        .unwrap(),
    });
    for (from, to) in [
        ("len", "buffer"),
        ("fill", "buffer"),
        ("buffer", "buffer_call"),
        ("len", "buffer_call"),
    ] {
        module.edges.push(Edge {
            kind: EdgeKind::Dep,
            from: from.to_owned(),
            to: to.to_owned(),
        });
    }

    let llvm_ir = emit_module(&module).expect("LLVM lowering should succeed");
    assert!(llvm_ir.contains("declare i64 @host_fill_buffer_ptr(ptr, i64)"));
    assert!(llvm_ir.contains("call i64 @host_fill_buffer_ptr(ptr"));
}

#[test]
fn emits_dynamic_declare_for_libc_read_ref_buffer_cpu_extern_calls() {
    let mut module = YirModule::new("0.1");
    module.resources.push(Resource {
        name: "cpu0".to_owned(),
        kind: ResourceKind::parse("cpu.main"),
    });
    for (name, instruction, value) in [
        ("fd", "cpu.const_i32", "-1"),
        ("len", "cpu.const_i64", "8"),
        ("fill", "cpu.const_i64", "0"),
    ] {
        module.nodes.push(Node {
            name: name.to_owned(),
            resource: "cpu0".to_owned(),
            op: Operation::parse(instruction, vec![value.to_owned()]).unwrap(),
        });
    }
    module.nodes.push(Node {
        name: "scratch".to_owned(),
        resource: "cpu0".to_owned(),
        op: Operation::parse(
            "cpu.alloc_buffer",
            vec!["len".to_owned(), "fill".to_owned()],
        )
        .unwrap(),
    });
    module.nodes.push(Node {
        name: "read_call".to_owned(),
        resource: "cpu0".to_owned(),
        op: Operation::parse(
            "cpu.extern_call_i64",
            vec![
                "libc".to_owned(),
                "read".to_owned(),
                "fd".to_owned(),
                "scratch".to_owned(),
                "len".to_owned(),
            ],
        )
        .unwrap(),
    });
    for (from, to) in [
        ("len", "scratch"),
        ("fill", "scratch"),
        ("fd", "read_call"),
        ("scratch", "read_call"),
        ("len", "read_call"),
    ] {
        module.edges.push(Edge {
            kind: EdgeKind::Dep,
            from: from.to_owned(),
            to: to.to_owned(),
        });
    }

    let llvm_ir = emit_module(&module).expect("LLVM lowering should succeed");
    assert!(llvm_ir.contains("declare i64 @read(i32, ptr, i64)"));
    assert!(llvm_ir.contains("call i64 @read(i32"));
}
