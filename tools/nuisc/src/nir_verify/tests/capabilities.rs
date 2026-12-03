use super::*;

#[test]
fn output_pipe_binding_created_in_both_branches_keeps_pipe_kind_after_if() {
    let module = module_with_body(vec![
        NirStmt::Let {
            name: "cond".to_owned(),
            ty: None,
            value: NirExpr::Bool(true),
        },
        NirStmt::If {
            condition: NirExpr::Var("cond".to_owned()),
            then_body: vec![NirStmt::Let {
                name: "pipe".to_owned(),
                ty: None,
                value: NirExpr::DataOutputPipe(Box::new(NirExpr::Int(1))),
            }],
            else_body: vec![NirStmt::Let {
                name: "pipe".to_owned(),
                ty: None,
                value: NirExpr::DataOutputPipe(Box::new(NirExpr::Int(2))),
            }],
        },
        NirStmt::Expr(NirExpr::DataInputPipe(Box::new(NirExpr::Var(
            "pipe".to_owned(),
        )))),
    ]);

    verify_nir_module(&module).unwrap();
}

#[test]
fn divergent_data_kinds_across_branches_degrade_pipe_capability_after_if() {
    let module = module_with_body(vec![
        NirStmt::Let {
            name: "cond".to_owned(),
            ty: None,
            value: NirExpr::Bool(true),
        },
        NirStmt::If {
            condition: NirExpr::Var("cond".to_owned()),
            then_body: vec![NirStmt::Let {
                name: "pipe".to_owned(),
                ty: None,
                value: NirExpr::DataOutputPipe(Box::new(NirExpr::Int(1))),
            }],
            else_body: vec![NirStmt::Let {
                name: "pipe".to_owned(),
                ty: None,
                value: NirExpr::Int(2),
            }],
        },
        NirStmt::Expr(NirExpr::DataInputPipe(Box::new(NirExpr::Var(
            "pipe".to_owned(),
        )))),
    ]);

    let error = verify_nir_module(&module).unwrap_err();
    assert!(error.contains("data_input_pipe expects output pipe input"));
}

#[test]
fn immutable_window_binding_created_in_both_branches_keeps_window_kind_after_if() {
    let module = module_with_body(vec![
        NirStmt::Let {
            name: "cond".to_owned(),
            ty: None,
            value: NirExpr::Bool(true),
        },
        NirStmt::If {
            condition: NirExpr::Var("cond".to_owned()),
            then_body: vec![NirStmt::Let {
                name: "window".to_owned(),
                ty: None,
                value: NirExpr::DataImmutableWindow {
                    input: Box::new(NirExpr::Int(1)),
                    offset: Box::new(NirExpr::Int(0)),
                    len: Box::new(NirExpr::Int(4)),
                },
            }],
            else_body: vec![NirStmt::Let {
                name: "window".to_owned(),
                ty: None,
                value: NirExpr::DataImmutableWindow {
                    input: Box::new(NirExpr::Int(2)),
                    offset: Box::new(NirExpr::Int(0)),
                    len: Box::new(NirExpr::Int(4)),
                },
            }],
        },
        NirStmt::Expr(NirExpr::DataReadWindow {
            window: Box::new(NirExpr::Var("window".to_owned())),
            index: Box::new(NirExpr::Int(0)),
        }),
    ]);

    verify_nir_module(&module).unwrap();
}

#[test]
fn divergent_window_mutability_across_branches_degrades_write_capability_after_if() {
    let module = module_with_body(vec![
        NirStmt::Let {
            name: "cond".to_owned(),
            ty: None,
            value: NirExpr::Bool(true),
        },
        NirStmt::If {
            condition: NirExpr::Var("cond".to_owned()),
            then_body: vec![NirStmt::Let {
                name: "window".to_owned(),
                ty: None,
                value: NirExpr::DataCopyWindow {
                    input: Box::new(NirExpr::Int(1)),
                    offset: Box::new(NirExpr::Int(0)),
                    len: Box::new(NirExpr::Int(4)),
                },
            }],
            else_body: vec![NirStmt::Let {
                name: "window".to_owned(),
                ty: None,
                value: NirExpr::DataImmutableWindow {
                    input: Box::new(NirExpr::Int(2)),
                    offset: Box::new(NirExpr::Int(0)),
                    len: Box::new(NirExpr::Int(4)),
                },
            }],
        },
        NirStmt::Expr(NirExpr::DataWriteWindow {
            window: Box::new(NirExpr::Var("window".to_owned())),
            index: Box::new(NirExpr::Int(0)),
            value: Box::new(NirExpr::Int(9)),
        }),
    ]);

    let error = verify_nir_module(&module).unwrap_err();
    assert!(error.contains("data_write_window expects mutable window input"));
}

