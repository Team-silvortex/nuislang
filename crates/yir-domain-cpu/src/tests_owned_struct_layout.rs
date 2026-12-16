use super::*;
use yir_core::{Operation, RegisteredMod, ResourceKind, StructValue, VariantUnionValue};

fn resource() -> Resource {
    Resource {
        name: "cpu0".to_owned(),
        kind: ResourceKind::parse("cpu.main"),
    }
}

fn call(layout: &str) -> Node {
    Node {
        name: "owned_call".to_owned(),
        resource: "cpu0".to_owned(),
        op: Operation {
            module: "cpu".to_owned(),
            instruction: "call_owned_struct".to_owned(),
            args: vec!["helper".to_owned(), layout.to_owned()],
        },
    }
}

#[test]
fn canonical_owned_struct_call_produces_default_fields() {
    let value = CpuMod
        .execute(
            &call("Summary{ready:bool;score:i64;ratio:f64}"),
            &resource(),
            &mut ExecutionState::default(),
        )
        .expect("execute canonical owned struct call");
    assert_eq!(
        value,
        Value::Struct(StructValue {
            type_name: "Summary".to_owned(),
            fields: vec![
                ("ready".to_owned(), Value::Bool(false)),
                ("score".to_owned(), Value::Int(0)),
                ("ratio".to_owned(), Value::F64(0.0)),
            ],
        })
    );
}

#[test]
fn canonical_owned_variant_call_produces_default_union() {
    let value = CpuMod
        .execute(
            &call(
                "__nuis_variant_union__Result{tag:i64;Result.Ok:Result.Ok{value:i64};Result.Err:Result.Err{message:String}}",
            ),
            &resource(),
            &mut ExecutionState::default(),
        )
        .expect("execute canonical owned variant call");
    let Value::VariantUnion(VariantUnionValue {
        parent_type_name,
        active_variant,
        variants,
    }) = value
    else {
        panic!("expected variant union")
    };
    assert_eq!(parent_type_name, "Result");
    assert_eq!(active_variant, "Result.Ok");
    assert_eq!(variants.len(), 2);
    assert_eq!(variants["Result.Ok"].fields[0].1, Value::Int(0));
}

#[test]
fn legacy_or_malformed_owned_struct_layout_fails_closed() {
    let error = CpuMod
        .execute(
            &call("Summary|ready:bool,score:i64"),
            &resource(),
            &mut ExecutionState::default(),
        )
        .expect_err("legacy layout must not bypass the canonical parser");
    assert!(error.contains("invalid owned struct layout"));
}

#[test]
fn owned_variant_return_preserves_the_union_shape() {
    let layout = "__nuis_variant_union__Result{tag:i64;Result.Ok:Result.Ok{value:i64};Result.Err:Result.Err{}}";
    let mut state = ExecutionState::default();
    let called = CpuMod
        .execute(&call(layout), &resource(), &mut state)
        .expect("create default variant union");
    state.values.insert("called".to_owned(), called.clone());
    let returned = CpuMod
        .execute(
            &Node {
                name: "owned_return".to_owned(),
                resource: "cpu0".to_owned(),
                op: Operation {
                    module: "cpu".to_owned(),
                    instruction: "return_owned_struct".to_owned(),
                    args: vec!["called".to_owned(), layout.to_owned()],
                },
            },
            &resource(),
            &mut state,
        )
        .expect("return owned variant union");
    assert_eq!(returned, called);
}

fn variant(tag: &str, n: i64) -> Value {
    Value::Struct(StructValue {
        type_name: tag.to_owned(),
        fields: vec![("value".to_owned(), Value::Int(n))],
    })
}

fn select(cond: bool, left: Value, right: Value) -> Value {
    let mut state = ExecutionState::default();
    state.values.insert("cond".to_owned(), Value::Bool(cond));
    state.values.insert("left".to_owned(), left);
    state.values.insert("right".to_owned(), right);
    let node = Node {
        name: "selected".to_owned(),
        resource: "cpu0".to_owned(),
        op: Operation::parse(
            "cpu.select",
            vec!["cond".into(), "left".into(), "right".into()],
        )
        .unwrap(),
    };
    CpuMod.execute(&node, &resource(), &mut state).unwrap()
}

fn check_active(value: Value, tag: &str, expected: i64) {
    let Value::VariantUnion(union) = value else {
        panic!("expected a union")
    };
    assert_eq!(union.active_variant, tag);
    assert_eq!(union.variants.len(), 2);
    assert_eq!(
        Value::Struct(union.variants[tag].clone()),
        variant(tag, expected)
    );
}

#[test]
fn repeated_variant_select_keeps_the_left_struct_payload() {
    let inner = select(false, variant("Result.Ok", 22), variant("Result.Err", 33));
    let ok = variant("Result.Ok", 11);
    check_active(select(false, ok.clone(), inner.clone()), "Result.Err", 33);
    check_active(select(true, ok, inner), "Result.Ok", 11);
}

#[test]
fn repeated_variant_select_keeps_the_right_struct_payload() {
    let inner = select(true, variant("Result.Ok", 22), variant("Result.Err", 33));
    let err = variant("Result.Err", 44);
    check_active(select(true, inner.clone(), err.clone()), "Result.Ok", 22);
    check_active(select(false, inner, err), "Result.Err", 44);
}

#[test]
fn repeated_variant_select_reads_the_chosen_union_when_tags_overlap() {
    for (cond, tag, n) in [(true, "Result.Ok", 22), (false, "Result.Err", 44)] {
        let left = select(true, variant("Result.Ok", 11), variant("Result.Err", 33));
        let right = select(cond, variant("Result.Ok", 22), variant("Result.Err", 44));
        check_active(select(true, left.clone(), right.clone()), "Result.Ok", 11);
        check_active(select(false, left, right), tag, n);
    }
}
