use super::*;

fn store(buffer: &str, index: NirExpr, value: NirExpr) -> NirStmt {
    NirStmt::Expr(NirExpr::StoreAt {
        buffer: Box::new(NirExpr::Var(buffer.into())),
        index: Box::new(index),
        value: Box::new(value),
    })
}

#[test]
fn resource_predicate_guarded_stores_share_one_leaf_with_the_return() {
    let (template, mut context, scope, live) = error_fixture();
    let (locals, leaf) = bound_index(&context);
    let read = NirExpr::LoadAt {
        buffer: Box::new(NirExpr::Var("pixels".into())),
        index: Box::new(NirExpr::Int(0)),
    };
    let suffix = |projection: NirExpr| {
        VecDeque::from([
            store(
                "pixels",
                projection.clone(),
                binary(NirBinaryOp::Add, read.clone(), projection.clone()),
            ),
            store("pixels", NirExpr::Int(0), projection.clone()),
            NirStmt::Return(Some(error_value(binary(
                NirBinaryOp::Add,
                projection,
                read.clone(),
            )))),
        ])
    };
    let mut body = suffix(leaf.clone());
    let prefix = stage_guarded_return_tail(
        &mut body,
        "ok",
        &template,
        &scope,
        &live,
        &mut context,
        &locals,
    )
    .unwrap();
    let [NirStmt::Let {
        name,
        value,
        ty: Some(kind),
    }] = prefix.as_slice()
    else {
        panic!("only the completed record field should leave the continuation")
    };
    assert_eq!((value, kind), (&leaf, &ty("i64")));
    assert_eq!(body, suffix(NirExpr::Var(name.clone())));
    let mut scope = scope;
    scope.push(NirParam {
        name: name.clone(),
        ty: kind.clone(),
    });
    let reserved = context.reserved.clone();
    assert!(stage_guarded_return_tail(
        &mut body,
        "ok",
        &template,
        &scope,
        &live,
        &mut context,
        &locals
    )
    .is_none());
    assert_eq!(reserved, context.reserved);
}

#[test]
fn resource_predicate_projected_readback_shares_only_the_completed_leaf() {
    let (template, mut context, scope, live) = error_fixture();
    let (locals, leaf) = bound_index(&context);
    let suffix = |projection: NirExpr| {
        VecDeque::from([
            store("pixels", projection.clone(), lazy()),
            NirStmt::Const {
                name: "observed".into(),
                ty: ty("i64"),
                value: loaded_plus(projection.clone()),
            },
            NirStmt::Return(Some(error_value(binary(
                NirBinaryOp::Add,
                NirExpr::Var("observed".into()),
                projection,
            )))),
        ])
    };
    let mut body = suffix(leaf.clone());
    let snapshots = stage_return_tail(&mut body, &template, &scope, &live, &mut context, &locals)
        .expect("a store and its readback share one snapshot with the error code");
    let [NirStmt::Let {
        name,
        value,
        ty: Some(kind),
    }] = snapshots.as_slice()
    else {
        panic!("the buffer read must stay in the continuation")
    };
    assert_eq!((value, kind), (&leaf, &ty("i64")));
    assert_eq!(body, suffix(NirExpr::Var(name.clone())));
}

fn loaded_plus(value: NirExpr) -> NirExpr {
    let load = NirExpr::LoadAt {
        buffer: Box::new(NirExpr::Var("pixels".into())),
        index: Box::new(NirExpr::Int(0)),
    };
    binary(NirBinaryOp::Add, load, value)
}

#[test]
fn resource_predicate_invalid_projected_readback_keeps_the_whole_suffix_intact() {
    let (template, mut context, scope, live) = error_fixture();
    let (locals, leaf) = bound_index(&context);
    let observed = NirExpr::Var("observed".into());
    let readback = |name: &str, value| NirStmt::Let {
        name: name.into(),
        ty: Some(ty("i64")),
        value,
    };
    let read = readback("observed", loaded_plus(leaf.clone()));
    let write = store("pixels", NirExpr::Int(0), leaf.clone());
    let ret = NirStmt::Return(Some(error_value(observed.clone())));
    let mut invalid = vec![
        vec![read.clone(), ret.clone()],
        vec![
            store("pixels", observed.clone(), leaf.clone()),
            read.clone(),
            ret.clone(),
        ],
        vec![write.clone(), read.clone(), read.clone(), ret.clone()],
        vec![
            write.clone(),
            read.clone(),
            NirStmt::Return(Some(error_value(moved()))),
        ],
    ];
    let mut deep = leaf.clone();
    for _ in 0..64 {
        deep = binary(NirBinaryOp::Add, deep, NirExpr::Int(1));
    }
    for bad in [
        readback("saved", loaded_plus(leaf.clone())),
        readback("pixels", loaded_plus(leaf.clone())),
        readback("prior", loaded_plus(leaf.clone())),
        readback(
            "observed",
            binary(NirBinaryOp::Add, loaded_plus(leaf.clone()), observed),
        ),
        readback(
            "observed",
            binary(NirBinaryOp::Eq, loaded_plus(leaf.clone()), NirExpr::Int(0)),
        ),
        readback(
            "observed",
            binary(
                NirBinaryOp::Add,
                leaf.clone(),
                NirExpr::BytesLen(Box::new(NirExpr::Var("saved".into()))),
            ),
        ),
        readback("observed", loaded_plus(deep)),
        readback("observed", loaded_plus(moved())),
        readback("observed", loaded_plus(NirExpr::Int(1))),
    ] {
        invalid.push(vec![
            write.clone(),
            bad,
            NirStmt::Return(Some(error_value(leaf.clone()))),
        ]);
    }
    for original in invalid {
        let mut body = VecDeque::from(original.clone());
        assert!(
            stage_return_tail(&mut body, &template, &scope, &live, &mut context, &locals).is_none()
        );
        assert_eq!(body, original);
        assert!(context.reserved.is_empty());
    }
}

