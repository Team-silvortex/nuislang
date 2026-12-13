use super::{
    RuntimeResultRecord, MAX_DISPATCHES, PAYLOAD_PREFIX, PAYLOAD_SUFFIX,
    PROVIDER_RUNTIME_RESULT_STREAM_FILE_NAME as STREAM,
};
use nuis_artifact::{preflight_artifact_tree, ArtifactPublication};
use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};

const STAGE: &str = ".nuis-provider-stage";

/// A single writer owns this directory until both staging and replacement end.
/// Never adopt or clean up a directory left by another writer.
struct Staging(PathBuf);

impl Staging {
    fn begin(root: &Path) -> Result<Self, String> {
        ArtifactPublication::ensure_available(root)?;
        let path = root.join(STAGE);
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(&path).map_err(|e| {
            format!(
                "cannot reserve provider staging directory `{}`: {e}",
                path.display()
            )
        })?;
        Ok(Self(path))
    }

    fn write(&self, name: &str, bytes: &[u8]) -> io::Result<()> {
        if Path::new(name).file_name() != Some(name.as_ref()) {
            return Err(io::Error::other("expected a provider file name"));
        }
        let path = self.0.join(name);
        let mut file = File::create_new(&path)?;
        #[cfg(any(test, feature = "carrier-probes"))]
        if name.starts_with("nuis.nsdb.provider-output.") {
            if let Some(WriteFault::PartialReceipt(inspect)) = WRITE_FAULT.get() {
                WRITE_FAULT.take();
                file.write_all(&bytes[..bytes.len() / 2])?;
                file.sync_all()?;
                inspect(&path, bytes.len())?;
                return Err(io::Error::other("injected partial provider receipt write"));
            }
        }
        file.write_all(bytes)?;
        file.sync_all()
    }
}

impl Drop for Staging {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.0) {
            eprintln!(
                "cannot clean provider stage `{}`: {error}",
                self.0.display()
            );
        }
    }
}

pub(super) fn publish(
    root: &Path,
    records: &[RuntimeResultRecord<'_>],
    manifest: &str,
    receipts: &[(String, String)],
) -> Result<(), String> {
    let stage = Staging::begin(root)?;
    let write = |name: &str, bytes: &[u8]| {
        stage
            .write(name, bytes)
            .map_err(|e| format!("failed to stage `{name}`: {e}"))
    };
    for record in records {
        write(&record.payload_path, &record.result.payload)?;
    }
    write(STREAM, manifest.as_bytes())?;
    for (name, content) in receipts {
        write(name, content.as_bytes())?;
    }

    // No live path changes until every write succeeds. Install the manifest
    // last; the journal also restores retired tail frames on a later error.
    let plan = preflight_artifact_tree(&stage.0, root).map_err(|e| e.to_string())?;
    let install = |name: &str| {
        fs::rename(stage.0.join(name), root.join(name))
            .map_err(|e| format!("failed to install provider result `{name}`: {e}"))
    };
    plan.publish(|journal| {
        for record in records {
            install(&record.payload_path)?;
        }
        for (name, _) in receipts {
            install(name)?;
        }
        // Do not mutate the directory while enumerating a shorter replacement.
        let mut stale = Vec::new();
        for entry in fs::read_dir(root).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            let name = entry.file_name();
            let Some(index) = name
                .to_str()
                .and_then(|s| s.strip_prefix(PAYLOAD_PREFIX))
                .and_then(|s| s.strip_suffix(PAYLOAD_SUFFIX))
                .filter(|s| s.len() == 4 && s.bytes().all(|b| b.is_ascii_digit()))
                .and_then(|s| s.parse::<usize>().ok())
            else {
                continue;
            };
            if (records.len()..MAX_DISPATCHES).contains(&index) {
                stale.push(entry.path());
            }
        }
        stale.sort();
        for path in stale {
            journal.retire(&path)?;
        }
        #[cfg(any(test, feature = "carrier-probes"))]
        if let Some(WriteFault::BeforeStream(inspect)) = WRITE_FAULT.take() {
            let stream = stage.0.join(STREAM);
            inspect(&stream).map_err(|e| format!("cannot inspect pending stream: {e}"))?;
            // Exercise the real final rename error, not a synthetic IPC rejection.
            fs::rename(stream, stage.0.join("withheld-stream"))
                .map_err(|e| format!("cannot withhold staged stream: {e}"))?;
        }
        install(STREAM)
    })
}

#[cfg(any(test, feature = "carrier-probes"))]
#[derive(Clone, Copy)]
enum WriteFault {
    PartialReceipt(fn(&Path, usize) -> io::Result<()>),
    BeforeStream(fn(&Path) -> io::Result<()>),
}

#[cfg(any(test, feature = "carrier-probes"))]
thread_local! {
    static WRITE_FAULT: std::cell::Cell<Option<WriteFault>> = const { std::cell::Cell::new(None) };
}

/// Only the probe build can arm a one-shot write fault on its serving thread.
#[cfg(any(test, feature = "carrier-probes"))]
fn with_write_fault<T>(fault: WriteFault, run: impl FnOnce() -> T) -> T {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            WRITE_FAULT.take();
        }
    }
    assert!(WRITE_FAULT.get().is_none());
    WRITE_FAULT.set(Some(fault));
    let _reset = Reset;
    run()
}

#[cfg(any(test, feature = "carrier-probes"))]
pub fn with_partial_provider_receipt<T>(
    inspect: fn(&Path, usize) -> io::Result<()>,
    run: impl FnOnce() -> T,
) -> T {
    with_write_fault(WriteFault::PartialReceipt(inspect), run)
}

#[cfg(any(test, feature = "carrier-probes"))]
pub fn with_provider_stream_install_failure<T>(
    inspect: fn(&Path) -> io::Result<()>,
    run: impl FnOnce() -> T,
) -> T {
    with_write_fault(WriteFault::BeforeStream(inspect), run)
}
