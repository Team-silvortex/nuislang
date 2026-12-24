use super::*;
use yir_core::{
    provider_runtime_ipc::{DispatchFrame, DispatchTarget},
    Operation, RenderPass, RenderPipeline, ResourceKind, SurfaceTarget, Viewport,
};

fn draw_fixture(
    sequence: usize,
    rgba: [u8; 4],
) -> (ProviderResultFrame, Node, Resource, ExecutionState) {
    let node = Node {
        name: "draw".to_owned(),
        resource: "gpu".to_owned(),
        op: Operation::parse(
            "shader.draw_instanced",
            ["pass", "packet", "4", "1"].map(str::to_owned).to_vec(),
        )
        .unwrap(),
    };
    let resource = Resource {
        name: "gpu".to_owned(),
        kind: ResourceKind::parse("shader.test"),
    };
    let mut state = ExecutionState::default();
    state.bind_value(
        "pass",
        Value::RenderPass(RenderPass {
            target: SurfaceTarget {
                format: "rgba8_unorm".to_owned(),
                width: 1,
                height: 1,
            },
            pipeline: RenderPipeline {
                shading_model: "ball".to_owned(),
                topology: "triangle_strip".to_owned(),
            },
            viewport: Viewport {
                width: 1,
                height: 1,
            },
            shader_module: None,
        }),
    );
    state.bind_value("packet", Value::Tuple(vec![Value::Int(1), Value::Int(2)]));
    let target = DispatchTarget {
        source_yir_fnv1a64: fnv1a64_hex(b"test"),
        module: "shader".to_owned(),
        instruction: "draw_instanced".to_owned(),
        node: node.name.clone(),
        resource: resource.name.clone(),
    };
    let frame = ProviderResultFrame::from_ipc(
        &target,
        DispatchFrame {
            sequence,
            arguments: yir_domain_shader::ShaderDrawArguments {
                width: 1,
                height: 1,
                vertex_count: 4,
                instance_count: 1,
            }
            .to_dispatch(),
            request_id: format!("render-{sequence}"),
            provider_family: "test:device".to_owned(),
            element_type: "u8".to_owned(),
            layout: "image-2d-row-major:pixel-format=rgba8".to_owned(),
            shape: vec![1, 1],
            row_stride_bytes: 4,
            payload: rgba.to_vec(),
            completion_wire: ProviderPhysicalCompletion::new(
                "shader.clock.frame.v1",
                "test.clock",
                "test.fence",
                sequence as i64 + 1,
            )
            .unwrap()
            .to_wire(),
        },
    )
    .unwrap();
    (frame, node, resource, state)
}

fn replay_adapter(frames: Vec<ProviderResultFrame>) -> ProviderResultShaderMod {
    let source = ProviderResultSource::Replay(ProviderResultQueue::new(frames).unwrap());
    ProviderResultShaderMod {
        projection: None,
        state: Arc::new(Mutex::new(source)),
        failures: FailureState::default(),
    }
}

fn fixture() -> (ProviderResultShaderMod, Node, Resource, ExecutionState) {
    let (frame, node, resource, state) = draw_fixture(0, [1, 2, 3, 255]);
    (replay_adapter(vec![frame]), node, resource, state)
}

fn remaining(adapter: &ProviderResultShaderMod) -> usize {
    let source = adapter.state.lock().unwrap();
    let ProviderResultSource::Replay(queue) = &*source else {
        unreachable!()
    };
    queue.frames.len()
}

#[test]
fn replay_admits_the_whole_rgba8_pair_before_exposing_the_first_frame() {
    let frame = || draw_fixture(0, [1, 2, 3, 255]).0;
    assert!(ProviderResultQueue::new(vec![frame(), frame()]).is_ok());
    for (height, bytes) in [(1, 8), (2, 4), (usize::MAX, 4)] {
        let mut tail = frame();
        tail.payload_path = "second.bin".into();
        tail.shape[1] = height;
        // The bytes agree with the recorded hash but not the declared rows.
        tail.payload = vec![0; bytes];
        tail.payload_hash = fnv1a64_hex(&tail.payload);
        let error = ProviderResultQueue::new(vec![frame(), tail])
            .err()
            .expect("a malformed second payload admitted the first frame");
        assert!(
            error.contains("second.bin") && error.contains("byte length"),
            "{error}"
        );
    }
}

