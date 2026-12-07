use super::{field, image_module, showcase_state::member, ApplicationSession, Value};
use yir_core::session_input_bytes;

pub(super) fn args(
    set: bool,
    cutoff: i64,
    undo: bool,
    render: bool,
    zoom: Option<i64>,
) -> Vec<Value> {
    vec![
        Value::Bool(set),
        Value::Int(cutoff),
        Value::Bool(undo),
        Value::Bool(render),
        Value::Bool(zoom.is_some()),
        Value::Int(zoom.unwrap_or(0)),
        Value::Bool(false),
        Value::Int(0),
        Value::Bool(false),
        Value::Int(0),
        Value::Bool(false),
        Value::Int(0),
        Value::Bool(false),
        Value::Int(0),
    ]
}

fn render() -> Vec<Value> {
    args(false, 0, false, true, None)
}

fn document(width: usize, height: usize) -> Vec<u8> {
    let mut bytes = format!("P6\n{width} {height}\n255\n").into_bytes();
    bytes.resize(bytes.len() + 3 * width * height, 128);
    bytes
}

#[test]
fn crop_registration_reads_source_without_inheriting_the_batch_draw() {
    use yir_lower_llvm::native_session::emit_registered;

    let module = image_module();
    let crop = emit_registered(module, "crop").unwrap();
    assert!(!crop.requires_live_draw);
    assert!(crop.llvm_ir.contains("@nuis_session_input_byte_v1"));
    assert!(!crop.llvm_ir.contains("@nuis_native_packet_draw"));
    assert!(emit_registered(module, "batch").unwrap().requires_live_draw);
}

#[test]
fn provider_free_crop_uses_the_requested_extent_or_exports_nothing() {
    let registry = yir_verify::default_registry();
    let source = ppm_region(0, 0, 63, 141);
    session_input_bytes::scoped(Some(source.into_boxed_slice()), || {
        let open = |args: [i64; 4]| {
            ApplicationSession::open_registered(
                image_module(),
                &registry,
                "crop",
                args.into_iter().map(Value::Int).collect(),
            )
            .unwrap()
            .0
        };
        let mut crop = open([5, 7, 37, 109]);
        assert_eq!(
            session_input_bytes::export_selected(crop.state()).unwrap(),
            ppm_region(5, 7, 37, 109)
        );
        for (delta, x, y) in [(i64::MAX, 26, 32), (i64::MIN, 0, 0)] {
            let trace = crop
                .event(vec![Value::Int(delta), Value::Int(delta)])
                .unwrap();
            assert!(
                trace.presented_frames.is_empty() && trace.provider_completion_witnesses.is_empty()
            );
            assert_eq!(
                session_input_bytes::export_selected(crop.state()).unwrap(),
                ppm_region(x, y, 37, 109)
            );
        }
        for rect in [
            [27, 0, 37, 109],
            [0, 33, 37, 109],
            [-1, 0, 1, 1],
            [0, 0, 0, 1],
            [0, 0, 1, -1],
            [0, 0, i64::MAX, 1],
        ] {
            let mut crop = open(rect);
            assert!(
                session_input_bytes::export_selected(crop.state())
                    .unwrap()
                    .is_empty(),
                "{rect:?}"
            );
            crop.event(vec![Value::Int(-1), Value::Int(-1)]).unwrap();
            assert!(
                session_input_bytes::export_selected(crop.state())
                    .unwrap()
                    .is_empty(),
                "{rect:?}"
            );
        }
    })
    .unwrap();
}

fn ppm_region(x: u8, y: u8, w: u8, h: u8) -> Vec<u8> {
    let mut bytes = format!("P6\n{w} {h}\n255\n").into_bytes();
    for row in y..y + h {
        for col in x..x + w {
            bytes.extend_from_slice(&[col, row, col ^ row]);
        }
    }
    bytes
}

