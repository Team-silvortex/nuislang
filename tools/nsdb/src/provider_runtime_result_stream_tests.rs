use crate::provider_runtime_result_stream::{
    persist_provider_runtime_results,
    publication::{with_partial_provider_receipt, with_provider_stream_install_failure},
    ProviderRuntimeResult, PROVIDER_RUNTIME_RESULT_STREAM_FILE_NAME as STREAM,
};
use std::{fs, path::Path, time::SystemTime};

pub(super) fn result() -> ProviderRuntimeResult {
    ProviderRuntimeResult {
        arguments: yir_core::provider_runtime_ipc::DispatchArguments::parse("test.v1|count:u64:4")
            .unwrap(),
        source_yir_fnv1a64: "0x0000000000000000".to_owned(),
        provider_family: "test.device".to_owned(),
        request_id: "draw".to_owned(),
        module: "shader".to_owned(),
        instruction: "draw_instanced".to_owned(),
        node: "draw".to_owned(),
        resource: "gpu".to_owned(),
        element_type: "u8".to_owned(),
        layout: "image-2d-row-major:pixel-format=rgba8".to_owned(),
        shape: vec![1, 1],
        row_stride_bytes: 4,
        payload: vec![1, 2, 3, 255],
        completion_wire: yir_core::ProviderPhysicalCompletion::new(
            "shader.clock.frame.v1",
            "test.clock",
            "test.fence",
            1,
        )
        .unwrap()
        .to_wire(),
    }
}

#[test]
fn rejected_replacement_preserves_previous_runtime_evidence() {
    let dir = temp_output_dir("preserve");
    fs::create_dir_all(&dir).unwrap();
    let manifest = persist_provider_runtime_results(&dir, &[result()], &[]).unwrap();
    let old_manifest = fs::read(&manifest).unwrap();
    let payload = dir.join("nuis.runtime.provider-result.0000.bin");
    let old_payload = fs::read(&payload).unwrap();
    for invalid_kind in 0..7 {
        let mut invalid = result();
        match invalid_kind {
            0 => invalid.completion_wire = "bad-completion".to_owned(),
            1 => invalid.payload.clear(),
            2 => invalid.request_id = "x".repeat(257),
            3 => invalid.request_id = "bad\nrecord".to_owned(),
            4 => invalid.module = "bad\rmodule".to_owned(),
            5 => invalid.layout = "bad\0layout".to_owned(),
            _ => invalid.shape = vec![1; 9],
        }
        assert!(persist_provider_runtime_results(&dir, &[result(), invalid], &[]).is_err());
        assert_eq!(fs::read(&manifest).unwrap(), old_manifest);
        assert_eq!(fs::read(&payload).unwrap(), old_payload);
        assert!(!dir.join("nuis.runtime.provider-result.0001.bin").exists());
    }
    fs::remove_dir_all(dir).unwrap();
}

fn temp_output_dir(label: &str) -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("nsdb-runtime-result-{label}-{nonce}"))
}

const FIRST: &str = "nuis.runtime.provider-result.0000.bin";
const SECOND: &str = "nuis.runtime.provider-result.0001.bin";
const RECEIPT: &str = "nuis.nsdb.provider-output.test.toml";

fn pair(dir: &Path) -> Vec<Vec<u8>> {
    [FIRST, SECOND, STREAM, RECEIPT]
        .map(|name| fs::read(dir.join(name)).unwrap())
        .into()
}

fn publish(dir: &Path, values: &[u8], receipt: &str) -> Result<(), String> {
    let frames = values
        .iter()
        .map(|&v| {
            let mut frame = result();
            frame.payload[0] = v;
            frame
        })
        .collect::<Vec<_>>();
    persist_provider_runtime_results(dir, &frames, &[(RECEIPT.into(), receipt.into())])?;
    Ok(())
}