#[test]
fn rejected_native_packet_projection_never_takes_a_frame_or_emits_a_draw() {
    use yir_core::{DataWindow, ShaderBinding, ShaderBindingSet, StructValue};
    use yir_domain_shader::packet_projection::Site;
    unsafe extern "C" fn reject(
        _: u32,
        _: u32,
        _: u32,
        _: *const i64,
        _: *mut std::ffi::c_void,
        _: crate::native_packet_submit::SubmitFn,
    ) -> i32 {
        1
    }
    let (mut adapter, mut node, resource, mut state) = fixture();
    let packet = Value::DataWindow(DataWindow {
        immutable: true,
        offset: 0,
        len: 1,
        base: Box::new(Value::Struct(StructValue {
            type_name: "Packet".into(),
            fields: vec![
                ("color".into(), Value::Int(3)),
                ("speed".into(), Value::Int(1)),
            ],
        })),
    });
    let Value::RenderPass(pass) = &state.values["pass"] else {
        unreachable!()
    };
    let bindings = ShaderBindingSet {
        pipeline: pass.pipeline.clone(),
        bindings: vec![ShaderBinding {
            kind: "uniform_binding".into(),
            slot: 2,
            value: Box::new(packet.clone()),
        }],
    };
    node.op.args.push("bindings".into());
    state.bind_value("packet", packet);
    state.bind_value("bindings", Value::BindingSet(bindings));
    let native = unsafe { crate::NativePacketSubmit::new(reject) };
    adapter.projection = Some((
        native.clone(),
        [(
            node.name.clone(),
            Site {
                ordinal: 0,
                slot: 2,
                width: 2,
            },
        )]
        .into(),
    ));
    let error = adapter.execute(&node, &resource, &mut state).unwrap_err();
    assert!(
        error.contains("native packet submission rejected before dispatch"),
        "{error}"
    );
    assert_eq!(remaining(&adapter), 1);
    assert!(state.events.is_empty());
    assert_eq!(native.completed(), 0);
}

#[test]
fn provider_frame_uses_pass_extent_not_ascii_preview_minimum_and_records_actual_pixels() {
    for model in ["ball", "control_panel", "custom"] {
        let (adapter, node, resource, mut state) = fixture();
        let Value::RenderPass(pass) = state.values.get_mut("pass").unwrap() else {
            unreachable!()
        };
        pass.pipeline.shading_model = model.to_owned();
        state.begin_registered_provider_completion(&node).unwrap();
        let value = adapter.execute(&node, &resource, &mut state).unwrap();
        let Value::Frame(frame) = value else {
            panic!("expected provider frame")
        };
        assert_eq!((frame.width, frame.height), (1, 1));
        assert!(frame.rows.is_empty());
        assert_eq!(frame.rgba8, Some(vec![1, 2, 3, 255]));
        assert_eq!(remaining(&adapter), 0);
        assert_eq!(
            state.events,
            ["effect shader.draw_instanced @gpu [shader.test]: frame[1x1; rgba8_bytes=4]"]
        );
        state
            .finish_registered_provider_completion(
                adapter.provider_completion_registration(&node).unwrap(),
                &node,
            )
            .unwrap();
    }
}

#[test]
fn invalid_request_fails_before_consuming_provider_result_or_emitting_draw() {
    for case in 0..4 {
        let (adapter, mut node, resource, mut state) = fixture();
        match case {
            0 => node.op.args[2] = "0".to_owned(),
            1 => state.bind_value("packet", Value::Unit),
            2 => node.op.args.push("packet".to_owned()),
            _ => node.op.args.clear(),
        }
        assert!(adapter.execute(&node, &resource, &mut state).is_err());
        assert_eq!(remaining(&adapter), 1);
        assert!(state.events.is_empty());
        assert!(state.lane_events.is_empty());
    }
}