#[test]
fn compact_selection_is_an_explicit_draw_free_full_view_action() {
    let registry = yir_verify::default_registry();
    let module = image_module();
    for (input, region) in [
        (Some(ppm_region(0, 0, 63, 141)), Some((16, 35, 31, 70))),
        (Some(ppm_region(0, 0, 157, 27)), Some((39, 7, 78, 13))),
        (Some(ppm_region(0, 0, 80, 60)), Some((20, 15, 40, 30))),
        (Some(ppm_region(0, 0, 1, 7)), Some((0, 2, 1, 3))),
        (Some(ppm_region(0, 0, 8, 1)), Some((2, 0, 4, 1))),
        (Some(ppm_region(0, 0, 1, 1)), None),
        (Some(b"P6\n63 141\n255\n".to_vec()), None),
        (None, None),
    ] {
        session_input_bytes::scoped(input.map(Vec::into_boxed_slice), || {
            let (mut window, _) = ApplicationSession::open_registered(
                module,
                &registry,
                "reload",
                vec![Value::Int(160), Value::Int(120)],
            )
            .unwrap();
            let key = |c: u8| vec![Value::Int(1), Value::Int(i64::from(c))];
            window.event(key(b'G')).unwrap();
            let full = window.state().clone();
            window.event(key(b'Z')).unwrap();
            assert_eq!(window.state(), &full);
            let trace = window.event(key(b'c')).unwrap();
            assert!(
                trace.presented_frames.is_empty() && trace.provider_completion_witnesses.is_empty()
            );
            match region {
                Some((x, y, w, h)) => {
                    let view = member(window.state(), "view");
                    assert_eq!(field(view, "zoom"), 2);
                    assert_eq!(
                        session_input_bytes::export_selected(window.state()).unwrap(),
                        ppm_region(x, y, w, h)
                    );
                    assert_eq!(
                        member(view, "filter"),
                        member(member(&full, "view"), "filter")
                    );
                    assert_eq!(member(window.state(), "undo"), member(&full, "undo"));
                    assert_eq!(member(window.state(), "app"), member(&full, "app"));
                    window.event(key(b'D')).unwrap();
                    let panned = window.state().clone();
                    window.event(key(b'C')).unwrap();
                    assert_eq!(window.state(), &panned);
                    window.event(key(b'z')).unwrap();
                }
                None => assert!(session_input_bytes::export_selected(window.state())
                    .unwrap()
                    .is_empty()),
            }
            assert_eq!(window.state(), &full);
        })
        .unwrap();
    }
}

#[test]
fn fine_selection_keys_move_one_source_pixel_without_drawing() {
    let registry = yir_verify::default_registry();
    session_input_bytes::scoped(Some(ppm_region(0, 0, 5, 7).into_boxed_slice()), || {
        let (mut window, _) = ApplicationSession::open_registered(
            image_module(),
            &registry,
            "reload",
            vec![Value::Int(160), Value::Int(120)],
        )
        .unwrap();
        let key = |c: u8| vec![Value::Int(1), Value::Int(i64::from(c))];
        window.event(key(b'G')).unwrap();
        let full = window.state().clone();
        for c in b'1'..=b'8' {
            assert!(window.event(key(c)).unwrap().presented_frames.is_empty());
            assert_eq!(window.state(), &full);
        }
        for (c, x, y, w, h) in [
            (b'C', 1, 2, 2, 3),
            (b'2', 2, 2, 2, 3),
            (b'4', 2, 3, 2, 3),
            (b'6', 2, 3, 3, 3),
            (b'8', 2, 3, 3, 4),
            (b'2', 2, 3, 3, 4), // pan at the right edge
            (b'4', 2, 3, 3, 4),
            (b'6', 2, 3, 3, 4), // growing past an edge must not shift the origin
            (b'8', 2, 3, 3, 4),
            (b'1', 1, 3, 3, 4),
            (b'3', 1, 2, 3, 4),
            (b'7', 1, 2, 3, 3),
            (b'5', 1, 2, 2, 3),
            (b'5', 1, 2, 1, 3),
            (b'5', 1, 2, 1, 3), // zero width is not a selection
        ] {
            let trace = window.event(key(c)).unwrap();
            assert!(
                trace.presented_frames.is_empty() && trace.provider_completion_witnesses.is_empty()
            );
            assert_eq!(
                session_input_bytes::export_selected(window.state()).unwrap(),
                ppm_region(x, y, w, h)
            );
            assert_eq!(member(window.state(), "app"), member(&full, "app"));
            assert_eq!(member(window.state(), "undo"), member(&full, "undo"));
            assert_eq!(
                member(member(window.state(), "view"), "filter"),
                member(member(&full, "view"), "filter")
            );
        }
    })
    .unwrap();
}

