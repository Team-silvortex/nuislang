use super::{compiled_source, Path};

#[test]
fn compiles_hello_thread_mutex_observe_memory_source() {
    let source = Path::new("../../examples/ns/memory/hello_thread_mutex_observe.ns");
    nuisc::pipeline::compile_source_path(source)
        .expect("hello_thread_mutex_observe memory source should compile");
}

#[test]
fn lowers_hello_thread_mutex_observe_memory_source_with_thread_and_lock_shape() {
    let artifacts = compiled_source("../../examples/ns/memory/hello_thread_mutex_observe.ns");

    let mutex_new_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "mutex_new")
        .count();
    let mutex_lock_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "mutex_lock")
        .count();
    let mutex_unlock_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "mutex_unlock")
        .count();
    let thread_spawn_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| {
            node.op.module == "cpu"
                && matches!(
                    node.op.instruction.as_str(),
                    "thread_spawn" | "spawn_thread"
                )
        })
        .count();
    let thread_join_result_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "thread_join_result")
        .count();
    let task_completed_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "task_completed")
        .count();
    let task_value_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "task_value")
        .count();

    assert_eq!(mutex_new_count, 1, "expected one mutex allocation path");
    assert_eq!(
        mutex_lock_count, 2,
        "expected initial and reopened lock paths"
    );
    assert_eq!(mutex_unlock_count, 1, "expected one guard release path");
    assert_eq!(thread_spawn_count, 1, "expected one spawned thread path");
    assert_eq!(
        thread_join_result_count, 1,
        "expected one thread result observation path"
    );
    assert_eq!(
        task_completed_count, 1,
        "expected one completion observer path"
    );
    assert_eq!(
        task_value_count, 1,
        "expected one joined payload extraction"
    );
}

#[test]
fn compiles_hello_thread_mutex_branch_observe_memory_source() {
    let source = Path::new("../../examples/ns/memory/hello_thread_mutex_branch_observe.ns");
    nuisc::pipeline::compile_source_path(source)
        .expect("hello_thread_mutex_branch_observe memory source should compile");
}

#[test]
fn lowers_hello_thread_mutex_branch_observe_memory_source_with_shared_observer_branch_shape() {
    let artifacts =
        compiled_source("../../examples/ns/memory/hello_thread_mutex_branch_observe.ns");

    let mutex_new_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "mutex_new")
        .count();
    let mutex_lock_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "mutex_lock")
        .count();
    let mutex_value_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "mutex_value")
        .count();
    let thread_spawn_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| {
            node.op.module == "cpu"
                && matches!(
                    node.op.instruction.as_str(),
                    "thread_spawn" | "spawn_thread"
                )
        })
        .count();
    let thread_join_result_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "thread_join_result")
        .count();
    let task_completed_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "task_completed")
        .count();
    let task_value_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "task_value")
        .count();
    let select_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "select")
        .count();

    assert_eq!(
        mutex_new_count, 2,
        "expected one mutex allocation per branch source"
    );
    assert_eq!(
        mutex_lock_count, 1,
        "expected one shared mutex_lock after match-selected mutex source"
    );
    assert_eq!(
        mutex_value_count, 1,
        "expected one shared mutex_value observer after guard selection"
    );
    assert_eq!(
        thread_spawn_count, 2,
        "expected one thread spawn per pre-branch thread source"
    );
    assert_eq!(
        thread_join_result_count, 1,
        "expected one shared thread_join_result after thread selection"
    );
    assert_eq!(
        task_completed_count, 1,
        "expected one shared task_completed probe"
    );
    assert_eq!(
        task_value_count, 1,
        "expected one shared task_value observer"
    );
    assert!(
        select_count >= 2,
        "expected select-driven shared observer lowering"
    );
}

#[test]
fn compiles_hello_thread_mutex_branch_suffix_memory_source() {
    let source = Path::new("../../examples/ns/memory/hello_thread_mutex_branch_suffix.ns");
    nuisc::pipeline::compile_source_path(source)
        .expect("hello_thread_mutex_branch_suffix memory source should compile");
}

#[test]
fn lowers_hello_thread_mutex_branch_suffix_memory_source_with_shared_pure_suffix_shape() {
    let artifacts = compiled_source("../../examples/ns/memory/hello_thread_mutex_branch_suffix.ns");

    let mutex_lock_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "mutex_lock")
        .count();
    let mutex_value_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "mutex_value")
        .count();
    let thread_join_result_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "thread_join_result")
        .count();
    let task_completed_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "task_completed")
        .count();
    let task_value_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "task_value")
        .count();
    let add_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "add")
        .count();
    let select_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "select")
        .count();

    assert_eq!(mutex_lock_count, 1, "expected one shared mutex_lock");
    assert_eq!(mutex_value_count, 1, "expected one shared mutex_value");
    assert_eq!(
        thread_join_result_count, 1,
        "expected one shared thread_join_result"
    );
    assert_eq!(
        task_completed_count, 1,
        "expected one shared task_completed"
    );
    assert_eq!(task_value_count, 1, "expected one shared task_value");
    assert!(
        add_count >= 4,
        "expected multi-stage shared pure suffix adds"
    );
    assert!(
        select_count >= 2,
        "expected select-driven branch merging before suffixes"
    );
}