#[test]
fn returned_dimension_drift_does_not_stage_completion_or_emit_draw() {
    let (adapter, node, resource, mut state) = fixture();
    let Value::RenderPass(pass) = state.values.get_mut("pass").unwrap() else {
        unreachable!()
    };
    pass.target.width = 2;
    pass.viewport.width = 2;
    state.begin_registered_provider_completion(&node).unwrap();
    assert!(adapter
        .execute(&node, &resource, &mut state)
        .unwrap_err()
        .contains("arguments mismatch"));
    assert_eq!(remaining(&adapter), 1);
    assert!(state.events.is_empty());
    assert!(state
        .finish_registered_provider_completion(
            adapter.provider_completion_registration(&node).unwrap(),
            &node,
        )
        .is_err());
}

#[test]
fn replay_rejects_changed_runtime_counts_before_consuming_frame() {
    for index in [2, 3] {
        let (adapter, mut node, resource, mut state) = fixture();
        node.op.args[index] = "3".to_owned();
        assert!(adapter
            .execute(&node, &resource, &mut state)
            .unwrap_err()
            .contains("arguments mismatch"));
        assert_eq!(remaining(&adapter), 1);
        assert!(state.events.is_empty());
    }
}

#[test]
fn unsupported_pass_projection_rejects_before_consuming_frame() {
    for case in 0..2 {
        let (adapter, node, resource, mut state) = fixture();
        let Value::RenderPass(pass) = state.values.get_mut("pass").unwrap() else {
            unreachable!()
        };
        if case == 0 {
            pass.target.format = "bgra8_unorm".to_owned();
        } else {
            pass.pipeline.topology = "triangle_list".to_owned();
        }
        assert!(adapter
            .execute(&node, &resource, &mut state)
            .unwrap_err()
            .contains("unsupported"));
        assert_eq!(remaining(&adapter), 1);
        assert!(state.events.is_empty());
    }
}

#[test]
fn unbound_draw_rejects_reference_fallback_without_consuming_provider_frame() {
    for instruction in [
        "draw_instanced",
        "draw_ball",
        "draw_sphere",
        "clear",
        "overlay",
    ] {
        let (adapter, mut node, resource, mut state) = fixture();
        node.name = "unbound.frame".to_owned();
        node.op.instruction = instruction.to_owned();
        node.op.args.clear();
        let error = adapter.execute(&node, &resource, &mut state).unwrap_err();
        assert!(
            error.contains("no admitted provider target"),
            "{instruction}: {error}"
        );
        assert_eq!(remaining(&adapter), 1);
        assert!(state.events.is_empty());
    }
}

#[test]
fn replay_uniform_identity_is_checked_before_consuming_frame() {
    for case in 0..3 {
        let (adapter, mut node, resource, mut state) = fixture();
        let uniform = yir_domain_shader::ShaderFragmentUniform {
            slot: 2,
            bytes: [0; 16],
        };
        {
            let mut source = adapter.state.lock().unwrap();
            let ProviderResultSource::Replay(queue) = &mut *source else {
                unreachable!()
            };
            uniform
                .bind_dispatch(&mut queue.frames.front_mut().unwrap().arguments)
                .unwrap();
        }
        let Value::RenderPass(pass) = state.expect_value("pass").unwrap() else {
            unreachable!()
        };
        let mut values = vec![Value::F32(0.0); 4];
        if case == 0 {
            values[0] = Value::F32(1.0);
        }
        if case == 2 {
            values[0] = Value::Int(0);
        }
        state.bind_value(
            "bindings",
            Value::BindingSet(yir_core::ShaderBindingSet {
                pipeline: pass.pipeline.clone(),
                bindings: vec![yir_core::ShaderBinding {
                    kind: "uniform_binding".to_owned(),
                    slot: if case == 1 { 3 } else { 2 },
                    value: Box::new(Value::Tuple(values)),
                }],
            }),
        );
        node.op.args.push("bindings".to_owned());
        assert!(adapter.execute(&node, &resource, &mut state).is_err());
        assert_eq!(remaining(&adapter), 1);
        assert!(state.events.is_empty());
    }
}

