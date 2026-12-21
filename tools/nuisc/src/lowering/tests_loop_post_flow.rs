#[path = "tests_loop_post_flow/branched_carries.rs"]
mod branched_carries;
#[path = "tests_loop_post_flow/controls.rs"]
mod controls;
#[path = "tests_loop_post_flow/nested.rs"]
mod nested;

use super::lower_nir_to_yir_builtin_cpu;
use crate::frontend::parse_nuis_module;

#[test]
fn rejects_general_iterative_while_until_loop_lowering_exists() {
    let module = parse_nuis_module(
        r#"
        mod cpu Main {
          fn main() -> i64 {
            let value: i64 = 0;
            while value < 3 {
              print(value);
            }
            return value;
          }
        }
        "#,
    )
    .unwrap();

    let error = lower_nir_to_yir_builtin_cpu(&module).unwrap_err();
    assert!(error.contains("body does not begin with a supported step prefix"));
    assert!(error.contains("loop state `value`"));
}

#[test]
fn rejects_memory_address_backedge_while_until_general_loop_lowering_exists() {
    let module = parse_nuis_module(
        r#"
        mod cpu Main {
          fn main() -> i64 {
            let step: i64 = 0;
            let total: i64 = 0;
            let tail: ref Node = move(alloc_node(30, null()));
            let head: ref Node = alloc_node(10, tail);
            while step < 2 {
              let head_ref: ref Node = borrow(head);
              let next_ptr: ref Node = load_next(head_ref);
              let tail_ref: ref Node = borrow(next_ptr);
              let total: i64 = total + load_value(head_ref) + load_value(tail_ref);
              borrow_end(tail_ref);
              borrow_end(head_ref);
              let step: i64 = step + 1;
            }
            store_value(head, total + step);
            let final_value: i64 = load_value(head);
            free(head);
            return final_value;
          }
        }
        "#,
    )
    .unwrap();

    let error = lower_nir_to_yir_builtin_cpu(&module).unwrap_err();
    assert!(error.contains("the first body binding `head_ref` is not a supported temp/step prefix"));
    assert!(error.contains("loop state `step`"));
}

#[test]
fn rejects_sync_chained_while_with_future_sibling_carry_dependency() {
    let module = parse_nuis_module(
        r#"
        mod cpu Main {
          fn main() -> i64 {
            let value: i64 = 0;
            let acc: i64 = 0;
            let slot: i64 = 1;
            let buffer: ref Buffer = alloc_buffer(4, 9);
            while value < 3 {
              let value: i64 = value + 1;
              let acc: i64 = acc + load_at(buffer, slot);
              if value > 1 {
                let slot: i64 = slot + value;
              } else {
                let slot: i64 = slot + 0;
              }
            }
            return acc + slot;
          }
        }
        "#,
    )
    .unwrap();

    let error = lower_nir_to_yir_builtin_cpu(&module).unwrap_err();
    assert!(error
        .contains("references sibling carry `slot` before that carry is updated in the loop body"));
}
