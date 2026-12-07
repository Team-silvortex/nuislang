use std::{
    ffi::{c_char, CStr},
    fs::{self, OpenOptions},
    io::Write,
    path::Path,
    slice,
};

pub const FRAME_EXPORT_CONTRACT: &str = "nuis-embedded-yir-frame-export-v1";

pub fn export_module_frame(source: &str, output: &Path) -> Result<(), String> {
    let live = std::env::var_os(crate::PROVIDER_DISPATCH_SOCKET_ENV).is_some();
    let replay = std::env::var_os(crate::PROVIDER_RESULT_STREAM_ENV).is_some();
    if live == replay {
        return Err("frame export requires exactly one registered provider IPC or replay source; reference rendering is not a device execution substitute".to_owned());
    }
    if live && !cfg!(unix) {
        return Err("frame export requires a registered IPC transport on this host".to_owned());
    }
    write_new_frame(output, || crate::render_module_to_ppm_bytes(source, 1))
}

pub(crate) fn require_new_frame_path(output: &Path) -> Result<(), String> {
    if output.as_os_str().is_empty() {
        return Err("frame output path must not be empty".to_owned());
    }
    match fs::symlink_metadata(output) {
        Ok(_) => Err(format!(
            "frame output `{}` already exists",
            output.display()
        )),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("cannot inspect frame output: {error}")),
    }
}

pub(crate) fn write_new_frame(
    output: &Path,
    render: impl FnOnce() -> Result<Vec<u8>, String>,
) -> Result<(), String> {
    require_new_frame_path(output)?;
    // Rendering may execute a lifecycle and fail or terminate. Create no output
    // until the caller has produced complete, validated bytes.
    let bytes = render()?;
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(output)
        .map_err(|error| format!("cannot create frame output `{}`: {error}", output.display()))?;
    let result = file
        .write_all(&bytes)
        .and_then(|_| file.flush())
        .map_err(|error| {
            format!(
                "failed to write frame output `{}`: {error}",
                output.display()
            )
        });
    drop(file);
    if result.is_err() {
        // Only remove a file exclusively created by this invocation.
        let _ = fs::remove_file(output);
    }
    result
}

pub(crate) fn write_presented_rgba8_ppm(
    output: &Path,
    width: usize,
    height: usize,
    rgba: &[u8],
) -> Result<(), String> {
    crate::native_event_wire::admit_frame(width, height, rgba.len(), 0, 0)
        .map_err(|e| e.to_string())?;
    write_new_frame(output, || {
        let mut ppm = format!("P6\n{width} {height}\n255\n").into_bytes();
        ppm.reserve_exact(rgba.len() / 4 * 3);
        for pixel in rgba.chunks_exact(4) {
            ppm.extend_from_slice(&pixel[..3]);
        }
        Ok(ppm)
    })
}

/// Write a snapshot supplied by a presentation sink, without running a module.
///
/// # Safety
/// `rgba` must be readable for `len` bytes and `output_path` must point to a
/// NUL-terminated UTF-8 string for the duration of this call.
#[no_mangle]
pub unsafe extern "C" fn nuis_save_presented_rgba8_ppm(
    width: usize,
    height: usize,
    rgba: *const u8,
    len: usize,
    output_path: *const c_char,
) -> i32 {
    if rgba.is_null()
        || output_path.is_null()
        || crate::native_event_wire::admit_frame(width, height, len, 0, 0).is_err()
    {
        return 1;
    }
    let Ok(output) = unsafe { CStr::from_ptr(output_path) }.to_str() else {
        return 2;
    };
    let result = write_presented_rgba8_ppm(Path::new(output), width, height, unsafe {
        slice::from_raw_parts(rgba, len)
    });
    if let Err(error) = result {
        eprintln!("nuis presented frame: {error}");
        return 3;
    }
    0
}