// Little-endian RGBA8: (150, 0, 0) and (0, 77, 0) have equal preview
// luma. A mirror changes the upload even if the gray image is identical.
const PREVIEW_ROW: [i64; 2] = [0xff00_0096, 0xff00_4d00];
// A different document with the same luma: (121, 0, 77) and (0, 48, 150).
const REPLACEMENT_ROW: [i64; 2] = [0xff4d_0079, 0xff96_3000];
// The third image uses (92, 0, 154) and (63, 0, 231), again with equal luma.
const THIRD_ROW: [i64; 2] = [0xff9a_005c, 0xffe7_003f];

fn bind_preview(state: &mut ExecutionState, pixels: [i64; 2], grayscale: bool) {
    use yir_core::{ShaderBinding, ShaderBindingSet};
    let Value::RenderPass(pass) = state.expect_value("pass").unwrap() else {
        unreachable!()
    };
    let mode = if grayscale { 4109.0 + 65536.0 } else { 4109.0 };
    state.bind_value(
        "bindings",
        Value::BindingSet(ShaderBindingSet {
            pipeline: pass.pipeline.clone(),
            bindings: vec![
                ShaderBinding {
                    kind: "uniform_binding".into(),
                    slot: 11,
                    value: Box::new(Value::Tuple(
                        [mode, 266.0, 134.0, 0.0].map(Value::F32).to_vec(),
                    )),
                },
                ShaderBinding {
                    kind: "storage_binding".into(),
                    slot: 7,
                    value: Box::new(Value::OwnedBytes(pixels.to_vec())),
                },
            ],
        }),
    );
}

fn recorded_arguments(
    node: &Node,
    resource: &Resource,
    state: &ExecutionState,
) -> DispatchArguments {
    let recorded = yir_domain_shader::ShaderMod
        .validate_draw_instanced(node, resource, state)
        .unwrap()
        .provider_arguments()
        .unwrap();
    // The stream contains upload identities, not the live upload bytes.
    DispatchArguments::parse(&recorded.to_wire().unwrap()).unwrap()
}

#[test]
fn replay_rejects_one_changed_storage_pixel_without_consuming_the_recorded_draw() {
    let (mut frame, mut node, resource, mut state) = draw_fixture(0, [1, 2, 3, 255]);
    node.op.args.push("bindings".into());
    bind_preview(&mut state, PREVIEW_ROW, false);
    frame.arguments = recorded_arguments(&node, &resource, &state);
    let adapter = replay_adapter(vec![frame]);
    bind_preview(&mut state, [PREVIEW_ROW[0], PREVIEW_ROW[1] ^ 1], false);
    let error = adapter.execute(&node, &resource, &mut state).unwrap_err();
    assert!(error.contains("dispatch arguments mismatch"), "{error}");
    assert_eq!(remaining(&adapter), 1);
    assert!(state.events.is_empty());

    bind_preview(&mut state, PREVIEW_ROW, false);
    state.begin_registered_provider_completion(&node).unwrap();
    let value = adapter.execute(&node, &resource, &mut state).unwrap();
    assert!(matches!(value, Value::Frame(_)));
    assert_eq!(remaining(&adapter), 0);
    assert_eq!(state.events.len(), 1);
    state
        .finish_registered_provider_completion(
            adapter.provider_completion_registration(&node).unwrap(),
            &node,
        )
        .unwrap();
}