#[test]
fn reloading_the_exported_selection_uses_its_own_document_coordinates() {
    let registry = yir_verify::default_registry();
    session_input_bytes::scoped(Some(ppm_region(0, 0, 63, 141).into_boxed_slice()), || {
        let (mut window, _) = ApplicationSession::open_registered(
            image_module(),
            &registry,
            "reload",
            vec![Value::Int(160), Value::Int(120)],
        )
        .unwrap();
        let key = |c: u8| vec![Value::Int(1), Value::Int(i64::from(c))];
        for &c in b"GC2358" {
            assert!(window.event(key(c)).unwrap().presented_frames.is_empty());
        }
        let exported = session_input_bytes::export_selected(window.state()).unwrap();
        assert_eq!(exported, ppm_region(17, 34, 30, 71));
        window.event(key(b'1')).unwrap();
        assert_eq!(window.event(key(b' ')).unwrap().presented_frames.len(), 1);
        let previous = window.state().clone();
        assert_eq!(
            session_input_bytes::export_selected(&previous).unwrap(),
            ppm_region(16, 34, 30, 71)
        );
        session_input_bytes::try_replacement::<String>(exported.into_boxed_slice(), || {
            let trace = window.event(key(b' '))?;
            assert_eq!(trace.presented_frames.len(), 1);
            Ok(true)
        })
        .unwrap();
        let view = member(window.state(), "view");
        assert_eq!(
            (field(view, "zoom"), field(view, "x"), field(view, "y")),
            (1, 0, 0)
        );
        assert_eq!(
            member(view, "filter"),
            member(member(&previous, "view"), "filter")
        );
        assert_eq!(member(window.state(), "undo"), member(&previous, "undo"));
        assert!(session_input_bytes::export_selected(window.state())
            .unwrap()
            .is_empty());
        assert!(window.event(key(b'C')).unwrap().presented_frames.is_empty());
        let selected = member(window.state(), "view");
        assert_eq!((field(selected, "x"), field(selected, "y")), (7, 18));
        assert_eq!(
            session_input_bytes::export_selected(window.state()).unwrap(),
            ppm_region(24, 52, 15, 35)
        );
    })
    .unwrap();
}

#[test]
fn replacement_clamps_only_the_overhanging_axis_of_a_valid_selection() {
    let registry = yir_verify::default_registry();
    session_input_bytes::scoped(Some(ppm_region(0, 0, 157, 113).into_boxed_slice()), || {
        let (mut window, _) = ApplicationSession::open_registered(
            image_module(),
            &registry,
            "reload",
            vec![Value::Int(160), Value::Int(120)],
        )
        .unwrap();
        let key = |c: u8| vec![Value::Int(1), Value::Int(i64::from(c))];
        for c in [b'Z', b'j', b'K', b'G'] {
            assert!(window.event(key(c)).unwrap().presented_frames.is_empty());
        }
        let edited = window.state().clone();
        for (w, h, tag, x, y) in [(90, 139, 4, 26, 26), (143, 89, 8, 26, 13)] {
            session_input_bytes::try_replacement::<String>(
                ppm_region(tag, tag, w, h).into_boxed_slice(),
                || {
                    let trace = window.event(key(b' '))?;
                    assert_eq!(trace.presented_frames.len(), 1);
                    Ok(true)
                },
            )
            .unwrap();
            let view = member(window.state(), "view");
            assert_eq!(
                (field(view, "x"), field(view, "y")),
                (i64::from(x), i64::from(y))
            );
            assert_eq!(
                member(view, "filter"),
                member(member(&edited, "view"), "filter")
            );
            assert_eq!(member(window.state(), "undo"), member(&edited, "undo"));
            assert_eq!(
                session_input_bytes::export_selected(window.state()).unwrap(),
                ppm_region(tag + x, tag + y, 64, 76)
            );
        }
        let committed = window.state().clone();
        let mut short = ppm_region(0, 0, 80, 80);
        short.pop();
        session_input_bytes::try_replacement::<String>(short.into_boxed_slice(), || {
            let trace = window.event(key(b' '))?;
            assert!(trace.presented_frames.is_empty());
            Ok(false)
        })
        .unwrap();
        assert_eq!(window.state(), &committed);
        assert_eq!(
            session_input_bytes::export_selected(window.state()).unwrap(),
            ppm_region(34, 21, 64, 76)
        );

        let (mut invalid, _) = ApplicationSession::open_registered(
            image_module(),
            &registry,
            "batch",
            vec![Value::Int(2), Value::Int(i64::MAX), Value::Int(0)],
        )
        .unwrap();
        let before = invalid.state().clone();
        assert!(invalid.event(render()).unwrap().presented_frames.is_empty());
        assert_eq!(invalid.state(), &before);
    })
    .unwrap();
}

