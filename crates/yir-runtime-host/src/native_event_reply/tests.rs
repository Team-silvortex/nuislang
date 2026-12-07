use super::*;
use std::io::{BufReader, Cursor, ErrorKind};
use yir_core::provider_runtime_ipc::{MAX_DISPATCHES, MAX_REPLAY_BYTES};

const OPEN: &[u8] = b"nuis-event-v1\topen\t0\t0\tS{n: 0}\n";
const PIXELS: &[u8] = b"nuis-event-v1\tframe\t1\t1\t1\t4\n\0\xff\n\t";
const EVENT: &[u8] = b"nuis-event-v1\tevent\t1\t1\tS{n: 1}\n";
const CLOSE: &[u8] = b"nuis-event-v1\tclose\t2\t0\tS{n: 1}\n";

fn reader(parts: &[&[u8]]) -> NativeEventReplyReader<BufReader<Cursor<Vec<u8>>>> {
    // Split headers and pixel payloads across reads, including protocol-like bytes.
    NativeEventReplyReader::new(BufReader::with_capacity(3, Cursor::new(parts.concat())))
}

#[test]
fn ack_moves_all_frames_in_order_and_leaves_trailer_to_caller() {
    let mut r = reader(&[
        b"launcher\n",
        OPEN,
        PIXELS,
        b"nuis-event-v1\tframe\t1\t2\t1\t8\n\x01\x02\x03\x04\x05\x06\x07\x08",
        b"nuis-event-v1\tevent\t1\t2\tS{n: 42}\n",
        CLOSE,
        b"finished: 2\n",
    ]);
    assert!(r.read_reply(Op::Open).unwrap().frames.is_empty());
    let reply = r.read_reply(Op::Event).unwrap();
    assert_eq!(
        (reply.sequence, reply.operation, reply.state.as_str()),
        (1, Op::Event, "S{n: 42}")
    );
    assert_eq!(reply.frames.len(), 2);
    assert_eq!(reply.frames[0].rgba8.as_deref(), Some(&b"\0\xff\n\t"[..]));
    assert_eq!((reply.frames[1].width, reply.frames[1].height), (2, 1));
    assert_eq!(
        reply.frames[1].rgba8.as_deref(),
        Some(&[1, 2, 3, 4, 5, 6, 7, 8][..])
    );
    assert!(r.read_reply(Op::Close).unwrap().frames.is_empty());
    let mut lines = Vec::new();
    r.read_end(|l| lines.push(l.to_owned())).unwrap();
    assert_eq!(lines, ["finished: 2"]);
}

#[test]
fn every_cut_before_the_ack_is_terminal_and_never_delivers_pixels() {
    let complete = [PIXELS, EVENT].concat();
    for end in 0..complete.len() {
        let mut r = reader(&[OPEN, &complete[..end]]);
        let first = r.read_reply(Op::Open).unwrap();
        assert_eq!(
            r.read_reply(Op::Event).unwrap_err().kind(),
            ErrorKind::UnexpectedEof,
            "cut at {end}"
        );
        assert!(r.read_reply(Op::Event).is_err());
        assert_eq!(first.sequence, 0);
        assert!(first.frames.is_empty());
    }
}

#[test]
fn missing_second_event_ack_does_not_replace_or_reissue_first_frame() {
    let mut r = reader(&[
        OPEN,
        PIXELS,
        EVENT,
        b"nuis-event-v1\tframe\t2\t1\t1\t4\nnew!",
    ]);
    r.read_reply(Op::Open).unwrap();
    let first = r.read_reply(Op::Event).unwrap();
    assert_eq!(
        r.read_reply(Op::Event).unwrap_err().kind(),
        ErrorKind::UnexpectedEof
    );
    assert!(r.read_reply(Op::Close).is_err());
    assert_eq!(first.sequence, 1);
    assert_eq!(first.state, "S{n: 1}");
    assert_eq!(first.frames[0].rgba8.as_deref(), Some(&b"\0\xff\n\t"[..]));
}

#[test]
fn close_and_event_count_limit_enforce_the_callback_lifecycle() {
    let events = (1..=MAX_EVENTS)
        .map(|n| format!("{PROTOCOL}\tevent\t{n}\t0\ts\n"))
        .collect::<String>();
    let close = format!("{PROTOCOL}\tclose\t{}\t0\ts\n", MAX_EVENTS + 1);
    for end in [Op::Event, Op::Close] {
        let mut r = reader(&[OPEN, events.as_bytes(), close.as_bytes()]);
        r.read_reply(Op::Open).unwrap();
        for n in 1..=MAX_EVENTS {
            assert_eq!(r.read_reply(Op::Event).unwrap().sequence, n);
        }
        if end == Op::Close {
            r.read_reply(end).unwrap();
            assert!(r.read_reply(Op::Event).is_err());
        } else {
            assert_eq!(
                r.read_reply(end).unwrap_err().kind(),
                ErrorKind::InvalidData
            );
        }
    }
}

