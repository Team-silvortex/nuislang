use std::{fs::OpenOptions, io::Read, path::Path};
use yir_core::session_input_bytes::MAX_BYTES;

/// Snapshot a bounded regular file into an immutable synchronous session input.
pub fn snapshot(path: &Path) -> Result<Box<[u8]>, String> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NONBLOCK);
    }
    let file = options
        .open(path)
        .map_err(|e| format!("cannot open session input: {e}"))?;
    let meta = file.metadata().map_err(|e| e.to_string())?;
    if !meta.is_file() || meta.len() > MAX_BYTES as u64 {
        return Err("session input must be a bounded regular file".into());
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    file.take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > MAX_BYTES {
        return Err("session input exceeds its byte limit".into());
    }
    Ok(bytes.into_boxed_slice())
}

#[no_mangle]
pub extern "C" fn nuis_session_input_byte_v1(offset: i64) -> i64 {
    yir_core::session_input_bytes::at(offset)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn snapshot_is_bounded_and_independent_of_later_file_edits() {
        let dir =
            std::env::temp_dir().join(format!("nuis-session-byte-snapshot-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("input");
        assert!(snapshot(&dir).is_err());
        fs::write(&path, [0, 128, 255]).unwrap();
        let bytes = snapshot(&path).unwrap();
        fs::write(&path, [7]).unwrap();
        yir_core::session_input_bytes::scoped(Some(bytes), || {
            assert_eq!(
                [
                    nuis_session_input_byte_v1(0),
                    nuis_session_input_byte_v1(2),
                    nuis_session_input_byte_v1(3)
                ],
                [0, 255, -1]
            );
        })
        .unwrap();
        let file = fs::OpenOptions::new().write(true).open(&path).unwrap();
        file.set_len(MAX_BYTES as u64).unwrap();
        assert_eq!(snapshot(&path).unwrap().len(), MAX_BYTES);
        file.set_len(MAX_BYTES as u64 + 1).unwrap();
        assert!(snapshot(&path).is_err());
        drop(file);
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
