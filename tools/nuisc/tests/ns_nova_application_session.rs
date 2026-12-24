use std::{collections::BTreeSet, path::PathBuf, sync::OnceLock};

use yir_core::{Value, YirFunctionRole, YirModule};
use yir_runtime_host::{ApplicationSession, ApplicationSessionPhase};

#[path = "ns_nova_application_session/batch_documents.rs"]
mod batch_documents;
#[path = "ns_nova_application_session/native_outcome.rs"]
mod native_outcome;
#[path = "ns_nova_application_session/native_packet_storage.rs"]
mod native_packet_storage;
#[path = "ns_nova_application_session/native_profile_reads.rs"]
mod native_profile_reads;
#[path = "ns_nova_application_session/reload_history.rs"]
mod reload_history;
#[path = "ns_nova_application_session/showcase_state.rs"]
mod showcase_state;

fn image_module() -> &'static YirModule {
    static MODULE: OnceLock<YirModule> = OnceLock::new();
    MODULE.get_or_init(|| {
        let project = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/projects/domains/ns_nova_image_showcase");
        nuisc::pipeline::compile_project(&project).unwrap().yir
    })
}

fn field(state: &Value, name: &str) -> i64 {
    let Value::Struct(state) = state else {
        panic!("expected Nuis state")
    };
    let (_, Value::Int(value)) = state
        .fields
        .iter()
        .find(|(field, _)| field == name)
        .unwrap()
    else {
        panic!("expected scalar state field {name}")
    };
    *value
}

#[test]
fn reload_grid_is_resolved_in_both_cpu_arguments_and_inline_wgsl() {
    let nodes = &image_module().nodes;
    let operation = |instruction: &str, first: &str| {
        let mut matches = nodes.iter().filter(|node| {
            node.op.instruction == instruction
                && node.op.args.first().is_some_and(|value| value == first)
        });
        let op = &matches.next().unwrap().op;
        assert!(matches.next().is_none());
        op
    };
    let int = |name: &str| {
        let node = nodes.iter().find(|node| node.name == name).unwrap();
        assert_eq!(node.op.instruction, "const_i64");
        node.op.args[0].parse::<usize>().unwrap()
    };
    let args = &operation("call_bool", "fill_source").args;
    let w = int(&args[args.len() - 2]);
    let h = int(&args[args.len() - 1]);
    assert_eq!((w, h), (32, 24));
    let buffer = nodes.iter().find(|node| node.name == args[1]).unwrap();
    assert_eq!(buffer.op.instruction, "alloc_buffer");
    assert_eq!(int(&buffer.op.args[0]), w * h);
    let wgsl = &operation("inline_wgsl", "pixelmagic_image_invert").args[1];
    assert!(!wgsl.contains("nuis_const"));
    assert!(wgsl.contains(&format!("array<u32, {}>", w * h)));
    assert!(wgsl.contains(&format!("u32(uv.y * {h}.0) * {w}u + u32(uv.x * {w}.0)")));
}

#[test]
fn reload_binding_slots_match_inline_declarations_at_the_draw() {
    let module = image_module();
    let nodes = &module.nodes;
    let operation = |name: &str, instruction: &str| {
        let node = nodes.iter().find(|n| n.name == name).unwrap();
        assert_eq!(node.op.full_name(), instruction);
        &node.op.args
    };
    let mut draws = nodes.iter().filter(|node| {
        node.op.full_name() == "shader.draw_instanced"
            && module
                .node_lanes
                .get(&node.name)
                .is_some_and(|lane| lane == "fn:render_showcase_frame")
    });
    let draw = &draws.next().unwrap().op.args;
    assert!(draws.next().is_none());
    let set = operation(&draw[4], "shader.bind_set");
    let uniform = operation(&set[1], "shader.uniform_binding");
    let storage = operation(&set[2], "shader.storage_binding");
    assert_eq!(uniform[1], draw[1]);
    assert_eq!((uniform[0].as_str(), storage[0].as_str()), ("2", "3"));
    let shader = nodes
        .iter()
        .find(|n| {
            n.op.full_name() == "shader.inline_wgsl" && n.op.args[0] == "pixelmagic_image_invert"
        })
        .unwrap();
    let wgsl = &shader.op.args[1];
    assert!(wgsl.contains(&format!("@binding({})\nvar<uniform> packet:", uniform[0])));
    assert!(wgsl.contains(&format!(
        "@binding({})\nvar<storage, read> pixels:",
        storage[0]
    )));
}

