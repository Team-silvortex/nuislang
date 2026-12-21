use super::module_with_body;
use nuis_semantics::model::{NirExpr, NirStmt};
use nuisc::nir_verify::verify_nir_module;

#[test]
fn glm_verifier_accepts_task_result_fanin_staged_through_buffer() {
    let module = module_with_body(vec![
        NirStmt::Let {
            name: "head".to_owned(),
            ty: None,
            value: NirExpr::Move(Box::new(NirExpr::AllocNode {
                value: Box::new(NirExpr::Int(7)),
                next: Box::new(NirExpr::Null),
            })),
        },
        NirStmt::Let {
            name: "head_ref".to_owned(),
            ty: None,
            value: NirExpr::Borrow(Box::new(NirExpr::Var("head".to_owned()))),
        },
        NirStmt::Let {
            name: "seed".to_owned(),
            ty: None,
            value: NirExpr::LoadValue(Box::new(NirExpr::Var("head_ref".to_owned()))),
        },
        NirStmt::Expr(NirExpr::BorrowEnd(Box::new(NirExpr::Var(
            "head_ref".to_owned(),
        )))),
        NirStmt::Expr(NirExpr::Free(Box::new(NirExpr::Var("head".to_owned())))),
        NirStmt::Let {
            name: "alpha_result".to_owned(),
            ty: None,
            value: NirExpr::CpuJoinResult(Box::new(NirExpr::CpuSpawn {
                callee: "alpha".to_owned(),
                args: vec![NirExpr::Var("seed".to_owned())],
            })),
        },
        NirStmt::Let {
            name: "beta_result".to_owned(),
            ty: None,
            value: NirExpr::CpuJoinResult(Box::new(NirExpr::CpuSpawn {
                callee: "beta".to_owned(),
                args: vec![NirExpr::Var("seed".to_owned())],
            })),
        },
        NirStmt::Let {
            name: "scratch".to_owned(),
            ty: None,
            value: NirExpr::Move(Box::new(NirExpr::AllocBuffer {
                len: Box::new(NirExpr::Int(2)),
                fill: Box::new(NirExpr::Int(0)),
            })),
        },
        NirStmt::If {
            condition: NirExpr::CpuTaskCompleted(Box::new(NirExpr::Var("alpha_result".to_owned()))),
            then_body: vec![NirStmt::Expr(NirExpr::StoreAt {
                buffer: Box::new(NirExpr::Var("scratch".to_owned())),
                index: Box::new(NirExpr::Int(0)),
                value: Box::new(NirExpr::CpuTaskValue(Box::new(NirExpr::Var(
                    "alpha_result".to_owned(),
                )))),
            })],
            else_body: vec![],
        },
        NirStmt::If {
            condition: NirExpr::CpuTaskCompleted(Box::new(NirExpr::Var("beta_result".to_owned()))),
            then_body: vec![NirStmt::Expr(NirExpr::StoreAt {
                buffer: Box::new(NirExpr::Var("scratch".to_owned())),
                index: Box::new(NirExpr::Int(1)),
                value: Box::new(NirExpr::CpuTaskValue(Box::new(NirExpr::Var(
                    "beta_result".to_owned(),
                )))),
            })],
            else_body: vec![],
        },
        NirStmt::Expr(NirExpr::LoadAt {
            buffer: Box::new(NirExpr::Var("scratch".to_owned())),
            index: Box::new(NirExpr::Int(0)),
        }),
        NirStmt::Expr(NirExpr::LoadAt {
            buffer: Box::new(NirExpr::Var("scratch".to_owned())),
            index: Box::new(NirExpr::Int(1)),
        }),
        NirStmt::Expr(NirExpr::Free(Box::new(NirExpr::Var("scratch".to_owned())))),
    ]);

    verify_nir_module(&module).unwrap();
}

#[test]
fn glm_verifier_rejects_join_result_after_join_of_same_task() {
    let module = module_with_body(vec![
        NirStmt::Let {
            name: "task".to_owned(),
            ty: None,
            value: NirExpr::Move(Box::new(NirExpr::AllocNode {
                value: Box::new(NirExpr::Int(10)),
                next: Box::new(NirExpr::Null),
            })),
        },
        NirStmt::Expr(NirExpr::CpuJoin(Box::new(NirExpr::Var("task".to_owned())))),
        NirStmt::Expr(NirExpr::CpuJoinResult(Box::new(NirExpr::Var(
            "task".to_owned(),
        )))),
    ]);

    let error = verify_nir_module(&module).unwrap_err();
    assert!(error.contains("use of moved value `task`"));
}