fn rejected_second_draw(
    pixels: [i64; 2],
    grayscale: bool,
) -> (DispatchArguments, DispatchArguments) {
    let (mut color, mut node, resource, mut state) = draw_fixture(0, [1, 2, 3, 255]);
    let gray_pixel = [210, 210, 210, 255];
    let mut gray = draw_fixture(1, gray_pixel).0;
    node.op.args.push("bindings".into());
    bind_preview(&mut state, PREVIEW_ROW, true);
    gray.arguments = recorded_arguments(&node, &resource, &state);
    bind_preview(&mut state, PREVIEW_ROW, false);
    color.arguments = recorded_arguments(&node, &resource, &state);
    let adapter = replay_adapter(vec![color, gray]);
    let registration = || adapter.provider_completion_registration(&node).unwrap();

    state.begin_registered_provider_completion(&node).unwrap();
    let Value::Frame(first) = adapter.execute(&node, &resource, &mut state).unwrap() else {
        panic!("missing first color frame")
    };
    assert_eq!(first.rgba8, Some(vec![1, 2, 3, 255]));
    let witness = state
        .finish_registered_provider_completion(registration(), &node)
        .unwrap();
    assert_eq!(witness.physical_source_clock, Some(1));
    assert_eq!(remaining(&adapter), 1);
    assert_eq!(state.events.len(), 1);

    // The second Space must not consume the gray frame or even stage a fence.
    bind_preview(&mut state, pixels, grayscale);
    let requested = recorded_arguments(&node, &resource, &state);
    state.begin_registered_provider_completion(&node).unwrap();
    let error = adapter.execute(&node, &resource, &mut state).unwrap_err();
    assert!(error.contains("dispatch arguments mismatch"), "{error}");
    assert!(state
        .finish_registered_provider_completion(registration(), &node)
        .unwrap_err()
        .contains("requires physical fence evidence"));
    assert_eq!(
        state.provider_completion_witnesses().get(&node.name),
        Some(&witness)
    );
    assert_eq!(state.events.len(), 1);
    let source = adapter.state.lock().unwrap();
    let ProviderResultSource::Replay(queue) = &*source else {
        unreachable!()
    };
    assert_eq!(queue.frames.len(), 1);
    assert_eq!(queue.frames[0].payload, gray_pixel);
    assert_eq!(queue.frames[0].completion.source_clock, 2);
    (queue.frames[0].arguments.clone(), requested)
}

#[test]
fn replay_skipping_grayscale_preserves_the_second_frame_and_first_completion() {
    let (recorded, requested) = rejected_second_draw(PREVIEW_ROW, false);
    assert_eq!(recorded.uploads, requested.uploads);
    assert_ne!(recorded.resources, requested.resources);
}

#[test]
fn replay_flipping_after_grayscale_rejects_only_the_changed_storage_identity() {
    let [left, right] = PREVIEW_ROW;
    let (mut recorded, requested) = rejected_second_draw([right, left], true);
    assert_eq!(
        recorded.resources["fragment.uniform.11"],
        requested.resources["fragment.uniform.11"]
    );
    // Normalizing just the digest must account for the entire difference.
    let storage = recorded.uploads.get_mut("fragment.storage.7").unwrap();
    let flipped = &requested.uploads["fragment.storage.7"];
    assert_ne!(storage.content_hash, flipped.content_hash);
    storage.content_hash.clone_from(&flipped.content_hash);
    assert_eq!(recorded, requested);
}

fn replay_preview_prefix(
    clocks: &[i64],
    draws: usize,
) -> (ProviderResultShaderMod, Node, Resource, ExecutionState) {
    replay_preview_history(clocks, draws, &[])
}

