use super::{lower_nir_to_yir_builtin_cpu, parse_nuis_module};

#[test]
fn lowers_nested_if_breaking_after_branching_carry_into_loop_while_scalar_post_flow_cond_chain() {
    let mut module = parse_nuis_module(
        r#"
        mod cpu Main {
          fn main() -> i64 {
            let value: i64 = 0;
            let acc: i64 = 0;
            while value < 6 {
              let value: i64 = value + 1;
              if value > 2 {
                let acc: i64 = acc + value;
              } else {
                let acc: i64 = acc + 0;
              }
              if acc > 4 {
                if acc > 6 {
                  break;
                } else {
                }
              } else {
              }
            }
            return acc;
          }
        }
        "#,
    )
    .unwrap();
    crate::optimize::simplify_nir_module(&mut module);

    let yir = lower_nir_to_yir_builtin_cpu(&module).unwrap();
    let loop_node = yir
        .nodes
        .iter()
        .find(|node| {
            node.op.module == "cpu"
                && node.op.instruction == "loop_while_scalar_post_flow_cond_chain"
        })
        .expect("expected loop_while_scalar_post_flow_cond_chain node");
    assert_eq!(loop_node.op.args[5], "and");
    assert_eq!(loop_node.op.args[6], "carry0_gt");
    assert_eq!(loop_node.op.args[8], "carry0_gt");
    assert_eq!(loop_node.op.args[10], "break");
    assert_eq!(loop_node.op.args[12], "current_gt");
    assert_eq!(loop_node.op.args[14], "add_current");
    assert_eq!(loop_node.op.args[15], "keep");
}

#[test]
fn lowers_nested_match_continuing_after_branching_carry_into_loop_while_scalar_post_flow_cond_chain(
) {
    let mut module = parse_nuis_module(
        r#"
        mod cpu Main {
          fn main() -> i64 {
            let value: i64 = 0;
            let acc: i64 = 0;
            while value < 6 {
              let value: i64 = value + 1;
              if value > 2 {
                let acc: i64 = acc + value;
              } else {
                let acc: i64 = acc + 0;
              }
              match acc {
                5 => { continue; },
                _ => {
                  if acc < 6 {
                    continue;
                  } else {
                  }
                }
              }
            }
            return acc;
          }
        }
        "#,
    )
    .unwrap();
    crate::optimize::simplify_nir_module(&mut module);

    let yir = lower_nir_to_yir_builtin_cpu(&module).unwrap();
    let loop_node = yir
        .nodes
        .iter()
        .find(|node| {
            node.op.module == "cpu"
                && node.op.instruction == "loop_while_scalar_post_flow_cond_chain"
        })
        .expect("expected loop_while_scalar_post_flow_cond_chain node");
    assert_eq!(loop_node.op.args[5], "or");
    assert_eq!(loop_node.op.args[6], "carry0_eq");
    assert_eq!(loop_node.op.args[8], "carry0_lt");
    assert_eq!(loop_node.op.args[10], "continue");
    assert_eq!(loop_node.op.args[12], "current_gt");
    assert_eq!(loop_node.op.args[14], "add_current");
    assert_eq!(loop_node.op.args[15], "keep");
}

#[test]
fn lowers_nested_if_continue_in_then_and_direct_continue_in_else_into_loop_while_scalar_post_flow_cond_chain(
) {
    let mut module = parse_nuis_module(
        r#"
        mod cpu Main {
          fn main() -> i64 {
            let value: i64 = 0;
            let acc: i64 = 0;
            while value < 6 {
              let value: i64 = value + 1;
              if value > 2 {
                let acc: i64 = acc + value;
              } else {
                let acc: i64 = acc + 0;
              }
              if acc > 4 {
                if acc < 8 {
                  continue;
                } else {
                }
              } else {
                continue;
              }
            }
            return acc;
          }
        }
        "#,
    )
    .unwrap();
    crate::optimize::simplify_nir_module(&mut module);

    let yir = lower_nir_to_yir_builtin_cpu(&module).unwrap();
    let loop_node = yir
        .nodes
        .iter()
        .find(|node| {
            node.op.module == "cpu"
                && node.op.instruction == "loop_while_scalar_post_flow_cond_chain"
        })
        .expect("expected loop_while_scalar_post_flow_cond_chain node");
    assert_eq!(loop_node.op.args[5], "or");
    assert!(loop_node.op.args.iter().any(|arg| arg == "carry0_lt"));
    assert!(loop_node.op.args.iter().any(|arg| arg == "carry0_le"));
    assert!(loop_node.op.args.iter().any(|arg| arg == "continue"));
    assert!(loop_node.op.args.iter().any(|arg| arg == "add_current"));
    assert!(loop_node.op.args.iter().any(|arg| arg == "keep"));
}