#[test]
fn bad_ack_and_extra_data_cannot_be_resynchronized() {
    for bad in [
        "nuis-event-v1\tevent\t0\t1\ts\n",
        "nuis-event-v1\tevent\t2\t1\ts\n",
        "nuis-event-v1\tclose\t1\t1\ts\n",
        "nuis-event-v1\tevent\t1\t0\ts\n",
        "nuis-event-v1\tevent\t1\t2\ts\n",
        "nuis-event-v1\tevent\t1\t1\t\n",
        "nuis-event-v1\tevent\t1\t1\ts\textra\n",
        "unframed bytes\n",
        "nuis-event-v2\tevent\t1\t1\ts\n",
    ] {
        let mut r = reader(&[OPEN, PIXELS, bad.as_bytes(), EVENT, CLOSE]);
        r.read_reply(Op::Open).unwrap();
        assert_eq!(
            r.read_reply(Op::Event).unwrap_err().kind(),
            ErrorKind::InvalidData,
            "{bad}"
        );
        assert!(r.read_reply(Op::Event).is_err());
        assert!(r.read_end(|_| {}).is_err());
    }
    let mut r = reader(&[OPEN, PIXELS]);
    r.read_reply(Op::Open).unwrap();
    assert!(r.read_end(|_| {}).is_err()); // host expected no more callbacks
}

#[test]
fn bad_headers_and_budgets_fail_before_payload_io() {
    for bad in [
        "frame\t1\t1\t1\t4",
        "frame\t0\t0\t1\t0",
        "frame\t0\t2\t1\t4",
        "frame\t0\t1\t1\t04",
        "frame\t0\t1\t1\t4\textra",
        "frame\t0\t18446744073709551615\t2\t8",
        "frame\t0\t4097\t1024\t16781312",
    ] {
        let bytes = format!("{PROTOCOL}\t{bad}\n");
        let mut r = reader(&[bytes.as_bytes()]);
        assert_eq!(
            r.read_reply(Op::Open).unwrap_err().kind(),
            ErrorKind::InvalidData,
            "{bad}"
        );
    }
    assert!(admit_frame(1, 1, 4, MAX_DISPATCHES, 0).is_err());
    assert!(admit_frame(1, 1, 4, 0, MAX_REPLAY_BYTES).is_err());
    assert_eq!(
        admit_frame(1, 1, 4, MAX_DISPATCHES - 1, MAX_REPLAY_BYTES - 4).unwrap(),
        MAX_REPLAY_BYTES
    );
    assert_eq!(
        reader(&[&vec![b'x'; MAX_REPLY_LINE + 1]])
            .read_reply(Op::Open)
            .unwrap_err()
            .kind(),
        ErrorKind::InvalidData
    );
}
#[test]
fn source_export_requires_a_matching_receipt_before_delivery() {
    use super::*;
    let open = b"nuis-event-v1\topen\t0\t0\ts\n";
    let result = b"nuis-event-v1\texport\t1\t3\n\x00\xff\nnuis-event-v1\texport-end\t1\n";
    for i in 0..result.len() {
        let wire = [&open[..], &result[..i]].concat();
        let mut reader = NativeEventReplyReader::new(wire.as_slice());
        reader.read_reply(Op::Open).unwrap();
        assert!(reader.read_export().is_err());
        assert!(reader.read_reply(Op::Close).is_err());
    }
    for wrong in [
        "export\t1\t1048577\n",
        "export\t2\t0\n",
        "export\t1\t0\nnuis-event-v1\texport-end\t0\n",
        "event\t1\t0\ts\n",
    ] {
        let wire = [&open[..], b"nuis-event-v1\t", wrong.as_bytes()].concat();
        let mut reader = NativeEventReplyReader::new(wire.as_slice());
        reader.read_reply(Op::Open).unwrap();
        assert!(reader.read_export().is_err());
    }
    let wire = [&open[..], &result[..], b"nuis-event-v1\tclose\t2\t0\ts\n"].concat();
    let mut reader = NativeEventReplyReader::new(wire.as_slice());
    reader.read_reply(Op::Open).unwrap();
    assert_eq!(reader.read_export().unwrap(), [0, 255, 10]);
    reader.read_reply(Op::Close).unwrap();
}
