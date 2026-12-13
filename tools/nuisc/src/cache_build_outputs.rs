use std::{
    collections::BTreeSet,
    fs,
    path::{Component, Path, PathBuf},
};

use super::{
    cache_entry::store_entry, fingerprint_records, CacheFingerprintRecord, CompileCacheEntry,
    CompileCacheKey,
};

const MANIFEST: &str = "nuis.build.manifest.toml";
const FINGERPRINT: &str = "nuis.compile-cache.v1.fnv1a64";

fn regular_file(path: &Path) -> Result<fs::Metadata, String> {
    match path.symlink_metadata() {
        Ok(meta) if meta.is_file() => Ok(meta),
        _ => Err(format!("missing regular build output `{}`", path.display())),
    }
}

/// A compile destination is not an isolated cache entry. Only the files declared
/// by the build can cross that boundary, in either direction.
#[derive(Default)]
pub(crate) struct BuildOutputs {
    pub(crate) files: BTreeSet<PathBuf>,
}

fn output_name(root: &Path, path: &str) -> Result<PathBuf, String> {
    let path = Path::new(path);
    if let Ok(name) = path.strip_prefix(root) {
        if let [Component::Normal(file)] = name.components().collect::<Vec<_>>().as_slice() {
            return Ok(PathBuf::from(file));
        }
    }
    Err(format!(
        "expected a direct build output: `{}`",
        path.display()
    ))
}

impl BuildOutputs {
    pub(crate) fn read(dir: &Path) -> Result<Self, String> {
        Self::load(dir).map(|(outputs, _)| outputs)
    }

    fn load(dir: &Path) -> Result<(Self, String), String> {
        let path = dir.join(MANIFEST);
        regular_file(&path)?;
        let source = fs::read_to_string(&path).map_err(|err| err.to_string())?;
        let manifest = nuis_artifact::parse_build_manifest_from_source(&source, &path)
            .map_err(|err| err.to_string())?;
        let root = Path::new(&manifest.output_dir);
        let mut outputs = Self::default();
        outputs.files.insert(MANIFEST.into());
        outputs
            .files
            .insert(output_name(root, &manifest.envelope_path)?);
        outputs
            .files
            .insert(output_name(root, &manifest.artifact_path)?);
        for row in manifest.artifact_hashes {
            outputs.files.insert(output_name(root, &row.path)?);
        }
        // Unlike native sessions, the embedded window host does not list its
        // launch capabilities in artifact_hashes. The window frontdoor reads them.
        if manifest.packaging_mode == "window-aot-bundle" {
            outputs.files.insert("bundle.txt".into());
        }
        // Native host objects are embedded in the compiled artifact but also
        // needed as separate inputs to reconstruct it on a hit.
        if manifest.packaging_mode == "native-cpu-llvm" {
            let input = format!("{}.ns", manifest.artifact_binary_name);
            let layout = crate::aot_output_layout::output_layout(Path::new(&input), Path::new(""));
            outputs.files.extend([
                layout.llvm_object_path,
                layout.runtime_object_path,
                layout.shim_path,
            ]);
        }
        Ok((outputs, source))
    }

    pub(crate) fn copy_to(&self, source: &Path, destination: &Path) -> Result<(), String> {
        fs::create_dir_all(destination).map_err(|e| e.to_string())?;
        for name in &self.files {
            let from = source.join(name);
            regular_file(&from)?;
            nuis_artifact::atomic_copy_artifact_file(&from, &destination.join(name))
                .map_err(|e| format!("failed to copy build output `{}`: {e}", from.display()))?;
        }
        Ok(())
    }

    // The embedded manifest keeps its original paths. Bind every selected file
    // (including the envelope, host objects and shim) by local name and bytes
    // instead of following those paths or fingerprinting unrelated files.
    fn fingerprint(&self, dir: &Path, key: &str) -> Result<String, String> {
        let mut records = vec![CacheFingerprintRecord::inline_bytes(
            FINGERPRINT,
            key.as_bytes().to_vec(),
        )];
        for name in &self.files {
            let path = dir.join(name);
            let meta = regular_file(&path)?;
            #[cfg(unix)]
            let executable = std::os::unix::fs::PermissionsExt::mode(&meta.permissions()) & 0o111;
            #[cfg(not(unix))]
            let executable = 0;
            records.push(CacheFingerprintRecord::file_path(
                format!("{}:{executable}:{}", meta.len(), name.display()),
                path,
            ));
        }
        fingerprint_records(&records)
    }

