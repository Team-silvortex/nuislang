use super::*;
use std::io::Read;

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("nuis-publication-{}-{nonce}", std::process::id()));
        fs::create_dir(&root).unwrap();
        Self(root)
    }

    fn assert_no_staging_files(&self) {
        for entry in fs::read_dir(&self.0).unwrap() {
            assert!(!entry
                .unwrap()
                .file_name()
                .to_string_lossy()
                .contains(".nuis-publish-"));
        }
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn publication_preflight_checks_only_incoming_paths_without_writing() {
    let staged = Fixture::new();
    let installed = Fixture::new();
    fs::create_dir(staged.0.join("assets")).unwrap();
    fs::write(staged.0.join("assets/new"), b"replacement").unwrap();
    fs::write(staged.0.join("app"), b"new").unwrap();
    fs::write(installed.0.join("app"), b"old").unwrap();
    fs::create_dir(installed.0.join("other")).unwrap();
    preflight_artifact_tree(&staged.0, &installed.0).unwrap();
    let assets = installed.0.join("assets");
    assert!(!assets.exists());
    fs::write(&assets, b"not a directory").unwrap();
    let error = preflight_artifact_tree(&staged.0, &installed.0).unwrap_err();
    assert!(error.0.contains("needs a directory"));
    assert_eq!(fs::read(&assets).unwrap(), b"not a directory");
    fs::remove_file(&assets).unwrap();
    let blocked = assets.join("new");
    fs::create_dir_all(&blocked).unwrap();
    fs::write(blocked.join("marker"), b"keep").unwrap();
    let error = preflight_artifact_tree(&staged.0, &installed.0).unwrap_err();
    assert!(error.0.contains("non-regular destination"));
    assert!(error.0.contains(&blocked.display().to_string()));
    assert_eq!(fs::read(blocked.join("marker")).unwrap(), b"keep");
    assert_eq!(fs::read(installed.0.join("app")).unwrap(), b"old");
    assert!(installed.0.join("other").is_dir());
    installed.assert_no_staging_files();
}

#[cfg(unix)]
#[test]
fn publication_preflight_rejects_links_only_on_incoming_paths() {
    use std::os::unix::fs::symlink;
    let staged = Fixture::new();
    let installed = Fixture::new();
    let other = Fixture::new();
    fs::create_dir(staged.0.join("assets")).unwrap();
    fs::write(staged.0.join("assets/file"), b"new").unwrap();
    symlink(&other.0, installed.0.join("unrelated")).unwrap();
    preflight_artifact_tree(&staged.0, &installed.0).unwrap();
    let assets = installed.0.join("assets");
    symlink(&other.0, &assets).unwrap();
    assert!(preflight_artifact_tree(&staged.0, &installed.0).is_err());
    fs::remove_file(&assets).unwrap();
    fs::create_dir(&assets).unwrap();
    symlink(other.0.join("missing"), assets.join("file")).unwrap();
    assert!(preflight_artifact_tree(&staged.0, &installed.0).is_err());
    assert!(!other.0.join("missing").exists());
}

#[test]
fn publication_rollback_restores_originals_and_reverses_retirement() {
    let staged = Fixture::new();
    let installed = Fixture::new();
    let root = &installed.0;
    let host = root.join("app");
    let manifest = root.join("manifest");
    let old = root.join("old.asset");
    let new = root.join("nested/new.asset");
    fs::create_dir(staged.0.join("nested")).unwrap();
    for name in ["app", "manifest", "nested/new.asset"] {
        fs::write(staged.0.join(name), b"incoming").unwrap();
    }
    for path in [&host, &manifest, &old] {
        fs::write(path, b"original").unwrap();
    }
    let retained = root.join("retained");
    fs::hard_link(&host, &retained).unwrap();
    let plan = preflight_artifact_tree(&staged.0, root).unwrap();
    let result: Result<(), String> = plan.publish(|journal| {
        fs::write(&host, b"new").unwrap();
        fs::create_dir(root.join("nested")).unwrap();
        fs::write(&new, b"new").unwrap();
        fs::write(&manifest, b"partial").unwrap();
        journal.retire(&old)?;
        assert!(!old.exists());
        assert_eq!(fs::read(&retained).unwrap(), b"original");
        Err("injected failure".into())
    });
    assert_eq!(result.unwrap_err(), "injected failure");
    for path in [&host, &manifest, &old] {
        assert_eq!(fs::read(path).unwrap(), b"original");
    }
    assert!(!root.join("nested").exists());
    assert!(!root.join(".nuis-rollback").exists());
    fs::write(&retained, b"identity check").unwrap();
    assert_eq!(fs::read(host).unwrap(), b"identity check");
}

#[test]
fn publication_rollback_restores_earlier_reservations_on_setup_error() {
    let staged = Fixture::new();
    let installed = Fixture::new();
    for name in ["a", "z"] {
        fs::write(staged.0.join(name), b"incoming").unwrap();
    }
    let first = installed.0.join("a");
    fs::write(&first, b"before").unwrap();
    let plan = preflight_artifact_tree(&staged.0, &installed.0).unwrap();
    fs::create_dir(installed.0.join("z")).unwrap();
    let result: Result<(), String> = plan.publish(|_| panic!("writer should never run"));
    assert!(result.unwrap_err().contains("non-regular destination"));
    assert_eq!(fs::read(first).unwrap(), b"before");
    assert!(installed.0.join("z").is_dir());
    assert!(!installed.0.join(".nuis-rollback").exists());
}

#[test]
fn publication_rollback_preserves_unrestorable_backup_and_blocks_reuse() {
    let staged = Fixture::new();
    let installed = Fixture::new();
    fs::write(staged.0.join("app"), b"incoming").unwrap();
    let app = installed.0.join("app");
    fs::write(&app, b"before").unwrap();
    let plan = preflight_artifact_tree(&staged.0, &installed.0).unwrap();
    let failure: Result<(), String> = plan.publish(|_| {
        fs::create_dir(&app).unwrap();
        Err("injected failure".into())
    });
    let message = failure.unwrap_err();
    assert!(message.contains("injected failure; rollback incomplete"));
    let retained = installed.0.join(".nuis-rollback/app");
    assert_eq!(fs::read(&retained).unwrap(), b"before");
    fs::remove_dir(&app).unwrap();
    assert!(ArtifactPublication::ensure_available(&installed.0)
        .unwrap_err()
        .contains("pending rollback directory"));
    let next = preflight_artifact_tree(&staged.0, &installed.0).unwrap();
    assert!(next.publish(|_| Ok(())).is_err());
    assert_eq!(fs::read(retained).unwrap(), b"before");
}

#[test]
fn publication_commit_keeps_the_new_image_and_removes_backups() {
    let staged = Fixture::new();
    let installed = Fixture::new();
    fs::write(staged.0.join("app"), b"incoming").unwrap();
    let app = installed.0.join("app");
    let old = installed.0.join("old.asset");
    fs::write(&app, b"before").unwrap();
    fs::write(&old, b"old").unwrap();
    let plan = preflight_artifact_tree(&staged.0, &installed.0).unwrap();
    plan.publish(|journal| {
        fs::write(&app, b"incoming").unwrap();
        journal.retire(&old)
    })
    .unwrap();
    assert_eq!(fs::read(app).unwrap(), b"incoming");
    assert!(!old.exists());
    assert!(!installed.0.join(".nuis-rollback").exists());
}

#[test]
fn publication_write_replaces_identity_without_mutating_retained_bytes() {
    let fixture = Fixture::new();
    let target = fixture.0.join("image");
    fs::write(&target, b"old").unwrap();
    let retained = fixture.0.join("retained");
    fs::hard_link(&target, &retained).unwrap();
    atomic_write_artifact_file(&target, b"new").unwrap();
    assert_eq!(fs::read(&target).unwrap(), b"new");
    assert_eq!(fs::read(retained).unwrap(), b"old");
    fixture.assert_no_staging_files();
}

#[test]
fn publication_copy_streams_bytes_and_preserves_source_permissions() {
    let fixture = Fixture::new();
    let source = fixture.0.join("source");
    let target = fixture.0.join("target");
    let bytes = vec![0x5a; 256 * 1024];
    fs::write(&source, &bytes).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&source, Permissions::from_mode(0o751)).unwrap();
    }
    atomic_copy_artifact_file(&source, &target).unwrap();
    assert_eq!(fs::read(&target).unwrap(), bytes);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            fs::metadata(&target).unwrap().permissions().mode() & 0o777,
            0o751
        );
    }
    fixture.assert_no_staging_files();
}

