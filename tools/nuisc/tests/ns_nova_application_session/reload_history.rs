//! The reference session can inspect Nuis State, unlike a window pixel capture.
use super::{
    field, image_module,
    showcase_state::{app, member},
    ApplicationSession, Value,
};
use yir_core::session_input_bytes::{self, at};

fn image(width: usize, height: usize, color: u8) -> Box<[u8]> {
    let mut data = format!("P6\n{width} {height}\n255\n").into_bytes();
    data.resize(data.len() + width * height * 3, color);
    data.into_boxed_slice()
}

fn key(code: u8) -> Vec<Value> {
    vec![Value::Int(1), Value::Int(i64::from(code))]
}

fn filter(state: &Value) -> &Value {
    member(member(state, "view"), "filter")
}

fn assert_edit(state: &Value, mirrored: bool, available: bool, frames: i64) {
    assert_eq!(field(app(state), "frame_index"), frames);
    assert_eq!(member(filter(state), "grayscale"), &Value::Bool(true));
    assert_eq!(member(filter(state), "flip_x"), &Value::Bool(mirrored));
    assert_eq!(
        member(member(state, "undo"), "available"),
        &Value::Bool(available)
    );
}

#[test]
fn reload_replacement_keeps_the_edit_not_the_previous_document() {
    run_history(None);
}

#[test]
fn reload_third_document_after_refusal_keeps_only_the_filter_history() {
    run_history(Some(137));
}

fn run_history(after_refusal: Option<u8>) {
    let registry = yir_verify::default_registry();
    for (edit_before_fourth, can_restore_mirror) in [(b'U', false), (b'F', true)] {
        session_input_bytes::scoped(Some(image(197, 93, 21)), || {
            let (mut window, _) = ApplicationSession::open_registered(
                image_module(),
                &registry,
                "reload",
                vec![Value::Int(160), Value::Int(120)],
            )
            .unwrap();
            let initial = window.event(vec![Value::Int(0), Value::Int(0)]).unwrap();
            assert_eq!(initial.presented_frames.len(), 1);
            for edit in [b'G', b'F', edit_before_fourth] {
                assert!(window.event(key(edit)).unwrap().presented_frames.is_empty());
                assert_eq!(window.event(key(b' ')).unwrap().presented_frames.len(), 1);
            }
            assert_edit(window.state(), false, can_restore_mirror, 4);
            let history = member(window.state(), "undo").clone();
            if can_restore_mirror {
                let previous = member(&history, "previous");
                assert_eq!(member(previous, "grayscale"), &Value::Bool(true));
                assert_eq!(member(previous, "flip_x"), &Value::Bool(true));
            }

            // A truncated candidate must not silently spend the undo slot.
            let before = window.state().clone();
            window
                .deliver_input_event(
                    key(b' '),
                    Some(Box::new(*b"P6\n93 197\n255\n")),
                    |state, trace| {
                        assert!(trace.presented_frames.is_empty());
                        assert_eq!(state, &before);
                        Ok(())
                    },
                )
                .unwrap();
            assert_eq!(window.state(), &before);
            assert_eq!(at(14), 21);

            let mut committed_clocks = None;
            window
                .deliver_input_event(key(b' '), Some(image(93, 197, 73)), |state, trace| {
                    assert_eq!(trace.presented_frames.len(), 1);
                    committed_clocks = Some(trace.provider_completion_witnesses.clone());
                    assert_eq!(at(14), 73);
                    assert_edit(state, false, can_restore_mirror, 5);
                    assert_eq!(member(state, "undo"), &history);
                    Ok(())
                })
                .unwrap();
            assert_eq!(at(14), 73);
            // A complete wire attachment, one byte short of a valid P6. It must
            // restore the portrait, not the landscape that opened the session.
            let portrait = window.state().clone();
            let mut clocks = committed_clocks.unwrap();
            let mut broken = image(93, 197, 182).into_vec();
            broken.pop();
            let last = broken.len() as i64;
            window
                .deliver_input_event(
                    key(b' '),
                    Some(broken.into_boxed_slice()),
                    |state, trace| {
                        assert_eq!((at(14), at(last)), (182, -1));
                        assert!(trace.presented_frames.is_empty());
                        assert_eq!(trace.provider_completion_witnesses, clocks);
                        assert_eq!(state, &portrait);
                        Ok(())
                    },
                )
                .unwrap();
            assert_eq!(window.state(), &portrait);
            assert_eq!((at(14), at(last), at(last + 1)), (73, 73, -1));
            let (sample, frames) = if let Some(color) = after_refusal {
                // Same shape as the accepted portrait; only the samples identify it.
                let sample = i64::from(color);
                window
                    .deliver_input_event(key(b' '), Some(image(93, 197, color)), |state, trace| {
                        assert_eq!((at(14), at(last), at(last + 1)), (sample, sample, -1));
                        assert_eq!(trace.presented_frames.len(), 1);
                        assert_edit(state, false, can_restore_mirror, 6);
                        assert_eq!(member(state, "undo"), &history);
                        clocks.clone_from(&trace.provider_completion_witnesses);
                        Ok(())
                    })
                    .unwrap();
                (sample, 6)
            } else {
                (73, 5)
            };
            assert_eq!((at(14), at(last)), (sample, sample));
            let edit = window.event(key(b'U')).unwrap();
            assert!(edit.presented_frames.is_empty());
            assert_eq!(edit.provider_completion_witnesses, clocks);
            assert_edit(window.state(), can_restore_mirror, false, frames);
            assert_eq!((at(14), at(last)), (sample, sample));
            assert_eq!(window.event(key(b' ')).unwrap().presented_frames.len(), 1);
            assert_edit(window.state(), can_restore_mirror, false, frames + 1);
            assert_eq!((at(14), at(last), at(last + 1)), (sample, sample, -1));
            let closed = window
                .close(vec![Value::Int(0), Value::Int(0)])
                .unwrap()
                .unwrap();
            assert!(closed.presented_frames.is_empty());
            window.completion_status().unwrap();
        })
        .unwrap();
        assert!(!session_input_bytes::attached());
    }
}
