use crate::{
    provider_runtime_result_stream::targets_from_manifest,
    provider_sample::{parse_device_provider_sample_manifest, DEVICE_PROVIDER_SAMPLE_FILE_NAME},
    provider_sample_payload::{
        provider_output_payload_file_name, push_toml_string, validate_provider_output_payload,
    },
};
use std::{fs, path::Path};

/// Check a generated replacement without using a previous session as launch authority.
/// The caller supplies the new registration and source identity from the verified image.
pub fn verify_runtime_registration_refresh(
    output_dir: &Path,
    previous: &str,
    generated: &str,
    verified_yir: &str,
) -> Result<(), String> {
    let path = output_dir.join(DEVICE_PROVIDER_SAMPLE_FILE_NAME);
    let old = parse_device_provider_sample_manifest(&path, previous);
    let new = parse_device_provider_sample_manifest(&path, generated);
    let ([record], [next]) = (old.records.as_slice(), new.records.as_slice()) else {
        return Err("registration refresh requires one sample".into());
    };
    let old_targets = targets_from_manifest(&old, None)?;
    let new_targets = targets_from_manifest(&new, None)?;
    let ([from], [to]) = (old_targets.as_slice(), new_targets.as_slice()) else {
        return Err("registration refresh requires one target".into());
    };
    let mut expected = from.clone();
    expected.source_yir_fnv1a64 = verified_yir.to_owned();
    if from == to || to != &expected {
        return Err("registration refresh rejected target or sample drift".into());
    }
    // Only the generated input row can change. Keep the runner, status and
    // every other byte of the one-sample envelope fixed across generations.
    let mut prior_row = String::new();
    let mut next_row = String::new();
    push_toml_string(&mut prior_row, "input_evidence", &record.input_evidence);
    push_toml_string(&mut next_row, "input_evidence", &next.input_evidence);
    if previous.replacen(&prior_row, &next_row, 1) != generated {
        return Err("registration refresh rejected sample envelope drift".into());
    }

    // The last provider output commits to the entire old input_evidence, not
    // just its source hash. Never repair an uncorroborated or edited sample.
    let name = provider_output_payload_file_name(&record.provider_family);
    let receipt = output_dir.join(&name);
    let inspect_error = |err: std::io::Error| {
        if err.kind() == std::io::ErrorKind::NotFound {
            format!("registration refresh requires prior provider output: missing `{name}`")
        } else {
            format!("registration refresh cannot read prior provider output `{name}`: {err}")
        }
    };
    let metadata = fs::symlink_metadata(&receipt).map_err(inspect_error)?;
    if !metadata.is_file() {
        return Err("registration refresh requires a regular provider output".into());
    }
    let bytes = fs::read(&receipt).map_err(inspect_error)?;
    validate_provider_output_payload(record, &bytes)
        .map_err(|reason| format!("registration refresh rejected prior output: {reason}"))?;
    let text = std::str::from_utf8(&bytes).map_err(|err| err.to_string())?;
    let mut inputs = text
        .lines()
        .filter(|row| row.starts_with("input_evidence = "));
    if inputs.next() != Some(prior_row.trim_end()) || inputs.next().is_some() {
        return Err("registration refresh rejected previous input evidence".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider_sample_artifact::fnv1a64_hex;

    fn sample(source: &str) -> (String, String) {
        let input = format!(
            "provider_buffer_descriptor_contract=nuis-provider-buffer-descriptor-v1;\
             provider_buffer_id=input.pixels;provider_buffer_element_type=u8;\
             provider_buffer_layout=image-2d-row-major:pixel-format=gray8;\
             provider_buffer_shape=2x2;provider_buffer_row_stride_bytes=2;\
             provider_buffer_byte_length=4;provider_buffer_payload_path=pixels.bin;\
             provider_buffer_content_hash=0x1234;\
             provider_kernel_descriptor_contract=nuis-provider-kernel-descriptor-v1;\
             provider_kernel_id=pixelmagic.gray8.invert;provider_kernel_operation=invert;\
             provider_kernel_input_buffer=input.pixels;provider_kernel_output_buffer=output.pixels;\
             provider_kernel_dispatch=2x2x1;provider_kernel_scalar_bindings=max_value:u8:15;\
             provider_runtime_result_binding_contract=nuis-provider-runtime-result-binding-v1;\
             provider_runtime_result_source_yir_fnv1a64={source};provider_runtime_result_module=shader;\
             provider_runtime_result_instruction=draw_instanced;provider_runtime_result_node=draw.frame;\
             provider_runtime_result_resource=shader0"
        );
        let manifest = format!(
            r#"protocol = "nuis-device-provider-samples-v1"
schema = "nsdb-yir-device-provider-sample-v1"
[[device_provider_samples]]
trace_id = "render"
provider = "render"
provider_family = "test.device"
materialization_status = "provider-sample-pending"
input_evidence = "{input}"
"#
        );
        let hash = fnv1a64_hex(input.as_bytes());
        let output = format!(
            r#"protocol = "nuis-provider-output-payload-v1"
schema = "nsdb-provider-output-payload-v1"
sample_execution_contract = "nuis-provider-sample-execution-v1"
trace_id = "render"
provider_family = "test.device"
input_evidence = "{input}"
input_evidence_hash = "{hash}"
"#
        );
        (manifest, output)
    }

    #[test]
    fn refresh_requires_prior_output_and_only_allows_a_verified_source_change() {
        let old = "0x0123456789abcdef";
        let new = "0x123456789abcdef0";
        let (previous, receipt) = sample(old);
        let (generated, unrelated) = sample(new);
        let root = std::env::temp_dir().join(format!(
            "nsdb-registration-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let path = root.join(provider_output_payload_file_name("test.device"));
        let check =
            |source: &str| verify_runtime_registration_refresh(&root, source, &generated, new);
        assert_eq!(
            check(&previous).unwrap_err(),
            "registration refresh requires prior provider output: missing `nuis.nsdb.provider-output.test-device.toml`"
        );
        assert!(!path.exists());
        fs::create_dir(&path).unwrap();
        assert!(check(&previous)
            .unwrap_err()
            .contains("regular provider output"));
        fs::remove_dir(&path).unwrap();
        for (bad, diagnostic) in [
            (unrelated, "mismatched-input_evidence_hash"),
            (
                receipt.replace("pixels.bin", "edited.bin"),
                "rejected previous input evidence",
            ),
            (
                format!("{receipt}input_evidence_hash = \"duplicate\"\n"),
                "duplicate-input_evidence_hash",
            ),
            (
                receipt.replace("input_evidence_hash =", "other_hash ="),
                "missing-input_evidence_hash",
            ),
        ] {
            fs::write(&path, &bad).unwrap();
            assert!(check(&previous).unwrap_err().ends_with(diagnostic));
            assert_eq!(fs::read_to_string(&path).unwrap(), bad);
        }
        fs::write(&path, &receipt).unwrap();
        check(&previous).unwrap();
        assert!(verify_runtime_registration_refresh(&root, &previous, &generated, old).is_err());
        for bad in [
            generated.clone(),
            previous.replace(old, "0x0000000000000000"),
            previous.replace("draw.frame", "other.draw"),
            previous.replace("provider-sample-pending", "edited"),
            previous.replace("pixels.bin", "edited.bin"),
            format!("{previous}input_evidence = \"duplicate\"\n"),
        ] {
            assert!(check(&bad).is_err());
        }
        assert_eq!(fs::read_to_string(&path).unwrap(), receipt);
        fs::remove_file(path).unwrap();
        fs::remove_dir(root).unwrap();
    }
}
