#![cfg(all(
    any(target_os = "macos", target_os = "linux"),
    target_pointer_width = "64"
))]

use super::*;

fn installed_snapshot(path: &Path) -> (u64, u64, u32, Vec<u8>) {
    use std::os::unix::fs::MetadataExt;
    let meta = fs::metadata(path).unwrap();
    (meta.dev(), meta.ino(), meta.mode(), fs::read(path).unwrap())
}

#[test]
fn rejected_render_upgrade_preserves_native_installation() {
    let project = Project::new(SOURCE);
    project.build(None);
    let build = project.0.join("build");
    let installed = project.0.join("installed");
    let input = build.join("nuis.compiled.artifact");
    success(project.command(
        "materialize-artifact",
        &input,
        &[installed.to_str().unwrap()],
    ));
    let mut bad = nuisc::aot::parse_nuis_compiled_artifact(&input).unwrap();
    let binary = installed.join(&bad.binary_name);
    let manifest = installed.join("nuis.build.manifest.toml");
    let before = (installed_snapshot(&binary), installed_snapshot(&manifest));
    let expected = states(&success(project.command(
        "run-artifact",
        &installed,
        SCRIPT,
    )));
    assert_eq!(expected.len(), 5);

    // A valid container that promises a render table its checkpoints cannot produce.
    bad.build_manifest_source.push_str(
        "\n[[artifact_hash]]\nkind = \"domain_codegen_table_shader_render\"\n\
         path = \"missing/render.toml\"\nbytes = 9\nfnv1a64 = \"0x0123456789abcdef\"\n",
    );
    bad.build_manifest_bytes = bad.build_manifest_source.len();
    let upgrade = project.0.join("nuis.compiled.artifact");
    nuisc::aot::write_nuis_compiled_artifact(&upgrade, &bad).unwrap();
    fs::remove_dir_all(build).unwrap();
    fs::remove_file(project.0.join("main.ns")).unwrap();
    fs::remove_file(project.0.join("nuis.toml")).unwrap();

    let result = project.command(
        "materialize-artifact",
        &upgrade,
        &[installed.to_str().unwrap(), "--json"],
    );
    assert_eq!(result.status.code(), Some(1));
    assert!(result.stdout.is_empty());
    assert_eq!(
        String::from_utf8_lossy(&result.stderr).trim(),
        "restored Shader render assets do not match the embedded application manifest"
    );
    assert!(before == (installed_snapshot(&binary), installed_snapshot(&manifest)));
    assert_eq!(
        states(&success(project.command(
            "run-artifact",
            &installed,
            SCRIPT
        ))),
        expected
    );
}

#[test]
fn occupied_upgrade_path_preserves_native_installation() {
    let project = Project::new(SOURCE);
    project.build(None);
    let installed = project.0.join("installed");
    let input = project.0.join("build/nuis.compiled.artifact");
    success(project.command(
        "materialize-artifact",
        &input,
        &[installed.to_str().unwrap()],
    ));
    let binary = installed.join("native_workflow");
    let manifest = installed.join("nuis.build.manifest.toml");
    let before = (installed_snapshot(&binary), installed_snapshot(&manifest));
    let expected = states(&success(project.command(
        "run-artifact",
        &installed,
        SCRIPT,
    )));
    assert_eq!(expected.len(), 5);

    // Give the replacement its own checkpoint name. The old image must not
    // depend on that path, even when it is still occupied during relaunch.
    let incoming = Project::new(SOURCE);
    let config = incoming.0.join("nuis.toml");
    let source = fs::read_to_string(&config).unwrap();
    fs::write(config, source.replace("native_workflow", "replacement")).unwrap();
    incoming.build(None);
    let upgrade = project.0.join("nuis.compiled.artifact");
    assert!(incoming.0.join("build/replacement.ll").is_file());
    fs::copy(incoming.0.join("build/nuis.compiled.artifact"), &upgrade).unwrap();
    drop(incoming);
    #[cfg(debug_assertions)]
    {
        let result = Command::new(env!("CARGO_BIN_EXE_nuis"))
            .arg("materialize-artifact")
            .arg(&upgrade)
            .arg(&installed)
            .arg("--json")
            .env("NUIS_TEST_PARTIAL_UPGRADE_MANIFEST", &manifest)
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(1));
        assert!(result.stdout.is_empty());
        assert_eq!(
            String::from_utf8_lossy(&result.stderr).trim(),
            "injected upgrade failure after partial manifest write"
        );
        assert!(before == (installed_snapshot(&binary), installed_snapshot(&manifest)));
        for path in [
            "replacement",
            "replacement.ll",
            "replacement.yir",
            ".nuis-rollback",
        ] {
            assert!(!installed.join(path).exists(), "rollback left {path}");
        }
        assert_eq!(
            states(&success(project.command(
                "run-artifact",
                &installed,
                SCRIPT
            ))),
            expected
        );
    }
    let blocked = installed.join("replacement.ll");
    fs::create_dir(&blocked).unwrap();
    let marker = blocked.join("marker");
    fs::write(&marker, b"keep").unwrap();
    let result = project.command(
        "materialize-artifact",
        &upgrade,
        &[installed.to_str().unwrap(), "--json"],
    );
    assert_eq!(result.status.code(), Some(1));
    assert!(result.stdout.is_empty());
    assert_eq!(
        String::from_utf8_lossy(&result.stderr).trim(),
        format!(
            "artifact publication refuses a non-regular destination: `{}`",
            blocked.display()
        )
    );
    assert!(before == (installed_snapshot(&binary), installed_snapshot(&manifest)));
    assert!(!installed.join("replacement").exists());
    assert_eq!(fs::read(marker).unwrap(), b"keep");
    assert_eq!(
        states(&success(project.command(
            "run-artifact",
            &installed,
            SCRIPT
        ))),
        expected
    );
}

