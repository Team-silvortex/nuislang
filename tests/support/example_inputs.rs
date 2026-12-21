use std::{fs, path::Path};

/// The compile cache belongs to the input, not the build output. The caller
/// owns the temporary directory and can build it again to test a cache hit.
pub(crate) fn stage_example<T: AsRef<Path>>(example: &str, create: impl FnOnce(&str) -> T) -> T {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/projects")
        .join(example);
    let root = create(source.file_name().unwrap().to_str().unwrap());
    copy_inputs(&source, root.as_ref());
    root
}

pub(crate) fn copy_inputs(source: &Path, destination: &Path) {
    for entry in fs::read_dir(source).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if entry.file_type().unwrap().is_file()
            && matches!(
                path.extension().and_then(|s| s.to_str()),
                Some("ns" | "toml")
            )
        {
            fs::copy(&path, destination.join(entry.file_name()))
                .unwrap_or_else(|error| panic!("stage {}: {error}", path.display()));
        }
    }
    assert!(
        destination.join("nuis.toml").is_file(),
        "{}",
        source.display()
    );
}