fn replay_preview_history(
    clocks: &[i64],
    draws: usize,
    gray_tail: &[[i64; 2]],
) -> (ProviderResultShaderMod, Node, Resource, ExecutionState) {
    let (_, mut node, resource, mut state) = draw_fixture(0, [0; 4]);
    node.op.args.push("bindings".into());
    let [left, right] = PREVIEW_ROW;
    // Mirror changes only the upload. Undo repeats both the gray bindings
    // and the readback, but must still consume a separate completion.
    let gray_pixel = [210, 210, 210, 255];
    let mut steps = vec![
        (PREVIEW_ROW, false, [105, 255, 255, 255]),
        (PREVIEW_ROW, true, gray_pixel),
        ([right, left], true, gray_pixel),
        (PREVIEW_ROW, true, gray_pixel),
    ];
    assert_eq!(clocks.len().saturating_sub(steps.len()), gray_tail.len());
    steps.extend(gray_tail.iter().map(|&row| (row, true, gray_pixel)));
    let steps = &steps[..clocks.len()];
    assert!(draws <= steps.len());
    let mut frames = Vec::new();
    for (i, &(pixels, gray, rgba)) in steps.iter().enumerate() {
        bind_preview(&mut state, pixels, gray);
        let mut frame = draw_fixture(i, rgba).0;
        frame.request_id = "reload".into();
        frame.arguments = recorded_arguments(&node, &resource, &state);
        frame.completion.source_clock = clocks[i];
        frame.completion_wire = frame.completion.to_wire();
        frames.push(frame);
    }
    if frames.len() >= 4 {
        assert_eq!(frames[3].arguments, frames[1].arguments);
        assert_eq!(frames[3].payload, frames[1].payload);
    }
    if let Some(&row) = gray_tail.first() {
        assert_eq!(frames[4].payload, frames[3].payload);
        for (i, pixels) in [(1, PREVIEW_ROW), (2, [right, left])] {
            assert_eq!(frames[4].arguments == frames[i].arguments, row == pixels);
        }
    }
    let adapter = replay_adapter(frames);
    for (i, &(pixels, gray, rgba)) in steps.iter().take(draws).enumerate() {
        bind_preview(&mut state, pixels, gray);
        let registration = adapter.provider_completion_registration(&node).unwrap();
        state.begin_registered_provider_completion(&node).unwrap();
        let Value::Frame(frame) = adapter.execute(&node, &resource, &mut state).unwrap() else {
            panic!("missing delivery at {i}")
        };
        assert_eq!(frame.rgba8, Some(rgba.to_vec()));
        let witness = state
            .finish_registered_provider_completion(registration, &node)
            .unwrap();
        assert_eq!(witness.completion_clock, (i + 1) as i64);
        assert_eq!(witness.clock_domain, "shader.clock.frame.v1");
        assert_eq!(
            witness.physical_source_clock_domain.as_deref(),
            Some("test.clock")
        );
        assert_eq!(witness.physical_fence_source.as_deref(), Some("test.fence"));
        assert_eq!(witness.physical_source_clock, Some(clocks[i]));
        assert_eq!(state.events.len(), i + 1);
        assert_eq!(remaining(&adapter), steps.len() - i - 1);
    }
    (adapter, node, resource, state)
}

#[test]
fn replay_color_gray_mirror_consumes_three_distinct_completions() {
    let (adapter, ..) = replay_preview_prefix(&[41, 47, 83], 3);
    finish_provider_source(&adapter.state).unwrap();
}

#[test]
fn replay_color_gray_mirror_rejects_close_before_the_third_delivery() {
    let (adapter, ..) = replay_preview_prefix(&[41, 47, 83], 2);
    let error = finish_provider_source(&adapter.state).unwrap_err();
    assert!(error.contains("retained 1 unconsumed frame"), "{error}");
    assert_eq!(remaining(&adapter), 1);
}

#[test]
fn replay_undo_flip_delivers_repeated_gray_with_its_own_completion() {
    let (adapter, ..) = replay_preview_prefix(&[41, 47, 83, 109], 4);
    finish_provider_source(&adapter.state).unwrap();
}

