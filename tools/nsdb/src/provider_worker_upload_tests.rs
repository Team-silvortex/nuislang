use super::*;
use crate::{
    provider_carrier_channel_unix::watch::{assert_held, assert_released, during},
    provider_prepared_input::PreparedProviderInput,
};
use yir_core::provider_runtime_ipc::DispatchUpload;

fn upload() -> DispatchUpload {
    DispatchUpload::new("u32", vec![768], vec![37; 3072]).unwrap()
}

fn prepare() -> (PreparedProviderInput, File) {
    let (input, witnesses) = during(|| PreparedProviderInput::from_runtime_upload(&upload()));
    let [witness] = witnesses.try_into().expect("one carrier per upload");
    (input.unwrap(), witness)
}

#[test]
fn terminal_worker_receipt_has_a_stage_status_and_no_output_rights() {
    let receipt = b"NUISPWUE1\tprocess-adapter\t-5";
    assert_eq!(
        decode_provider_worker_failure(receipt, 0).unwrap(),
        Some(("process-adapter", -5))
    );
    assert!(decode_provider_worker_failure(receipt, 1).is_err());
    assert_eq!(decode_provider_worker_failure(b"NUISPWUR7\t", 1), Ok(None));
    for invalid in [
        &b"NUISPWUE1\t\t-5"[..],
        b"NUISPWUE1\tprocess-adapter",
        b"NUISPWUE1\tprocess-adapter\t-5\t5",
        b"NUISPWUE1\tprocess-adapter\t-5\n",
        b"NUISPWUE1\tprocess-adapter\toops",
        b"NUISPWUE1\t\xff\t-5",
    ] {
        assert!(decode_provider_worker_failure(invalid, 0).is_err());
    }
}

#[cfg(all(feature = "carrier-probes", target_os = "macos"))]
#[test]
fn missing_entry_is_explicit_and_consumed_once_within_the_probe() {
    use crate::provider_carrier_channel_unix::watch::*;
    assert!(fail_next_metal_entry().is_err());
    assert!(fail_next_metal_output_seal().is_err());
    assert!(change_next_metal_sealed_pixel().is_err());
    assert!(change_next_received_output(0).is_err());
    assert!(change_next_received_output_and_lose_close(0).is_err());
    with_carrier_probe(|| {
        assert_eq!(take_metal_fault(), None);
        fail_next_metal_entry()?;
        assert!(change_next_received_output(0).is_err());
        assert!(fail_next_metal_entry().is_err());
        assert!(fail_next_metal_output_seal().is_err());
        assert_eq!(take_metal_fault(), Some(MetalProbeFault::MissingEntry));
        assert_eq!(take_metal_fault(), None);
        fail_next_metal_output_seal()?;
        assert!(change_next_metal_sealed_pixel().is_err());
        assert!(fail_next_metal_entry().is_err());
        assert_eq!(take_metal_fault(), Some(MetalProbeFault::OutputSeal));
        assert_eq!(take_metal_fault(), None);
        change_next_metal_sealed_pixel()?;
        assert!(fail_next_metal_output_seal().is_err());
        assert_eq!(take_metal_fault(), Some(MetalProbeFault::SealedPixel));
        assert_eq!(take_metal_fault(), None);
        Ok(())
    })
    .unwrap();
    assert!(with_carrier_probe(fail_next_metal_entry).is_err());
    assert!(with_carrier_probe(fail_next_metal_output_seal).is_err());
    assert!(with_carrier_probe(change_next_metal_sealed_pixel).is_err());
    assert!(with_carrier_probe(|| {
        change_next_received_output(0)?;
        assert!(change_next_received_output_and_lose_close(1).is_err());
        assert!(change_next_received_output(1).is_err());
        assert!(change_next_metal_sealed_pixel().is_err());
        Ok(())
    })
    .is_err());
    assert!(take_host_output_rejection().unwrap().is_none());
    assert_eq!(take_metal_fault(), None);
}

#[test]
fn invalid_upload_opens_no_carrier_and_partial_preparation_unwinds() {
    let invalid = upload().descriptor();
    let (result, witnesses) = during(|| PreparedProviderInput::from_runtime_upload(&invalid));
    assert!(result.is_err());
    assert!(witnesses.is_empty());

    let (result, witnesses) = during(|| {
        [upload(), upload(), invalid]
            .iter()
            .map(PreparedProviderInput::from_runtime_upload)
            .collect::<Result<Vec<_>, _>>()
    });
    assert!(result.is_err());
    assert_eq!(witnesses.len(), 2);
    for witness in witnesses {
        assert_released(witness);
    }
}

