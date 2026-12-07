use super::*;
use yir_core::provider_runtime_ipc::hash_bytes;
use yir_core::ProviderPhysicalCompletion;

// Explicitly launch a new process on the same verified bundle and output
// directory. A prior one-frame success stream is still present after failure.
pub(super) fn verify_after_failure(dir: &Path, out: &Path, baseline: &str) {
    let mut script = script();
    script.events = vec![vec![9, 0], vec![1, 32], vec![1, 32]];
    let output = dir.join("reopened.ppm");
    let (status, stdout, log) = bounded(
        frontdoor()
            .arg("run-artifact")
            .arg(out)
            .arg("--native-session")
            .args(&script.to_arguments().unwrap()[1..])
            .arg("--presented-frame-output")
            .arg(&output),
        dir,
    );
    assert!(status.success(), "{stdout}\n{log}");
    assert!(
        stdout
            .lines()
            .any(|l| l.trim() == "native_draw_provider_invocations: 2"),
        "{stdout}"
    );
    let states = accepted_states(&log);
    let [idle, first, second] = states.as_slice() else {
        panic!("unexpected states: {states:?}");
    };
    let open = |s: &str| {
        s.strip_prefix("nuis: native_session_state=open:")
            .map(str::to_owned)
    };
    let initial = baseline.lines().filter_map(open).collect::<Vec<_>>();
    assert_eq!(initial.len(), 1);
    assert_eq!(log.lines().filter_map(open).collect::<Vec<_>>(), initial);
    assert_eq!(*idle, initial[0]);
    assert_eq!(*first, accepted_states(baseline)[0]);
    for (state, index, tick) in [(*idle, 0, 0), (*first, 1, 2), (*second, 2, 4)] {
        for field in [
            format!("frame_index: {index}"),
            format!("presented_frames: {index}"),
            format!("last_completion_tick: {tick}"),
        ] {
            assert!(
                state.split(['{', ',', '}']).any(|s| s.trim() == field),
                "{state}"
            );
        }
    }

    let mut fences = Vec::new();
    let mut frames = Vec::new();
    let (mut downlinks, mut presents) = (0, 0);
    let mut deliveries = Vec::new();
    for line in log.lines() {
        if let Some(draw) = line.strip_prefix("nuis: native_session_draw_event=") {
            let (_, wire) = draw.rsplit_once(" completion=").unwrap();
            fences.push(wire);
        } else if line.starts_with("nuis: native_session_data_event=effect data.input_pipe")
            && line.contains("base=frame[")
        {
            downlinks += 1;
        } else if line.starts_with("nuis: native_session_present_event=") {
            presents += 1;
        } else if let Some(frame) = line.strip_prefix("nuis: native_session_frame=") {
            frames.push(frame);
        } else if line.starts_with("nuis: native_session_state=event:") {
            deliveries.push((fences.len(), downlinks, presents, frames.len()));
        }
    }
    assert_eq!(deliveries, [(0, 0, 0, 0), (1, 1, 1, 1), (2, 2, 2, 2)]);
    assert_eq!(
        (fences.len(), downlinks, presents, frames.len()),
        (2, 2, 2, 2)
    );
    assert_eq!(
        frames,
        [0, 1].map(|phase| format!(
            "160x120;rgba8_fnv1a64={};bytes=76800",
            hash_bytes(&expected_frame(phase))
        ))
    );
    assert_eq!(log.matches("nuis: native_session_state=close:").count(), 1);
    assert_eq!(log.matches("nuis: native_session_completed=1").count(), 1);
    let mut expected = b"P6\n160 120\n255\n".to_vec();
    for pixel in expected_frame(1).chunks_exact(4) {
        expected.extend_from_slice(&pixel[..3]);
    }
    assert!(fs::read(output).unwrap() == expected, "wrong final frame");

    // The new Finish persisted both actual dispatches. Compare their physical
    // evidence to the callbacks, not to a presumed global device epoch.
    let saved = fs::read_to_string(nsdb::provider_runtime_result_stream_path(out)).unwrap();
    assert!(saved.lines().any(|l| l == "frame_count = 2"));
    let saved_fences: Vec<_> = saved
        .lines()
        .filter_map(|l| l.strip_prefix("completion_wire = \"")?.strip_suffix('"'))
        .collect();
    assert_eq!(fences, saved_fences);
    let receipts: Vec<_> = fences
        .iter()
        .map(|wire| ProviderPhysicalCompletion::parse(wire).unwrap())
        .collect();
    assert_eq!(receipts[0].fence_source, receipts[1].fence_source);
    assert_eq!(
        receipts[0].source_clock_domain,
        receipts[1].source_clock_domain
    );
    assert!(receipts[0].source_clock < receipts[1].source_clock);
}
