#![cfg(target_os = "macos")]
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};
use yir_core::provider_runtime_ipc::DispatchArguments;

struct Artifacts(PathBuf);
impl Drop for Artifacts {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn strict_frames_dispatch_once_in_pipe_order_without_reference_execution() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = std::env::temp_dir().join(format!("nuis-strict-draw-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let artifacts = Artifacts(dir);
    let out = artifacts.0.join("out");
    let cli = || {
        let mut c = Command::new(env!("CARGO_BIN_EXE_nuis"));
        c.current_dir(&root)
            .env("CARGO_INCREMENTAL", "0")
            .env("CARGO_BUILD_JOBS", "1")
            .env_remove(yir_runtime_host::PROVIDER_RESULT_STREAM_ENV)
            .env_remove(yir_runtime_host::PROVIDER_DISPATCH_SOCKET_ENV);
        c
    };
    let build = cli()
        .args(["build", "examples/projects/domains/ns_nova_packet_draw"])
        .arg(&out)
        .args(["--packaging-mode", "native-session-aot-bundle:frame"])
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    let manifest =
        nuisc::aot::verify_build_manifest(&out.join("nuis.build.manifest.toml")).unwrap();
    let script = [
        "frame",
        "--open-args",
        "",
        "--event-args",
        "0",
        "--event-args",
        "-1",
        "--event-args",
        "1",
        "--close-args",
        "",
    ];
    let missing = Command::new(out.join(&manifest.artifact_binary_name))
        .env_remove(yir_runtime_host::PROVIDER_DISPATCH_SOCKET_ENV)
        .env_remove(yir_runtime_host::PROVIDER_RESULT_STREAM_ENV)
        .arg("--application-session")
        .args(script)
        .output()
        .unwrap();
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("requires a live provider"));
    let run = cli()
        .arg("run-artifact")
        .arg(&out)
        .arg("--native-session")
        .args(script)
        .output()
        .unwrap();
    let log = String::from_utf8(run.stderr).unwrap();
    assert!(
        run.status.success(),
        "{log}\n{}",
        String::from_utf8_lossy(&run.stdout)
    );
    assert!(String::from_utf8_lossy(&run.stdout).contains("native_draw_provider_invocations: 2"));
    let sequence = log
        .lines()
        .filter_map(|line| {
            if line.contains("native_session_data_event=effect data.output_pipe ") {
                Some("out")
            } else if line.contains("native_session_data_event=effect data.input_pipe ") {
                Some("in")
            } else if line.contains("native_session_draw_event=effect shader.draw_instanced ") {
                Some("draw")
            } else if line.contains("native_session_state=event:") {
                Some("event")
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    assert_eq!(
        sequence,
        ["out", "in", "draw", "event", "event", "out", "in", "draw", "event"],
        "{log}"
    );
    let stream = fs::read_to_string(out.join("nuis.runtime.provider-result-stream.toml")).unwrap();
    let entries = |key: &str| {
        stream
            .lines()
            .filter_map(|l| l.trim().split_once(" = "))
            .filter(|(k, _)| *k == key)
            .map(|(_, v)| v.trim_matches('"').to_owned())
            .collect::<Vec<_>>()
    };
    let args = entries("dispatch_arguments");
    let paths = entries("payload_path");
    assert_eq!((args.len(), paths.len()), (2, 2));
    for (i, (args, path)) in args.iter().zip(paths).enumerate() {
        let args = DispatchArguments::parse(args).unwrap();
        let tint = if i == 0 {
            [1f32, 0., 0., 1.]
        } else {
            [0f32, 0., 1., 1.]
        };
        assert_eq!(
            args.resources["fragment.uniform.2"].bytes,
            tint.into_iter()
                .flat_map(f32::to_le_bytes)
                .collect::<Vec<_>>()
        );
        let pixels = fs::read(out.join(path)).unwrap();
        assert_eq!(pixels.len(), 160 * 120 * 4);
        assert!(pixels
            .chunks_exact(4)
            .all(|p| p[i * 2] > 0 && p[2 - i * 2] == 0 && p[1] == 0 && p[3] == 255));
    }
}