#[test]
fn queued_and_received_upload_outlives_sender_until_receiver_drop() {
    let (sender, receiver) = worker_socket_pair().unwrap();
    let (input, witness) = prepare();
    let fd = input.worker_descriptor().unwrap().unwrap();
    let original = input.direct_channel().unwrap().worker_descriptor().unwrap();
    assert_eq!(fd.as_fd().as_raw_fd(), original.as_raw_fd());
    let descriptors = [UnixWorkerDescriptor {
        role: "input.0",
        descriptor: fd.as_fd(),
    }];
    send_worker_request(&sender, "lease:upload", 0, "draw", b"data", &descriptors).unwrap();
    input.finish().unwrap();
    assert_held(&witness);
    let received = receive_worker_request(&receiver, "lease:upload", 0, "draw").unwrap();
    assert_held(&witness);
    drop(received);
    assert_released(witness);
}

#[test]
fn rejected_transfer_drops_receiver_but_not_the_prepared_owner() {
    let (sender, receiver) = worker_socket_pair().unwrap();
    let (input, witness) = prepare();
    let fd = input.worker_descriptor().unwrap().unwrap();
    let descriptors = [UnixWorkerDescriptor {
        role: "input.0",
        descriptor: fd.as_fd(),
    }];
    send_worker_request(&sender, "lease:upload", 0, "draw", b"data", &descriptors).unwrap();
    assert!(receive_worker_request(&receiver, "lease:upload", 1, "draw").is_err());
    assert_held(&witness);
    drop(input);
    assert_released(witness);
}

#[test]
fn persistent_worker_releases_uploads_between_requests_and_on_failure() {
    let paths = WorkerProbePaths::new();
    let image =
        crate::provider_worker_image::resolve_provider_worker_image("data:host", &paths.output_dir)
            .unwrap();
    let mut worker = UnixWorkerProcessTransport::spawn(
        &mut image.command(),
        "lease:upload",
        image.registration.descriptor_capability,
        image.registration.output_descriptor_capability,
    )
    .unwrap();
    let payload = b"capsule_token=capsule-token:101\ninvoker_token=invoker-token:301\ninput_roles=input.0\noutput_roles=output.primary\ninputs=1\noutputs=1\n";
    for sequence in 0..2 {
        let (input, witness) = prepare();
        let fd = input.worker_descriptor().unwrap().unwrap();
        let descriptors = [UnixWorkerDescriptor {
            role: "input.0",
            descriptor: fd.as_fd(),
        }];
        let reply = worker.request("draw", payload, &descriptors).unwrap();
        assert_eq!(reply.sequence, sequence);
        assert_eq!(reply.descriptor_count, 1);
        assert_eq!(reply.first_byte_sum, u32::from(b'N')); // NUISPFD1 packet
        assert_held(&witness);
        input.finish().unwrap();
        assert_released(witness);
        assert!(worker.child.as_mut().unwrap().try_wait().unwrap().is_none());
    }
    let (input, witness) = prepare();
    let fd = input.worker_descriptor().unwrap().unwrap();
    let descriptors = [UnixWorkerDescriptor {
        role: "input.0",
        descriptor: fd.as_fd(),
    }];
    let bad = b"capsule_token=capsule-token:101\ninput_roles=input.0\noutput_roles=output.primary\ninputs=1\noutputs=1\n";
    let error = worker
        .request("draw", bad, &descriptors)
        .err()
        .expect("missing invoker");
    assert!(error.contains("capsule-metadata\t-1"), "{error}");
    assert!(matches!(worker.state, WorkerState::Reaped), "{error}");
    assert_eq!(
        worker
            .child
            .as_mut()
            .unwrap()
            .try_wait()
            .unwrap()
            .unwrap()
            .code(),
        Some(5)
    );
    assert_eq!(worker.next_sequence, 2);
    assert_eq!(
        worker
            .request("draw", payload, &descriptors)
            .err()
            .as_deref(),
        Some("Unix provider worker is closed")
    );
    assert_held(&witness);
    drop(input);
    assert_released(witness);
    worker.finish_lease().expect("no close request after exit");
}
