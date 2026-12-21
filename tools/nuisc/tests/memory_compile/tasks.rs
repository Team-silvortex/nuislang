use super::{compiled_source, Path};

#[test]
fn compiles_hello_task_result_control_flow_memory_source() {
    let source = Path::new("../../examples/ns/memory/hello_task_result_control_flow.ns");
    nuisc::pipeline::compile_source_path(source)
        .expect("hello_task_result_control_flow memory source should compile");
}

#[test]
fn lowers_hello_task_result_control_flow_memory_source_with_unit_error_struct_shape() {
    let artifacts = compiled_source("../../examples/ns/memory/hello_task_result_control_flow.ns");

    assert!(
        artifacts.yir.nodes.iter().any(|node| {
            node.op.module == "cpu"
                && node.op.instruction == "struct"
                && node
                    .op
                    .args
                    .first()
                    .is_some_and(|arg| arg == "Error.InvalidInput")
                && node.op.args.len() == 1
        }),
        "expected unit-variant error path to lower through zero-field cpu.struct"
    );
}

#[test]
fn compiles_hello_task_glm_status_path_memory_source() {
    let source = Path::new("../../examples/ns/memory/hello_task_glm_status_path.ns");
    nuisc::pipeline::compile_source_path(source)
        .expect("hello_task_glm_status_path memory source should compile");
}

#[test]
fn lowers_hello_task_glm_status_path_memory_source_with_task_status_observer_shape() {
    let artifacts = compiled_source("../../examples/ns/memory/hello_task_glm_status_path.ns");

    let join_result_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "join_result")
        .count();
    let completed_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "task_completed")
        .count();
    let timed_out_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "task_timed_out")
        .count();
    let cancelled_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "task_cancelled")
        .count();

    assert_eq!(
        join_result_count, 3,
        "expected three task result observations"
    );
    assert_eq!(completed_count, 1, "expected one completed observer path");
    assert_eq!(timed_out_count, 1, "expected one timed-out observer path");
    assert_eq!(cancelled_count, 1, "expected one cancelled observer path");
}

#[test]
fn compiles_hello_task_glm_lifecycle_path_memory_source() {
    let source = Path::new("../../examples/ns/memory/hello_task_glm_lifecycle_path.ns");
    nuisc::pipeline::compile_source_path(source)
        .expect("hello_task_glm_lifecycle_path memory source should compile");
}

#[test]
fn lowers_hello_task_glm_lifecycle_path_memory_source_with_timeout_cancel_chain_shape() {
    let artifacts = compiled_source("../../examples/ns/memory/hello_task_glm_lifecycle_path.ns");

    let timeout_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "timeout")
        .count();
    let cancel_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "cancel")
        .count();
    let join_result_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "join_result")
        .count();

    assert_eq!(timeout_count, 1, "expected one timeout lifecycle path");
    assert_eq!(cancel_count, 1, "expected one cancel lifecycle path");
    assert_eq!(
        join_result_count, 2,
        "expected one join_result per lifecycle task observation"
    );
}

#[test]
fn compiles_hello_task_glm_value_path_memory_source() {
    let source = Path::new("../../examples/ns/memory/hello_task_glm_value_path.ns");
    nuisc::pipeline::compile_source_path(source)
        .expect("hello_task_glm_value_path memory source should compile");
}

#[test]
fn lowers_hello_task_glm_value_path_memory_source_with_completed_value_shape() {
    let artifacts = compiled_source("../../examples/ns/memory/hello_task_glm_value_path.ns");

    let join_result_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "join_result")
        .count();
    let completed_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "task_completed")
        .count();
    let value_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "task_value")
        .count();

    assert_eq!(join_result_count, 1, "expected one task result observation");
    assert_eq!(completed_count, 1, "expected one completed probe");
    assert_eq!(value_count, 1, "expected one payload extraction path");
}

#[test]
fn compiles_hello_task_glm_compare_memory_source() {
    let source = Path::new("../../examples/ns/memory/hello_task_glm_compare.ns");
    nuisc::pipeline::compile_source_path(source)
        .expect("hello_task_glm_compare memory source should compile");
}

#[test]
fn lowers_hello_task_glm_compare_memory_source_with_join_and_join_result_shape() {
    let artifacts = compiled_source("../../examples/ns/memory/hello_task_glm_compare.ns");

    let join_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "join")
        .count();
    let join_result_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "join_result")
        .count();
    let timeout_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "timeout")
        .count();
    let value_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "task_value")
        .count();

    assert_eq!(join_count, 1, "expected one direct join path");
    assert_eq!(
        join_result_count, 1,
        "expected one observed join_result path"
    );
    assert_eq!(
        timeout_count, 2,
        "expected one timeout per spawned task path"
    );
    assert_eq!(
        value_count, 1,
        "expected one observed payload extraction path"
    );
}

#[test]
fn compiles_hello_task_glm_observe_memory_source() {
    let source = Path::new("../../examples/ns/memory/hello_task_glm_observe.ns");
    nuisc::pipeline::compile_source_path(source)
        .expect("hello_task_glm_observe memory source should compile");
}

#[test]
fn lowers_hello_task_glm_observe_memory_source_with_timeout_observer_shape() {
    let artifacts = compiled_source("../../examples/ns/memory/hello_task_glm_observe.ns");

    let timeout_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "timeout")
        .count();
    let join_result_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "join_result")
        .count();
    let completed_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "task_completed")
        .count();
    let value_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "task_value")
        .count();

    assert_eq!(timeout_count, 1, "expected one timeout wrapper");
    assert_eq!(join_result_count, 1, "expected one observed task result");
    assert_eq!(completed_count, 1, "expected one completed probe");
    assert_eq!(value_count, 1, "expected one observed payload extraction");
}

#[test]
fn compiles_hello_task_glm_boundary_compare_memory_source() {
    let source = Path::new("../../examples/ns/memory/hello_task_glm_boundary_compare.ns");
    nuisc::pipeline::compile_source_path(source)
        .expect("hello_task_glm_boundary_compare memory source should compile");
}

#[test]
fn lowers_hello_task_glm_boundary_compare_memory_source_with_join_timeout_cancel_boundary_shape() {
    let artifacts = compiled_source("../../examples/ns/memory/hello_task_glm_boundary_compare.ns");

    let join_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "join")
        .count();
    let timeout_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "timeout")
        .count();
    let cancel_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "cancel")
        .count();
    let join_result_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "join_result")
        .count();
    let timed_out_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "task_timed_out")
        .count();
    let cancelled_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "task_cancelled")
        .count();

    assert_eq!(join_count, 1, "expected one direct join boundary path");
    assert_eq!(timeout_count, 1, "expected one timeout boundary path");
    assert_eq!(cancel_count, 1, "expected one cancel boundary path");
    assert_eq!(
        join_result_count, 2,
        "expected observed timeout and cancel results"
    );
    assert_eq!(timed_out_count, 1, "expected one timed-out observer path");
    assert_eq!(cancelled_count, 1, "expected one cancelled observer path");
}
