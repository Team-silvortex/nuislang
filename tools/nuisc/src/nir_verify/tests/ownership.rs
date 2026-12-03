use super::*;

#[test]
fn explicit_borrow_end_allows_owner_write() {
    let module = module_with_body(vec![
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
fn lowered_match_with_balanced_borrows_allows_owner_write_after_match() {
    let module = parse_nuis_module(
        r#"
        mod cpu Main {
          fn main() {
            let head: ref Node = move(alloc_node(10, null()));
            match 1 {
              1 => {
                let head_ref: ref Node = borrow(head);
                borrow_end(head_ref);
              }
              _ => {
                let head_ref: ref Node = borrow(head);
                borrow_end(head_ref);
              }
            }
            head.value = 77;
          }
        }
        "#,
    )
    .unwrap();

    verify_nir_module(&module).unwrap();
}

#[test]
fn lowered_match_with_unbalanced_borrows_rejects_owner_write_after_match() {
    let module = parse_nuis_module(
        r#"
        mod cpu Main {
          fn main() {
            let head: ref Node = move(alloc_node(10, null()));
            match 1 {
              1 => {
                let head_ref: ref Node = borrow(head);
              }
              _ => {
                let head_ref: ref Node = borrow(head);
              }
            }
            head.value = 77;
          }
        }
        "#,
    )
    .unwrap();

    let error = verify_nir_module(&module).unwrap_err();
    assert!(error.contains("cannot write `head` while borrow(s) are active"));
}

#[test]
fn fixed_readable_carry_source_helper_accepts_load_value_and_load_at() {
    assert!(expr_is_fixed_readable_carry_source(&NirExpr::LoadValue(
        Box::new(NirExpr::Var("head".to_owned()),)
    )));
    assert!(expr_is_fixed_readable_carry_source(&NirExpr::LoadAt {
        buffer: Box::new(NirExpr::Var("buffer".to_owned())),
        index: Box::new(NirExpr::Int(0)),
    }));
}

#[test]
fn fixed_readable_carry_source_helper_rejects_non_read_memory_shapes() {
    assert!(!expr_is_fixed_readable_carry_source(&NirExpr::LoadNext(
        Box::new(NirExpr::Var("head".to_owned()),)
    )));
    assert!(!expr_is_fixed_readable_carry_source(&NirExpr::StoreAt {
        buffer: Box::new(NirExpr::Var("buffer".to_owned())),
        index: Box::new(NirExpr::Int(0)),
        value: Box::new(NirExpr::Int(9)),
    }));
}

#[test]
fn borrowed_load_value_and_load_at_remain_verifier_valid() {
    let module = module_with_body(vec![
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
        NirStmt::Expr(NirExpr::LoadValue(Box::new(NirExpr::Var(
            "head_ref".to_owned(),
        )))),
        NirStmt::Let {
            name: "buffer".to_owned(),
            ty: None,
            value: NirExpr::AllocBuffer {
                len: Box::new(NirExpr::Int(4)),
                fill: Box::new(NirExpr::Int(0)),
            },
        },
        NirStmt::Let {
            name: "buffer_ref".to_owned(),
            ty: None,
            value: NirExpr::Borrow(Box::new(NirExpr::Var("buffer".to_owned()))),
        },
        NirStmt::Expr(NirExpr::LoadAt {
            buffer: Box::new(NirExpr::Var("buffer_ref".to_owned())),
            index: Box::new(NirExpr::Int(1)),
        }),
    ]);

    verify_nir_module(&module).unwrap();
}

#[test]
fn owner_write_while_borrowed_is_rejected() {
    let module = module_with_body(vec![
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
        NirStmt::Expr(NirExpr::StoreValue {
            target: Box::new(NirExpr::Var("head".to_owned())),
            value: Box::new(NirExpr::Int(77)),
        }),
    ]);

    let error = verify_nir_module(&module).unwrap_err();
    assert!(error.contains("cannot write `head` while borrow(s) are active"));
}

#[test]
fn store_value_with_borrowed_target_is_rejected() {
    let module = module_with_body(vec![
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
        NirStmt::Expr(NirExpr::StoreValue {
            target: Box::new(NirExpr::Var("head_ref".to_owned())),
            value: Box::new(NirExpr::Int(77)),
        }),
    ]);

    let error = verify_nir_module(&module).unwrap_err();
    assert!(error.contains("store_value(..., target) expects owned address"));
    assert!(error.contains("borrowed address alias"));
}

#[test]
fn owner_write_after_conditional_borrow_is_rejected() {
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
            else_body: vec![],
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
fn owner_use_after_conditional_move_is_rejected() {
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
                name: "taken".to_owned(),
                ty: None,
                value: NirExpr::Move(Box::new(NirExpr::Var("head".to_owned()))),
            }],
            else_body: vec![],
        },
        NirStmt::Expr(NirExpr::LoadValue(Box::new(NirExpr::Var(
            "head".to_owned(),
        )))),
    ]);

    let error = verify_nir_module(&module).unwrap_err();
    assert!(error.contains("use of moved value `head`"));
}