#[test]
fn compiled_nuis_image_state_survives_independent_events_without_main_replay() {
    let module = image_module();
    let registry = yir_verify::default_registry();
    let (mut session, opened) = ApplicationSession::open_registered(
        module,
        &registry,
        "image",
        vec![
            Value::Int(640),
            Value::Int(400),
            Value::Int(60),
            Value::Int(0),
        ],
    )
    .unwrap();
    assert_eq!(field(session.state(), "frame_index"), 0);
    assert!(opened.presented_frames.is_empty());

    let entry_nodes = module
        .functions
        .iter()
        .filter(|function| function.role == YirFunctionRole::Entry)
        .flat_map(|function| function.body_nodes.iter().map(String::as_str))
        .collect::<BTreeSet<_>>();
    let mut prior_clock = 0;
    let mut prior_root = 0;
    let mut traces = vec![opened];
    // Two separate host deliveries, deliberately skipping the middle image input.
    // These are reference-provider checks, not a claim of live Metal execution.
    for (ordinal, input) in [(1, 0), (2, 2)] {
        let trace = session.event(vec![Value::Int(input)]).unwrap();
        assert_eq!(field(session.state(), "frame_index"), ordinal);
        assert_eq!(field(session.state(), "presented_frames"), ordinal);
        assert_eq!(field(session.state(), "dropped_frames"), 0);
        assert_eq!(
            trace.presented_frames.len(),
            1,
            "frame history must be drained"
        );
        assert_eq!(trace.presented_frames[0].width, 160);
        assert_eq!(trace.presented_frames[0].height, 120);
        let clock = field(session.state(), "last_completion_tick");
        let root = field(session.state(), "last_completion_root");
        assert!(
            clock > prior_clock,
            "provider clock must survive independent calls"
        );
        assert!(root > 0);
        if prior_root != 0 {
            assert_eq!(root, prior_root);
        }
        prior_clock = clock;
        prior_root = root;
        traces.push(trace);
    }
    let closed = session
        .close(vec![Value::Int(prior_clock + 1)])
        .unwrap()
        .unwrap();
    assert_eq!(session.phase(), ApplicationSessionPhase::Closed);
    assert_eq!(field(session.state(), "status"), 2);
    assert_eq!(field(session.state(), "frame_index"), 2);
    assert!(closed.presented_frames.is_empty());
    assert!(session.close(vec![Value::Int(999)]).unwrap().is_none());
    assert!(session.event(vec![Value::Int(1)]).is_err());
    traces.push(closed);
    for trace in traces {
        assert!(
            trace.values.is_empty(),
            "session traces must not export heap capabilities"
        );
        for step in trace.lane_steps.values().flatten() {
            let node = step.rsplit_once(" -> ").unwrap().1;
            assert!(!entry_nodes.contains(node), "replayed main node {node}");
        }
    }
}

#[test]
fn compiled_window_selection_skips_ignored_events_and_matches_image_inputs() {
    let registry = yir_verify::default_registry();
    let (mut image, _) = ApplicationSession::open_registered(
        image_module(),
        &registry,
        "image",
        vec![
            Value::Int(640),
            Value::Int(400),
            Value::Int(60),
            Value::Int(0),
        ],
    )
    .unwrap();
    let expected = [0, 2].map(|input| {
        image
            .event(vec![Value::Int(input)])
            .unwrap()
            .presented_frames
            .remove(0)
    });
    assert_ne!(
        expected[0], expected[1],
        "the reference inputs must produce distinguishable frames"
    );
    image.close(vec![Value::Int(1000)]).unwrap().unwrap();

    for reversed in [false, true] {
        let mut module = image_module().clone();
        if reversed {
            module.nodes.reverse();
            for function in &mut module.functions {
                function.body_nodes.reverse();
            }
        }
        let render_nodes = module
            .nodes
            .iter()
            .filter(|node| {
                matches!(node.op.module.as_str(), "shader" | "data")
                    || matches!(node.op.instruction.as_str(), "alloc_buffer" | "store_at")
            })
            .map(|node| node.name.as_str())
            .collect::<BTreeSet<_>>();
        let (mut window, opened) = ApplicationSession::open_registered(
            &module,
            &registry,
            "window",
            vec![Value::Int(640), Value::Int(400)],
        )
        .unwrap();
        let mut witnesses = opened.provider_completion_witnesses;
        for (ordinal, kind, code) in [(0, 0, 99), (1, 1, 32)] {
            for ignored in [(2, 0), (1, 31), (-1, 32)] {
                let before = window.state().clone();
                let trace = window
                    .event(vec![Value::Int(ignored.0), Value::Int(ignored.1)])
                    .unwrap();
                assert_eq!(window.state(), &before);
                assert!(trace.presented_frames.is_empty());
                // Completion witnesses are cumulative; ignored events add no work.
                assert_eq!(trace.provider_completion_witnesses, witnesses);
                for step in trace.lane_steps.values().flatten() {
                    assert!(!render_nodes.contains(step.rsplit_once(" -> ").unwrap().1));
                }
            }
            let trace = window
                .event(vec![Value::Int(kind), Value::Int(code)])
                .unwrap();
            assert_eq!(trace.presented_frames.len(), 1);
            assert_eq!(trace.presented_frames[0], expected[ordinal]);
            witnesses = trace.provider_completion_witnesses;
            let app = showcase_state::app(window.state());
            assert_eq!(field(app, "frame_index"), ordinal as i64 + 1);
            assert_eq!(field(app, "presented_frames"), ordinal as i64 + 1);
            assert_eq!(field(app, "dropped_frames"), 0);
        }
        let closed = window
            .close(vec![Value::Int(0), Value::Int(0)])
            .unwrap()
            .unwrap();
        assert!(closed.presented_frames.is_empty());
        assert_eq!(field(showcase_state::app(window.state()), "status"), 2);
        assert!(window
            .close(vec![Value::Int(0), Value::Int(0)])
            .unwrap()
            .is_none());
    }
}

