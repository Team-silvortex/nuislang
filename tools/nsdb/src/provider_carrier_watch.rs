//! Test-only witness for the lifetime of the open file description, not an fd number.
use std::{
    cell::RefCell,
    fs::{File, TryLockError},
    path::Path,
};

#[cfg(feature = "carrier-probes")]
#[path = "provider_carrier_host_probe.rs"]
mod host;
#[cfg(feature = "carrier-probes")]
pub(crate) use host::{
    change_if_armed, discard_close_reply, record_close_exit, record_close_send,
    record_host_retirement, record_packet_mismatch,
};
#[cfg(feature = "carrier-probes")]
pub use host::{
    change_next_received_output, change_next_received_output_and_lose_close,
    take_host_output_rejection, HostOutputRejectionProbe,
};

thread_local! {
    static WATCH: RefCell<Option<Vec<File>>> = const { RefCell::new(None) };
}

#[cfg(feature = "carrier-probes")]
thread_local! {
    static METAL_FAULT: std::cell::Cell<Option<MetalProbeFault>> = const { std::cell::Cell::new(None) };
    static EXIT: RefCell<Option<WorkerExitProbe>> = const { RefCell::new(None) };
    static WORKER_DISPATCHES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

// Count actual sends, not the application requests that may fail preflight.
#[cfg(feature = "carrier-probes")]
pub(crate) fn record_worker_dispatch() {
    if WATCH.with_borrow(Option::is_some) {
        WORKER_DISPATCHES.set(WORKER_DISPATCHES.get() + 1);
    }
}

#[cfg(feature = "carrier-probes")]
pub fn worker_dispatch_count() -> Option<usize> {
    WATCH
        .with_borrow(Option::is_some)
        .then(|| WORKER_DISPATCHES.get())
}

#[cfg(feature = "carrier-probes")]
pub struct WorkerExitProbe {
    pub stage: String,
    pub status: i32,
    pub exit_code: Option<i32>,
    pub diagnostic: Vec<u8>,
}

#[cfg(feature = "carrier-probes")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MetalProbeFault {
    MissingEntry,
    OutputSeal,
    SealedPixel,
}

#[cfg(feature = "carrier-probes")]
fn arm_metal_fault(fault: MetalProbeFault) -> Result<(), String> {
    if !WATCH.with_borrow(Option::is_some) || METAL_FAULT.get().is_some() || host::pending() {
        return Err("missing or already armed carrier probe".into());
    }
    METAL_FAULT.set(Some(fault));
    Ok(())
}

#[cfg(feature = "carrier-probes")]
pub fn fail_next_metal_entry() -> Result<(), String> {
    arm_metal_fault(MetalProbeFault::MissingEntry)
}

#[cfg(feature = "carrier-probes")]
pub fn fail_next_metal_output_seal() -> Result<(), String> {
    arm_metal_fault(MetalProbeFault::OutputSeal)
}

#[cfg(feature = "carrier-probes")]
pub fn change_next_metal_sealed_pixel() -> Result<(), String> {
    arm_metal_fault(MetalProbeFault::SealedPixel)
}

#[cfg(all(feature = "carrier-probes", target_os = "macos"))]
pub(crate) fn take_metal_fault() -> Option<MetalProbeFault> {
    METAL_FAULT.take()
}

#[cfg(feature = "carrier-probes")]
pub(crate) fn record_worker_exit(
    stage: &str,
    status: i32,
    exit: std::process::ExitStatus,
    child: &mut std::process::Child,
) {
    use std::{io::Read, os::fd::AsRawFd};
    if !WATCH.with_borrow(Option::is_some) {
        return;
    }
    // A bounded snapshot of this reaped worker's own pipe. Never block on
    // another inheritor or forward adapter diagnostics over the runtime IPC.
    let mut diagnostic = Vec::new();
    if let Some(stderr) = child.stderr.take() {
        let fd = stderr.as_raw_fd();
        let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
        if flags >= 0 && unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) } == 0 {
            let _ = stderr.take(4096).read_to_end(&mut diagnostic);
        }
    }
    let previous = EXIT.replace(Some(WorkerExitProbe {
        stage: stage.to_owned(),
        status,
        exit_code: exit.code(),
        diagnostic,
    }));
    assert!(previous.is_none(), "multiple worker exits before one reply");
}

#[cfg(feature = "carrier-probes")]
pub fn take_worker_exit() -> Option<WorkerExitProbe> {
    EXIT.take()
}

pub(super) fn observe(file: &File, path: &Path) -> std::io::Result<()> {
    WATCH.with_borrow_mut(|watch| {
        if let Some(watch) = watch {
            // A second open, not try_clone: SCM_RIGHTS and dup share the original
            // lock until the last reference (including a queued message) goes away.
            let witness = File::options().read(true).write(true).open(path)?;
            file.try_lock()?;
            if !matches!(witness.try_lock(), Err(TryLockError::WouldBlock)) {
                return Err(std::io::Error::other("carrier lock was not observable"));
            }
            watch.push(witness);
        }
        Ok(())
    })
}

pub(crate) fn during<T>(prepare: impl FnOnce() -> T) -> (T, Vec<File>) {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            WATCH.take();
            #[cfg(feature = "carrier-probes")]
            {
                METAL_FAULT.take();
                EXIT.take();
                WORKER_DISPATCHES.take();
                host::reset();
            }
        }
    }
    WATCH.with_borrow_mut(|slot| {
        assert!(slot.is_none());
        *slot = Some(Vec::new());
    });
    let _reset = Reset;
    (prepare(), WATCH.take().unwrap())
}

#[cfg(feature = "carrier-probes")]
pub fn with_carrier_probe<T>(run: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    let (result, pending) = during(|| {
        let result = run();
        if METAL_FAULT.get().is_some() || EXIT.with_borrow(Option::is_some) || host::pending() {
            return Err("unconsumed adapter probe at end of provider session".into());
        }
        result
    });
    if !pending.is_empty() {
        return Err("carrier observation missing at the end of the provider session".into());
    }
    result
}

/// Inspect only the single-frame carriers created since the previous reply
/// on this thread. Never wait for an outstanding owner to disappear.
#[cfg(feature = "carrier-probes")]
pub fn take_carrier_releases() -> Result<Option<Vec<(usize, u64)>>, String> {
    use std::os::unix::fs::FileExt;
    let Some(files) = WATCH.with_borrow_mut(|watch| watch.as_mut().map(std::mem::take)) else {
        return Ok(None);
    };
    let mut frames = Vec::new();
    for file in files {
        file.try_lock()
            .map_err(|e| format!("carrier still held at reply: {e}"))?;
        let len = file.metadata().map_err(|e| e.to_string())?.len() as usize;
        let hash = super::hash_file_prefix(&file, len)?;
        let carrier = super::InheritedFdCarrier::from_received_single_frame(file, len, hash)?;
        let layout = &carrier.frame_layouts[0];
        let mut bytes = vec![0; layout.byte_len];
        carrier
            .file
            .read_exact_at(&mut bytes, layout.offset as u64)
            .map_err(|e| e.to_string())?;
        frames.push((bytes.len(), super::fnv1a64(&bytes)));
    }
    Ok(Some(frames))
}

#[cfg(test)]
pub(crate) fn assert_held(witness: &File) {
    assert!(matches!(witness.try_lock(), Err(TryLockError::WouldBlock)));
}

#[cfg(test)]
pub(crate) fn assert_released(witness: File) {
    witness
        .try_lock()
        .expect("a carrier reference is still live");
}
