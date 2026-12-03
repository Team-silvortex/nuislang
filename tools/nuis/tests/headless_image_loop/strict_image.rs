use super::*;
use yir_core::{
    issue_provider_completion_receipt,
    provider_runtime_ipc::{hash_bytes, DispatchArguments},
    ProviderPhysicalCompletion, YirResultFamily,
};

#[test]
#[ignore = "requires two cold strict image bundles and a live Metal device"]
fn bootstrap_pair_draws_and_closes() {
    let artifact = |key| fs::canonicalize(std::env::var_os(key).expect(key)).unwrap();
    let stage0 = artifact("NUIS_BOOTSTRAP_STAGE0_IMAGE");
    let candidate = artifact("NUIS_BOOTSTRAP_CANDIDATE_IMAGE");
    assert_ne!(stage0, candidate, "must run independently built bundles");
    let scratch =
        Artifacts(std::env::temp_dir().join(format!("nuis-image-pair-{}", std::process::id())));
    fs::create_dir(&scratch.0).unwrap();
    let first = run(&stage0, &scratch.0);
    let second = run(&candidate, &scratch.0);
    // Physical timestamps differ across launches; compare the Nuis-visible deliveries.
    assert_eq!(first, second);
    eprintln!("strict-image-live: both native deliveries verified");
}