#[test]
fn reload_preview_edits_are_independent_and_send_filter_settings_in_the_packet() {
    let mut ppm = b"P6\n160 120\n255\n".to_vec();
    ppm.resize(57615, 128);
    yir_core::session_input_bytes::scoped(Some(ppm.into_boxed_slice()), || {
        let registry = yir_verify::default_registry();
        let (mut session, _) = ApplicationSession::open_registered(
            image_module(),
            &registry,
            "reload",
            vec![Value::Int(160), Value::Int(120)],
        )
        .unwrap();
        for code in [b'Z', b'D'] {
            session
                .event(vec![Value::Int(1), Value::Int(i64::from(code))])
                .unwrap();
        }
        let before = session.state().clone();
        let selection = yir_core::session_input_bytes::export_selected(&before).unwrap();
        assert_eq!(selection.len(), 14413);
        for (code, restored) in [(b'F', false), (b'f', true), (b'G', false), (b'F', false), (b'g', false), (b'f', true), (b']', true)] {
            let trace = session
                .event(vec![Value::Int(1), Value::Int(i64::from(code))])
                .unwrap();
            assert!(trace.presented_frames.is_empty());
            assert!(trace.provider_completion_witnesses.is_empty());
            assert_eq!(
                showcase_state::app(session.state()),
                showcase_state::app(&before)
            );
            assert_eq!(
                yir_core::session_input_bytes::export_selected(session.state()).unwrap(),
                selection
            );
            assert_eq!(showcase_state::member(session.state(), "view") == showcase_state::member(&before, "view"), restored);
        }
        for (key, color_word, level) in [
            (b'G', 69645, None), (b'T', 69645, Some(128)), (b']', 69645, Some(129)),
            (b't', 69645, None), (b'[', 69645, None), (b'T', 69645, Some(129)),
            (b'[', 69645, Some(128)), (b't', 69645, None), (b'g', 4109, None),
        ] {
            let edited = session.event(vec![Value::Int(1), Value::Int(i64::from(key))]).unwrap();
            assert!(edited.presented_frames.is_empty());
            let draw = session.event(vec![Value::Int(1), Value::Int(32)]).unwrap();
            assert_eq!(draw.presented_frames.len(), 1);
            let speed_word = 266 + level.map_or(0, |v| 32768 + 65536 * v);
            let packet = format!("PixelMagicImageSurfacePacket{{color: {color_word}, speed: {speed_word}, radius_scale: 134}}");
            let effects: Vec<_> = draw.events.iter().filter(|line| line.contains(&packet)).collect();
            for op in ["output_pipe", "input_pipe"] {
                assert_eq!(effects.iter().filter(|line| line.starts_with(&format!("effect data.{op} "))).count(), 1);
            }
        }
    })
    .unwrap();
}

