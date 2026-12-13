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