#[test]
fn owner_write_after_branch_ended_borrow_is_allowed() {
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
        NirStmt::If {
            condition: NirExpr::Var("cond".to_owned()),
            then_body: vec![NirStmt::Expr(NirExpr::BorrowEnd(Box::new(NirExpr::Var(
                "head_ref".to_owned(),
            ))))],
            else_body: vec![NirStmt::Expr(NirExpr::BorrowEnd(Box::new(NirExpr::Var(
                "head_ref".to_owned(),
            ))))],
        },
        NirStmt::Expr(NirExpr::StoreValue {
            target: Box::new(NirExpr::Var("head".to_owned())),
            value: Box::new(NirExpr::Int(77)),
        }),
    ]);

    verify_nir_module(&module).unwrap();
}

#[test]
fn load_value_from_borrowed_target_is_allowed() {
    let module = module_with_body(vec![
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
        NirStmt::Let {
            name: "value".to_owned(),
            ty: None,
            value: NirExpr::LoadValue(Box::new(NirExpr::Var("head_ref".to_owned()))),
        },
    ]);

    verify_nir_module(&module).unwrap();
}

#[test]
fn load_at_from_borrowed_buffer_is_allowed() {
    let module = module_with_body(vec![
        NirStmt::Let {
            name: "scratch".to_owned(),
            ty: None,
            value: NirExpr::AllocBuffer {
                len: Box::new(NirExpr::Int(4)),
                fill: Box::new(NirExpr::Int(0)),
            },
        },
        NirStmt::Let {
            name: "scratch_ref".to_owned(),
            ty: None,
            value: NirExpr::Borrow(Box::new(NirExpr::Var("scratch".to_owned()))),
        },
        NirStmt::Let {
            name: "value".to_owned(),
            ty: None,
            value: NirExpr::LoadAt {
                buffer: Box::new(NirExpr::Var("scratch_ref".to_owned())),
                index: Box::new(NirExpr::Int(0)),
            },
        },
    ]);

    verify_nir_module(&module).unwrap();
}

#[test]
fn buffer_len_from_borrowed_buffer_is_allowed() {
    let module = module_with_body(vec![
        NirStmt::Let {
            name: "scratch".to_owned(),
            ty: None,
            value: NirExpr::AllocBuffer {
                len: Box::new(NirExpr::Int(4)),
                fill: Box::new(NirExpr::Int(0)),
            },
        },
        NirStmt::Let {
            name: "scratch_ref".to_owned(),
            ty: None,
            value: NirExpr::Borrow(Box::new(NirExpr::Var("scratch".to_owned()))),
        },
        NirStmt::Let {
            name: "len".to_owned(),
            ty: None,
            value: NirExpr::BufferLen(Box::new(NirExpr::Var("scratch_ref".to_owned()))),
        },
    ]);

    verify_nir_module(&module).unwrap();
}

#[test]
fn move_of_borrowed_pointer_is_rejected() {
    let module = module_with_body(vec![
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
        NirStmt::Let {
            name: "taken".to_owned(),
            ty: None,
            value: NirExpr::Move(Box::new(NirExpr::Var("head_ref".to_owned()))),
        },
    ]);

    let error = verify_nir_module(&module).unwrap_err();
    assert!(error.contains("move(...) expects owned address"));
    assert!(error.contains("borrowed address alias"));
}