#[test]
fn batch_preview_threshold_is_one_saturated_undoable_edit() {
    use showcase_state::member;
    let mut input = b"P6\n160 120\n255\n".to_vec();
    input.resize(57615, 128);
    yir_core::session_input_bytes::scoped(Some(input.into_boxed_slice()), || {
        let registry = yir_verify::default_registry();
        let open = |z, x, y| {
            ApplicationSession::open_registered(
                image_module(),
                &registry,
                "batch",
                vec![Value::Int(z), Value::Int(x), Value::Int(y)],
            )
            .unwrap()
            .0
        };
        let event =
            |set, value, undo, render| batch_documents::args(set, value, undo, render, None);
        let mut batch = open(2, 56, 30);
        let initial = batch.state().clone();
        for (set, value, undo, render, cutoff) in [
            (true, i64::MAX, false, false, 255),
            (true, i64::MIN, false, false, 0),
            (true, 0, false, false, 0),
            (false, 0, true, false, 255),
            (true, 128, false, true, 255),
            (false, 0, true, true, 255),
        ] {
            let trace = batch.event(event(set, value, undo, render)).unwrap();
            assert!(
                trace.presented_frames.is_empty() && trace.provider_completion_witnesses.is_empty()
            );
            let filter = member(member(batch.state(), "view"), "filter");
            assert_eq!(member(filter, "threshold"), &Value::Bool(true));
            assert_eq!(field(filter, "cutoff"), cutoff);
            assert_eq!(member(batch.state(), "app"), member(&initial, "app"));
        }
        assert_eq!(
            batch
                .event(event(false, 0, false, true))
                .unwrap()
                .presented_frames
                .len(),
            1
        );
        for (zoom, x, y) in [(0, 0, 0), (2, 81, 30), (1, 0, -1)] {
            let trace = open(zoom, x, y)
                .event(event(false, 0, false, true))
                .unwrap();
            assert!(
                trace.presented_frames.is_empty() && trace.provider_completion_witnesses.is_empty()
            );
        }
    })
    .unwrap();
}

#[test]
fn reload_preview_undo_is_one_effective_edit_not_viewport_or_redo() {
    use showcase_state::member;
    let mut input = b"P6\n160 120\n255\n".to_vec();
    input.resize(57615, 128);
    yir_core::session_input_bytes::scoped(Some(input.into_boxed_slice()), || {
        let registry = yir_verify::default_registry();
        let (mut session, _) = ApplicationSession::open_registered(
            image_module(),
            &registry,
            "reload",
            vec![Value::Int(160), Value::Int(120)],
        )
        .unwrap();
        let key = |s: &mut ApplicationSession<'_>, code: u8| {
            let trace = s
                .event(vec![Value::Int(1), Value::Int(i64::from(code))])
                .unwrap();
            assert!(trace.presented_frames.is_empty());
            assert!(trace.provider_completion_witnesses.is_empty());
        };
        let initial = session.state().clone();
        key(&mut session, b'U');
        assert_eq!(session.state(), &initial);

        key(&mut session, b'F');
        let flipped = member(member(session.state(), "view"), "filter").clone();
        key(&mut session, b'G');
        let edited = session.state().clone();
        key(&mut session, b']'); // Threshold is off; keep the pre-G snapshot.
        assert_eq!(session.state(), &edited);
        key(&mut session, b'Z');
        key(&mut session, b'D');
        let selection = member(session.state(), "source_export_v1").clone();
        key(&mut session, b'u');
        let view = member(session.state(), "view");
        assert_eq!(
            (field(view, "zoom"), field(view, "x"), field(view, "y")),
            (2, 56, 30)
        );
        assert_eq!(member(view, "filter"), &flipped);
        assert_eq!(member(session.state(), "source_export_v1"), &selection);
        let consumed = session.state().clone();
        key(&mut session, b'U');
        assert_eq!(session.state(), &consumed);

        key(&mut session, b'T');
        for _ in 128..255 {
            key(&mut session, b']');
        }
        let saturated = session.state().clone();
        assert_eq!(
            field(member(member(&saturated, "view"), "filter"), "cutoff"),
            255
        );
        key(&mut session, b']');
        assert_eq!(session.state(), &saturated);
        key(&mut session, b'U');
        assert_eq!(
            field(member(member(session.state(), "view"), "filter"), "cutoff"),
            254
        );
        assert_eq!(member(session.state(), "app"), member(&initial, "app"));
    })
    .unwrap();
}

