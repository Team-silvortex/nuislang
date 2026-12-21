use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

/// The stage0 record binds the actual driver bytes. Cargo may replace the
/// target binary between two invocations, even during a single test.
pub(super) struct Driver {
    root: PathBuf,
    pub(super) image: PathBuf,
    pub(super) output: PathBuf,
}

impl Driver {
    pub(super) fn new() -> Self {
        Self::freeze(Path::new(env!("CARGO_BIN_EXE_nuis")))
    }

    fn freeze(source: &Path) -> Self {
        let root = scratch();
        let driver = Self {
            image: root.join(format!("nuis{}", std::env::consts::EXE_SUFFIX)),
            output: root.join("output"),
            root,
        };
        fs::copy(source, &driver.image).expect("freeze stage0 driver");
        fs::create_dir(&driver.output).expect("create empty candidate output");
        driver
    }

    pub(super) fn command(&self) -> Command {
        Command::new(&self.image)
    }

    pub(super) fn run(&self, args: &[&str]) -> Output {
        self.command()
            .args(args)
            .output()
            .unwrap_or_else(|error| panic!("failed to run nuis {args:?}: {error}"))
    }
}

fn scratch() -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "nuis_projection_candidate_{}_{nonce}",
        std::process::id()
    ));
    fs::create_dir(&root).expect("create private candidate test directory");
    root
}

impl Drop for Driver {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.root) {
            eprintln!(
                "failed to clear test directory {}: {error}",
                self.root.display()
            );
        }
    }
}

#[test]
fn driver_identity_survives_same_size_rebuild() {
    let target = scratch();
    let source = target.join("nuis");
    fs::write(&source, b"first").unwrap();
    let driver = Driver::freeze(&source);
    let root = driver.root.clone();
    fs::write(&source, b"later").unwrap();
    assert_eq!(driver.command().get_program(), driver.image.as_os_str());
    assert_eq!(fs::read(&driver.image).unwrap(), b"first");
    assert!(fs::read_dir(&driver.output).unwrap().next().is_none());
    drop(driver);
    assert!(!root.exists());
    assert_eq!(fs::read(&source).unwrap(), b"later");
    fs::remove_dir_all(target).unwrap();
}