#[test]
fn move_of_loaded_next_from_borrowed_source_is_rejected() {
    let module = module_with_body(vec![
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
        NirStmt::Let {
            name: "taken".to_owned(),
            ty: None,
            value: NirExpr::Move(Box::new(NirExpr::Var("next_ptr".to_owned()))),
        },
    ]);

    let error = verify_nir_module(&module).unwrap_err();
    assert!(error.contains("move(...) expects owned address"));
    assert!(error.contains("borrowed traversal alias"));
}

#[test]
fn free_of_borrowed_pointer_is_rejected() {
    let module = module_with_body(vec![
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
        NirStmt::Expr(NirExpr::Free(Box::new(NirExpr::Var("head_ref".to_owned())))),
    ]);

    let error = verify_nir_module(&module).unwrap_err();
    assert!(error.contains("free(...) expects owned address"));
    assert!(error.contains("borrowed address alias"));
}

#[test]
fn alloc_node_with_borrowed_next_is_rejected() {
    let module = module_with_body(vec![
        NirStmt::Let {
            name: "tail".to_owned(),
            ty: None,
            value: NirExpr::Move(Box::new(NirExpr::AllocNode {
                value: Box::new(NirExpr::Int(30)),
                next: Box::new(NirExpr::Null),
            })),
        },
        NirStmt::Let {
            name: "tail_ref".to_owned(),
            ty: None,
            value: NirExpr::Borrow(Box::new(NirExpr::Var("tail".to_owned()))),
        },
        NirStmt::Let {
            name: "head".to_owned(),
            ty: None,
            value: NirExpr::AllocNode {
                value: Box::new(NirExpr::Int(10)),
                next: Box::new(NirExpr::Var("tail_ref".to_owned())),
            },
        },
    ]);

    let error = verify_nir_module(&module).unwrap_err();
    assert!(error.contains("alloc_node(..., next) requires owned structural address"));
    assert!(error.contains("borrowed address alias"));
}

#[test]
fn store_next_with_borrowed_pointer_is_rejected() {
    let module = module_with_body(vec![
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
                next: Box::new(NirExpr::Null),
            })),
        },
        NirStmt::Let {
            name: "tail_ref".to_owned(),
            ty: None,
            value: NirExpr::Borrow(Box::new(NirExpr::Var("tail".to_owned()))),
        },
        NirStmt::Expr(NirExpr::StoreNext {
            target: Box::new(NirExpr::Var("head".to_owned())),
            next: Box::new(NirExpr::Var("tail_ref".to_owned())),
        }),
    ]);

    let error = verify_nir_module(&module).unwrap_err();
    assert!(error.contains("store_next(..., next) requires owned structural address"));
    assert!(error.contains("borrowed address alias"));
}

#[test]
fn store_next_with_loaded_next_from_borrowed_source_mentions_traversal_alias() {
    let module = module_with_body(vec![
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
        NirStmt::Let {
            name: "other".to_owned(),
            ty: None,
            value: NirExpr::Move(Box::new(NirExpr::AllocNode {
                value: Box::new(NirExpr::Int(99)),
                next: Box::new(NirExpr::Null),
            })),
        },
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
        NirStmt::Expr(NirExpr::StoreNext {
            target: Box::new(NirExpr::Var("other".to_owned())),
            next: Box::new(NirExpr::Var("next_ptr".to_owned())),
        }),
    ]);

    let error = verify_nir_module(&module).unwrap_err();
    assert!(error.contains("store_next(..., next) requires owned structural address"));
    assert!(error.contains("borrowed traversal alias"));
}

#[test]
fn store_next_with_borrowed_target_is_rejected() {
    let module = module_with_body(vec![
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
                next: Box::new(NirExpr::Null),
            })),
        },
        NirStmt::Let {
            name: "head_ref".to_owned(),
            ty: None,
            value: NirExpr::Borrow(Box::new(NirExpr::Var("head".to_owned()))),
        },
        NirStmt::Expr(NirExpr::StoreNext {
            target: Box::new(NirExpr::Var("head_ref".to_owned())),
            next: Box::new(NirExpr::Var("tail".to_owned())),
        }),
    ]);

    let error = verify_nir_module(&module).unwrap_err();
    assert!(error.contains("store_next(..., target) expects owned address"));
    assert!(error.contains("borrowed address alias"));
}