#[test]
fn partial_receipt_does_not_replace_a_live_pair() {
    let dir = temp_output_dir("partial-receipt");
    fs::create_dir(&dir).unwrap();
    publish(&dir, &[1, 2], "previous").unwrap();
    let old = pair(&dir);
    let error = with_partial_provider_receipt(
        |path, total| {
            let stage = path.parent().unwrap();
            let live = stage.parent().unwrap();
            assert_eq!(total, 10);
            assert_eq!(fs::read(path)?, b"fresh");
            assert_eq!(fs::read(stage.join(FIRST))?[0], 3);
            assert_eq!(fs::read(stage.join(SECOND))?[0], 4);
            assert_ne!(fs::read(stage.join(STREAM))?, fs::read(live.join(STREAM))?);
            assert_eq!(fs::read(live.join(FIRST))?[0], 1);
            assert_eq!(fs::read(live.join(SECOND))?[0], 2);
            assert_eq!(fs::read(live.join(RECEIPT))?, b"previous");
            Ok(())
        },
        || publish(&dir, &[3, 4], "fresh-data"),
    )
    .unwrap_err();
    assert!(
        error.contains("injected partial provider receipt write"),
        "{error}"
    );
    assert_eq!(pair(&dir), old);
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 4);
    publish(&dir, &[3, 4], "fresh-data").unwrap();
    let new = pair(&dir);
    assert!(old.iter().zip(&new).all(|(a, b)| a != b));
    assert_eq!(new[3], b"fresh-data");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn failed_stream_install_rolls_back_both_frames_and_receipt_before_retry() {
    let dir = temp_output_dir("stream-install");
    fs::create_dir(&dir).unwrap();
    publish(&dir, &[1, 2], "old").unwrap();
    let old = pair(&dir);
    let error = with_provider_stream_install_failure(
        |stream| {
            let stage = stream.parent().unwrap();
            let live = stage.parent().unwrap();
            let journal = live.join(".nuis-rollback");
            assert_eq!(fs::read_dir(stage)?.count(), 1);
            assert!(!live.join(STREAM).try_exists()?);
            assert_ne!(fs::read(stream)?, fs::read(journal.join(STREAM))?);
            for (name, before, after) in [(FIRST, 1, 3), (SECOND, 2, 4)] {
                assert_eq!(fs::read(journal.join(name))?[0], before);
                assert_eq!(fs::read(live.join(name))?[0], after);
            }
            assert_eq!(fs::read(journal.join(RECEIPT))?, b"old");
            assert_eq!(fs::read(live.join(RECEIPT))?, b"new");
            Ok(())
        },
        || publish(&dir, &[3, 4], "new"),
    )
    .unwrap_err();
    assert!(
        error.contains(&format!("failed to install provider result `{STREAM}`")),
        "{error}"
    );
    assert_eq!(pair(&dir), old);
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 4);
    publish(&dir, &[3, 4], "new").unwrap();
    let new = pair(&dir);
    assert_eq!((new[0][0], new[1][0]), (3, 4));
    assert_ne!(new[2], old[2]);
    assert_eq!(new[3], b"new");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn shorter_stream_install_failure_restores_retired_tail_until_clean_finish() {
    let dir = temp_output_dir("short-stream");
    fs::create_dir(&dir).unwrap();
    publish(&dir, &[1, 2], "old").unwrap();
    let old = pair(&dir);
    let user = dir.join("nuis.runtime.provider-result.0001.bin.notes");
    fs::write(&user, b"user").unwrap();
    let error = with_provider_stream_install_failure(
        |stream| {
            let stage = stream.parent().unwrap();
            let live = stage.parent().unwrap();
            let journal = live.join(".nuis-rollback");
            assert_eq!(fs::read_dir(stage)?.count(), 1);
            assert!(fs::read_to_string(stream)?.contains("frame_count = 1\n"));
            assert!(fs::read_to_string(journal.join(STREAM))?.contains("frame_count = 2\n"));
            assert!(!live.join(STREAM).try_exists()?);
            assert!(!live.join(SECOND).try_exists()?);
            assert_eq!(fs::read(journal.join(SECOND))?[0], 2);
            assert_eq!(fs::read(live.join(FIRST))?[0], 3);
            assert_eq!(fs::read(live.join(RECEIPT))?, b"new");
            Ok(())
        },
        || publish(&dir, &[3], "new"),
    )
    .unwrap_err();
    assert!(
        error.contains(&format!("failed to install provider result `{STREAM}`")),
        "{error}"
    );
    assert_eq!(pair(&dir), old);
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 5);
    assert_eq!(fs::read(&user).unwrap(), b"user");
    publish(&dir, &[3], "new").unwrap();
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 4);
    assert!(!dir.join(SECOND).exists());
    assert_eq!(fs::read(dir.join(FIRST)).unwrap()[0], 3);
    assert_eq!(fs::read(dir.join(RECEIPT)).unwrap(), b"new");
    assert!(fs::read_to_string(dir.join(STREAM))
        .unwrap()
        .contains("frame_count = 1\n"));
    assert_eq!(fs::read(&user).unwrap(), b"user");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn growing_stream_install_failure_removes_only_the_new_tail() {
    let dir = temp_output_dir("grow-stream");
    fs::create_dir(&dir).unwrap();
    publish(&dir, &[1], "old").unwrap();
    let original =
        |root: &Path| [FIRST, STREAM, RECEIPT].map(|name| fs::read(root.join(name)).unwrap());
    let old = original(&dir);
    let user = dir.join("nuis.runtime.provider-result.0001.bin.notes");
    fs::write(&user, b"user").unwrap();
    let error = with_provider_stream_install_failure(
        |stream| {
            let stage = stream.parent().unwrap();
            let live = stage.parent().unwrap();
            let journal = live.join(".nuis-rollback");
            assert_eq!(fs::read_dir(stage)?.count(), 1);
            assert!(fs::read_to_string(stream)?.contains("frame_count = 2\n"));
            assert!(!live.join(STREAM).try_exists()?);
            assert_eq!(fs::read(journal.join(FIRST))?[0], 1);
            assert!(fs::read_to_string(journal.join(STREAM))?.contains("frame_count = 1\n"));
            assert_eq!(fs::read(journal.join(RECEIPT))?, b"old");
            assert!(!journal.join(SECOND).try_exists()?);
            assert_eq!(fs::read(live.join(FIRST))?[0], 2);
            assert_eq!(fs::read(live.join(SECOND))?[0], 3);
            assert_eq!(fs::read(live.join(RECEIPT))?, b"pending");
            Ok(())
        },
        || publish(&dir, &[2, 3], "pending"),
    )
    .unwrap_err();
    assert!(
        error.contains(&format!("failed to install provider result `{STREAM}`")),
        "{error}"
    );
    assert_eq!(original(&dir), old);
    assert!(!dir.join(SECOND).exists());
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 4);
    assert_eq!(fs::read(&user).unwrap(), b"user");
    publish(&dir, &[4, 5], "committed").unwrap();
    let new = pair(&dir);
    assert_eq!((new[0][0], new[1][0]), (4, 5));
    assert!(std::str::from_utf8(&new[2])
        .unwrap()
        .contains("frame_count = 2\n"));
    assert_eq!(new[3], b"committed");
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 5);
    assert_eq!(fs::read(user).unwrap(), b"user");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn failed_retirement_restores_the_receipt_payloads_and_stream() {
    let dir = temp_output_dir("restore-tail");
    fs::create_dir(&dir).unwrap();
    publish(&dir, &[1, 2], "old").unwrap();
    let old = pair(&dir);
    let lookalike = dir.join("nuis.runtime.provider-result.notes.bin");
    fs::write(&lookalike, b"user").unwrap();
    // Retirement runs after both the replacement payload and receipt moved.
    // A non-regular third target blocks it after the old second payload moved.
    let blocked = dir.join("nuis.runtime.provider-result.0002.bin");
    fs::create_dir(&blocked).unwrap();
    let error = publish(&dir, &[8], "new").unwrap_err();
    assert!(error.contains("non-regular destination"), "{error}");
    assert_eq!(pair(&dir), old);
    assert!(blocked.is_dir());
    assert!(!dir.join(".nuis-rollback").exists());
    assert!(!dir.join(".nuis-provider-stage").exists());
    fs::remove_dir(blocked).unwrap();
    publish(&dir, &[8], "new").unwrap();
    assert!(!dir.join(SECOND).exists());
    assert_eq!(fs::read(dir.join(FIRST)).unwrap()[0], 8);
    assert_eq!(fs::read(dir.join(RECEIPT)).unwrap(), b"new");
    assert!(fs::read_to_string(dir.join(STREAM))
        .unwrap()
        .contains("frame_count = 1\n"));
    assert_eq!(fs::read(lookalike).unwrap(), b"user");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn occupied_publication_directories_are_not_reused_or_cleaned() {
    let dir = temp_output_dir("busy");
    fs::create_dir(&dir).unwrap();
    publish(&dir, &[1, 2], "old").unwrap();
    let old = pair(&dir);
    for name in [".nuis-rollback", ".nuis-provider-stage"] {
        let occupied = dir.join(name);
        fs::create_dir(&occupied).unwrap();
        fs::write(occupied.join("keep"), b"other writer").unwrap();
        assert!(publish(&dir, &[8], "new").is_err());
        assert_eq!(fs::read(occupied.join("keep")).unwrap(), b"other writer");
        assert_eq!(pair(&dir), old);
        fs::remove_dir_all(occupied).unwrap();
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn missing_provider_manifest_has_no_runtime_targets() {
    let output_dir = temp_output_dir("missing");
    assert!(
        crate::provider_runtime_result_stream::provider_runtime_result_targets(&output_dir, None)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn present_provider_manifest_with_wrong_protocol_fails_closed() {
    let output_dir = temp_output_dir("protocol");
    fs::create_dir_all(&output_dir).unwrap();
    fs::write(
        output_dir.join("nuis.nsdb.device-provider-samples.toml"),
        "protocol = \"wrong\"\nschema = \"nsdb-yir-device-provider-sample-v1\"\n",
    )
    .unwrap();

    let error =
        crate::provider_runtime_result_stream::provider_runtime_result_targets(&output_dir, None)
            .unwrap_err();
    assert!(error.contains("rejected manifest protocol"));
    fs::remove_dir_all(output_dir).unwrap();
}

#[test]
fn malformed_runtime_binding_fails_instead_of_disappearing() {
    let output_dir = temp_output_dir("binding");
    fs::create_dir_all(&output_dir).unwrap();
    fs::write(
        output_dir.join("nuis.nsdb.device-provider-samples.toml"),
        r#"protocol = "nuis-device-provider-samples-v1"
schema = "nsdb-yir-device-provider-sample-v1"

[[device_provider_samples]]
trace_id = "render"
provider = "render"
provider_family = "metal"
materialization_status = "provider-sample-materialized"
input_evidence = "provider_request_collection_contract=nuis-provider-request-collection-v1;provider_request_count=1;provider_request_0_runtime_result_binding_contract=unsupported"
"#,
    )
    .unwrap();

    let error =
        crate::provider_runtime_result_stream::provider_runtime_result_targets(&output_dir, None)
            .unwrap_err();
    assert!(error.contains("runtime result binding") && error.contains("malformed"));
    fs::remove_dir_all(output_dir).unwrap();
}