#[test]
fn publication_writer_failure_preserves_old_file_and_cleans_staging() {
    let fixture = Fixture::new();
    let target = fixture.0.join("image");
    fs::write(&target, b"old").unwrap();
    let error = publish(&target, None, |file| {
        file.write_all(b"partial new image")?;
        Err(io::Error::other("injected write failure"))
    })
    .unwrap_err();
    assert!(error.0.contains("injected write failure"));
    assert_eq!(fs::read(target).unwrap(), b"old");
    fixture.assert_no_staging_files();
}

#[test]
fn publication_missing_source_preserves_existing_destination() {
    let fixture = Fixture::new();
    let target = fixture.0.join("image");
    fs::write(&target, b"old").unwrap();
    assert!(atomic_copy_artifact_file(&fixture.0.join("missing"), &target).is_err());
    assert_eq!(fs::read(target).unwrap(), b"old");
    fixture.assert_no_staging_files();
}

#[test]
fn publication_refuses_directory_destinations_and_sources() {
    let fixture = Fixture::new();
    let directory = fixture.0.join("directory");
    fs::create_dir(&directory).unwrap();
    fs::write(directory.join("marker"), b"keep").unwrap();
    assert!(atomic_write_artifact_file(&directory, b"replace").is_err());
    assert!(atomic_copy_artifact_file(&directory, &fixture.0.join("target")).is_err());
    assert_eq!(fs::read(directory.join("marker")).unwrap(), b"keep");
    fixture.assert_no_staging_files();
}