#[test]
fn glm_verifier_rejects_join_result_after_cancel_of_same_task() {
    let module = module_with_body(vec![
        NirStmt::Let {
            name: "task".to_owned(),
            ty: None,
            value: NirExpr::Move(Box::new(NirExpr::AllocNode {
                value: Box::new(NirExpr::Int(10)),
                next: Box::new(NirExpr::Null),
            })),
        },
        NirStmt::Expr(NirExpr::CpuCancel(Box::new(NirExpr::Var(
            "task".to_owned(),
        )))),
        NirStmt::Expr(NirExpr::CpuJoinResult(Box::new(NirExpr::Var(
            "task".to_owned(),
        )))),
    ]);

    let error = verify_nir_module(&module).unwrap_err();
    assert!(error.contains("use of moved value `task`"));
}

#[test]
fn glm_verifier_rejects_join_result_after_timeout_of_same_task() {
    let module = module_with_body(vec![
        NirStmt::Let {
            name: "task".to_owned(),
            ty: None,
            value: NirExpr::Move(Box::new(NirExpr::AllocNode {
                value: Box::new(NirExpr::Int(10)),
                next: Box::new(NirExpr::Null),
            })),
        },
        NirStmt::Expr(NirExpr::CpuTimeout {
            task: Box::new(NirExpr::Var("task".to_owned())),
            limit: Box::new(NirExpr::Int(16)),
        }),
        NirStmt::Expr(NirExpr::CpuJoinResult(Box::new(NirExpr::Var(
            "task".to_owned(),
        )))),
    ]);

    let error = verify_nir_module(&module).unwrap_err();
    assert!(error.contains("use of moved value `task`"));
}

#[test]
fn glm_verifier_accepts_reused_task_result_observation_sequence() {
    let module = module_with_body(vec![
        NirStmt::Let {
            name: "task".to_owned(),
            ty: None,
            value: NirExpr::Move(Box::new(NirExpr::AllocNode {
                value: Box::new(NirExpr::Int(10)),
                next: Box::new(NirExpr::Null),
            })),
        },
        NirStmt::Let {
            name: "result".to_owned(),
            ty: None,
            value: NirExpr::CpuJoinResult(Box::new(NirExpr::Var("task".to_owned()))),
        },
        NirStmt::Expr(NirExpr::CpuTaskCompleted(Box::new(NirExpr::Var(
            "result".to_owned(),
        )))),
        NirStmt::Expr(NirExpr::CpuTaskValue(Box::new(NirExpr::Var(
            "result".to_owned(),
        )))),
    ]);

    verify_nir_module(&module).unwrap();
}

#[test]
fn glm_verifier_accepts_task_value_inside_completed_branch() {
    let module = module_with_body(vec![
        NirStmt::Let {
            name: "task".to_owned(),
            ty: None,
            value: NirExpr::Move(Box::new(NirExpr::AllocNode {
                value: Box::new(NirExpr::Int(10)),
                next: Box::new(NirExpr::Null),
            })),
        },
        NirStmt::Let {
            name: "result".to_owned(),
            ty: None,
            value: NirExpr::CpuJoinResult(Box::new(NirExpr::Var("task".to_owned()))),
        },
        NirStmt::If {
            condition: NirExpr::CpuTaskCompleted(Box::new(NirExpr::Var("result".to_owned()))),
            then_body: vec![NirStmt::Expr(NirExpr::CpuTaskValue(Box::new(
                NirExpr::Var("result".to_owned()),
            )))],
            else_body: vec![],
        },
    ]);

    verify_nir_module(&module).unwrap();
}

