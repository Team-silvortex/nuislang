use std::path::Path;
use yir_core::{Edge, EdgeKind};
use yir_lower_llvm::native_session::emit_registered;

#[test]
fn reload_reports_the_invalid_fragment_binding_at_the_data_handoff() {
    let graph = super::image_module();
    let binding = |name: &str| {
        graph
            .nodes
            .iter()
            .position(|n| {
                n.op.full_name() == name
                    && graph
                        .node_lanes
                        .get(&n.name)
                        .is_some_and(|lane| lane == "fn:render_showcase_frame")
            })
            .unwrap()
    };
    let uniform = binding("shader.uniform_binding");
    let storage = binding("shader.storage_binding");
    let set = binding("shader.bind_set");
    for (u, s, reason) in [
        (11, 11, "uniform and storage bindings overlap at slot 11"),
        (
            11,
            31,
            "storage requires a literal slot in 0..=30, got `31`",
        ),
        (31, 7, "uniform requires a literal slot in 0..=30, got `31`"),
    ] {
        let mut invalid = graph.clone();
        invalid.nodes[uniform].op.args[0] = u.to_string();
        invalid.nodes[storage].op.args[0] = s.to_string();
        for _ in 0..2 {
            let error = emit_registered(&invalid, "reload").unwrap_err();
            assert!(error.contains(reason), "{error}");
            invalid.nodes[set].op.args.swap(1, 2);
        }
    }
}

