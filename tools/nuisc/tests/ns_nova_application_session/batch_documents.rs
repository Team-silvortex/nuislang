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