#[test]
fn replay_undo_flip_missing_edit_preserves_the_fourth_draw() {
    let (adapter, node, resource, mut state) = replay_preview_prefix(&[41, 47, 83, 109], 3);
    // No U event: the mirrored upload is still bound at the next Space.
    state.begin_registered_provider_completion(&node).unwrap();
    let error = adapter.execute(&node, &resource, &mut state).unwrap_err();
    assert!(error.contains("dispatch arguments mismatch"), "{error}");
    state.abort_registered_provider_completion(&node);
    assert_eq!(state.events.len(), 3);
    assert_eq!(remaining(&adapter), 1);
    assert!(finish_provider_source(&adapter.state).is_err());
}

fn check_stale_preview_fence(clocks: &[i64], gray_tail: &[[i64; 2]]) {
    let (&stale, valid) = clocks.split_last().unwrap();
    let (adapter, node, resource, mut state) =
        replay_preview_history(clocks, valid.len(), gray_tail);
    let upload = gray_tail.last().copied().unwrap_or(PREVIEW_ROW);
    let previous = state.provider_completion_witnesses()[&node.name].clone();
    assert_eq!(previous.physical_source_clock, valid.last().copied());
    bind_preview(&mut state, upload, true);
    let registration = adapter.provider_completion_registration(&node).unwrap();
    state.begin_registered_provider_completion(&node).unwrap();
    adapter.execute(&node, &resource, &mut state).unwrap();
    let error = state
        .finish_registered_provider_completion(registration, &node)
        .unwrap_err();
    assert!(
        error.contains(&format!("clock {stale} is stale")),
        "{error}"
    );
    assert_eq!(state.provider_completion_witnesses()[&node.name], previous);
}

#[test]
fn replay_undo_flip_cannot_commit_the_earlier_gray_fence() {
    // The last committed fence is the mirror's, not the last identical gray draw's.
    for stale in [47, 82, 83] {
        check_stale_preview_fence(&[41, 47, 83, stale], &[]);
    }
}

#[test]
fn replay_edit_history_cannot_reuse_the_mirror_or_fourth_fence() {
    let [left, right] = PREVIEW_ROW;
    for final_upload in [PREVIEW_ROW, [right, left]] {
        for stale in [83, 109] {
            check_stale_preview_fence(&[41, 47, 83, 109, stale], &[final_upload]);
        }
    }
}

#[test]
fn replay_edit_history_consumes_five_fences_even_with_equal_gray_pixels() {
    let [left, right] = PREVIEW_ROW;
    for final_upload in [PREVIEW_ROW, [right, left]] {
        let (adapter, ..) = replay_preview_history(&[41, 47, 83, 109, 110], 5, &[final_upload]);
        finish_provider_source(&adapter.state).unwrap();
    }
}

fn rejected_preview_step(
    clocks: &[i64],
    draws: usize,
    gray_tail: &[[i64; 2]],
    requested: [i64; 2],
) -> (ProviderResultShaderMod, ExecutionState) {
    let (adapter, node, resource, mut state) = replay_preview_history(clocks, draws, gray_tail);
    let previous = state.provider_completion_witnesses()[&node.name].clone();
    bind_preview(&mut state, requested, true);
    state.begin_registered_provider_completion(&node).unwrap();
    let error = adapter.execute(&node, &resource, &mut state).unwrap_err();
    assert!(error.contains("dispatch arguments mismatch"), "{error}");
    state.abort_registered_provider_completion(&node);
    assert_eq!(state.provider_completion_witnesses()[&node.name], previous);
    (adapter, state)
}

#[test]
fn replay_edit_history_crossed_upload_cannot_consume_the_fifth_result() {
    let [left, right] = PREVIEW_ROW;
    let mirror = [right, left];
    for (recorded, requested) in [(PREVIEW_ROW, mirror), (mirror, PREVIEW_ROW)] {
        let (adapter, state) =
            rejected_preview_step(&[41, 47, 83, 109, 110], 4, &[recorded], requested);
        assert_eq!(state.events.len(), 4);
        assert_eq!(remaining(&adapter), 1);
        let error = finish_provider_source(&adapter.state).unwrap_err();
        assert!(error.contains("retained 1 unconsumed frame"), "{error}");
    }
}

