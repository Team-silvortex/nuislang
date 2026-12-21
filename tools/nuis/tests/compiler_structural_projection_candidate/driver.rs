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
    project: PathBuf,
    pub(super) image: PathBuf,
    pub(super) output: PathBuf,
}

impl Driver {
    pub(super) fn new() -> Self {
        Self::freeze(
            Path::new(env!("CARGO_BIN_EXE_nuis")),
            Path::new("../../examples/projects/tooling/bootstrap_structural_projection_candidate"),
        )
    }

    fn freeze(source: &Path, project: &Path) -> Self {
        let root = scratch();
        let driver = Self {
            project: root.join(project.file_name().unwrap()),
            image: root.join(format!("nuis{}", std::env::consts::EXE_SUFFIX)),
            output: root.join("output"),
            root,
        };
        fs::copy(source, &driver.image).expect("freeze stage0 driver");
        fs::create_dir(&driver.output).expect("create empty candidate output");
        // Caches follow the input project. Do not read or populate the checkout's .nuis.
        fs::create_dir(&driver.project).expect("create isolated candidate project");
        for name in ["nuis.toml", "main.ns", "fresh_source.ns"] {
            fs::copy(project.join(name), driver.project.join(name)).expect("stage candidate input");
        }
        driver
    }

    pub(super) fn project(&self) -> &str {
        self.project.to_str().expect("UTF-8 candidate fixture path")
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
    let project = target.join("project");
    fs::create_dir_all(project.join(".nuis/cache")).unwrap();
    fs::write(project.join(".nuis/cache/keep"), "original").unwrap();
    for name in ["nuis.toml", "main.ns", "fresh_source.ns"] {
        fs::write(project.join(name), name).unwrap();
    }
    let driver = Driver::freeze(&source, &project);
    let root = driver.root.clone();
    fs::write(&source, b"later").unwrap();
    fs::write(project.join("fresh_source.ns"), "later").unwrap();
    assert_eq!(driver.command().get_program(), driver.image.as_os_str());
    assert_eq!(fs::read(&driver.image).unwrap(), b"first");
    assert_eq!(
        fs::read(driver.project.join("fresh_source.ns")).unwrap(),
        b"fresh_source.ns"
    );
    assert!(!driver.project.join(".nuis").exists());
    fs::create_dir_all(driver.project.join(".nuis/cache/compile")).unwrap();
    assert!(fs::read_dir(&driver.output).unwrap().next().is_none());
    drop(driver);
    assert!(!root.exists());
    assert_eq!(fs::read(&source).unwrap(), b"later");
    assert_eq!(
        fs::read(project.join(".nuis/cache/keep")).unwrap(),
        b"original"
    );
    fs::remove_dir_all(target).unwrap();
}