    pub(crate) fn store(&self, key: &CompileCacheKey, dir: &Path) -> Result<(), String> {
        store_entry(key, |temp| {
            self.copy_to(dir, temp)?;
            let digest = self.fingerprint(temp, &key.key)?;
            fs::write(temp.join(FINGERPRINT), digest).map_err(|err| err.to_string())
        })
        .map(|_| ())
    }

    pub(crate) fn verified_entry(
        entry: &CompileCacheEntry,
    ) -> Result<(Self, String, Vec<String>), String> {
        let dir = &entry.entry_dir;
        let stamp = dir.join(FINGERPRINT);
        let (outputs, source) = Self::load(dir)?;
        if regular_file(&stamp)?.len() != 16
            || fs::read_to_string(stamp).map_err(|err| err.to_string())?
                != outputs.fingerprint(dir, &entry.key)?
        {
            return Err("compile cache output fingerprint mismatch".to_owned());
        }
        let path = dir.join(MANIFEST);
        let core = crate::aot_manifest_core_verify::verify_manifest_core(&source, &path)?;
        let fields = crate::aot_manifest_fields::verify_manifest_fields(&source, &path)?;
        if fields.compile_cache_key.as_deref() != Some(entry.key.as_str()) {
            return Err("compile cache key does not match its manifest".to_owned());
        }
        Ok((outputs, core.packaging_mode, fields.loaded_nustar))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cache::cache_restore_native_tests::Fixture;

    #[test]
    fn only_direct_output_names_can_be_relocated() {
        let root = Path::new("out");
        assert_eq!(
            output_name(root, "out/app.ll").unwrap(),
            Path::new("app.ll")
        );
        for path in ["out", "other/app.ll", "out/sub/app.ll", "out/../app.ll"] {
            assert!(output_name(root, path).is_err(), "{path}");
        }
    }

    #[test]
    fn entry_fingerprint_tracks_selected_files_but_not_their_directory() {
        let fixture = Fixture::new();
        let source = fixture.0.join("first");
        let target = fixture.0.join("other");
        fs::create_dir(&source).unwrap();
        fs::write(source.join("main.ll"), b"generated").unwrap();
        let mut outputs = BuildOutputs::default();
        outputs.files.insert("main.ll".into());
        let fingerprint = outputs.fingerprint(&source, "key").unwrap();
        outputs.copy_to(&source, &target).unwrap();
        fs::write(target.join("notes"), b"unrelated").unwrap();
        assert_eq!(outputs.fingerprint(&target, "key").unwrap(), fingerprint);
        assert_ne!(outputs.fingerprint(&target, "other").unwrap(), fingerprint);
        fs::write(target.join("main.ll"), b"corrupted").unwrap();
        assert_ne!(outputs.fingerprint(&target, "key").unwrap(), fingerprint);
        fs::remove_file(target.join("main.ll")).unwrap();
        assert!(outputs.fingerprint(&target, "key").is_err());
    }

    #[cfg(unix)]
    #[test]
    fn entry_fingerprint_rejects_symlinks_and_detects_lost_execution_permission() {
        use std::os::unix::fs::{symlink, PermissionsExt};

        let fixture = Fixture::new();
        let dir = &fixture.0;
        let binary = dir.join("app");
        fs::write(&binary, b"executable").unwrap();
        let mut outputs = BuildOutputs::default();
        outputs.files.insert("app".into());
        fs::set_permissions(&binary, fs::Permissions::from_mode(0o755)).unwrap();
        let fingerprint = outputs.fingerprint(dir, "key").unwrap();
        fs::set_permissions(&binary, fs::Permissions::from_mode(0o644)).unwrap();
        assert_ne!(outputs.fingerprint(dir, "key").unwrap(), fingerprint);
        let elsewhere = dir.join("other");
        fs::rename(&binary, &elsewhere).unwrap();
        symlink(elsewhere, binary).unwrap();
        assert!(outputs.fingerprint(dir, "key").is_err());
    }
}