#[test]
fn mixed_packet_set_requires_an_ordered_bounded_snapshot() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/projects/domains/ns_nova_packet_storage");
    let graph = nuisc::pipeline::compile_project(&path).unwrap().yir;
    let index = |op: &str| {
        graph
            .nodes
            .iter()
            .position(|n| {
                n.op.full_name() == op
                    && graph
                        .node_lanes
                        .get(&n.name)
                        .is_some_and(|l| l == "fn:render_frame")
            })
            .unwrap()
    };
    let ir = emit_registered(&graph, "frame").unwrap().llvm_ir;
    assert!(ir.contains("call i1 @nuis_fn_PixelMagicPixels.fill_checkerboard("));
    assert_eq!(
        ir.lines()
            .filter(|l| l.contains("call ") && l.contains("@nuis_fn_PixelMagicPixels.recolor_run("))
            .count(),
        1
    );
    assert!(ir.contains("buffer_index_invalid"));
    let producer = graph
        .functions
        .iter()
        .find(|f| f.name == "PixelMagicPixels.fill_checkerboard")
        .unwrap();
    let mut owned = graph.clone();
    owned
        .functions
        .iter_mut()
        .find(|f| f.name == producer.name)
        .unwrap()
        .parameters[0]
        .ownership = yir_core::YirValueOwnership::Owned;
    assert!(
        emit_registered(&owned, "frame").is_err(),
        "borrowed helper cannot take ownership"
    );
    let mut escape = graph.clone();
    let len = escape
        .nodes
        .iter_mut()
        .find(|n| {
            n.op.instruction == "buffer_len"
                && n.op.args.first() == Some(&producer.parameters[0].node)
        })
        .unwrap();
    len.op.instruction = "free".into();
    assert!(
        emit_registered(&escape, "frame").is_err(),
        "helper cannot free the caller's allocation"
    );
    assert_eq!(
        ir.matches("call i32 @nuis_native_packet_draw_v3(").count(),
        1
    );
    assert!(!ir.contains("call i32 @nuis_native_packet_draw_v2("));
    assert_eq!(
        ir.matches("call i32 @nuis_native_frame_step_v1(").count(),
        2
    );
    assert_eq!(
        ir.matches("call i32 @nuis_native_frame_choose_v1(").count(),
        1
    );
    let sink = index("cpu.branch_effect");
    let present = &graph.nodes[sink];
    let policy = yir_core::native_scalar_session::FramePresentation::parse(present).unwrap();
    let input = policy.input;
    let guard = policy.guard.unwrap().0;
    let mut non_bool = graph.clone();
    let scalar = graph
        .nodes
        .iter()
        .find(|n| n.name == guard)
        .unwrap()
        .op
        .args[0]
        .clone();
    non_bool.nodes[sink].op.args[0] = scalar.clone();
    for e in &mut non_bool.edges {
        if e.from == guard && e.to == present.name && e.kind == EdgeKind::Dep {
            e.from = scalar.clone();
        }
    }
    assert!(
        emit_registered(&non_bool, "frame").is_err(),
        "integer frame predicate admitted"
    );
    let mut unconditional = graph.clone();
    unconditional.nodes[sink].op.instruction = "present_frame".into();
    unconditional.nodes[sink].op.args = vec![input.into()];
    unconditional
        .edges
        .retain(|e| !(e.from == guard && e.to == present.name && e.kind == EdgeKind::Dep));
    let direct_ir = emit_registered(&unconditional, "frame").unwrap().llvm_ir;
    assert_eq!(
        direct_ir
            .matches("call i32 @nuis_native_frame_step_v1(")
            .count(),
        3
    );
    assert!(!direct_ir.contains("call i32 @nuis_native_frame_choose_v1("));
    let mut otherwise = graph.clone();
    otherwise.nodes[sink].op.args[2..].rotate_right(1);
    let inverse = emit_registered(&otherwise, "frame").unwrap().llvm_ir;
    assert!(inverse
        .lines()
        .any(|l| l.contains("select i1") && l.ends_with("i32 0, i32 1")));
    let mut extra = graph.clone();
    extra.nodes[sink].op.args.pop();
    extra.nodes[sink]
        .op
        .args
        .extend_from_slice(&present.op.args[2..9]);
    assert!(
        emit_registered(&extra, "frame").is_err(),
        "extra branch action admitted"
    );
    let mut unordered = graph.clone();
    unordered
        .edges
        .retain(|e| !(e.from == input && e.kind == EdgeKind::Effect));
    assert!(emit_registered(&unordered, "frame").is_err());
    let mut direct = graph.clone();
    let value = graph.nodes[index("shader.value")].name.clone();
    *direct.nodes[sink]
        .op
        .args
        .iter_mut()
        .find(|a| a.as_str() == input)
        .unwrap() = value.clone();
    for e in &mut direct.edges {
        if e.to == present.name && e.kind == EdgeKind::CrossDomainExchange {
            e.from = value.clone()
        }
    }
    assert!(
        emit_registered(&direct, "frame").is_err(),
        "raw frame bypassed the downlink"
    );
    let mut reversed = graph.clone();
    reversed.nodes[index("shader.bind_set")].op.args.swap(1, 2);
    assert!(emit_registered(&reversed, "frame").is_ok());
    let storage = index("shader.storage_binding");
    let mut overlap = graph.clone();
    overlap.nodes[storage].op.args[0] =
        graph.nodes[index("shader.uniform_binding")].op.args[0].clone();
    assert!(emit_registered(&overlap, "frame").is_err());
    let alloc = &graph.nodes[index("cpu.alloc_buffer")];
    let mut borrowed = graph.clone();
    borrowed.nodes[storage].op.args[1] = alloc.name.clone();
    for e in &mut borrowed.edges {
        if e.to == graph.nodes[storage].name && e.kind == EdgeKind::CrossDomainExchange {
            e.from = alloc.name.clone();
        }
    }
    assert!(emit_registered(&borrowed, "frame").is_err());
    let max = yir_core::native_scalar_session::MAX_PACKET_STORAGE_ELEMENTS;
    for count in [0, max, max + 1] {
        let mut resized = graph.clone();
        resized
            .nodes
            .iter_mut()
            .find(|n| n.name == alloc.op.args[0])
            .unwrap()
            .op
            .args[0] = count.to_string();
        let result = emit_registered(&resized, "frame");
        if count == max {
            assert!(result
                .unwrap()
                .llvm_ir
                .contains(&format!("alloca [{max} x i64]")));
        } else {
            let error = result.unwrap_err();
            assert!(error.contains(&format!("1..={max} elements")), "{error}");
            assert!(error.contains(&format!("requested {count}")), "{error}");
        }
    }
    for (constant, value) in [
        (&graph.nodes[index("cpu.store_at")].op.args[1], "768"),
        (&graph.nodes[index("cpu.load_at")].op.args[1], "768"),
        (&graph.nodes[index("cpu.load_at")].op.args[1], "-1"),
    ] {
        let mut bad = graph.clone();
        bad.nodes
            .iter_mut()
            .find(|n| n.name == *constant)
            .unwrap()
            .op
            .args[0] = value.into();
        assert!(emit_registered(&bad, "frame").is_err());
    }
    let read = index("cpu.load_at");
    let channel = &graph
        .functions
        .iter()
        .find(|f| f.name == "render_frame")
        .unwrap()
        .parameters
        .last()
        .unwrap()
        .node;
    let mut dynamic = graph.clone();
    dynamic.nodes[read].op.args[1] = channel.clone();
    for e in &mut dynamic.edges {
        if e.from == graph.nodes[read].op.args[1]
            && e.to == graph.nodes[read].name
            && e.kind == EdgeKind::Dep
        {
            e.from = channel.clone();
        }
    }
    assert!(emit_registered(&dynamic, "frame")
        .unwrap_err()
        .contains("strict storage requires"));
    // Keep the address and constant-index dependencies but remove the fill-before-read order.
    let mut unordered_read = graph.clone();
    let load = &graph.nodes[read];
    unordered_read
        .edges
        .retain(|e| e.kind != EdgeKind::Effect || (e.to != load.name && e.to != load.op.args[1]));
    assert!(emit_registered(&unordered_read, "frame")
        .unwrap_err()
        .contains("strict storage requires"));
    let mut early_drop = graph.clone();
    let drop = &graph.nodes[index("cpu.drop_owned_bytes")].name;
    early_drop
        .edges
        .retain(|e| e.to != *drop || e.kind != EdgeKind::Effect);
    assert!(
        emit_registered(&early_drop, "frame").is_err(),
        "a drop without draw-to-drop order must not be admitted"
    );
    let mut escaped = graph.clone();
    let original = &graph.nodes[index("cpu.guard_return")];
    let mut guard = original.clone();
    guard.name = "return_with_live_snapshot".into();
    escaped
        .node_lanes
        .insert(guard.name.clone(), "fn:render_frame".into());
    escaped
        .functions
        .iter_mut()
        .find(|f| f.name == "render_frame")
        .unwrap()
        .body_nodes
        .push(guard.name.clone());
    for e in graph
        .edges
        .iter()
        .filter(|e| e.to == original.name && e.kind == EdgeKind::Dep)
    {
        escaped.edges.push(Edge {
            to: guard.name.clone(),
            ..e.clone()
        });
    }
    escaped.edges.extend([
        Edge {
            from: graph.nodes[index("cpu.free")].name.clone(),
            to: guard.name.clone(),
            kind: EdgeKind::Effect,
        },
        Edge {
            from: guard.name.clone(),
            to: graph.nodes[storage].name.clone(),
            kind: EdgeKind::Effect,
        },
    ]);
    escaped.nodes.push(guard);
    let err = emit_registered(&escaped, "frame").unwrap_err();
    assert!(
        err.contains("early return must precede allocation or follow snapshot release"),
        "{err}"
    );
}
