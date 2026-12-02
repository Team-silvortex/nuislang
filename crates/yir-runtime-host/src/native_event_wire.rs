//! Bounds shared by the strict process writer and the host reader.
use std::io;
use yir_core::provider_runtime_ipc::{MAX_DISPATCHES, MAX_PAYLOAD_BYTES, MAX_REPLAY_BYTES};

pub const PROTOCOL: &str = "nuis-event-v1";
pub(crate) const MAX_EVENTS: usize = 64;
// Includes the terminating newline.
pub(crate) const MAX_REPLY_LINE: usize = 128 * 1024;

pub(crate) fn admit_frame(
    width: usize,
    height: usize,
    len: usize,
    count: usize,
    pending: usize,
) -> io::Result<usize> {
    if len == 0 || width.checked_mul(height).and_then(|n| n.checked_mul(4)) != Some(len) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "native RGBA8 extent/length mismatch",
        ));
    }
    if count >= MAX_DISPATCHES || len > MAX_PAYLOAD_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "native reply frame limit exceeded",
        ));
    }
    pending
        .checked_add(len)
        .filter(|&n| n <= MAX_REPLAY_BYTES)
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "native reply pixel budget exceeded",
            )
        })
}