fn run(out: &Path, scratch: &Path) -> Vec<String> {
    let manifest =
        nuisc::aot::verify_build_manifest(&out.join("nuis.build.manifest.toml")).unwrap();
    assert_eq!(manifest.packaging_mode, "native-session-aot-bundle:image");
    let (exit, stdout, stderr) = bounded(
        frontdoor().arg("run-artifact").arg(out).args([
            "--native-session",
            "image",
            "--open-args",
            "640,400,60,0",
            "--event-args",
            "0",
            "--event-args",
            "2",
            "--close-args",
            "17",
        ]),
        scratch,
    );
    assert!(exit.success(), "{stdout}\n{stderr}");
    let counts: Vec<_> = stdout
        .lines()
        .filter_map(|l| l.trim().strip_prefix("native_draw_provider_invocations: "))
        .collect();
    assert_eq!(counts, ["2"], "{stdout}");
    let stream = fs::read_to_string(nsdb::provider_runtime_result_stream_path(out)).unwrap();
    let fields = |key: &str| -> Vec<&str> {
        stream
            .lines()
            .filter_map(|l| {
                let (k, v) = l.split_once(" = ")?;
                (k == key).then(|| v.trim_matches('"'))
            })
            .collect()
    };
    assert_eq!(fields("frame_count"), ["2"]);
    assert_eq!(fields("provider_family"), ["metal:apple-silicon-gpu"; 2]);
    assert_eq!(fields("instruction"), ["draw_instanced"; 2]);
    assert_eq!(fields("index"), ["0", "1"]);
    let wires = fields("completion_wire");
    let paths = fields("payload_path");
    let sites = fields("node");
    let resources = fields("resource");
    let requests = fields("request_id");
    let args = fields("dispatch_arguments");
    for entries in [&wires, &paths, &sites, &resources, &requests, &args] {
        assert_eq!(entries.len(), 2);
    }
    assert_eq!((sites[0], resources[0]), (sites[1], resources[1]));
    assert_ne!(paths[0], paths[1]);

    let mut events = stderr
        .lines()
        .filter_map(|l| l.strip_prefix("nuis: native_session_"));
    let mut states = vec![state("open", 1, 0, 0, 0, 0)];
    assert_eq!(events.next(), Some(states[0].as_str()), "{stderr}");
    let mut previous_clock = 0;
    let mut root = 0;
    let mut token = 0;
    let mut hashes = Vec::new();
    for phase in 0..2 {
        let frame = 2 * phase;
        let (color, speed, radius) = (4109 + 2 * frame, 266 + 2 * frame, 134 + frame);
        let packet = format!("PixelMagicImageSurfacePacket{{color: {color}, speed: {speed}, radius_scale: {radius}}}");
        pipes(&mut events, &packet);
        let dispatch = DispatchArguments::parse(args[phase]).unwrap();
        assert_eq!(dispatch.scalars["vertex_count"], 3);
        assert_eq!(dispatch.scalars["instance_count"], 1 + frame as u64);
        let uniform = [color as f32, speed as f32, radius as f32, 0.0];
        assert_eq!(dispatch.resources.len(), 1);
        assert_eq!(
            dispatch.resources["fragment.uniform.2"].bytes,
            uniform
                .into_iter()
                .flat_map(f32::to_le_bytes)
                .collect::<Vec<_>>()
        );
        assert_eq!(dispatch.uploads.len(), 1);
        let upload = &dispatch.uploads["fragment.storage.3"];
        let snapshot: Vec<_> = (0..768)
            .flat_map(|p| {
                let word: u32 = if p < 4 {
                    0xff00ff00
                } else if (p % 32 / 4 + p / 32 / 4 + phase) % 2 == 0 {
                    0xff0000ff
                } else {
                    0xffff0000
                };
                word.to_le_bytes()
            })
            .collect();
        assert_eq!(upload.shape, [768]);
        assert_eq!(upload.content_hash, hash_bytes(&snapshot));
        let pixels = expected_frame(phase);
        let hash = hash_bytes(&pixels);
        // Read the persisted output, not a reference renderer's frame or just its hash.
        assert_eq!(
            Path::new(paths[phase]).file_name().and_then(|s| s.to_str()),
            Some(paths[phase])
        );
        assert!(
            fs::read(out.join(paths[phase])).unwrap() == pixels,
            "wrong RGBA8 pixels in frame {phase}"
        );
        let draw = format!(
            "draw_event=effect shader.draw_instanced {}: request={} rgba8={hash} completion={}",
            sites[phase], requests[phase], wires[phase]
        );
        assert_eq!(events.next(), Some(draw.as_str()));
        let fence = ProviderPhysicalCompletion::parse(wires[phase]).unwrap();
        assert_eq!(fence.target_clock_domain, "shader.clock.frame.v1");
        assert_eq!(fence.source_clock_domain, "apple.mach-continuous.v1");
        assert_eq!(fence.fence_source, "metal.command-buffer.completed");
        assert!(fence.source_clock > previous_clock);
        previous_clock = fence.source_clock;
        let surface = "frame[160x120; rgba8_bytes=76800]";
        pipes(&mut events, surface);
        let present = events.next().unwrap();
        assert!(
            present.starts_with("present_event=effect cpu.present_frame ")
                && present.ends_with(surface),
            "{present}"
        );
        let published = format!("frame=160x120;rgba8_fnv1a64={hash};bytes=76800");
        assert_eq!(events.next(), Some(published.as_str()));
        let count = phase as i64 + 1;
        let receipt = issue_provider_completion_receipt(
            YirResultFamily::Shader,
            resources[phase],
            sites[phase],
            "frame_ready",
            2 * count,
        );
        root = receipt.root;
        token = receipt.token;
        states.push(state("event", 1, count, 2 * count, root, token));
        assert_eq!(events.next(), states.last().map(String::as_str));
        hashes.push(hash);
    }
    assert_ne!(hashes[0], hashes[1]);
    assert_eq!(fields("payload_hash"), hashes);
    states.push(state("close", 2, 2, 17, root, token));
    assert_eq!(events.next(), states.last().map(String::as_str));
    assert_eq!(events.next(), Some("completed=1"));
    assert_eq!(events.next(), None, "unexpected duplicate delivery");
    states
}

fn pipes<'a>(events: &mut impl Iterator<Item = &'a str>, payload: &str) {
    let window = format!("window[immutable offset=0 len=1 base={payload}]");
    for (op, value) in [
        ("output_pipe", format!("pipe[output {window}]")),
        ("input_pipe", window),
    ] {
        let line = events.next().unwrap();
        let (site, actual) = line.split_once(": ").unwrap();
        assert!(
            site.starts_with(&format!("data_event=effect data.{op} ")),
            "{site}"
        );
        assert_eq!(actual, value);
    }
}

fn state(role: &str, status: i64, count: i64, tick: i64, root: i64, token: i64) -> String {
    let last = 2 * count;
    format!("state={role}:NovaAppState{{status: {status}, width: 640, height: 400, target_fps: 60, frame_index: {count}, timeline_tick: {tick}, presented_frames: {count}, dropped_frames: 0, last_completion_token: {token}, last_completion_tick: {last}, last_completion_root: {root}, failure_kind: 0}}")
}
