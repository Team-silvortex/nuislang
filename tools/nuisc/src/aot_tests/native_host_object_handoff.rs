use super::*;

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn check_cache_integrity(entry_dir: &std::path::Path, key: &str) {
    use crate::cache::{BuildOutputs, CompileCacheEntry};

    let mut entry = CompileCacheEntry {
        root: entry_dir.parent().unwrap().to_owned(),
        key: key.to_owned(),
        entry_dir: entry_dir.to_owned(),
    };
    BuildOutputs::verified_entry(&entry).unwrap();
    for name in [
        "main",
        "main.host-program.o",
        "main.host-runtime.o",
        "main_shim.c",
        "nuis.executable.envelope.toml",
        "nuis.compiled.artifact",
        "nuis.build.manifest.toml",
        "nuis.compile-cache.v1.fnv1a64",
    ] {
        let path = entry_dir.join(name);
        let mut bytes = fs::read(&path).unwrap();
        bytes[0] ^= 1;
        fs::write(&path, &bytes).unwrap();
        assert!(BuildOutputs::verified_entry(&entry).is_err(), "{name}");
        bytes[0] ^= 1;
        fs::write(path, bytes).unwrap();
    }
    BuildOutputs::verified_entry(&entry).unwrap();
    entry.key.push('0');
    assert!(BuildOutputs::verified_entry(&entry).is_err());
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[test]
fn native_compile_embeds_real_relocatable_host_objects() {
    let dir = temp_dir("native_host_object_handoff");
    let input = dir.join("main.ns");
    let first_output = dir.join("first");
    let restored_output = dir.join("restored");
    let repaired_output = dir.join("repaired");
    fs::create_dir_all(first_output.join("notes")).unwrap();
    fs::write(first_output.join("notes/local.txt"), b"private").unwrap();
    fs::write(&input, "mod cpu Main { fn main() -> i64 { return 0; } }\n").unwrap();

    crate::run(crate::cli::CommandKind::Compile {
        input: input.clone(),
        output_dir: first_output.clone(),
        verbose_cache: false,
        cpu_abi: None,
        target: None,
        packaging_mode: Some("native-cpu-llvm".to_owned()),
    })
    .unwrap();
    assert!(first_output.join("main.host-program.o").is_file());
    assert!(first_output.join("main.host-runtime.o").is_file());
    let first = verify_build_manifest(&first_output.join("nuis.build.manifest.toml")).unwrap();
    let cache_entry = PathBuf::from(first.compile_cache_root.unwrap())
        .join(first.compile_cache_key.as_ref().unwrap());
    assert!(!cache_entry.join("notes").exists());
    let moved = dir.join("first-moved");
    fs::rename(&first_output, &moved).unwrap();
    check_cache_integrity(&cache_entry, first.compile_cache_key.as_ref().unwrap());
    // A legacy entry may contain unrelated files. They must not overwrite the destination.
    fs::write(cache_entry.join("local.txt"), b"stale").unwrap();
    fs::create_dir(&restored_output).unwrap();
    fs::write(restored_output.join("local.txt"), b"edited").unwrap();

    crate::run(crate::cli::CommandKind::Compile {
        input: input.clone(),
        output_dir: restored_output.clone(),
        verbose_cache: false,
        cpu_abi: None,
        target: None,
        packaging_mode: Some("native-cpu-llvm".to_owned()),
    })
    .unwrap();
    assert!(!first_output.exists());
    assert_eq!(
        fs::read(moved.join("main")).unwrap(),
        fs::read(restored_output.join("main")).unwrap()
    );
    assert!(restored_output.join("main.host-program.o").is_file());
    assert!(restored_output.join("main.host-runtime.o").is_file());
    assert_eq!(
        fs::read(restored_output.join("local.txt")).unwrap(),
        b"edited"
    );
    assert!(!restored_output.join("notes").exists());

    let artifact_path = restored_output.join("nuis.compiled.artifact");
    let artifact = parse_nuis_compiled_artifact(&artifact_path).unwrap();
    assert_eq!(artifact.host_objects.len(), 2);
    assert_eq!(
        artifact
            .host_objects
            .iter()
            .map(|object| object.role.as_str())
            .collect::<Vec<_>>(),
        vec!["program-llvm", "runtime-shim"]
    );
    for object in &artifact.host_objects {
        assert_eq!(&object.bytes[..4], &[0xcf, 0xfa, 0xed, 0xfe]);
        assert_eq!(
            u32::from_le_bytes(object.bytes[12..16].try_into().unwrap()),
            1
        );
    }

    let report = verify_nuis_compiled_artifact(&artifact_path).unwrap();
    assert_eq!(report.host_object_count, 2);
    assert_eq!(
        report.host_object_roles,
        vec!["program-llvm", "runtime-shim"]
    );
    assert_eq!(report.host_object_hashes.len(), 2);
    assert!(report.artifact_section_names.contains(
        &nuis_artifact::protocol::COMPILED_ARTIFACT_SECTION_HOST_OBJECTS_BINARY.to_owned()
    ));

    let manifest_report =
        verify_build_manifest(&restored_output.join("nuis.build.manifest.toml")).unwrap();
    assert_eq!(manifest_report.compile_cache_status.as_deref(), Some("hit"));

    assert_eq!(manifest_report.compile_cache_key, first.compile_cache_key);
    assert!(!restored_output
        .join("nuis.compile-cache.v1.fnv1a64")
        .exists());
    fs::remove_file(cache_entry.join("main.host-program.o")).unwrap();
    crate::run(crate::cli::CommandKind::Compile {
        input: input.clone(),
        output_dir: repaired_output.clone(),
        verbose_cache: false,
        cpu_abi: None,
        target: None,
        packaging_mode: Some("native-cpu-llvm".to_owned()),
    })
    .unwrap();
    assert!(repaired_output.join("main.host-program.o").is_file());
    assert!(repaired_output.join("main.host-runtime.o").is_file());
    let repaired_manifest =
        verify_build_manifest(&repaired_output.join("nuis.build.manifest.toml")).unwrap();
    assert_eq!(
        repaired_manifest.compile_cache_status.as_deref(),
        Some("miss")
    );

    let _ = fs::remove_dir_all(cache_entry);
    fs::remove_dir_all(dir).unwrap();
}