#[test]
fn task_value_after_completed_fact_in_both_branches_is_allowed() {
    let module = module_with_body(vec![
        NirStmt::Let {
            name: "task".to_owned(),
            ty: None,
            value: NirExpr::Int(0),
        },
        NirStmt::If {
            condition: NirExpr::CpuTaskCompleted(Box::new(NirExpr::Var("task".to_owned()))),
            then_body: vec![NirStmt::Expr(NirExpr::CpuTaskValue(Box::new(
                NirExpr::Var("task".to_owned()),
            )))],
            else_body: vec![],
        },
    ]);

    verify_nir_module(&module).unwrap();
}

#[test]
fn task_value_after_completed_fact_in_only_one_branch_is_treated_as_unknown() {
    let module = module_with_body(vec![
        NirStmt::Let {
            name: "cond".to_owned(),
            ty: None,
            value: NirExpr::Bool(true),
        },
        NirStmt::Let {
            name: "task".to_owned(),
            ty: None,
            value: NirExpr::Int(0),
        },
        NirStmt::If {
            condition: NirExpr::Var("cond".to_owned()),
            then_body: vec![NirStmt::Expr(NirExpr::CpuTaskCompleted(Box::new(
                NirExpr::Var("task".to_owned()),
            )))],
            else_body: vec![],
        },
        NirStmt::Expr(NirExpr::CpuTaskValue(Box::new(NirExpr::Var(
            "task".to_owned(),
        )))),
    ]);

    verify_nir_module(&module).unwrap();
}

#[test]
fn task_value_inside_timed_out_condition_branch_is_rejected() {
    let module = module_with_body(vec![
        NirStmt::Let {
            name: "task".to_owned(),
            ty: None,
            value: NirExpr::Int(0),
        },
        NirStmt::If {
            condition: NirExpr::CpuTaskTimedOut(Box::new(NirExpr::Var("task".to_owned()))),
            then_body: vec![NirStmt::Expr(NirExpr::CpuTaskValue(Box::new(
                NirExpr::Var("task".to_owned()),
            )))],
            else_body: vec![],
        },
    ]);

    let error = verify_nir_module(&module).unwrap_err();
    assert!(error.contains("cannot extract task_value from `task`"));
}

#[test]
fn task_value_after_completed_condition_loop_is_treated_as_unknown() {
    let module = module_with_body(vec![
        NirStmt::Let {
            name: "task".to_owned(),
            ty: None,
            value: NirExpr::Int(0),
        },
        NirStmt::While {
            condition: NirExpr::CpuTaskCompleted(Box::new(NirExpr::Var("task".to_owned()))),
            body: vec![],
        },
        NirStmt::Expr(NirExpr::CpuTaskValue(Box::new(NirExpr::Var(
            "task".to_owned(),
        )))),
    ]);

    verify_nir_module(&module).unwrap();
}

#[test]
fn data_input_pipe_requires_output_pipe_source() {
    let module = module_with_body(vec![NirStmt::Expr(NirExpr::DataInputPipe(Box::new(
        NirExpr::Int(7),
    )))]);

    let error = verify_nir_module(&module).unwrap_err();
    assert!(error.contains("data_input_pipe expects output pipe input"));
}

#[test]
fn data_output_pipe_rejects_nested_pipe() {
    let module = module_with_body(vec![NirStmt::Expr(NirExpr::DataOutputPipe(Box::new(
        NirExpr::DataOutputPipe(Box::new(NirExpr::Int(7))),
    )))]);

    let error = verify_nir_module(&module).unwrap_err();
    assert!(error.contains("data_output_pipe cannot wrap nested pipe"));
}

