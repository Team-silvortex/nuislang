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
    run_frames(false)
}

#[test]
fn strict_storage_draw_keeps_the_snapshot_until_completion() {
    run_frames(true)
}

fn run_frames(mixed: bool) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let project = root.join("examples/projects/domains").join(if mixed {
        "ns_nova_packet_storage"
    } else {
        "ns_nova_packet_draw"
    });
    let dir = std::env::temp_dir().join(format!("nuis-strict-{mixed}-{}", std::process::id()));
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
        .arg("build")
        .arg(&project)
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
    let channels: &[i64] = if mixed {
        &[0, 2, 3, 4, 5, 6, -1, 1]
    } else {
        &[0, -1, 1]
    };
    let draws_channel = |c: i64| c >= 0 && (!mixed || !(3..=6).contains(&c));
    let draws: Vec<_> = channels
        .iter()
        .copied()
        .filter(|c| draws_channel(*c))
        .collect();
    let mut script = vec![String::from("frame"), "--open-args".into(), String::new()];
    for c in channels {
        script.extend(["--event-args".into(), c.to_string()]);
    }
    script.extend(["--close-args".into(), String::new()]);
    let missing = Command::new(out.join(&manifest.artifact_binary_name))
        .env_remove(yir_runtime_host::PROVIDER_DISPATCH_SOCKET_ENV)
        .env_remove(yir_runtime_host::PROVIDER_RESULT_STREAM_ENV)
        .arg("--application-session")
        .args(&script)
        .output()
        .unwrap();
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("requires a live provider"));
    assert!(!String::from_utf8_lossy(&missing.stderr).contains("native_session_state="));
    let run = cli()
        .arg("run-artifact")
        .arg(&out)
        .arg("--native-session")
        .args(&script)
        .output()
        .unwrap();
    let log = String::from_utf8(run.stderr).unwrap();
    assert!(
        run.status.success(),
        "{log}\n{}",
        String::from_utf8_lossy(&run.stdout)
    );
    assert!(String::from_utf8_lossy(&run.stdout)
        .lines()
        .any(|l| l.trim() == format!("native_draw_provider_invocations: {}", draws.len())));
    let sequence = log
        .lines()
        .filter_map(|line| {
            if line.contains("native_session_data_event=effect data.output_pipe ") {
                Some(if line.contains("base=frame[") {
                    "down-out"
                } else {
                    "out"
                })
            } else if line.contains("native_session_data_event=effect data.input_pipe ") {
                Some(if line.contains("base=frame[") {
                    "down-in"
                } else {
                    "in"
                })
            } else if line.contains("native_session_draw_event=effect shader.draw_instanced ") {
                Some("draw")
            } else if line.contains("native_session_present_event=effect cpu.present_frame ") {
                Some("present")
            } else if line.contains("native_session_state=event:") {
                Some("event")
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    let mut wanted = Vec::new();
    for &c in channels {
        if draws_channel(c) {
            wanted.extend(["out", "in", "draw"]);
            if mixed {
                wanted.extend(["down-out", "down-in"]);
                if c != 2 {
                    wanted.push("present");
                }
            }
        }
        wanted.push("event");
    }
    assert_eq!(sequence, wanted, "{log}");
    let presented: Vec<_> = log
        .lines()
        .filter_map(|l| l.strip_prefix("nuis: native_session_frame="))
        .collect();
    assert_eq!(presented.len(), if mixed { 2 } else { 0 }, "{log}");
    // The oracle runs separately, never inside the packaged process.
    let graph = nuisc::pipeline::compile_project(&project).unwrap().yir;
    let registry = yir_verify::default_registry();
    let (mut reference, _) =
        yir_runtime_host::ApplicationSession::open_registered(&graph, &registry, "frame", vec![])
            .unwrap();
    let mut expected = vec![format!("open:{}", reference.state())];
    let mut reference_uploads = Vec::new();
    for &channel in channels {
        let trace = reference
            .event(vec![yir_core::Value::Int(channel)])
            .unwrap();
        if mixed && channel >= 0 {
            let snapshot = trace
                .events
                .iter()
                .position(|e| e.starts_with("effect cpu.copy_buffer_owned "))
                .unwrap();
            let mut image = [0u32; 768];
            let mut writes = 0;
            let mut marker_writes = Vec::new();
            for e in trace.events[..snapshot]
                .iter()
                .filter(|e| e.starts_with("effect cpu.store_at "))
            {
                let (index, word) = e
                    .rsplit_once(" index=")
                    .unwrap()
                    .1
                    .split_once(" value=")
                    .unwrap();
                let index: usize = index.parse().unwrap();
                let word: u32 = word.parse().unwrap();
                image[index] = word;
                if matches!(word, 0xff00ff00 | 0xff00ff01) {
                    marker_writes.push((index, word));
                }
                writes += 1;
            }
            let (range, color) = match channel {
                3 => (0..32, 0xff00ff00), // failed fill left a solid row
                4 => (8..12, 0xff00ff00), // right count and sum, wrong end
                5 => (1..4, 0xff00ff00),  // right end, short run
                6 => (0..4, 0xff00ff01),  // right end and count, wrong sum
                _ => (0..4, 0xff00ff00),
            };
            assert_eq!(writes, range.len() + if channel == 3 { 0 } else { 768 });
            assert_eq!(marker_writes, range.map(|i| (i, color)).collect::<Vec<_>>());
            let frees: Vec<_> = trace
                .events
                .iter()
                .enumerate()
                .filter(|(_, e)| e.starts_with("effect cpu.free "))
                .map(|(i, _)| i)
                .collect();
            assert_eq!(frees.len(), 1);
            assert!(frees[0] > snapshot);
            let exits = trace
                .events
                .iter()
                .enumerate()
                .filter(|(_, e)| {
                    e.starts_with("effect cpu.guard_drop_owned_bytes_return ")
                        && e.contains(": if true then drop ")
                })
                .map(|(i, _)| i)
                .collect::<Vec<_>>();
            if draws_channel(channel) {
                assert!(exits.is_empty());
            } else {
                assert_eq!(exits.len(), 1, "channel {channel}");
                assert!(exits[0] > frees[0]);
            }
            if draws_channel(channel) {
                let bytes = image
                    .into_iter()
                    .flat_map(u32::to_le_bytes)
                    .collect::<Vec<_>>();
                reference_uploads.push(yir_core::provider_runtime_ipc::hash_bytes(&bytes));
            }
        }
        assert_eq!(
            trace.presented_frames.len(),
            usize::from(mixed && draws_channel(channel) && channel != 2)
        );
        expected.push(format!("event:{}", reference.state()));
    }
    reference.close(vec![]).unwrap();
    expected.push(format!("close:{}", reference.state()));
    let states: Vec<_> = log
        .lines()
        .filter_map(|l| l.split_once("native_session_state=").map(|(_, s)| s))
        .collect();
    assert_eq!(states, expected);
    let mut submitted = 0;
    for (i, &channel) in channels.iter().enumerate() {
        if draws_channel(channel) {
            submitted += 1;
        }
        assert!(
            states[i + 1].contains(&format!("clock: {}", 2 * submitted)),
            "{states:?}"
        );
    }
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
    assert_eq!((args.len(), paths.len()), (draws.len(), draws.len()));
    let mut published = presented.into_iter();
    for (i, (args, path)) in args.iter().zip(paths).enumerate() {
        let args = DispatchArguments::parse(args).unwrap();
        let tint = if mixed {
            [10.0 + draws[i] as f32, 1., 2., 1.]
        } else if i == 0 {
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
        if mixed {
            let channel = draws[i];
            if channel != 2 {
                assert_eq!(
                    published.next().unwrap(),
                    format!(
                        "160x120;rgba8_fnv1a64={};bytes=76800",
                        yir_core::provider_runtime_ipc::hash_bytes(&pixels)
                    )
                );
            }
            let red = |x: usize, y: usize| ((x / 4 + y / 4) % 2) == channel as usize % 2;
            let mut source: Vec<u32> = (0..768)
                .map(|p| {
                    if red(p % 32, p / 32) {
                        0xff0000ff
                    } else {
                        0xffff0000
                    }
                })
                .collect();
            source[..4].fill(0xff00ff00);
            let packed = source
                .into_iter()
                .flat_map(u32::to_le_bytes)
                .collect::<Vec<_>>();
            assert_eq!(args.resources.len(), 1);
            assert_eq!(args.uploads.len(), 1);
            let upload = &args.uploads["fragment.storage.3"];
            assert_eq!(upload.shape, [768]);
            assert_eq!(upload.content_hash, reference_uploads[i]);
            assert_eq!(
                upload.content_hash,
                yir_core::provider_runtime_ipc::hash_bytes(&packed)
            );
            for (pos, pixel) in pixels.chunks_exact(4).enumerate() {
                let expected = if pos % 160 < 5 && pos / 160 < 5 {
                    [255, 0, 255, 27 + channel as u8]
                } else if pos % 160 < 20 && pos / 160 < 5 {
                    [255, 0, 255, 255]
                } else if red(pos % 160 / 5, pos / 160 / 5) {
                    [0, 255, 255, 255]
                } else {
                    [255, 255, 0, 255]
                };
                assert_eq!(pixel, expected, "frame {i} pixel {pos}");
            }
            continue;
        }
        assert!(args.uploads.is_empty());
        assert!(pixels
            .chunks_exact(4)
            .all(|p| p[i * 2] > 0 && p[2 - i * 2] == 0 && p[1] == 0 && p[3] == 255));
    }
    assert!(published.next().is_none());
}