#[test]
fn reload_preview_cutoff_clamps_and_fits_the_float_uniform_exactly() {
    let registry = yir_verify::default_registry();
    let name = "PixelMagicContracts.image_preview_speed_word";
    let mut session =
        yir_exec::FunctionSession::new_rooted_budgeted(image_module(), &registry, &[name], 4096)
            .unwrap();
    for (seed, enabled, level, expected) in [
        (-1, false, i64::MAX, 32767),
        (32768, true, i64::MIN, 32768),
        (1, true, 0, 32769),
        (-1, true, 255, 0xffffff),
        (-1, true, i64::MAX, 0xffffff),
    ] {
        let result = session
            .invoke(
                name,
                vec![Value::Int(seed), Value::Bool(enabled), Value::Int(level)],
            )
            .unwrap();
        assert_eq!(result.value, Value::Int(expected));
        assert_eq!(expected as f32 as i64, expected);
    }
}

#[test]
fn compiled_tile_validates_file_groups_before_any_draw() {
    let registry = yir_verify::default_registry();
    let word = |bytes: &[u8]| bytes.iter().fold(0i64, |n, &b| n * 256 + i64::from(b));
    let valid = [
        23,
        word(b"P6\n2 2"),
        word(b"\n255\n"),
        0x00230aff017f,
        0x1080f055aa33,
    ];
    for change in [
        None,
        Some((0, 22)),
        Some((0, 24)),
        Some((1, word(b"P3\n2 2"))),
        Some((2, word(b"\n254\n"))),
        Some((3, -1)),
        Some((4, 1 << 48)),
    ] {
        let mut args = valid;
        if let Some((index, bad)) = change {
            args[index] = bad;
        }
        let (mut session, opened) = ApplicationSession::open_registered(
            image_module(),
            &registry,
            "tile",
            args.map(Value::Int).into(),
        )
        .unwrap();
        assert!(opened.presented_frames.is_empty());
        let before = session.state().clone();
        let trace = session.event(vec![Value::Int(0), Value::Int(0)]).unwrap();
        if change.is_some() {
            assert_eq!(session.state(), &before);
            assert!(trace.presented_frames.is_empty());
            assert!(trace.provider_completion_witnesses.is_empty());
        } else {
            assert_eq!(trace.presented_frames.len(), 1);
            assert_eq!(
                field(showcase_state::app(session.state()), "presented_frames"),
                1
            );
        }
    }
}

#[test]
fn compiled_reload_requires_one_exact_snapshot_without_extra_scalar_arguments() {
    let registry = yir_verify::default_registry();
    let mut ppm = b"P6\n160 120\n255\n".to_vec();
    ppm.resize(57615, 128);
    for (input, valid) in [
        (None, false),
        (Some(&ppm[..57614]), false),
        (Some(&ppm[..]), true),
    ] {
        yir_core::session_input_bytes::scoped(input.map(Box::from), || {
            let (mut session, _) = ApplicationSession::open_registered(
                image_module(),
                &registry,
                "reload",
                vec![Value::Int(160), Value::Int(120)],
            )
            .unwrap();
            let before = session.state().clone();
            let trace = session.event(vec![Value::Int(0), Value::Int(0)]).unwrap();
            assert_eq!(trace.presented_frames.len(), usize::from(valid));
            if !valid {
                assert_eq!(session.state(), &before);
                assert!(trace.provider_completion_witnesses.is_empty());
            }
        })
        .unwrap();
    }
}

#[test]
fn compiled_registration_roundtrips_and_rejects_signature_drift() {
    let module = image_module();
    let source = nuisc::render::render_yir(module);
    let roundtrip = yir_syntax::parse_module(&source).unwrap();
    assert_eq!(roundtrip.application_sessions, module.application_sessions);
    assert_eq!(roundtrip.application_sessions[0].id, "image");
    yir_verify::verify_module(&roundtrip).unwrap();
    let mut drift = roundtrip.clone();
    drift.application_sessions[0].event = "missing_event".to_owned();
    assert!(yir_verify::verify_module(&drift)
        .unwrap_err()
        .contains("unknown function"));
    let mut duplicate = roundtrip;
    duplicate
        .application_sessions
        .push(duplicate.application_sessions[0].clone());
    assert!(yir_verify::verify_module(&duplicate)
        .unwrap_err()
        .contains("duplicate application session"));
}