#[test]
fn data_window_rejects_marker_source() {
    let module = module_with_body(vec![NirStmt::Expr(NirExpr::DataCopyWindow {
        input: Box::new(NirExpr::DataMarker("ready".to_owned())),
        offset: Box::new(NirExpr::Int(0)),
        len: Box::new(NirExpr::Int(1)),
    })]);

    let error = verify_nir_module(&module).unwrap_err();
    assert!(error.contains("cannot create nested data window"));
}

#[test]
fn data_window_rejects_nested_window_source() {
    let module = module_with_body(vec![NirStmt::Expr(NirExpr::DataCopyWindow {
        input: Box::new(NirExpr::DataImmutableWindow {
            input: Box::new(NirExpr::Int(7)),
            offset: Box::new(NirExpr::Int(0)),
            len: Box::new(NirExpr::Int(1)),
        }),
        offset: Box::new(NirExpr::Int(0)),
        len: Box::new(NirExpr::Int(1)),
    })]);

    let error = verify_nir_module(&module).unwrap_err();
    assert!(error.contains("cannot create nested data window"));
}

#[test]
fn data_profile_send_rejects_handle_table_source() {
    let module = module_with_body(vec![NirStmt::Expr(NirExpr::DataProfileSendUplink {
        unit: "FabricPlane".to_owned(),
        input: Box::new(NirExpr::DataHandleTable(vec![(
            "host".to_owned(),
            "cpu0".to_owned(),
        )])),
    })]);

    let error = verify_nir_module(&module).unwrap_err();
    assert!(error.contains("data_profile_send cannot wrap illegal window payload"));
}

#[test]
fn data_profile_send_rejects_mutable_window_source() {
    let module = module_with_body(vec![NirStmt::Expr(NirExpr::DataProfileSendUplink {
        unit: "FabricPlane".to_owned(),
        input: Box::new(NirExpr::DataCopyWindow {
            input: Box::new(NirExpr::Int(7)),
            offset: Box::new(NirExpr::Int(0)),
            len: Box::new(NirExpr::Int(1)),
        }),
    })]);

    let error = verify_nir_module(&module).unwrap_err();
    assert!(error.contains("requires immutable window payload"));
}

#[test]
fn data_profile_send_accepts_frozen_window_source() {
    let module = module_with_body(vec![NirStmt::Expr(NirExpr::DataProfileSendUplink {
        unit: "FabricPlane".to_owned(),
        input: Box::new(NirExpr::DataFreezeWindow(Box::new(
            NirExpr::DataCopyWindow {
                input: Box::new(NirExpr::Int(7)),
                offset: Box::new(NirExpr::Int(0)),
                len: Box::new(NirExpr::Int(1)),
            },
        ))),
    })]);

    verify_nir_module(&module).unwrap();
}

#[test]
fn data_write_window_requires_mutable_window_source() {
    let module = module_with_body(vec![NirStmt::Expr(NirExpr::DataWriteWindow {
        window: Box::new(NirExpr::DataImmutableWindow {
            input: Box::new(NirExpr::Int(7)),
            offset: Box::new(NirExpr::Int(0)),
            len: Box::new(NirExpr::Int(1)),
        }),
        index: Box::new(NirExpr::Int(0)),
        value: Box::new(NirExpr::Int(9)),
    })]);

    let error = verify_nir_module(&module).unwrap_err();
    assert!(error.contains("expects mutable window input"));
}

#[test]
fn data_read_window_accepts_immutable_window_source() {
    let module = module_with_body(vec![NirStmt::Expr(NirExpr::DataReadWindow {
        window: Box::new(NirExpr::DataImmutableWindow {
            input: Box::new(NirExpr::Int(7)),
            offset: Box::new(NirExpr::Int(0)),
            len: Box::new(NirExpr::Int(1)),
        }),
        index: Box::new(NirExpr::Int(0)),
    })]);

    verify_nir_module(&module).unwrap();
}

#[test]
fn data_read_window_accepts_data_value_of_window_result() {
    let module = parse_nuis_module(
        r#"
        mod cpu Main { fn main() -> i64 {
            let window: DataResult<Window<i64>> =
              data_result(data_freeze_window(data_copy_window(7, 0, 1)));
            return data_read_window(data_value(window), 0);
          }
        }
        "#,
    )
    .unwrap();

    verify_nir_module(&module).unwrap();
}
