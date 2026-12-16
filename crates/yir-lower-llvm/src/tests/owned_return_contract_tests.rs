use super::support::*;
use crate::{LlvmValueRef, StructLlvmValueRef};

fn lower_guard(value: LlvmValueRef, local_layout: Option<&str>) -> Result<String, String> {
    let layout = yir_core::parse_owned_struct_layout("State{carry0:i64;carry1:i64}").unwrap();
    let mut args = vec!["condition".to_owned(), "returned".to_owned()];
    args.extend(local_layout.map(str::to_owned));
    let node = Node {
        name: "early".to_owned(),
        resource: "cpu0".to_owned(),
        op: Operation::parse("cpu.guard_return", args).unwrap(),
    };
    let registers = BTreeMap::from([
        ("condition".to_owned(), LlvmValueRef::I64("1".to_owned())),
        ("returned".to_owned(), value),
    ]);
    let mut body = Vec::new();
    crate::guard_return_lowering::lower_cpu_guard_return_node(
        &node,
        &mut body,
        &registers,
        &mut 0,
        &mut 0,
        CpuCallScalarKind::I64,
        Some(&layout),
    )?;
    Ok(body.join("\n"))
}

fn returned() -> StructLlvmValueRef {
    StructLlvmValueRef {
        type_name: "State".to_owned(),
        fields: vec![
            ("carry0".to_owned(), LlvmValueRef::I64("11".to_owned())),
            ("carry1".to_owned(), LlvmValueRef::I64("22".to_owned())),
        ],
    }
}

#[test]
fn aggregate_early_returns_enforce_the_function_layout_before_emitting() {
    let mut wrong_type = returned();
    wrong_type.type_name = "Other".to_owned();
    let mut short = returned();
    short.fields.pop();
    let mut wrong_scalar = returned();
    wrong_scalar.fields[1].1 = LlvmValueRef::I32("22".to_owned());
    let mut duplicate = returned();
    duplicate.fields[1].0 = "carry0".to_owned();
    for value in [
        LlvmValueRef::I64("1".to_owned()),
        LlvmValueRef::Struct(wrong_type),
        LlvmValueRef::Struct(short),
        LlvmValueRef::Struct(wrong_scalar),
        LlvmValueRef::Struct(duplicate),
    ] {
        assert!(lower_guard(value, None)
            .unwrap_err()
            .contains("function return layout"));
    }
    assert!(lower_guard(
        LlvmValueRef::Struct(returned()),
        Some("Other{carry0:i64;carry1:i64}")
    )
    .unwrap_err()
    .contains("function return layout"));
}

#[test]
fn aggregate_early_returns_pack_in_declared_field_order() {
    let mut value = returned();
    value.fields.reverse();
    let body = lower_guard(LlvmValueRef::Struct(value), None).unwrap();
    assert!(body.contains("i64 0, i64 11)"), "{body}");
    assert!(body.contains("i64 1, i64 22)"), "{body}");
    assert!(body.contains("ret i64"));
}

#[test]
fn immediate_returns_consume_empty_variant_markers_before_following_fields() {
    let template = crate::call_lowering::parse_owned_struct_layout(
        "Token{kind:__nuis_variant_union__Kind{tag:i64;Kind.Word:Kind.Word{};Kind.End:Kind.End{}};start:i64;end:i64}",
    )
    .unwrap();
    let mut body = Vec::new();
    let value =
        crate::call_lowering::unpack_immediate_owned_struct("%token", &template, &mut body, &mut 0);
    // The tag and both unit variants precede the two source offsets.
    for (field, slot) in [("start", 3), ("end", 4)] {
        let (_, LlvmValueRef::I64(reg)) =
            value.fields.iter().find(|(name, _)| name == field).unwrap()
        else {
            panic!("expected an integer offset");
        };
        assert!(
            body.iter().any(|line| {
                line.contains(&format!(
                    "{reg} = call i64 @nuis_scheduler_owned_aggregate_get_v1("
                )) && line.ends_with(&format!("i64 {slot})"))
            }),
            "{body:?}"
        );
    }
}

