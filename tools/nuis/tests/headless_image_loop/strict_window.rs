use super::*;

#[test]
fn showcase_window_executes_the_private_draw_helper_natively() {
    run(false);
}

#[test]
fn showcase_window_rejects_a_bad_checksum_then_draws_again() {
    run(true);
}

fn run(bad_checksum: bool) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let project = root.join("examples/projects/domains/ns_nova_image_showcase");
    let dir = Artifacts(std::env::temp_dir().join(format!(
        "nuis-strict-window-{}-{bad_checksum}",
        std::process::id()
    )));
    fs::create_dir(&dir.0).unwrap();
    // The normal window never asks for a bad marker. Change only the replacement
    // word in a temporary copy: frame 2 still writes four pixels ending at 4.
    let project = if bad_checksum {
        let copy = dir.0.join("project");
        fs::create_dir(&copy).unwrap();
        for path in ["nuis.toml", "fabric_plane.ns"] {
            fs::copy(project.join(path), copy.join(path)).unwrap();
        }
        let source = fs::read_to_string(project.join("main.ns")).unwrap();
        let needle = "pixels[0], marker_word)";
        assert_eq!(source.matches(needle).count(), 1);
        fs::write(
            copy.join("main.ns"),
            source.replace(needle, "pixels[0], marker_word + frame_index)"),
        )
        .unwrap();
        copy
    } else {
        project
    };
    let out = dir.0.join("out");
    let (status, stdout, log) = bounded(
        frontdoor()
            .current_dir(&root)
            .arg("build")
            .arg(project)
            .arg(&out)
            .args(["--packaging-mode", "native-session-aot-bundle:window"]),
        &dir.0,
    );
    assert!(status.success(), "{stdout}\n{log}");
    let manifest =
        nuisc::aot::verify_build_manifest(&out.join("nuis.build.manifest.toml")).unwrap();
    assert_eq!(manifest.packaging_mode, "native-session-aot-bundle:window");
    let mut script = script();
    script.events.push(vec![0, 0]); // a good frame even after a rejected edit
    let args = script.to_arguments().unwrap();
    let (status, _, log) = bounded(
        Command::new(out.join(&manifest.artifact_binary_name))
            .env_remove(yir_runtime_host::PROVIDER_DISPATCH_SOCKET_ENV)
            .env_remove(yir_runtime_host::PROVIDER_RESULT_STREAM_ENV)
            .args(&args),
        &dir.0,
    );
    assert!(
        !status.success() && log.contains("requires a live provider"),
        "{log}"
    );
    let (status, stdout, log) = bounded(
        frontdoor()
            .arg("run-artifact")
            .arg(&out)
            .arg("--native-session")
            .args(&args[1..]),
        &dir.0,
    );
    assert!(
        status.success() && log.contains("native_session_completed=1"),
        "{stdout}\n{log}"
    );
    let draws = if bad_checksum { 2 } else { 3 };
    assert!(
        stdout
            .lines()
            .any(|l| l.trim() == format!("native_draw_provider_invocations: {draws}")),
        "{stdout}"
    );
    let mut sequence = Vec::new();
    let mut native_states = Vec::new();
    let mut frames = Vec::new();
    for line in log.lines() {
        if let Some(msg) = line.strip_prefix("nuis: native_session_data_event=effect data.") {
            sequence.push(msg.split_whitespace().next().unwrap());
        } else if line.starts_with("nuis: native_session_draw_event=") {
            sequence.push("draw");
        } else if line.starts_with("nuis: native_session_present_event=") {
            sequence.push("present");
        } else if let Some(state) = line.strip_prefix("nuis: native_session_state=") {
            let (role, state) = state.split_once(':').unwrap();
            sequence.push(role);
            native_states.push(state);
        } else if let Some(frame) = line.strip_prefix("nuis: native_session_frame=") {
            frames.push(frame);
        }
    }
    let mut wanted = vec!["open"];
    for draw in [true, false, !bad_checksum, true] {
        if draw {
            wanted.extend([
                "output_pipe",
                "input_pipe",
                "draw",
                "output_pipe",
                "input_pipe",
                "present",
            ]);
        }
        wanted.push("event");
    }
    wanted.push("close");
    assert_eq!(sequence, wanted);
    let phases: &[usize] = if bad_checksum { &[0, 0] } else { &[0, 1, 0] };
    assert_eq!(
        frames,
        phases
            .iter()
            .map(|&phase| format!(
                "160x120;rgba8_fnv1a64={};bytes=76800",
                yir_core::provider_runtime_ipc::hash_bytes(&expected_frame(phase))
            ))
            .collect::<Vec<_>>()
    );
    if bad_checksum {
        assert_eq!(
            native_states[2], native_states[3],
            "failed edit changed state"
        );
    }
    // Replay is an independent oracle, never an input to the native process.
    let source =
        fs::read_to_string(out.join(format!("{}.yir", manifest.artifact_binary_name))).unwrap();
    let mut states = Vec::new();
    let mut clean_exits = 0;
    let outcome = run_application_script(
        source,
        ApplicationProviderSource::Replay(&out.join("nuis.runtime.provider-result-stream.toml")),
        script,
        Duration::from_secs(90),
        |reply| {
            states.push(reply.state.as_ref().unwrap().to_string());
            let events = &reply.trace.as_ref().unwrap().events;
            if let Some(drop) = events.iter().position(|e| {
                e.starts_with("effect cpu.guard_drop_owned_bytes_return ")
                    && e.contains(": if true then drop ")
            }) {
                assert_eq!(
                    events[..drop]
                        .iter()
                        .filter(|e| e.starts_with("effect cpu.free "))
                        .count(),
                    1
                );
                assert!(!events
                    .iter()
                    .any(|e| e.starts_with("effect shader.draw_instanced ")));
                clean_exits += 1;
            }
        },
    )
    .unwrap();
    assert!(matches!(outcome, ApplicationScriptOutcome::Finished(_)));
    assert_eq!(clean_exits, usize::from(bad_checksum));
    assert_eq!(native_states, states);
}