#[test]
fn compiled_nuis_close_reason_sets_and_preserves_failure_without_frame_replay() {
    let module = image_module();
    let registry = yir_verify::default_registry();
    let image = yir_core::registered_application_session(module, "image").unwrap();
    let legacy_close = module
        .functions
        .iter()
        .find(|f| f.name == image.close)
        .unwrap();
    let mut cleanup = yir_exec::FunctionSession::new(module, &registry).unwrap();
    for (reason, failure, expected) in [
        (0, 0, 0),
        (1, 0, 1),
        (2, 0, 2),
        (-1, 0, 255),
        (99, 0, 255),
        (1, 3, 3),
        (1, 4, 4),
        (1, 5, 5),
        (1, 6, 6),
        (1, 7, 7),
        (1, 8, 8),
        (1, 9, 9),
        (1, 10, 10),
        (1, 11, 11),
        (1, 12, 255),
        (1, -1, 255),
        (0, 99, 255),
        (0, 3, 3),
    ] {
        let (mut session, _) = ApplicationSession::open_registered(
            module,
            &registry,
            "window",
            vec![Value::Int(640), Value::Int(400)],
        )
        .unwrap();
        let trace = session
            .close(vec![Value::Int(reason), Value::Int(failure)])
            .unwrap()
            .unwrap();
        let status = if expected == 0 { 2 } else { 4 };
        let app = showcase_state::app(session.state());
        assert_eq!(field(app, "status"), status);
        assert_eq!(field(app, "failure_kind"), expected);
        assert_eq!(field(app, "frame_index"), 0);
        assert_eq!(field(app, "last_completion_root"), 0);
        assert!(trace.presented_frames.is_empty());
        assert!(trace.provider_completion_witnesses.is_empty());
        // A subsequent ordinary std cleanup must not clear an application failure.
        let (tick, state_params) = legacy_close.parameters.split_last().unwrap();
        assert_eq!(tick.name, "observed_tick");
        let args = state_params
            .iter()
            .map(|p| Value::Int(field(app, p.name.strip_prefix("state.").unwrap())))
            .chain([Value::Int(10)])
            .collect();
        let closed = cleanup.invoke(&legacy_close.name, args).unwrap();
        assert_eq!(field(&closed.value, "status"), status);
        assert_eq!(field(&closed.value, "failure_kind"), expected);
        assert!(closed.trace.presented_frames.is_empty());
    }
}

#[test]
fn registration_preserves_uncalled_helpers_as_host_roots() {
    use std::{
        fs,
        sync::atomic::{AtomicUsize, Ordering},
    };
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    struct Project(PathBuf);
    impl Drop for Project {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let project = Project(std::env::temp_dir().join(format!(
        "nuis-registered-roots-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )));
    fs::create_dir(&project.0).unwrap();
    let manifest = "name = \"registered_roots\"\nentry = \"main.ns\"\nmodules = [\"main.ns\"]\napplication_sessions = [\"counter open=start event=step close=stop state=state\"]\n";
    fs::write(project.0.join("nuis.toml"), manifest).unwrap();
    fs::write(
        project.0.join("main.ns"),
        r#"
mod cpu Main {
  struct Counter { count: i64 }
  fn start(seed: i64) -> Counter { return Counter { count: seed }; }
  fn step(state: Counter, input: i64) -> Counter {
    return Counter { count: state.count + input };
  }
  fn stop(state: Counter) -> Counter { return state; }
  fn main() { print(999); }
}
"#,
    )
    .unwrap();
    let compiled = nuisc::pipeline::compile_project(&project.0).unwrap();
    let registry = yir_verify::default_registry();
    let (mut session, opened) = ApplicationSession::open_registered(
        &compiled.yir,
        &registry,
        "counter",
        vec![Value::Int(40)],
    )
    .unwrap();
    let entry_nodes = compiled
        .yir
        .functions
        .iter()
        .filter(|function| function.role == YirFunctionRole::Entry)
        .flat_map(|function| function.body_nodes.iter().map(String::as_str))
        .collect::<BTreeSet<_>>();
    assert!(!entry_nodes.is_empty());
    for step in opened.lane_steps.values().flatten() {
        assert!(
            !entry_nodes.contains(step.rsplit_once(" -> ").unwrap().1),
            "registration replayed main: {step}"
        );
    }
    session.event(vec![Value::Int(2)]).unwrap();
    assert_eq!(field(session.state(), "count"), 42);
    session.close(vec![]).unwrap();
    session.completion_status().unwrap();

    fs::write(
        project.0.join("nuis.toml"),
        manifest.replace("event=step", "event=missing"),
    )
    .unwrap();
    let error = nuisc::pipeline::compile_project(&project.0).err().unwrap();
    assert!(error.contains("host entry function `missing`"), "{error}");
}
