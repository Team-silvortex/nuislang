use super::*;
use std::{
    io::ErrorKind,
    os::unix::net::{UnixListener, UnixStream},
};

pub(super) fn accept_peer(listener: &UnixListener) -> UnixStream {
    let deadline = Instant::now() + Duration::from_secs(90);
    let conn = loop {
        match listener.accept() {
            Ok((stream, _)) => break stream,
            Err(e) if e.kind() == ErrorKind::WouldBlock && Instant::now() < deadline => {
                thread::sleep(Duration::from_millis(10));
            }
            Err(e) => panic!("provider accept: {e}"),
        }
    };
    conn.set_nonblocking(false).unwrap();
    let timeout = Some(Duration::from_secs(90));
    conn.set_read_timeout(timeout).unwrap();
    conn.set_write_timeout(timeout).unwrap();
    conn
}

pub(super) fn accepted_states(log: &str) -> Vec<&str> {
    log.lines()
        .filter_map(|l| l.strip_prefix("nuis: native_session_state=event:"))
        .collect()
}

pub(super) fn assert_only_first_frame(log: &str, state: &str) {
    assert!(
        !log.contains("native_session_completed=") && !log.contains("native_session_state=close:"),
        "{log}"
    );
    assert_eq!(accepted_states(log), [state], "{log}");
    assert_eq!(
        log.matches("native_session_draw_event=").count(),
        1,
        "{log}"
    );
    assert_eq!(
        log.matches("native_session_present_event=").count(),
        1,
        "{log}"
    );
    assert_eq!(
        log.lines()
            .filter(
                |l| l.contains("native_session_data_event=effect data.input_pipe")
                    && l.contains("base=frame[")
            )
            .count(),
        1,
        "{log}"
    );
    let hash = yir_core::provider_runtime_ipc::hash_bytes(&expected_frame(0));
    assert_eq!(
        log.lines()
            .filter_map(|l| l.strip_prefix("nuis: native_session_frame="))
            .collect::<Vec<_>>(),
        [format!("160x120;rgba8_fnv1a64={hash};bytes=76800")],
        "{log}"
    );
}