#[test]
fn native_cache_and_repeated_materialization_publish_fresh_file_identities() {
    use std::os::unix::fs::MetadataExt;
    let project = Project::new(SOURCE);
    project.build(None);
    let output = project.0.join("build");
    let report =
        nuisc::aot::verify_build_manifest(&output.join("nuis.build.manifest.toml")).unwrap();
    let binary_name = report.artifact_binary_name;
    let binary = output.join(&binary_name);
    let bytes = fs::read(&binary).unwrap();
    let expected = states(&success(project.command("run-artifact", &output, SCRIPT)));
    assert_eq!(expected.len(), 5);
    let previous = project.0.join("previous-build-image");
    fs::hard_link(&binary, &previous).unwrap();
    let cached = project.build(None);
    assert!(cached.contains("compile_cache: hit"), "{cached}");
    assert_ne!(
        fs::metadata(&binary).unwrap().ino(),
        fs::metadata(&previous).unwrap().ino()
    );
    assert_eq!(fs::read(&previous).unwrap(), bytes);
    assert_eq!(
        states(&success(project.command("run-artifact", &output, SCRIPT))),
        expected
    );
    let standalone = project.0.join("standalone");
    fs::create_dir(&standalone).unwrap();
    let artifact = standalone.join("nuis.compiled.artifact");
    fs::copy(output.join("nuis.compiled.artifact"), &artifact).unwrap();
    fs::remove_dir_all(output).unwrap();
    fs::remove_file(project.0.join("main.ns")).unwrap();
    fs::remove_file(project.0.join("nuis.toml")).unwrap();
    let restored = project.0.join("restored");
    for cycle in 0..4 {
        let previous = project.0.join(format!("previous-restored-image-{cycle}"));
        if cycle != 0 {
            fs::hard_link(restored.join(&binary_name), &previous).unwrap();
        }
        success(project.command(
            "materialize-artifact",
            &artifact,
            &[restored.to_str().unwrap()],
        ));
        let binary = restored.join(&binary_name);
        assert_eq!(fs::read(&binary).unwrap(), bytes);
        if cycle != 0 {
            assert_ne!(
                fs::metadata(&binary).unwrap().ino(),
                fs::metadata(&previous).unwrap().ino()
            );
            assert_eq!(fs::read(previous).unwrap(), bytes);
        }
        let run = success(project.command("run-artifact", &restored, SCRIPT));
        assert_eq!(
            states(&run),
            expected,
            "source-free publication cycle {cycle}"
        );
        assert!(String::from_utf8_lossy(&run.stderr).contains("native_session_completed=1"));
    }
    assert!(!project.0.join("main.ns").exists());
    assert!(!project.0.join("nuis.toml").exists());
    for entry in fs::read_dir(&restored).unwrap() {
        assert!(!entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .contains(".nuis-publish-"));
    }
    let binary = restored.join(binary_name);
    let referent = project.0.join("must-not-overwrite");
    fs::write(&referent, b"protected data").unwrap();
    fs::remove_file(&binary).unwrap();
    std::os::unix::fs::symlink(&referent, &binary).unwrap();
    let rejected = project.command(
        "materialize-artifact",
        &artifact,
        &[restored.to_str().unwrap()],
    );
    assert!(!rejected.status.success());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("non-regular destination"));
    assert_eq!(fs::read(referent).unwrap(), b"protected data");
}