#[test]
fn store_at_with_borrowed_buffer_is_rejected() {
    let module = module_with_body(vec![
        NirStmt::Let {
            name: "scratch".to_owned(),
            ty: None,
            value: NirExpr::AllocBuffer {
                len: Box::new(NirExpr::Int(4)),
                fill: Box::new(NirExpr::Int(0)),
            },
        },
        NirStmt::Let {
            name: "scratch_ref".to_owned(),
            ty: None,
            value: NirExpr::Borrow(Box::new(NirExpr::Var("scratch".to_owned()))),
        },
        NirStmt::Expr(NirExpr::StoreAt {
            buffer: Box::new(NirExpr::Var("scratch_ref".to_owned())),
            index: Box::new(NirExpr::Int(0)),
            value: Box::new(NirExpr::Int(7)),
        }),
    ]);

    let error = verify_nir_module(&module).unwrap_err();
    assert!(error.contains("store_at(..., buffer) expects owned address"));
    assert!(error.contains("borrowed address alias"));
}

#[test]
fn borrow_end_without_active_borrow_is_rejected() {
    let module = module_with_body(vec![
        NirStmt::Let {
            name: "head".to_owned(),
            ty: None,
            value: NirExpr::Move(Box::new(NirExpr::AllocNode {
                value: Box::new(NirExpr::Int(10)),
                next: Box::new(NirExpr::Null),
            })),
        },
        NirStmt::Expr(NirExpr::BorrowEnd(Box::new(NirExpr::Var(
            "head".to_owned(),
        )))),
    ]);

    let error = verify_nir_module(&module).unwrap_err();
    assert!(error.contains("cannot end borrow"));
}

#[test]
fn ending_traversal_alias_does_not_release_direct_owner_borrow() {
    let module = module_with_body(vec![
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
        NirStmt::Expr(NirExpr::StoreValue {
            target: Box::new(NirExpr::Var("head".to_owned())),
            value: Box::new(NirExpr::Int(77)),
        }),
    ]);

    let error = verify_nir_module(&module).unwrap_err();
    assert!(error.contains("cannot write `head` while borrow(s) are active"));
}

#[test]
fn borrowing_traversal_alias_keeps_owner_borrow_active() {
    let module = module_with_body(vec![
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
        NirStmt::Let {
            name: "tail_ref".to_owned(),
            ty: None,
            value: NirExpr::Borrow(Box::new(NirExpr::Var("next_ptr".to_owned()))),
        },
        NirStmt::Expr(NirExpr::BorrowEnd(Box::new(NirExpr::Var(
            "head_ref".to_owned(),
        )))),
        NirStmt::Expr(NirExpr::StoreValue {
            target: Box::new(NirExpr::Var("head".to_owned())),
            value: Box::new(NirExpr::Int(77)),
        }),
    ]);

    let error = verify_nir_module(&module).unwrap_err();
    assert!(error.contains("cannot write `head` while borrow(s) are active"));
}

#[test]
fn rebind_of_owner_while_borrowed_is_rejected() {
    let module = module_with_body(vec![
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
        NirStmt::Let {
            name: "head".to_owned(),
            ty: None,
            value: NirExpr::Move(Box::new(NirExpr::AllocNode {
                value: Box::new(NirExpr::Int(11)),
                next: Box::new(NirExpr::Null),
            })),
        },
    ]);

    let error = verify_nir_module(&module).unwrap_err();
    assert!(error.contains("cannot rebind `head` while borrow(s) are active"));
}

#[test]
fn rebind_of_borrow_alias_while_active_is_rejected() {
    let module = module_with_body(vec![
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
        NirStmt::Let {
            name: "head_ref".to_owned(),
            ty: None,
            value: NirExpr::Null,
        },
    ]);

    let error = verify_nir_module(&module).unwrap_err();
    assert!(error.contains("cannot rebind borrow alias `head_ref`"));
}

#[test]
fn borrow_alias_can_be_rebound_after_borrow_end() {
    let module = module_with_body(vec![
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
        NirStmt::Expr(NirExpr::BorrowEnd(Box::new(NirExpr::Var(
            "head_ref".to_owned(),
        )))),
        NirStmt::Let {
            name: "head_ref".to_owned(),
            ty: None,
            value: NirExpr::Null,
        },
    ]);

    verify_nir_module(&module).unwrap();
}
