use super::*;

#[test]
fn scalar_binding_created_in_both_branches_is_available_after_if() {
    let module = module_with_body(vec![
        NirStmt::Let {
            name: "cond".to_owned(),
            ty: None,
            value: NirExpr::Bool(true),
        },
        NirStmt::If {
            condition: NirExpr::Var("cond".to_owned()),
            then_body: vec![NirStmt::Let {
                name: "x".to_owned(),
                ty: None,
                value: NirExpr::Int(1),
            }],
            else_body: vec![NirStmt::Let {
                name: "x".to_owned(),
                ty: None,
                value: NirExpr::Int(2),
            }],
        },
        NirStmt::Expr(NirExpr::Var("x".to_owned())),
    ]);

    verify_nir_module(&module).unwrap();
}

#[test]
fn scalar_binding_created_in_only_one_branch_is_unbound_after_if() {
    let module = module_with_body(vec![
        NirStmt::Let {
            name: "cond".to_owned(),
            ty: None,
            value: NirExpr::Bool(true),
        },
        NirStmt::If {
            condition: NirExpr::Var("cond".to_owned()),
            then_body: vec![NirStmt::Let {
                name: "x".to_owned(),
                ty: None,
                value: NirExpr::Int(1),
            }],
            else_body: vec![],
        },
        NirStmt::Expr(NirExpr::Var("x".to_owned())),
    ]);

    let error = verify_nir_module(&module).unwrap_err();
    assert!(error.contains("use of unbound value `x`"));
}

#[test]
fn scalar_binding_created_in_surviving_branch_is_available_after_other_branch_returns() {
    let module = module_with_body(vec![
        NirStmt::Let {
            name: "cond".to_owned(),
            ty: None,
            value: NirExpr::Bool(true),
        },
        NirStmt::If {
            condition: NirExpr::Var("cond".to_owned()),
            then_body: vec![NirStmt::Let {
                name: "x".to_owned(),
                ty: None,
                value: NirExpr::Int(1),
            }],
            else_body: vec![NirStmt::Return(Some(NirExpr::Int(-1)))],
        },
        NirStmt::Expr(NirExpr::Var("x".to_owned())),
    ]);

    verify_nir_module(&module).unwrap();
}

#[test]
fn branch_local_borrow_alias_created_in_both_branches_can_be_ended_after_if() {
    let module = module_with_body(vec![
        NirStmt::Let {
            name: "cond".to_owned(),
            ty: None,
            value: NirExpr::Bool(true),
        },
        NirStmt::Let {
            name: "head".to_owned(),
            ty: None,
            value: NirExpr::Move(Box::new(NirExpr::AllocNode {
                value: Box::new(NirExpr::Int(10)),
                next: Box::new(NirExpr::Null),
            })),
        },
        NirStmt::If {
            condition: NirExpr::Var("cond".to_owned()),
            then_body: vec![NirStmt::Let {
                name: "head_ref".to_owned(),
                ty: None,
                value: NirExpr::Borrow(Box::new(NirExpr::Var("head".to_owned()))),
            }],
            else_body: vec![NirStmt::Let {
                name: "head_ref".to_owned(),
                ty: None,
                value: NirExpr::Borrow(Box::new(NirExpr::Var("head".to_owned()))),
            }],
        },
        NirStmt::Expr(NirExpr::BorrowEnd(Box::new(NirExpr::Var(
            "head_ref".to_owned(),
        )))),
        NirStmt::Expr(NirExpr::StoreValue {
            target: Box::new(NirExpr::Var("head".to_owned())),
            value: Box::new(NirExpr::Int(77)),
        }),
    ]);

    verify_nir_module(&module).unwrap();
}

#[test]
fn branch_local_borrow_alias_created_in_both_branches_keeps_owner_borrow_active_after_if() {
    let module = module_with_body(vec![
        NirStmt::Let {
            name: "cond".to_owned(),
            ty: None,
            value: NirExpr::Bool(true),
        },
        NirStmt::Let {
            name: "head".to_owned(),
            ty: None,
            value: NirExpr::Move(Box::new(NirExpr::AllocNode {
                value: Box::new(NirExpr::Int(10)),
                next: Box::new(NirExpr::Null),
            })),
        },
        NirStmt::If {
            condition: NirExpr::Var("cond".to_owned()),
            then_body: vec![NirStmt::Let {
                name: "head_ref".to_owned(),
                ty: None,
                value: NirExpr::Borrow(Box::new(NirExpr::Var("head".to_owned()))),
            }],
            else_body: vec![NirStmt::Let {
                name: "head_ref".to_owned(),
                ty: None,
                value: NirExpr::Borrow(Box::new(NirExpr::Var("head".to_owned()))),
            }],
        },
        NirStmt::Expr(NirExpr::StoreValue {
            target: Box::new(NirExpr::Var("head".to_owned())),
            value: Box::new(NirExpr::Int(77)),
        }),
    ]);

    let error = verify_nir_module(&module).unwrap_err();
    assert!(error.contains("cannot write `head` while borrow(s) are active"));
}

