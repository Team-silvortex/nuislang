use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::{
    aot::PublishedRenderAssets, aot_artifact_hash::append_artifact_hash_manifest_sections,
    aot_encoding::fnv1a64_hex, shader_render_codegen_table::render_asset_filename,
};

fn shader(dir: &Path, bytes: &[u8]) -> PathBuf {
    let path = dir.join(render_asset_filename(&fnv1a64_hex(bytes)));
    fs::write(&path, bytes).unwrap();
    path
}

fn declare(dir: &Path, paths: &[&PathBuf]) {
    let path = dir.join("nuis.build.manifest.toml");
    let mut source = fs::read_to_string(&path).unwrap();
    let assets = paths
        .iter()
        .enumerate()
        .map(|(i, path)| {
            (
                format!("domain_code_asset_shader_render_{i}"),
                (*path).clone(),
            )
        })
        .collect::<Vec<_>>();
    append_artifact_hash_manifest_sections(&mut source, &assets).unwrap();
    fs::write(path, source).unwrap();
}

#[test]
fn retirement_requires_an_unmodified_unreferenced_record() {
    let fixture = super::fixture();
    let dir = &fixture.0;
    let old = shader(dir, b"obsolete");
    let edited = shader(dir, b"original");
    let shared = shader(dir, b"shared");
    let missing = shader(dir, b"already missing");
    let unrelated = shader(dir, b"user");
    declare(dir, &[&old, &edited, &shared, &missing]);
    let previous = PublishedRenderAssets::capture(dir).unwrap();
    fs::write(&edited, b"modified").unwrap();
    fs::remove_file(missing).unwrap();
    previous.retire_replaced([&shared]).unwrap();
    assert!(!old.exists());
    assert_eq!(fs::read(edited).unwrap(), b"modified");
    assert_eq!(fs::read(shared).unwrap(), b"shared");
    assert_eq!(fs::read(unrelated).unwrap(), b"user");
}

#[test]
fn rollback_after_render_retirement_restores_only_the_owned_shader() {
    let fixture = super::fixture();
    let dir = &fixture.0;
    let old = shader(dir, b"old");
    let edited = shader(dir, b"generated");
    let handwritten = shader(dir, b"handwritten");
    declare(dir, &[&old, &edited]);
    fs::write(&edited, b"user edit").unwrap();
    let previous = PublishedRenderAssets::capture(dir).unwrap();
    let manifest = dir.join("nuis.build.manifest.toml");
    let before = fs::read(&manifest).unwrap();
    let stage = dir.join("staged");
    fs::create_dir(&stage).unwrap();
    fs::write(stage.join("nuis.build.manifest.toml"), b"new manifest").unwrap();
    let incoming = shader(&stage, b"new");
    let new = dir.join(incoming.file_name().unwrap());
    let plan = nuis_artifact::preflight_artifact_tree(&stage, dir).unwrap();
    let result: Result<(), String> = plan.publish(|journal| {
        fs::write(&manifest, b"new manifest").unwrap();
        fs::copy(&incoming, &new).unwrap();
        previous.retire_with_journal([&new], journal)?;
        assert!(!old.exists());
        let retired = dir.join(".nuis-rollback").join(old.file_name().unwrap());
        assert_eq!(fs::read(retired).unwrap(), b"old");
        assert_eq!(fs::read(&edited).unwrap(), b"user edit");
        assert_eq!(fs::read(&handwritten).unwrap(), b"handwritten");
        Err("after retirement".into())
    });
    assert_eq!(result.unwrap_err(), "after retirement");
    assert_eq!(fs::read(manifest).unwrap(), before);
    assert_eq!(fs::read(old).unwrap(), b"old");
    assert_eq!(fs::read(edited).unwrap(), b"user edit");
    assert_eq!(fs::read(handwritten).unwrap(), b"handwritten");
    assert!(!new.exists());
    assert!(!dir.join(".nuis-rollback").exists());
}

#[test]
fn copied_manifest_and_nonlocal_paths_do_not_confer_ownership() {
    let fixture = super::fixture();
    let dir = &fixture.0;
    let other = dir.join("other");
    fs::create_dir(&other).unwrap();
    let local = shader(dir, b"old");
    let copy = shader(&other, b"old");
    declare(dir, &[&local]);
    let name = "nuis.build.manifest.toml";
    fs::copy(dir.join(name), other.join(name)).unwrap();
    assert!(PublishedRenderAssets::capture(&other).is_none());
    declare(dir, &[&copy]);
    assert!(PublishedRenderAssets::capture(dir).is_none());
}

#[cfg(unix)]
#[test]
fn matching_symlink_target_does_not_grant_ownership_of_the_link() {
    let fixture = super::fixture();
    let dir = &fixture.0;
    let path = shader(dir, b"old");
    declare(dir, &[&path]);
    let target = dir.join("local");
    fs::rename(&path, &target).unwrap();
    std::os::unix::fs::symlink(&target, &path).unwrap();
    PublishedRenderAssets::capture(dir)
        .unwrap()
        .retire_replaced([])
        .unwrap();
    assert_eq!(fs::read_link(path).unwrap(), target);
    assert_eq!(fs::read(target).unwrap(), b"old");
}