#[test]
fn publication_readers_observe_complete_old_or_complete_new_file() {
    let fixture = Fixture::new();
    let target = fixture.0.join("image");
    fs::write(&target, b"old").unwrap();
    let mut retained = File::open(&target).unwrap();
    publish(&target, None, |file| {
        file.write_all(b"new")?;
        assert_eq!(fs::read(&target).unwrap(), b"old");
        Ok(())
    })
    .unwrap();
    assert_eq!(fs::read(target).unwrap(), b"new");
    let mut previous = Vec::new();
    retained.read_to_end(&mut previous).unwrap();
    assert_eq!(previous, b"old");
    fixture.assert_no_staging_files();
}

#[cfg(unix)]
#[test]
fn publication_write_does_not_inherit_execute_permissions() {
    use std::os::unix::fs::PermissionsExt;
    let fixture = Fixture::new();
    let target = fixture.0.join("image");
    fs::write(&target, b"old").unwrap();
    fs::set_permissions(&target, Permissions::from_mode(0o755)).unwrap();
    atomic_write_artifact_file(&target, b"unadmitted").unwrap();
    assert_eq!(
        fs::metadata(target).unwrap().permissions().mode() & 0o777,
        0o600
    );
}

#[cfg(unix)]
#[test]
fn publication_refuses_symlinks_without_modifying_their_referent() {
    use std::os::unix::fs::symlink;
    let fixture = Fixture::new();
    let outside = fixture.0.join("outside");
    let target = fixture.0.join("link");
    fs::write(&outside, b"keep").unwrap();
    symlink(&outside, &target).unwrap();
    assert!(atomic_write_artifact_file(&target, b"replace").is_err());
    assert!(atomic_copy_artifact_file(&outside, &target).is_err());
    assert_eq!(fs::read(outside).unwrap(), b"keep");
    assert!(fs::symlink_metadata(target)
        .unwrap()
        .file_type()
        .is_symlink());
    fixture.assert_no_staging_files();
}

#[cfg(target_os = "linux")]
#[test]
fn publication_supports_non_utf8_file_names() {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;
    let fixture = Fixture::new();
    let target = fixture.0.join(OsString::from_vec(vec![b'i', 0xff]));
    atomic_write_artifact_file(&target, b"first").unwrap();
    atomic_write_artifact_file(&target, b"second").unwrap();
    assert_eq!(fs::read(target).unwrap(), b"second");
    fixture.assert_no_staging_files();
}

#[test]
fn publication_supports_utf8_file_names() {
    let fixture = Fixture::new();
    let target = fixture.0.join("image-\u{56fe}\u{50cf}");
    atomic_write_artifact_file(&target, b"first").unwrap();
    atomic_write_artifact_file(&target, b"second").unwrap();
    assert_eq!(fs::read(target).unwrap(), b"second");
    fixture.assert_no_staging_files();
}

#[cfg(unix)]
#[test]
fn publication_does_not_extend_near_limit_destination_names() {
    let fixture = Fixture::new();
    let target = fixture.0.join("a".repeat(240));
    atomic_write_artifact_file(&target, b"complete").unwrap();
    assert_eq!(fs::read(target).unwrap(), b"complete");
    fixture.assert_no_staging_files();
}