#[test]
fn replay_document_history_requires_fresh_fences_even_on_identical_gray_frames() {
    let [left, right] = REPLACEMENT_ROW;
    for last in [REPLACEMENT_ROW, [right, left]] {
        let tail = [REPLACEMENT_ROW, last];
        let (adapter, ..) = replay_preview_history(&[41, 47, 83, 109, 110, 111], 6, &tail);
        finish_provider_source(&adapter.state).unwrap();
        for stale in [109, 110] {
            check_stale_preview_fence(&[41, 47, 83, 109, 110, stale], &tail);
        }
    }
}

#[test]
fn replay_document_history_rejects_old_or_crossed_storage_before_consumption() {
    let [a, b] = PREVIEW_ROW;
    let [x, y] = REPLACEMENT_ROW;
    let clocks = [41, 47, 83, 109, 110, 111];
    for (last, crossed) in [([x, y], [y, x]), ([y, x], [x, y])] {
        let tail = [REPLACEMENT_ROW, last];
        for (draws, requested) in [
            (4, [a, b]),
            (4, [b, a]),
            (5, [a, b]),
            (5, [b, a]),
            (5, crossed),
        ] {
            let (adapter, state) = rejected_preview_step(&clocks, draws, &tail, requested);
            assert_eq!(state.events.len(), draws);
            assert_eq!(remaining(&adapter), clocks.len() - draws);
            assert!(finish_provider_source(&adapter.state).is_err());
        }
    }
}

#[test]
fn replay_document_history_third_image_requires_fresh_sixth_and_seventh_completions() {
    // The refused attachment after draw five supplies no result or clock.
    let [left, right] = THIRD_ROW;
    for last in [THIRD_ROW, [right, left]] {
        let tail = [REPLACEMENT_ROW, THIRD_ROW, last];
        let (adapter, ..) = replay_preview_history(&[41, 47, 83, 109, 110, 111, 112], 7, &tail);
        finish_provider_source(&adapter.state).unwrap();
        check_stale_preview_fence(&[41, 47, 83, 109, 110, 110], &tail[..2]);
        for stale in [110, 111] {
            check_stale_preview_fence(&[41, 47, 83, 109, 110, 111, stale], &tail);
        }
    }
}

#[test]
fn replay_document_history_third_image_rejects_stale_or_crossed_uploads_without_dequeue() {
    let [a, b] = PREVIEW_ROW;
    let [x, y] = REPLACEMENT_ROW;
    let [u, v] = THIRD_ROW;
    let clocks = [41, 47, 83, 109, 110, 111, 112];
    for last in [[u, v], [v, u]] {
        let tail = [REPLACEMENT_ROW, THIRD_ROW, last];
        for (draws, expected) in [(5, THIRD_ROW), (6, last)] {
            let [left, right] = expected;
            for wrong in [[a, b], [b, a], [x, y], [y, x], [right, left]] {
                let (adapter, state) = rejected_preview_step(&clocks, draws, &tail, wrong);
                assert_eq!(state.events.len(), draws);
                assert_eq!(remaining(&adapter), clocks.len() - draws);
                assert!(finish_provider_source(&adapter.state).is_err());
            }
        }
    }
}

#[test]
fn replay_exhaustion_is_typed_without_matching_the_diagnostic() {
    let (adapter, node, resource, mut state) = fixture();
    {
        let mut source = adapter.state.lock().unwrap();
        let ProviderResultSource::Replay(queue) = &mut *source else {
            unreachable!()
        };
        queue.frames.clear();
    }
    let error = adapter.execute(&node, &resource, &mut state).unwrap_err();
    assert!(error.contains("exhausted"));
    assert_eq!(
        adapter.failures.kind(),
        ApplicationFailureKind::ReplayExhausted
    );
    assert!(state.events.is_empty());
    adapter.failures.record(ApplicationFailureKind::Host);
    assert_eq!(
        adapter.failures.kind(),
        ApplicationFailureKind::ReplayExhausted
    );
}