#[test]
fn glm_verifier_rejects_task_value_inside_timed_out_branch() {
    let module = module_with_body(vec![
        NirStmt::Let {
            name: "task".to_owned(),
            ty: None,
            value: NirExpr::Move(Box::new(NirExpr::AllocNode {
                value: Box::new(NirExpr::Int(10)),
                next: Box::new(NirExpr::Null),
            })),
        },
        NirStmt::Let {
            name: "result".to_owned(),
            ty: None,
            value: NirExpr::CpuJoinResult(Box::new(NirExpr::Var("task".to_owned()))),
        },
        NirStmt::If {
            condition: NirExpr::CpuTaskTimedOut(Box::new(NirExpr::Var("result".to_owned()))),
            then_body: vec![NirStmt::Expr(NirExpr::CpuTaskValue(Box::new(
                NirExpr::Var("result".to_owned()),
            )))],
            else_body: vec![],
        },
    ]);

    let error = verify_nir_module(&module).unwrap_err();
    assert!(
        error.contains("cannot extract task_value from `result` on a non-completed lifecycle path")
    );
}

#[test]
fn glm_verifier_rejects_task_value_inside_cancelled_branch() {
    let module = module_with_body(vec![
        NirStmt::Let {
            name: "task".to_owned(),
            ty: None,
            value: NirExpr::Move(Box::new(NirExpr::AllocNode {
                value: Box::new(NirExpr::Int(10)),
                next: Box::new(NirExpr::Null),
            })),
        },
        NirStmt::Let {
            name: "result".to_owned(),
            ty: None,
            value: NirExpr::CpuJoinResult(Box::new(NirExpr::Var("task".to_owned()))),
        },
        NirStmt::If {
            condition: NirExpr::CpuTaskCancelled(Box::new(NirExpr::Var("result".to_owned()))),
            then_body: vec![NirStmt::Expr(NirExpr::CpuTaskValue(Box::new(
                NirExpr::Var("result".to_owned()),
            )))],
            else_body: vec![],
        },
    ]);

    let error = verify_nir_module(&module).unwrap_err();
    assert!(
        error.contains("cannot extract task_value from `result` on a non-completed lifecycle path")
    );
}

#[test]
fn glm_verifier_accepts_task_value_on_rhs_of_completed_and_condition() {
    let module = module_with_body(vec![
        NirStmt::Let {
            name: "task".to_owned(),
            ty: None,
            value: NirExpr::Move(Box::new(NirExpr::AllocNode {
                value: Box::new(NirExpr::Int(10)),
                next: Box::new(NirExpr::Null),
            })),
        },
        NirStmt::Let {
            name: "result".to_owned(),
            ty: None,
            value: NirExpr::CpuJoinResult(Box::new(NirExpr::Var("task".to_owned()))),
        },
        NirStmt::If {
            condition: NirExpr::Binary {
                op: nuis_semantics::model::NirBinaryOp::And,
                lhs: Box::new(NirExpr::CpuTaskCompleted(Box::new(NirExpr::Var(
                    "result".to_owned(),
                )))),
                rhs: Box::new(NirExpr::Binary {
                    op: nuis_semantics::model::NirBinaryOp::Gt,
                    lhs: Box::new(NirExpr::CpuTaskValue(Box::new(NirExpr::Var(
                        "result".to_owned(),
                    )))),
                    rhs: Box::new(NirExpr::Int(0)),
                }),
            },
            then_body: vec![],
            else_body: vec![],
        },
    ]);

    verify_nir_module(&module).unwrap();
}

#[test]
fn glm_verifier_rejects_task_value_inside_else_of_completed_branch() {
    let module = module_with_body(vec![
        NirStmt::Let {
            name: "task".to_owned(),
            ty: None,
            value: NirExpr::Move(Box::new(NirExpr::AllocNode {
                value: Box::new(NirExpr::Int(10)),
                next: Box::new(NirExpr::Null),
            })),
        },
        NirStmt::Let {
            name: "result".to_owned(),
            ty: None,
            value: NirExpr::CpuJoinResult(Box::new(NirExpr::Var("task".to_owned()))),
        },
        NirStmt::If {
            condition: NirExpr::CpuTaskCompleted(Box::new(NirExpr::Var("result".to_owned()))),
            then_body: vec![],
            else_body: vec![NirStmt::Expr(NirExpr::CpuTaskValue(Box::new(
                NirExpr::Var("result".to_owned()),
            )))],
        },
    ]);

    let error = verify_nir_module(&module).unwrap_err();
    assert!(
        error.contains("cannot extract task_value from `result` on a non-completed lifecycle path")
    );
}