#[test]
fn reload_preview_pan_keys_still_move_in_source_pixel_steps() {
    let registry = yir_verify::default_registry();
    session_input_bytes::scoped(Some(document(160, 120).into_boxed_slice()), || {
        let (mut window, _) = ApplicationSession::open_registered(
            image_module(),
            &registry,
            "reload",
            vec![Value::Int(160), Value::Int(120)],
        )
        .unwrap();
        for (key, x, y) in [
            (b'Z', 40, 30),
            (b'D', 56, 30),
            (b'w', 56, 14),
            (b'W', 56, 0),
            (b'w', 56, 0),
            (b'a', 40, 0),
            (b'S', 40, 16),
        ] {
            let trace = window
                .event(vec![Value::Int(1), Value::Int(i64::from(key))])
                .unwrap();
            assert!(
                trace.presented_frames.is_empty() && trace.provider_completion_witnesses.is_empty()
            );
            let view = member(window.state(), "view");
            assert_eq!((field(view, "x"), field(view, "y")), (x, y));
            assert_eq!(
                field(member(window.state(), "source_export_v1"), "offset"),
                15 + 3 * (160 * y + x)
            );
        }
    })
    .unwrap();
}

#[test]
fn reload_selection_size_keys_preserve_the_installed_frame_and_origin() {
    let module = image_module();
    assert!(
        yir_lower_llvm::native_session::emit_registered(module, "reload")
            .unwrap()
            .requires_live_draw
    );
    let registry = yir_verify::default_registry();
    session_input_bytes::scoped(Some(ppm_region(0, 0, 157, 113).into_boxed_slice()), || {
        let (mut window, _) = ApplicationSession::open_registered(
            module,
            &registry,
            "reload",
            vec![Value::Int(160), Value::Int(120)],
        )
        .unwrap();
        let key = |k: u8| vec![Value::Int(1), Value::Int(i64::from(k))];
        let full = window.state().clone();
        window.event(key(b'L')).unwrap();
        assert_eq!(window.state(), &full);
        window.event(key(b'Z')).unwrap();
        let base = window.state().clone();
        for (k, w, h) in [
            (b'j', 64, 60),
            (b'K', 64, 76),
            (b'k', 64, 76),
            (b'l', 80, 76),
            (b'I', 80, 60),
            (b'J', 64, 60),
            (b'j', 48, 60),
            (b'J', 32, 60),
            (b'j', 16, 60),
            (b'j', 16, 60),
        ] {
            let trace = window.event(key(k)).unwrap();
            assert!(
                trace.presented_frames.is_empty() && trace.provider_completion_witnesses.is_empty()
            );
            let view = member(window.state(), "view");
            assert_eq!((field(view, "x"), field(view, "y")), (38, 26));
            assert_eq!(
                session_input_bytes::export_selected(window.state()).unwrap(),
                ppm_region(38, 26, w, h)
            );
            assert_eq!(member(window.state(), "app"), member(&base, "app"));
            assert_eq!(member(window.state(), "undo"), member(&base, "undo"));
            assert_eq!(
                member(view, "filter"),
                member(member(&base, "view"), "filter")
            );
        }
    })
    .unwrap();
}

