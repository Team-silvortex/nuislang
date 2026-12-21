use std::{
    fs,
    ops::Deref,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

/// A command can own a copy of the path, but the fixture stays with the test.
#[must_use]
pub(crate) struct TestDir(PathBuf);

pub(crate) fn temp_dir(label: &str) -> TestDir {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    assert!(!label.contains(['/', '\\']));
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let sequence = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "nuisc_{label}_{}_{nonce}_{sequence}",
        std::process::id()
    ));
    fs::create_dir(&dir).expect("create a new compiler test directory");
    TestDir(dir)
}

impl Deref for TestDir {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl AsRef<Path> for TestDir {
    fn as_ref(&self) -> &Path {
        self
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.0) {
            if error.kind() != std::io::ErrorKind::NotFound {
                eprintln!("cannot remove fixture {}: {error}", self.0.display());
            }
        }
    }
}
