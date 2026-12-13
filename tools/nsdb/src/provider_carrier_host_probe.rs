//! Observe a successful transfer followed by rejection at the receiving end.
use super::super::{fnv1a64, InheritedFdCarrier};
use std::{
    cell::RefCell,
    fs::File,
    os::{
        fd::{AsRawFd, RawFd},
        unix::fs::{FileExt, MetadataExt},
    },
    time::Instant,
};

thread_local! {
    static HOST: RefCell<Option<Pending>> = const { RefCell::new(None) };
}

struct Pending {
    index: usize,
    received: Vec<(RawFd, u64, u64)>,
    changed: Option<HostOutputRejectionProbe>,
    mismatch: Option<u64>,
    retired: Option<usize>,
    lose_reply: bool,
    close_sent: Option<(usize, Instant)>,
    discarded: bool,
    exit: Option<(std::process::ExitStatus, bool, u128)>,
}

pub struct HostOutputRejectionProbe {
    pub sequence: usize,
    pub output_index: usize,
    pub length: usize,
    pub original: u64,
    pub changed: u64,
    pub expected_packet: u64,
    pub observed_packet: u64,
    pub protocol: Vec<u8>,
    pub lost_close: Option<(usize, u128)>,
}

pub(super) fn pending() -> bool {
    HOST.with_borrow(Option::is_some)
}

pub(super) fn reset() {
    HOST.take();
}

pub fn change_next_received_output(index: usize) -> Result<(), String> {
    arm(index, false)
}

pub fn change_next_received_output_and_lose_close(index: usize) -> Result<(), String> {
    arm(index, true)
}

fn arm(index: usize, lose_reply: bool) -> Result<(), String> {
    if !super::WATCH.with_borrow(Option::is_some) || super::METAL_FAULT.get().is_some() || pending()
    {
        return Err("missing or already armed carrier probe".into());
    }
    HOST.set(Some(Pending {
        index,
        received: Vec::new(),
        changed: None,
        mismatch: None,
        retired: None,
        lose_reply,
        close_sent: None,
        discarded: false,
        exit: None,
    }));
    Ok(())
}

pub(crate) fn change_if_armed(
    file: &File,
    index: usize,
    packet_len: usize,
    packet_hash: u64,
    output_hash: u64,
    protocol: &[u8],
) -> Result<(), String> {
    HOST.with_borrow_mut(|pending| {
        let Some(probe) = pending else { return Ok(()) };
        let metadata = file.metadata().map_err(|e| e.to_string())?;
        probe
            .received
            .push((file.as_raw_fd(), metadata.dev(), metadata.ino()));
        if probe.index != index {
            return Ok(());
        }
        if probe.changed.is_some() {
            return Err("received output probe invoked twice".into());
        }
        // Establish that the original packet, seal and adapter agree. Do not
        // hold a cloned descriptor or mapping across the real admission check.
        let carrier = InheritedFdCarrier::from_received_single_frame(
            file.try_clone().map_err(|e| e.to_string())?,
            packet_len,
            packet_hash,
        )?;
        let layout = &carrier.frame_layouts[0];
        let mut bytes = vec![0; layout.byte_len];
        let mut seal = [0; 8];
        file.read_exact_at(&mut bytes, layout.offset as u64)
            .map_err(|e| e.to_string())?;
        file.read_exact_at(&mut seal, layout.hash_offset as u64)
            .map_err(|e| e.to_string())?;
        if bytes.is_empty()
            || fnv1a64(&bytes) != output_hash
            || u64::from_le_bytes(seal) != output_hash
        {
            return Err("expected an intact sealed output before host probe".into());
        }
        let last = bytes.len() - 1;
        bytes[last] ^= 1;
        file.write_all_at(&bytes[last..], (layout.offset + last) as u64)
            .map_err(|e| e.to_string())?;
        probe.changed = Some(HostOutputRejectionProbe {
            sequence: 0,
            output_index: index,
            length: bytes.len(),
            original: output_hash,
            changed: fnv1a64(&bytes),
            expected_packet: packet_hash,
            observed_packet: 0,
            protocol: protocol.to_vec(),
            lost_close: None,
        });
        Ok(())
    })
}