fn with_pan(mut event: Vec<Value>, x: Option<i64>, y: Option<i64>) -> Vec<Value> {
    event[6..10].clone_from_slice(&[
        Value::Bool(x.is_some()),
        Value::Int(x.unwrap_or(0)),
        Value::Bool(y.is_some()),
        Value::Int(y.unwrap_or(0)),
    ]);
    event
}

#[test]
fn batch_size_pair_validates_at_the_current_origin_before_committing() {
    let registry = yir_verify::default_registry();
    let resize = |mut event: Vec<Value>, w, h| {
        event[10..].clone_from_slice(&[
            Value::Bool(true),
            Value::Int(w),
            Value::Bool(true),
            Value::Int(h),
        ]);
        event
    };
    let idle = || args(false, 0, false, false, None);
    session_input_bytes::scoped(Some(document(93, 197).into_boxed_slice()), || {
        let (mut batch, _) = ApplicationSession::open_registered(
            image_module(),
            &registry,
            "batch",
            vec![Value::Int(2), Value::Int(6), Value::Int(68)],
        )
        .unwrap();
        let old = batch.state().clone();
        let trace = batch.event(resize(idle(), 37, 109)).unwrap();
        assert!(
            trace.presented_frames.is_empty() && trace.provider_completion_witnesses.is_empty()
        );
        let resized = batch.state().clone();
        assert_eq!(member(&old, "app"), member(&resized, "app"));
        assert_eq!(member(&old, "undo"), member(&resized, "undo"));
        assert_eq!(
            member(member(&old, "view"), "filter"),
            member(member(&resized, "view"), "filter")
        );
        assert_eq!(
            session_input_bytes::export_selected(&resized).unwrap(),
            document(37, 109)
        );
        for event in [
            resize(idle(), 88, 1),
            resize(idle(), 1, 130),
            resize(idle(), 0, 1),
            resize(idle(), i64::MAX, 1),
            resize(idle(), 1, i64::MIN),
            resize(render(), 1, 1),
        ] {
            let trace = batch.event(event).unwrap();
            assert!(
                trace.presented_frames.is_empty() && trace.provider_completion_witnesses.is_empty()
            );
            assert_eq!(batch.state(), &resized);
        }
    })
    .unwrap();
}

