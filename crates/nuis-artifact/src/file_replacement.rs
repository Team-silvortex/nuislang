use std::{
    fs, io,
    path::{Path, PathBuf},
};

use super::validate_target;

pub(super) const JOURNAL_DIR: &str = ".nuis-rollback";

/// Only the incoming inventory is reserved. Never sweep the install directory.
#[derive(Debug, Default)]
pub struct ArtifactPublication {
    destination: Option<PathBuf>,
    pub(super) files: Vec<PathBuf>,
    pub(super) missing_dirs: Vec<PathBuf>,
}

impl ArtifactPublication {
    /// An interrupted replacement may have moved the build manifest itself.
    /// Do not treat that destination as a fresh install.
    pub fn ensure_available(root: &Path) -> Result<(), String> {
        let backup = root.join(JOURNAL_DIR);
        match backup.symlink_metadata() {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("cannot inspect `{}`: {e}", backup.display())),
            Ok(_) => Err(format!(
                "installation has a pending rollback directory: `{}`",
                backup.display()
            )),
        }
    }

    pub(super) fn replacement(destination: &Path) -> Self {
        Self {
            destination: Some(destination.to_owned()),
            ..Self::default()
        }
    }

    /// The caller writes the preflighted inventory, then verifies it before
    /// returning success. An empty plan keeps the fresh-install path unchanged.
    pub fn publish<T>(
        self,
        write: impl FnOnce(&mut PublicationJournal) -> Result<T, String>,
    ) -> Result<T, String> {
        let Some(root) = self.destination else {
            return write(&mut PublicationJournal::default());
        };
        let mut journal = PublicationJournal::begin(&root)?;
        for path in self.files {
            let relative = path.strip_prefix(&root).expect("preflighted child");
            if let Err(error) = journal.reserve(&path, relative) {
                return Err(journal.abort(error));
            }
        }
        journal.missing_dirs = self.missing_dirs;
        match write(&mut journal) {
            Ok(value) => {
                journal.commit();
                Ok(value)
            }
            Err(error) => Err(journal.abort(error)),
        }
    }
}

/// Renaming, rather than linking or copying, preserves the old inode even
/// when a writer truncates a file in place. There is no crash recovery here.
#[derive(Default)]
pub struct PublicationJournal {
    backup: Option<PathBuf>,
    entries: Vec<(PathBuf, Option<PathBuf>)>,
    missing_dirs: Vec<PathBuf>,
}

impl PublicationJournal {
    fn begin(root: &Path) -> Result<Self, String> {
        let backup = root.join(JOURNAL_DIR);
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(&backup).map_err(|e| {
            format!(
                "cannot reserve rollback directory `{}`: {e}",
                backup.display()
            )
        })?;
        Ok(Self {
            backup: Some(backup),
            entries: Vec::new(),
            missing_dirs: Vec::new(),
        })
    }

    fn reserve(&mut self, path: &Path, relative: &Path) -> Result<(), String> {
        validate_target(path).map_err(|e| e.to_string())?;
        let backup = self.backup.as_ref().expect("active journal").join(relative);
        if backup.try_exists().map_err(|e| e.to_string())? {
            return Err(format!("duplicate publication target `{}`", path.display()));
        }
        let parent = backup.parent().expect("backup child");
        fs::create_dir_all(parent)
            .map_err(|e| format!("cannot prepare `{}`: {e}", parent.display()))?;
        let saved = match fs::rename(path, &backup) {
            Ok(()) => Some(backup),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(format!("cannot preserve `{}`: {e}", path.display())),
        };
        self.entries.push((path.to_owned(), saved));
        Ok(())
    }

    pub fn is_replacement(&self) -> bool {
        self.backup.is_some()
    }

    /// Retire a verified, superseded direct child only on commit.
    pub fn retire(&mut self, path: &Path) -> Result<(), String> {
        if self.is_replacement() {
            let name = path.file_name().ok_or("missing retired file name")?;
            self.reserve(path, Path::new(name))?;
            // Missing files also reserve a journal entry. Only a completed move
            // may satisfy the late-failure probe, never an absent original.
            #[cfg(debug_assertions)]
            if std::env::var_os("NUIS_TEST_FAIL_AFTER_RETIRE").as_deref() == Some(path.as_os_str())
            {
                let moved =
                    matches!(self.entries.last(), Some((_, Some(saved))) if saved.is_file());
                let absent = matches!(path.symlink_metadata(), Err(e) if e.kind() == io::ErrorKind::NotFound);
                if moved && absent {
                    return Err(format!(
                        "injected upgrade failure after retiring `{}`",
                        path.display()
                    ));
                }
                return Err(format!(
                    "expected retirement did not move `{}`",
                    path.display()
                ));
            }
            Ok(())
        } else {
            fs::remove_file(path).map_err(|e| format!("failed to retire `{}`: {e}", path.display()))
        }
    }

    fn commit(&mut self) {
        if let Some(backup) = self.backup.take() {
            if let Err(e) = fs::remove_dir_all(&backup) {
                eprintln!(
                    "cannot clean committed rollback directory `{}`: {e}",
                    backup.display()
                );
            }
        }
    }

    fn abort(&mut self, error: String) -> String {
        let Some(backup) = self.backup.take() else {
            return error;
        };
        let mut failures = Vec::new();
        for (path, original) in self.entries.iter().rev() {
            let result = match original {
                Some(saved) => fs::rename(saved, path),
                None => remove_if_present(fs::remove_file(path)),
            };
            if let Err(e) = result {
                failures.push(format!("`{}`: {e}", path.display()));
            }
        }
        for path in self.missing_dirs.iter().rev() {
            if let Err(e) = remove_if_present(fs::remove_dir(path)) {
                failures.push(format!("`{}`: {e}", path.display()));
            }
        }
        if failures.is_empty() {
            if let Err(e) = fs::remove_dir_all(&backup) {
                failures.push(e.to_string());
            }
        }
        if failures.is_empty() {
            error
        } else {
            format!(
                "{error}; rollback incomplete, retained `{}`: {}",
                backup.display(),
                failures.join("; ")
            )
        }
    }
}

fn remove_if_present(result: io::Result<()>) -> io::Result<()> {
    match result {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

impl Drop for PublicationJournal {
    fn drop(&mut self) {
        if self.is_replacement() {
            let _ = self.abort("publication interrupted".into());
        }
    }
}