pub(crate) fn record_packet_mismatch(file: &File, expected: u64, actual: u64) {
    HOST.with_borrow_mut(|pending| {
        if let Some(probe) = pending {
            if probe
                .received
                .last()
                .is_some_and(|fd| fd.0 == file.as_raw_fd())
                && probe
                    .changed
                    .as_ref()
                    .is_some_and(|p| p.expected_packet == expected)
            {
                assert!(probe.mismatch.replace(actual).is_none());
            }
        }
    });
}

pub(crate) fn record_close_send(sequence: usize) -> bool {
    HOST.with_borrow_mut(|pending| {
        let Some(probe) = pending else { return false };
        assert!(probe.mismatch.is_some());
        assert!(probe
            .close_sent
            .replace((sequence, Instant::now()))
            .is_none());
        probe.lose_reply
    })
}

pub(crate) fn discard_close_reply(
    packet: &[u8],
    outputs: usize,
    lease: &str,
    sequence: usize,
    pid: u32,
) -> Result<(), String> {
    HOST.with_borrow_mut(|pending| {
        let probe = pending.as_mut().ok_or("missing close probe")?;
        let reply = crate::provider_worker_request::decode_provider_worker_reply(packet, outputs)?;
        let empty = crate::provider_sample_artifact::fnv1a64_hex(&[]);
        if probe.discarded
            || reply.request_id != "__close__"
            || reply.lease_id != lease
            || reply.sequence != sequence
            || reply.worker_pid != pid
            || reply.descriptor_count != 0
            || reply.request_payload_length != 0
            || reply.dispatch_status != 1
            || outputs != 0
            || reply.request_payload_hash != empty
            || reply.payload_hash != empty
            || !reply.adapter_protocol.is_empty()
        {
            return Err("expected exactly one matching worker close reply".into());
        }
        probe.discarded = true;
        Ok(())
    })
}

pub(crate) fn record_close_exit(exit: std::process::ExitStatus, accepted: bool) {
    HOST.with_borrow_mut(|pending| {
        if let Some(probe) = pending {
            let (_, start) = probe.close_sent.expect("close was sent");
            assert!(probe
                .exit
                .replace((exit, accepted, start.elapsed().as_millis()))
                .is_none());
        }
    });
}

pub(crate) fn record_host_retirement(sequence: usize) {
    HOST.with_borrow_mut(|pending| {
        if let Some(probe) = pending {
            assert!(probe.retired.replace(sequence).is_none());
        }
    });
}

pub fn take_host_output_rejection() -> Result<Option<HostOutputRejectionProbe>, String> {
    let Some(probe) = HOST.take() else {
        return Ok(None);
    };
    let mut result = probe.changed.ok_or("received output was never changed")?;
    result.observed_packet = probe.mismatch.ok_or("missing host packet rejection")?;
    result.sequence = probe.retired.ok_or("worker not retired before rejection")?;
    let (close_sequence, _) = probe.close_sent.ok_or("worker close not sent")?;
    let (exit, accepted, elapsed) = probe.exit.ok_or("worker exit not observed")?;
    if close_sequence != result.sequence + 1
        || !exit.success()
        || probe.lose_reply != probe.discarded
        || accepted == probe.discarded
    {
        return Err("inconsistent close receipt or worker retirement".into());
    }
    result.lost_close = probe.discarded.then_some((close_sequence, elapsed));
    for (fd, dev, ino) in probe.received {
        // Do not take ownership of a possibly reused number. Only count the
        // original file identity as a live received descriptor.
        let mut stat = std::mem::MaybeUninit::<libc::stat>::uninit();
        if unsafe { libc::fstat(fd, stat.as_mut_ptr()) } == 0 {
            let stat = unsafe { stat.assume_init() };
            if (stat.st_dev as u64, stat.st_ino as u64) == (dev, ino) {
                return Err("received output still open at rejection".into());
            }
        } else if std::io::Error::last_os_error().raw_os_error() != Some(libc::EBADF) {
            return Err("cannot verify received output release".into());
        }
    }
    Ok(Some(result))
}