/// Export the last presented frame after one complete embedded YIR lifecycle.
///
/// # Safety
/// `source_ptr` must reference `source_len` readable bytes. `output_path` must
/// reference a readable, NUL-terminated UTF-8 path for the duration of this call.
#[no_mangle]
pub unsafe extern "C" fn nuis_export_embedded_yir_ppm(
    source_ptr: *const u8,
    source_len: usize,
    output_path: *const c_char,
) -> i32 {
    if source_ptr.is_null() || output_path.is_null() || source_len > isize::MAX as usize {
        return 1;
    }
    let source = unsafe { slice::from_raw_parts(source_ptr, source_len) };
    let output = unsafe { CStr::from_ptr(output_path) };
    let (Ok(source), Ok(output)) = (std::str::from_utf8(source), output.to_str()) else {
        return 2;
    };
    match export_module_frame(source, Path::new(output)) {
        Ok(()) => {
            println!("frame_export_contract: {FRAME_EXPORT_CONTRACT}");
            println!("frame_export_execution: embedded-yir-lifecycle");
            0
        }
        Err(error) => {
            eprintln!("nuis frame export: {error}");
            3
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn output_path() -> std::path::PathBuf {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        std::env::temp_dir().join(format!(
            "nuis-frame-export-{}-{}-\u{56fe}\u{50cf}.ppm",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ))
    }

    #[test]
    fn writes_utf8_path_and_refuses_to_clobber_before_rendering() {
        let output = output_path();
        let ppm = b"P6\n1 1\n255\n\x01\x02\x03";
        write_new_frame(&output, || Ok(ppm.to_vec())).unwrap();
        assert!(write_new_frame(&output, || panic!("must not execute twice")).is_err());
        assert_eq!(fs::read(&output).unwrap(), ppm);
        fs::remove_file(output).unwrap();
    }

    #[test]
    fn presented_ppm_validates_extent_skips_alpha_and_preserves_existing_file() {
        let output = output_path();
        let path = std::ffi::CString::new(output.to_str().unwrap()).unwrap();
        let save = |w, h, pixels: &[u8]| unsafe {
            nuis_save_presented_rgba8_ppm(w, h, pixels.as_ptr(), pixels.len(), path.as_ptr())
        };
        assert_eq!(save(0, 1, &[]), 1);
        assert_eq!(save(usize::MAX, 2, &[0; 8]), 1);
        assert_eq!(save(1, 2, &[0; 4]), 1);
        assert!(!output.exists());
        assert_eq!(save(1, 2, &[1, 2, 3, 0, 4, 5, 6, 128]), 0);
        assert_eq!(save(1, 1, &[0; 4]), 3);
        assert_eq!(
            fs::read(&output).unwrap(),
            b"P6\n1 2\n255\n\x01\x02\x03\x04\x05\x06"
        );
        fs::remove_file(output).unwrap();
    }

    #[test]
    fn failed_lifecycle_leaves_no_partial_frame() {
        let output = output_path();
        assert_eq!(
            write_new_frame(&output, || Err("dispatch failed".to_owned())).unwrap_err(),
            "dispatch failed"
        );
        assert!(!output.exists());
    }

    #[test]
    fn output_created_during_render_is_preserved() {
        let output = output_path();
        let result = write_new_frame(&output, || {
            assert!(
                !output.exists(),
                "no output may precede lifecycle completion"
            );
            fs::write(&output, b"another writer").unwrap();
            Ok(b"frame bytes".to_vec())
        });
        assert!(result.is_err());
        assert_eq!(fs::read(&output).unwrap(), b"another writer");
        fs::remove_file(output).unwrap();
    }

    #[test]
    fn ffi_rejects_null_and_invalid_utf8() {
        unsafe {
            assert_eq!(
                nuis_export_embedded_yir_ppm(std::ptr::null(), 0, c"x".as_ptr()),
                1
            );
            assert_eq!(
                nuis_export_embedded_yir_ppm(b"x".as_ptr(), 1, std::ptr::null()),
                1
            );
            assert_eq!(
                nuis_export_embedded_yir_ppm([0xff].as_ptr(), 1, c"x".as_ptr()),
                2
            );
        }
    }
}