#[test]
fn glm_verifier_rejects_task_value_on_rhs_of_completed_or_condition() {
    let module = module_with_body(vec![
        NirStmt::Let {
            name: "task".to_owned(),
            ty: None,
            value: NirExpr::Move(Box::new(NirExpr::AllocNode {
                value: Box::new(NirExpr::Int(10)),
                next: Box::new(NirExpr::Null),
            })),
        },
        NirStmt::Let {
            name: "result".to_owned(),
            ty: None,
            value: NirExpr::CpuJoinResult(Box::new(NirExpr::Var("task".to_owned()))),
        },
        NirStmt::If {
            condition: NirExpr::Binary {
                op: nuis_semantics::model::NirBinaryOp::Or,
                lhs: Box::new(NirExpr::CpuTaskCompleted(Box::new(NirExpr::Var(
                    "result".to_owned(),
                )))),
                rhs: Box::new(NirExpr::Binary {
                    op: nuis_semantics::model::NirBinaryOp::Gt,
                    lhs: Box::new(NirExpr::CpuTaskValue(Box::new(NirExpr::Var(
                        "result".to_owned(),
                    )))),
                    rhs: Box::new(NirExpr::Int(0)),
                }),
            },
            then_body: vec![],
            else_body: vec![],
        },
    ]);

    let error = verify_nir_module(&module).unwrap_err();
    assert!(
        error.contains("cannot extract task_value from `result` on a non-completed lifecycle path")
    );
}

#[test]
fn glm_verifier_accepts_task_value_on_rhs_of_completed_and_while_condition() {
    let module = module_with_body(vec![
        NirStmt::Let {
            name: "task".to_owned(),
            ty: None,
            value: NirExpr::Move(Box::new(NirExpr::AllocNode {
                value: Box::new(NirExpr::Int(10)),
                next: Box::new(NirExpr::Null),
            })),
        },
        NirStmt::Let {
            name: "result".to_owned(),
            ty: None,
            value: NirExpr::CpuJoinResult(Box::new(NirExpr::Var("task".to_owned()))),
        },
        NirStmt::While {
            condition: NirExpr::Binary {
                op: nuis_semantics::model::NirBinaryOp::And,
                lhs: Box::new(NirExpr::CpuTaskCompleted(Box::new(NirExpr::Var(
                    "result".to_owned(),
                )))),
                rhs: Box::new(NirExpr::Binary {
                    op: nuis_semantics::model::NirBinaryOp::Gt,
                    lhs: Box::new(NirExpr::CpuTaskValue(Box::new(NirExpr::Var(
                        "result".to_owned(),
                    )))),
                    rhs: Box::new(NirExpr::Int(0)),
                }),
            },
            body: vec![NirStmt::Break],
        },
    ]);

    verify_nir_module(&module).unwrap();
}

#[test]
fn glm_verifier_rejects_task_value_on_rhs_of_completed_or_while_condition() {
    let module = module_with_body(vec![
        NirStmt::Let {
            name: "task".to_owned(),
            ty: None,
            value: NirExpr::Move(Box::new(NirExpr::AllocNode {
                value: Box::new(NirExpr::Int(10)),
                next: Box::new(NirExpr::Null),
            })),
        },
        NirStmt::Let {
            name: "result".to_owned(),
            ty: None,
            value: NirExpr::CpuJoinResult(Box::new(NirExpr::Var("task".to_owned()))),
        },
        NirStmt::While {
            condition: NirExpr::Binary {
                op: nuis_semantics::model::NirBinaryOp::Or,
                lhs: Box::new(NirExpr::CpuTaskCompleted(Box::new(NirExpr::Var(
                    "result".to_owned(),
                )))),
                rhs: Box::new(NirExpr::Binary {
                    op: nuis_semantics::model::NirBinaryOp::Gt,
                    lhs: Box::new(NirExpr::CpuTaskValue(Box::new(NirExpr::Var(
                        "result".to_owned(),
                    )))),
                    rhs: Box::new(NirExpr::Int(0)),
                }),
            },
            body: vec![NirStmt::Break],
        },
    ]);

    let error = verify_nir_module(&module).unwrap_err();
    assert!(
        error.contains("cannot extract task_value from `result` on a non-completed lifecycle path")
    );
}