#[test]
fn resource_predicate_guarded_stores_reject_an_invalid_prefix_atomically() {
    let (template, mut context, scope, live) = error_fixture();
    let (locals, leaf) = bound_index(&context);
    for invalid in [
        store("saved", NirExpr::Int(0), leaf.clone()),
        store("pixels", NirExpr::Bool(true), leaf.clone()),
        store(
            "pixels",
            NirExpr::Int(0),
            NirExpr::BytesLen(Box::new(NirExpr::Var("missing".into()))),
        ),
        store("pixels", lazy(), NirExpr::Bool(true)),
        store("pixels", moved(), lazy()),
        store("pixels", NirExpr::Int(0), NirExpr::Bool(false)),
        NirStmt::Expr(NirExpr::DropBytes(Box::new(NirExpr::Var("saved".into())))),
    ] {
        let mut body = VecDeque::from([
            store("pixels", NirExpr::Int(0), leaf.clone()),
            invalid,
            NirStmt::Return(Some(error_value(leaf.clone()))),
        ]);
        let original = body.clone();
        assert!(stage_guarded_return_tail(
            &mut body,
            "ok",
            &template,
            &scope,
            &live,
            &mut context,
            &locals
        )
        .is_none());
        assert_eq!(body, original);
        assert!(context.reserved.is_empty());
    }
}

#[test]
fn resource_predicate_lazy_store_binds_index_then_intact_value_before_one_write() {
    let (template, mut context, scope, live) = error_fixture();
    let (locals, leaf) = bound_index(&context);
    let index = NirExpr::LoadAt {
        buffer: Box::new(NirExpr::Var("pixels".into())),
        index: Box::new(NirExpr::Int(1)),
    };
    let value = |leaf| binary(NirBinaryOp::Add, leaf, lazy());
    let stmt = store("pixels", index.clone(), value(leaf.clone()));
    let mut tail = VecDeque::from([NirStmt::Return(Some(error_value(leaf.clone())))]);
    let out = super::super::super::stores::split(
        &stmt,
        &mut tail,
        &template,
        &scope,
        &live,
        &mut context,
        &locals,
    )
    .unwrap();
    let [NirStmt::Let {
        name: snap,
        value: projection,
        ..
    }, NirStmt::Let {
        name: i, value: ix, ..
    }, NirStmt::Let {
        name: v,
        value: rhs,
        ..
    }, write] = out.as_slice()
    else {
        panic!("expected one shared projection, index, guarded value and store")
    };
    assert_eq!(projection, &leaf);
    assert_eq!(ix, &index);
    assert_eq!(rhs, &value(NirExpr::Var(snap.clone())));
    assert_eq!(
        write,
        &store("pixels", NirExpr::Var(i.clone()), NirExpr::Var(v.clone()))
    );
    assert_eq!(
        tail,
        VecDeque::from([NirStmt::Return(Some(error_value(NirExpr::Var(
            snap.clone()
        ))))])
    );
}

#[test]
fn resource_predicate_two_lazy_store_operands_keep_order_and_one_write() {
    let (template, mut context, scope, live) = error_fixture();
    let index = binary(NirBinaryOp::Div, lazy(), NirExpr::Int(9));
    let value = binary(NirBinaryOp::Add, NirExpr::Int(1), lazy());
    let statement = store("pixels", index.clone(), value.clone());
    let mut tail = VecDeque::from([NirStmt::Return(Some(error_value(NirExpr::Int(7))))]);
    let original = tail.clone();
    let out = super::super::super::stores::split(
        &statement,
        &mut tail,
        &template,
        &scope,
        &live,
        &mut context,
        &LocalRecords::default(),
    )
    .unwrap();
    let [NirStmt::Let {
        name: i,
        value: first,
        ty: Some(a),
    }, NirStmt::Let {
        name: v,
        value: second,
        ty: Some(b),
    }, write] = out.as_slice()
    else {
        panic!("expected index, value, one store");
    };
    assert_ne!(i, v);
    assert_eq!((a, b), (&ty("i64"), &ty("i64")));
    assert_eq!((first, second), (&index, &value));
    assert_eq!(
        write,
        &store("pixels", NirExpr::Var(i.clone()), NirExpr::Var(v.clone()))
    );
    assert_eq!(tail, original);
}