#[test]
fn owner_write_after_loop_local_borrow_is_rejected() {
    let module = module_with_body(vec![
        NirStmt::Let {
            name: "cond".to_owned(),
            ty: None,
            value: NirExpr::Bool(true),
        },
        NirStmt::Let {
            name: "head".to_owned(),
            ty: None,
            value: NirExpr::Move(Box::new(NirExpr::AllocNode {
                value: Box::new(NirExpr::Int(10)),
                next: Box::new(NirExpr::Null),
            })),
        },
        NirStmt::While {
            condition: NirExpr::Var("cond".to_owned()),
            body: vec![NirStmt::Let {
                name: "head_ref".to_owned(),
                ty: None,
                value: NirExpr::Borrow(Box::new(NirExpr::Var("head".to_owned()))),
            }],
        },
        NirStmt::Expr(NirExpr::StoreValue {
            target: Box::new(NirExpr::Var("head".to_owned())),
            value: Box::new(NirExpr::Int(77)),
        }),
    ]);

    let error = verify_nir_module(&module).unwrap_err();
    assert!(error.contains("cannot write `head` while borrow(s) are active"));
}

#[test]
fn owner_write_after_preloop_borrow_and_loop_borrow_end_is_rejected() {
    let module = module_with_body(vec![
        NirStmt::Let {
            name: "cond".to_owned(),
            ty: None,
            value: NirExpr::Bool(true),
        },
        NirStmt::Let {
            name: "head".to_owned(),
            ty: None,
            value: NirExpr::Move(Box::new(NirExpr::AllocNode {
                value: Box::new(NirExpr::Int(10)),
                next: Box::new(NirExpr::Null),
            })),
        },
        NirStmt::Let {
            name: "head_ref".to_owned(),
            ty: None,
            value: NirExpr::Borrow(Box::new(NirExpr::Var("head".to_owned()))),
        },
        NirStmt::While {
            condition: NirExpr::Var("cond".to_owned()),
            body: vec![NirStmt::Expr(NirExpr::BorrowEnd(Box::new(NirExpr::Var(
                "head_ref".to_owned(),
            ))))],
        },
        NirStmt::Expr(NirExpr::StoreValue {
            target: Box::new(NirExpr::Var("head".to_owned())),
            value: Box::new(NirExpr::Int(77)),
        }),
    ]);

    let error = verify_nir_module(&module).unwrap_err();
    assert!(error.contains("cannot write `head` while borrow(s) are active"));
}

#[test]
fn owner_write_after_balanced_loop_local_borrow_is_allowed() {
    let module = module_with_body(vec![
        NirStmt::Let {
            name: "cond".to_owned(),
            ty: None,
            value: NirExpr::Bool(true),
        },
        NirStmt::Let {
            name: "head".to_owned(),
            ty: None,
            value: NirExpr::Move(Box::new(NirExpr::AllocNode {
                value: Box::new(NirExpr::Int(10)),
                next: Box::new(NirExpr::Null),
            })),
        },
        NirStmt::While {
            condition: NirExpr::Var("cond".to_owned()),
            body: vec![
                NirStmt::Let {
                    name: "head_ref".to_owned(),
                    ty: None,
                    value: NirExpr::Borrow(Box::new(NirExpr::Var("head".to_owned()))),
                },
                NirStmt::Expr(NirExpr::BorrowEnd(Box::new(NirExpr::Var(
                    "head_ref".to_owned(),
                )))),
            ],
        },
        NirStmt::Expr(NirExpr::StoreValue {
            target: Box::new(NirExpr::Var("head".to_owned())),
            value: Box::new(NirExpr::Int(77)),
        }),
    ]);

    verify_nir_module(&module).unwrap();
}