#[test]
fn inactive_variant_bytes_are_absent_but_runtime_allocations_stay_checked() {
    let template = crate::call_lowering::parse_owned_struct_layout(
        "__nuis_variant_union__Result{tag:i64;Result.Ok:Result.Ok{value:Packet{bytes:Bytes}};Result.Err:Result.Err{value:i64}}"
    ).unwrap();
    let err = LlvmValueRef::Struct(StructLlvmValueRef {
        type_name: "Result.Err".to_owned(),
        fields: vec![("value".to_owned(), LlvmValueRef::I64("17".to_owned()))],
    });
    let inactive =
        crate::task_owned_payload::materialize_owned_variant_storage(&err, &template).unwrap();
    let mut body = Vec::new();
    assert!(crate::task_owned_payload::emit_owned_struct_return(
        &inactive, &mut body, &mut 0
    ));
    let ir = body.join("\n");
    assert!(
        !ir.contains("@nuis_scheduler_owned_aggregate_set_blob_v1"),
        "{ir}"
    );
    assert!(ir.contains("i64 1, i64 0)"));
    let dynamic = StructLlvmValueRef {
        type_name: "Packet".to_owned(),
        fields: vec![(
            "bytes".to_owned(),
            LlvmValueRef::OwnedBytes {
                blob: "%allocated".to_owned(),
            },
        )],
    };
    body.clear();
    assert!(crate::task_owned_payload::emit_owned_struct_return(
        &dynamic, &mut body, &mut 0
    ));
    assert!(body.join("\n").contains("i64 0, ptr %allocated)"));
}

#[test]
fn declared_entry_result_wins_over_last_scheduled_scalar() {
    for reversed in [false, true] {
        let mut module = module_with_cpu0();
        push_cpu_node(&mut module, "answer", "cpu.const_i64", vec!["123"]);
        push_cpu_node(&mut module, "induction", "cpu.const_i64", vec!["8"]);
        module.functions.push(yir_core::YirFunction {
            name: "main".to_owned(),
            domain: "cpu".to_owned(),
            role: yir_core::YirFunctionRole::Entry,
            parameters: vec![],
            result: Some(yir_core::YirFunctionResult {
                ty: "i64".to_owned(),
                ownership: yir_core::YirValueOwnership::Value,
                node: "answer".to_owned(),
            }),
            body_nodes: vec!["answer".to_owned(), "induction".to_owned()],
        });
        if reversed {
            module.nodes.reverse();
            module.functions[0].body_nodes.reverse();
        }
        let llvm = emit_module(&module).unwrap();
        let answer = llvm
            .lines()
            .find_map(|line| line.trim().strip_suffix(" = add i64 0, 123"))
            .unwrap();
        let unused = llvm
            .lines()
            .find_map(|line| line.trim().strip_suffix(" = add i64 0, 8"))
            .unwrap();
        assert!(llvm.contains(&format!("ret i64 {answer}\n")), "{llvm}");
        assert!(!llvm.contains(&format!("ret i64 {unused}\n")));
    }
}

#[test]
fn unavailable_declared_entry_result_traps_instead_of_using_an_unrelated_scalar() {
    let mut module = module_with_cpu0();
    push_cpu_const_i64(&mut module, "unrelated", "8");
    let nodes = module
        .nodes
        .iter()
        .map(|node| (node.name.as_str(), node))
        .collect();
    let resources = module
        .resources
        .iter()
        .map(|resource| (resource.name.clone(), resource))
        .collect();
    for registers in [
        BTreeMap::new(),
        BTreeMap::from([("result".to_owned(), LlvmValueRef::Struct(returned()))]),
    ] {
        let emitted = emit_cpu_function(
            &nodes,
            &resources,
            &["unrelated".to_owned()],
            &registers,
            &BTreeMap::new(),
            &BTreeMap::new(),
            &BTreeMap::new(),
            &BTreeMap::new(),
            &crate::default_branch_effect_llvm_emitters(),
            CpuCallScalarKind::I64,
            None,
            None,
            Some("result"),
            false,
            false,
            &mut 0,
        )
        .unwrap();
        assert!(emitted
            .body
            .contains("deferred lowering for declared CPU function result `result`"));
        assert!(
            emitted
                .body
                .ends_with("call void @llvm.trap()\n  unreachable"),
            "{}",
            emitted.body
        );
        assert!(!emitted.body.contains("ret i64"), "{}", emitted.body);
    }
}