#[test]
fn batch_preview_pan_clamps_before_add_and_preserves_non_view_state() {
    let registry = yir_verify::default_registry();
    let open = |zoom, x, y| {
        ApplicationSession::open_registered(
            image_module(),
            &registry,
            "batch",
            vec![Value::Int(zoom), Value::Int(x), Value::Int(y)],
        )
        .unwrap()
        .0
    };
    let idle = || args(false, 0, false, false, None);
    session_input_bytes::scoped(Some(document(160, 120).into_boxed_slice()), || {
        let mut batch = open(2, 40, 30);
        batch.event(args(true, 129, false, false, None)).unwrap();
        let before = batch.state().clone();
        for command in [
            with_pan(idle(), Some(1), Some(1)),
            with_pan(render(), Some(1), None),
            with_pan(args(false, 0, false, false, Some(1)), None, Some(1)),
            with_pan(args(false, 0, true, false, None), Some(1), None),
            with_pan(args(true, 0, false, false, None), None, Some(1)),
        ] {
            assert!(batch.event(command).unwrap().presented_frames.is_empty());
            assert_eq!(batch.state(), &before);
        }
        for (dx, dy, x, y) in [
            (Some(13), None, 53, 30),
            (None, Some(-7), 53, 23),
            (Some(i64::MAX), None, 80, 23),
            (None, Some(i64::MIN), 80, 0),
            (None, Some(-1), 80, 0),
            (Some(i64::MIN), None, 0, 0),
            (None, Some(i64::MAX), 0, 60),
            (Some(0), None, 0, 60),
        ] {
            let trace = batch.event(with_pan(idle(), dx, dy)).unwrap();
            assert!(
                trace.presented_frames.is_empty() && trace.provider_completion_witnesses.is_empty()
            );
            let view = member(batch.state(), "view");
            assert_eq!(
                (field(view, "x"), field(view, "y"), field(view, "zoom")),
                (x, y, 2)
            );
            assert_eq!(
                field(member(batch.state(), "source_export_v1"), "offset"),
                15 + 3 * (160 * y + x)
            );
            assert_eq!(
                member(view, "filter"),
                member(member(&before, "view"), "filter")
            );
            for name in ["undo", "app"] {
                assert_eq!(member(batch.state(), name), member(&before, name));
            }
        }
    })
    .unwrap();
    for (source, zoom, x) in [
        (Some(document(160, 120)), 1, 0),
        (Some(document(80, 60)), 2, 0),
        (None, 2, 0),
        (Some(vec![1]), 2, 0),
        (Some(document(160, 120)), 2, i64::MIN),
    ] {
        session_input_bytes::scoped(source.map(Vec::into_boxed_slice), || {
            let mut batch = open(zoom, x, 0);
            let before = batch.state().clone();
            assert!(batch
                .event(with_pan(idle(), Some(1), None))
                .unwrap()
                .presented_frames
                .is_empty());
            assert_eq!(batch.state(), &before);
        })
        .unwrap();
    }
}

#[test]
fn portrait_replacement_owns_zoom_pan_and_source_rows_until_redraw() {
    let registry = yir_verify::default_registry();
    session_input_bytes::scoped(Some(document(197, 93).into_boxed_slice()), || {
        let (mut batch, _) = ApplicationSession::open_registered(
            image_module(),
            &registry,
            "batch",
            vec![Value::Int(1), Value::Int(0), Value::Int(0)],
        )
        .unwrap();
        assert_eq!(batch.event(render()).unwrap().presented_frames.len(), 1);
        let mut portrait = b"P6\n93 197\n255\n".to_vec();
        for y in 0..197 {
            for x in 0..93 {
                portrait.extend_from_slice(&[x, y, 19]);
            }
        }
        session_input_bytes::try_replacement::<String>(portrait.into_boxed_slice(), || {
            assert_eq!(batch.event(render())?.presented_frames.len(), 1);
            Ok(true)
        })
        .unwrap();

        let last_app = member(batch.state(), "app").clone();
        let idle = || args(false, 0, false, false, None);
        for (command, x, y) in [
            (args(false, 0, false, false, Some(2)), 6, 68),
            (with_pan(idle(), Some(999), None), 13, 68),
            (with_pan(idle(), None, Some(999)), 13, 137),
        ] {
            assert!(batch.event(command).unwrap().presented_frames.is_empty());
            assert_eq!(member(batch.state(), "app"), &last_app);
            let view = member(batch.state(), "view");
            assert_eq!(
                (field(view, "zoom"), field(view, "x"), field(view, "y")),
                (2, x, y)
            );
            let mut expected = b"P6\n80 60\n255\n".to_vec();
            for row in y..y + 60 {
                for col in x..x + 80 {
                    expected.extend_from_slice(&[col as u8, row as u8, 19]);
                }
            }
            assert_eq!(
                session_input_bytes::export_selected(batch.state()).unwrap(),
                expected
            );
        }
        assert_eq!(batch.event(render()).unwrap().presented_frames.len(), 1);
        assert_eq!(field(member(batch.state(), "app"), "frame_index"), 3);
    })
    .unwrap();
}

