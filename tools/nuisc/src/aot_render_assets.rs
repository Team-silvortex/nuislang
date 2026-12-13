use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::{Path, PathBuf},
};

use crate::{aot_encoding::fnv1a64_hex, shader_render_codegen_table::render_asset_filename};

/// A snapshot of generated project shaders, taken before replacing the manifest.
/// Never infer ownership from a directory scan or a filename alone.
pub struct PublishedRenderAssets {
    dir: PathBuf,
    assets: BTreeMap<PathBuf, (usize, String)>,
}

impl PublishedRenderAssets {
    pub fn capture(dir: &Path) -> Option<Self> {
        let path = dir.join("nuis.build.manifest.toml");
        if !path.symlink_metadata().ok()?.is_file() {
            return None;
        }
        let manifest = nuis_artifact::parse_build_manifest(&path).ok()?;
        let root = Path::new(&manifest.output_dir);
        let dir = dir.canonicalize().ok()?;
        if root.canonicalize().ok()? != dir {
            return None;
        }
        let mut assets = BTreeMap::new();
        for row in manifest.artifact_hashes {
            if !row.kind.starts_with("domain_code_asset_shader_render_") {
                continue;
            }
            let path = Path::new(&row.path);
            let name = PathBuf::from(path.file_name()?);
            if path.parent()? != root || name != Path::new(&render_asset_filename(&row.fnv1a64)) {
                return None;
            }
            assets.insert(name, (row.bytes, row.fnv1a64));
        }
        Some(Self { dir, assets })
    }

    /// Call only after the new bundle is published. Edits and links belong to the user.
    pub fn retire_replaced<'a>(
        self,
        published: impl IntoIterator<Item = &'a PathBuf>,
    ) -> Result<(), String> {
        self.retire_with_journal(published, &mut nuis_artifact::PublicationJournal::default())
    }

    pub fn retire_with_journal<'a>(
        self,
        published: impl IntoIterator<Item = &'a PathBuf>,
        journal: &mut nuis_artifact::PublicationJournal,
    ) -> Result<(), String> {
        let retained: BTreeSet<_> = published
            .into_iter()
            .filter_map(|path| path.file_name())
            .collect();
        for (name, (size, hash)) in &self.assets {
            if retained.contains(name.as_os_str()) {
                continue;
            }
            let path = self.dir.join(name);
            let meta = match path.symlink_metadata() {
                Ok(meta) => meta,
                Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                Err(e) => return Err(format!("failed to inspect `{}`: {e}", path.display())),
            };
            if !meta.is_file() || meta.len() != *size as u64 {
                continue;
            }
            let bytes =
                fs::read(&path).map_err(|e| format!("failed to read `{}`: {e}", path.display()))?;
            if fnv1a64_hex(&bytes) == *hash {
                journal.retire(&path)?;
            }
        }
        Ok(())
    }
}