#[test]
fn lowers_post_flow_break_after_multi_arm_match_helper_carry_into_loop_while_scalar_post_flow_cond_chain(
) {
    let mut module = parse_nuis_module(
        r#"
        mod cpu Main {
          fn update_acc(acc: i64, value: i64) -> i64 {
            match value {
              2 => { return acc + value; },
              3 => { return acc + value; },
              _ => { return acc + 0; }
            }
          }

          fn main() -> i64 {
            let value: i64 = 0;
            let acc: i64 = 0;
            while value < 6 {
              let value: i64 = value + 1;
              let acc: i64 = update_acc(acc, value);
              if acc > 4 {
                break;
              }
            }
            return acc;
          }
        }
        "#,
    )
    .unwrap();
    crate::optimize::simplify_nir_module(&mut module);

    let yir = lower_nir_to_yir_builtin_cpu(&module).unwrap();
    let loop_node = yir
        .nodes
        .iter()
        .find(|node| {
            node.op.module == "cpu"
                && node.op.instruction == "loop_while_scalar_post_flow_cond_chain"
        })
        .expect("expected loop_while_scalar_post_flow_cond_chain node");
    assert_eq!(loop_node.op.args[5], "carry0_gt");
    assert_eq!(loop_node.op.args[7], "break");
    assert_eq!(loop_node.op.args[9], "or");
    assert_eq!(loop_node.op.args[10], "current_eq");
    assert_eq!(loop_node.op.args[12], "current_eq");
    assert_eq!(loop_node.op.args[14], "add_current");
    assert_eq!(loop_node.op.args[15], "keep");
}

#[test]
fn lowers_post_flow_continue_with_recursive_boolean_condition_into_recursive_post_flow_cond_chain()
{
    let mut module = parse_nuis_module(
        r#"
        mod cpu Main {
          fn main() -> i64 {
            let value: i64 = 0;
            let acc: i64 = 0;
            while value < 7 {
              let value: i64 = value + 1;
              if value > 4 {
                let acc: i64 = acc + value;
              } else {
                let acc: i64 = acc + 0;
              }
              if acc > 1 && acc > 3 && acc < 10 {
                continue;
              } else {
              }
            }
            return acc;
          }
        }
        "#,
    )
    .unwrap();
    crate::optimize::simplify_nir_module(&mut module);

    let yir = lower_nir_to_yir_builtin_cpu(&module).unwrap();
    let loop_node = yir
        .nodes
        .iter()
        .find(|node| {
            node.op.module == "cpu"
                && node.op.instruction == "loop_while_scalar_post_flow_cond_chain"
        })
        .expect("expected loop_while_scalar_post_flow_cond_chain node");
    assert_eq!(loop_node.op.args[5], "and");
    assert_eq!(loop_node.op.args[6], "and");
    assert_eq!(loop_node.op.args[7], "carry0_gt");
    assert_eq!(loop_node.op.args[9], "carry0_gt");
    assert_eq!(loop_node.op.args[11], "carry0_lt");
    assert_eq!(loop_node.op.args[13], "continue");
    assert_eq!(loop_node.op.args[15], "current_gt");
    assert_eq!(loop_node.op.args[17], "add_current");
    assert_eq!(loop_node.op.args[18], "keep");
}

#[test]
fn lowers_post_flow_break_after_four_arm_match_helper_carry_into_recursive_post_flow_cond_chain() {
    let mut module = parse_nuis_module(
        r#"
        mod cpu Main {
          fn update_acc(acc: i64, value: i64) -> i64 {
            match value {
              2 => { return acc + value; },
              3 => { return acc + value; },
              4 => { return acc + value; },
              _ => { return acc + 0; }
            }
          }

          fn main() -> i64 {
            let value: i64 = 0;
            let acc: i64 = 0;
            while value < 7 {
              let value: i64 = value + 1;
              let acc: i64 = update_acc(acc, value);
              if acc > 5 {
                break;
              }
            }
            return acc;
          }
        }
        "#,
    )
    .unwrap();
    crate::optimize::simplify_nir_module(&mut module);

    let yir = lower_nir_to_yir_builtin_cpu(&module).unwrap();
    let loop_node = yir
        .nodes
        .iter()
        .find(|node| {
            node.op.module == "cpu"
                && node.op.instruction == "loop_while_scalar_post_flow_cond_chain"
        })
        .expect("expected loop_while_scalar_post_flow_cond_chain node");
    assert_eq!(loop_node.op.args[5], "carry0_gt");
    assert_eq!(loop_node.op.args[7], "break");
    assert_eq!(loop_node.op.args[9], "or");
    assert_eq!(loop_node.op.args[10], "current_eq");
    assert_eq!(loop_node.op.args[12], "or");
    assert_eq!(loop_node.op.args[13], "current_eq");
    assert_eq!(loop_node.op.args[15], "current_eq");
    assert_eq!(loop_node.op.args[17], "add_current");
    assert_eq!(loop_node.op.args[18], "keep");
}