#[test]
fn loop_local_binding_is_unbound_after_while() {
    let module = module_with_body(vec![
        NirStmt::Let {
            name: "cond".to_owned(),
            ty: None,
            value: NirExpr::Bool(true),
        },
        NirStmt::While {
            condition: NirExpr::Var("cond".to_owned()),
            body: vec![NirStmt::Let {
                name: "x".to_owned(),
                ty: None,
                value: NirExpr::Int(1),
            }],
        },
        NirStmt::Expr(NirExpr::Var("x".to_owned())),
    ]);

    let error = verify_nir_module(&module).unwrap_err();
    assert!(error.contains("use of unbound value `x`"));
}

#[test]
fn rebinding_can_reference_previous_binding_value() {
    let module = module_with_body(vec![
        NirStmt::Let {
            name: "value".to_owned(),
            ty: None,
            value: NirExpr::Int(1),
        },
        NirStmt::Let {
            name: "value".to_owned(),
            ty: None,
            value: NirExpr::Binary {
                op: NirBinaryOp::Add,
                lhs: Box::new(NirExpr::Var("value".to_owned())),
                rhs: Box::new(NirExpr::Int(1)),
            },
        },
        NirStmt::Expr(NirExpr::Var("value".to_owned())),
    ]);

    verify_nir_module(&module).unwrap();
}

#[test]
fn loop_carry_rebinding_can_reference_previous_binding_value() {
    let module = module_with_body(vec![
        NirStmt::Let {
            name: "value".to_owned(),
            ty: None,
            value: NirExpr::Int(0),
        },
        NirStmt::While {
            condition: NirExpr::Binary {
                op: NirBinaryOp::Lt,
                lhs: Box::new(NirExpr::Var("value".to_owned())),
                rhs: Box::new(NirExpr::Int(3)),
            },
            body: vec![NirStmt::Let {
                name: "value".to_owned(),
                ty: None,
                value: NirExpr::Binary {
                    op: NirBinaryOp::Add,
                    lhs: Box::new(NirExpr::Var("value".to_owned())),
                    rhs: Box::new(NirExpr::Int(1)),
                },
            }],
        },
        NirStmt::Expr(NirExpr::Var("value".to_owned())),
    ]);

    verify_nir_module(&module).unwrap();
}

#[test]
fn owner_write_after_loop_balanced_traversal_borrows_is_allowed() {
    let module = module_with_body(vec![
        NirStmt::Let {
            name: "cond".to_owned(),
            ty: None,
            value: NirExpr::Bool(true),
        },
        NirStmt::Let {
            name: "tail".to_owned(),
            ty: None,
            value: NirExpr::Move(Box::new(NirExpr::AllocNode {
                value: Box::new(NirExpr::Int(30)),
                next: Box::new(NirExpr::Null),
            })),
        },
        NirStmt::Let {
            name: "head".to_owned(),
            ty: None,
            value: NirExpr::Move(Box::new(NirExpr::AllocNode {
                value: Box::new(NirExpr::Int(10)),
                next: Box::new(NirExpr::Var("tail".to_owned())),
            })),
        },
        NirStmt::While {
            condition: NirExpr::Var("cond".to_owned()),
            body: vec![
                NirStmt::Let {
                    name: "head_ref".to_owned(),
                    ty: None,
                    value: NirExpr::Borrow(Box::new(NirExpr::Var("head".to_owned()))),
                },
                NirStmt::Let {
                    name: "next_ptr".to_owned(),
                    ty: None,
                    value: NirExpr::LoadNext(Box::new(NirExpr::Var("head_ref".to_owned()))),
                },
                NirStmt::Expr(NirExpr::BorrowEnd(Box::new(NirExpr::Var(
                    "next_ptr".to_owned(),
                )))),
                NirStmt::Expr(NirExpr::BorrowEnd(Box::new(NirExpr::Var(
                    "head_ref".to_owned(),
                )))),
            ],
        },
        NirStmt::Expr(NirExpr::StoreValue {
            target: Box::new(NirExpr::Var("head".to_owned())),
            value: Box::new(NirExpr::Int(77)),
        }),
    ]);

    verify_nir_module(&module).unwrap();
}