#[test]
fn batch_preview_commits_compact_view_only_with_a_frame() {
    let registry = yir_verify::default_registry();
    let open = |zoom, x, y| {
        ApplicationSession::open_registered(
            image_module(),
            &registry,
            "batch",
            vec![Value::Int(zoom), Value::Int(x), Value::Int(y)],
        )
        .unwrap()
        .0
    };
    let full = document(160, 120);
    let compact = document(80, 60);
    session_input_bytes::scoped(Some(full.clone().into_boxed_slice()), || {
        let mut batch = open(2, 56, 30);
        batch.event(args(true, 129, false, false, None)).unwrap();
        let first = batch.event(render()).unwrap();
        assert_eq!(first.presented_frames.len(), 1);
        let before = batch.state().clone();
        let crop = member(&before, "source_export_v1");
        assert_eq!(field(crop, "rows"), 60);
        assert_eq!(field(crop, "offset"), 15 + 3 * (160 * 30 + 56));

        let mut truncated = compact.clone();
        truncated.pop();
        session_input_bytes::try_replacement::<String>(truncated.into_boxed_slice(), || {
            let trace = batch.event(render())?;
            assert!(trace.presented_frames.is_empty());
            assert_eq!(
                trace.provider_completion_witnesses,
                first.provider_completion_witnesses
            );
            assert_eq!(batch.state(), &before);
            Ok(false)
        })
        .unwrap();
        for (i, bytes) in [compact.clone(), full].into_iter().enumerate() {
            session_input_bytes::try_replacement::<String>(bytes.into_boxed_slice(), || {
                assert_eq!(batch.event(render())?.presented_frames.len(), 1);
                let view = member(batch.state(), "view");
                assert_eq!(
                    (field(view, "zoom"), field(view, "x"), field(view, "y")),
                    (1, 0, 0)
                );
                assert_eq!(
                    member(view, "filter"),
                    member(member(&before, "view"), "filter")
                );
                assert_eq!(member(batch.state(), "undo"), member(&before, "undo"));
                assert_eq!(field(member(batch.state(), "source_export_v1"), "rows"), 0);
                assert_eq!(
                    field(member(batch.state(), "app"), "frame_index"),
                    2 + i as i64
                );
                Ok(true)
            })
            .unwrap();
            let previous = batch.state().clone();
            for command in [
                args(false, 0, false, false, Some(3)),
                args(true, 5, false, false, Some(2)),
                args(false, 0, true, false, Some(2)),
                args(false, 0, false, true, Some(2)),
            ] {
                assert!(batch.event(command).unwrap().presented_frames.is_empty());
                assert_eq!(batch.state(), &previous);
            }
            let edit = batch.event(args(false, 0, false, false, Some(2))).unwrap();
            assert!(edit.presented_frames.is_empty());
            if i == 0 {
                assert_eq!(batch.state(), &previous, "compact source cannot zoom");
            } else {
                let view = member(batch.state(), "view");
                assert_eq!(
                    (field(view, "zoom"), field(view, "x"), field(view, "y")),
                    (2, 40, 30)
                );
                assert_eq!(
                    member(view, "filter"),
                    member(member(&previous, "view"), "filter")
                );
                assert_eq!(member(batch.state(), "undo"), member(&previous, "undo"));
                assert_eq!(member(batch.state(), "app"), member(&previous, "app"));
                assert_eq!(
                    field(member(batch.state(), "source_export_v1"), "offset"),
                    15 + 3 * (30 * 160 + 40)
                );
                let reset = batch.event(args(false, 0, false, false, Some(1))).unwrap();
                assert!(reset.presented_frames.is_empty());
                assert_eq!(
                    batch.state(),
                    &previous,
                    "full view restores the prior selection"
                );
            }
        }
    })
    .unwrap();
    session_input_bytes::scoped(Some(compact.into_boxed_slice()), || {
        for (zoom, x, y) in [(0, 0, 0), (2, 81, 30), (1, -1, 0)] {
            let mut batch = open(zoom, x, y);
            let before = batch.state().clone();
            let trace = batch.event(render()).unwrap();
            assert!(
                trace.presented_frames.is_empty() && trace.provider_completion_witnesses.is_empty()
            );
            assert_eq!(batch.state(), &before);
        }
    })
    .unwrap();
}