#[test]
fn owner_write_after_loop_with_unbalanced_traversal_borrow_is_rejected() {
    let module = module_with_body(vec![
        NirStmt::Let {
            name: "cond".to_owned(),
            ty: None,
            value: NirExpr::Bool(true),
        },
        NirStmt::Let {
            name: "tail".to_owned(),
            ty: None,
            value: NirExpr::Move(Box::new(NirExpr::AllocNode {
                value: Box::new(NirExpr::Int(30)),
                next: Box::new(NirExpr::Null),
            })),
        },
        NirStmt::Let {
            name: "head".to_owned(),
            ty: None,
            value: NirExpr::Move(Box::new(NirExpr::AllocNode {
                value: Box::new(NirExpr::Int(10)),
                next: Box::new(NirExpr::Var("tail".to_owned())),
            })),
        },
        NirStmt::While {
            condition: NirExpr::Var("cond".to_owned()),
            body: vec![
                NirStmt::Let {
                    name: "head_ref".to_owned(),
                    ty: None,
                    value: NirExpr::Borrow(Box::new(NirExpr::Var("head".to_owned()))),
                },
                NirStmt::Let {
                    name: "next_ptr".to_owned(),
                    ty: None,
                    value: NirExpr::LoadNext(Box::new(NirExpr::Var("head_ref".to_owned()))),
                },
                NirStmt::Expr(NirExpr::BorrowEnd(Box::new(NirExpr::Var(
                    "next_ptr".to_owned(),
                )))),
            ],
        },
        NirStmt::Expr(NirExpr::StoreValue {
            target: Box::new(NirExpr::Var("head".to_owned())),
            value: Box::new(NirExpr::Int(77)),
        }),
    ]);

    let error = verify_nir_module(&module).unwrap_err();
    assert!(error.contains("cannot write `head` while borrow(s) are active"));
}

#[test]
fn free_of_traversal_alias_inside_loop_is_rejected() {
    let module = module_with_body(vec![
        NirStmt::Let {
            name: "cond".to_owned(),
            ty: None,
            value: NirExpr::Bool(true),
        },
        NirStmt::Let {
            name: "tail".to_owned(),
            ty: None,
            value: NirExpr::Move(Box::new(NirExpr::AllocNode {
                value: Box::new(NirExpr::Int(30)),
                next: Box::new(NirExpr::Null),
            })),
        },
        NirStmt::Let {
            name: "head".to_owned(),
            ty: None,
            value: NirExpr::Move(Box::new(NirExpr::AllocNode {
                value: Box::new(NirExpr::Int(10)),
                next: Box::new(NirExpr::Var("tail".to_owned())),
            })),
        },
        NirStmt::While {
            condition: NirExpr::Var("cond".to_owned()),
            body: vec![
                NirStmt::Let {
                    name: "head_ref".to_owned(),
                    ty: None,
                    value: NirExpr::Borrow(Box::new(NirExpr::Var("head".to_owned()))),
                },
                NirStmt::Let {
                    name: "next_ptr".to_owned(),
                    ty: None,
                    value: NirExpr::LoadNext(Box::new(NirExpr::Var("head_ref".to_owned()))),
                },
                NirStmt::Expr(NirExpr::Free(Box::new(NirExpr::Var("next_ptr".to_owned())))),
            ],
        },
    ]);

    let error = verify_nir_module(&module).unwrap_err();
    assert!(error.contains("free(...) expects owned address"));
    assert!(error.contains("borrowed traversal alias"));
}

#[test]
fn owner_use_after_while_body_move_is_rejected() {
    let module = module_with_body(vec![
        NirStmt::Let {
            name: "cond".to_owned(),
            ty: None,
            value: NirExpr::Bool(true),
        },
        NirStmt::Let {
            name: "head".to_owned(),
            ty: None,
            value: NirExpr::Move(Box::new(NirExpr::AllocNode {
                value: Box::new(NirExpr::Int(10)),
                next: Box::new(NirExpr::Null),
            })),
        },
        NirStmt::While {
            condition: NirExpr::Var("cond".to_owned()),
            body: vec![NirStmt::Let {
                name: "taken".to_owned(),
                ty: None,
                value: NirExpr::Move(Box::new(NirExpr::Var("head".to_owned()))),
            }],
        },
        NirStmt::Expr(NirExpr::LoadValue(Box::new(NirExpr::Var(
            "head".to_owned(),
        )))),
    ]);

    let error = verify_nir_module(&module).unwrap_err();
    assert!(error.contains("use of moved value `head`"));
}
