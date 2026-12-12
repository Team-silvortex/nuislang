use crate::provider_sample_artifact::fnv1a64_hex;

pub(crate) const PROVIDER_WORKER_REQUEST_CONTRACT: &str =
    "nuis-provider-worker-request-envelope-v1";
pub(crate) const PROVIDER_WORKER_REQUEST_MAGIC: &str = "NUISPWU2";
pub(crate) const PROVIDER_WORKER_REPLY_MAGIC: &str = "NUISPWUR7";
pub(crate) const MAX_PROVIDER_WORKER_PAYLOAD_BYTES: usize = 60 * 1024;
pub(crate) use crate::provider_worker_descriptor_capability::PROVIDER_WORKER_DESCRIPTOR_ENVELOPE_LIMIT as MAX_PROVIDER_WORKER_DESCRIPTORS;

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ProviderWorkerRequestEnvelope {
    pub(crate) lease_id: String,
    pub(crate) sequence: usize,
    pub(crate) request_id: String,
    pub(crate) payload: Vec<u8>,
    pub(crate) payload_hash: String,
    pub(crate) descriptor_roles: Vec<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ProviderWorkerReplyEnvelope {
    pub(crate) lease_id: String,
    pub(crate) sequence: usize,
    pub(crate) request_id: String,
    pub(crate) worker_pid: u32,
    pub(crate) descriptor_count: usize,
    pub(crate) first_byte_sum: u32,
    pub(crate) dispatch_status: i64,
    pub(crate) request_payload_hash: String,
    pub(crate) descriptor_roles: Vec<String>,
    pub(crate) request_payload_length: usize,
    pub(crate) payload_hash: String,
    pub(crate) output_descriptor_count: usize,
    pub(crate) output_descriptor_roles: Vec<String>,
    pub(crate) output_descriptor_byte_lengths: Vec<usize>,
    pub(crate) output_descriptor_hashes: Vec<String>,
    pub(crate) output_descriptor_modes: Vec<String>,
    pub(crate) adapter_protocol: Vec<u8>,
    pub(crate) adapter_protocol_hash: String,
}

pub(crate) fn encode_provider_worker_request(
    lease_id: &str,
    sequence: usize,
    request_id: &str,
    payload: &[u8],
    descriptor_roles: &[&str],
) -> Result<Vec<u8>, String> {
    validate_frame_token(lease_id, "lease id")?;
    validate_frame_token(request_id, "request id")?;
    validate_payload(payload)?;
    validate_descriptor_roles(descriptor_roles)?;
    let payload_hash = fnv1a64_hex(payload);
    let role_manifest = render_role_manifest(descriptor_roles);
    let header = format!(
        "{PROVIDER_WORKER_REQUEST_MAGIC}\t{lease_id}\t{sequence}\t{request_id}\t{}\t{payload_hash}\t{}\t{role_manifest}\n",
        payload.len(),
        descriptor_roles.len()
    );
    let mut frame = Vec::with_capacity(header.len() + payload.len());
    frame.extend_from_slice(header.as_bytes());
    frame.extend_from_slice(payload);
    Ok(frame)
}

pub(crate) fn decode_provider_worker_request(
    frame: &[u8],
    received_descriptor_count: usize,
) -> Result<ProviderWorkerRequestEnvelope, String> {
    let header_end = frame
        .iter()
        .position(|byte| *byte == b'\n')
        .ok_or_else(|| "provider worker request header is unterminated".to_owned())?;
    let header = std::str::from_utf8(&frame[..header_end])
        .map_err(|_| "provider worker request header is not UTF-8".to_owned())?;
    let fields = header.split('\t').collect::<Vec<_>>();
    if fields.len() != 8 || fields[0] != PROVIDER_WORKER_REQUEST_MAGIC {
        return Err("provider worker request envelope is invalid".to_owned());
    }
    validate_frame_token(fields[1], "lease id")?;
    validate_frame_token(fields[3], "request id")?;
    let sequence = parse_usize(fields[2], "sequence")?;
    let payload_length = parse_usize(fields[4], "payload length")?;
    let declared_descriptor_count = parse_usize(fields[6], "descriptor count")?;
    if declared_descriptor_count != received_descriptor_count {
        return Err("provider worker descriptor count mismatch".to_owned());
    }
    let descriptor_roles = parse_role_manifest(fields[7], declared_descriptor_count)?;
    let payload = &frame[header_end + 1..];
    if payload.len() != payload_length {
        return Err("provider worker payload length mismatch".to_owned());
    }
    validate_payload(payload)?;
    let payload_hash = fnv1a64_hex(payload);
    if fields[5] != payload_hash {
        return Err("provider worker payload hash mismatch".to_owned());
    }
    Ok(ProviderWorkerRequestEnvelope {
        lease_id: fields[1].to_owned(),
        sequence,
        request_id: fields[3].to_owned(),
        payload: payload.to_vec(),
        payload_hash,
        descriptor_roles,
    })
}

pub(crate) struct ProviderWorkerReplyIdentity<'a> {
    pub(crate) lease_id: &'a str,
    pub(crate) sequence: usize,
    pub(crate) request_id: &'a str,
    pub(crate) worker_pid: u32,
    pub(crate) descriptor_count: usize,
    pub(crate) first_byte_sum: u32,
    pub(crate) dispatch_status: i64,
    pub(crate) request_payload_hash: &'a str,
    pub(crate) descriptor_roles: &'a [&'a str],
    pub(crate) output_descriptor_count: usize,
    pub(crate) output_descriptor_roles: &'a [&'a str],
    pub(crate) output_descriptor_byte_lengths: &'a [usize],
    pub(crate) output_descriptor_hashes: &'a [&'a str],
    pub(crate) output_descriptor_modes: &'a [&'a str],
}

pub(crate) fn encode_provider_worker_reply(
    identity: ProviderWorkerReplyIdentity<'_>,
    payload: &[u8],
    adapter_protocol: &[u8],
) -> Result<Vec<u8>, String> {
    validate_frame_token(identity.lease_id, "lease id")?;
    validate_frame_token(identity.request_id, "request id")?;
    validate_payload(payload)?;
    validate_descriptor_roles(identity.descriptor_roles)?;
    if identity.descriptor_count != identity.descriptor_roles.len() {
        return Err("provider worker reply descriptor role count mismatch".to_owned());
    }
    validate_descriptor_roles(identity.output_descriptor_roles)?;
    validate_payload(adapter_protocol)?;
    if identity.output_descriptor_count != identity.output_descriptor_roles.len() {
        return Err("provider worker output descriptor role count mismatch".to_owned());
    }
    validate_output_descriptor_metadata(
        identity.output_descriptor_count,
        identity.output_descriptor_byte_lengths,
        identity.output_descriptor_hashes,
        identity.output_descriptor_modes,
    )?;
    let payload_hash = fnv1a64_hex(payload);
    let adapter_protocol_hash = fnv1a64_hex(adapter_protocol);
    let roles = render_role_manifest(identity.descriptor_roles);
    let header = format!(
        "{PROVIDER_WORKER_REPLY_MAGIC}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{roles}\t{}\t{payload_hash}\t{}\t{}\t{}\t{}\t{}\t{}\t{adapter_protocol_hash}\n",
        identity.lease_id,
        identity.sequence,
        identity.request_id,
        identity.worker_pid,
        identity.descriptor_count,
        identity.first_byte_sum,
        identity.dispatch_status,
        identity.request_payload_hash,
        payload.len(),
        identity.output_descriptor_count,
        render_role_manifest(identity.output_descriptor_roles),
        render_usize_manifest(identity.output_descriptor_byte_lengths),
        render_string_manifest(identity.output_descriptor_hashes),
        render_string_manifest(identity.output_descriptor_modes),
        adapter_protocol.len(),
    );
    let mut frame = Vec::with_capacity(header.len() + adapter_protocol.len());
    frame.extend_from_slice(header.as_bytes());
    frame.extend_from_slice(adapter_protocol);
    Ok(frame)
}

#[cfg(unix)]
pub(crate) fn decode_provider_worker_failure(
    frame: &[u8],
    descriptor_count: usize,
) -> Result<Option<(&str, i32)>, String> {
    let Some(fields) = frame.strip_prefix(b"NUISPWUE1\t") else {
        return Ok(None);
    };
    if descriptor_count != 0 {
        return Err("provider worker error receipt carries descriptors".to_owned());
    }
    let (stage, status) = std::str::from_utf8(fields)
        .map_err(|_| "provider worker error receipt is not UTF-8")?
        .split_once('\t')
        .ok_or("provider worker error receipt is missing its status")?;
    validate_frame_token(stage, "failure stage")?;
    let status = status
        .parse()
        .map_err(|_| "provider worker error status is invalid")?;
    Ok(Some((stage, status)))
}

pub(crate) fn decode_provider_worker_reply(
    frame: &[u8],
    received_output_descriptor_count: usize,
) -> Result<ProviderWorkerReplyEnvelope, String> {
    let header_end = frame
        .iter()
        .position(|byte| *byte == b'\n')
        .ok_or_else(|| "provider worker reply header is unterminated".to_owned())?;
    let header = std::str::from_utf8(&frame[..header_end])
        .map_err(|_| "provider worker reply header is not UTF-8".to_owned())?;
    let fields = header.split('\t').collect::<Vec<_>>();
    if fields.len() != 19 || fields[0] != PROVIDER_WORKER_REPLY_MAGIC {
        return Err("provider worker reply envelope is invalid".to_owned());
    }
    validate_frame_token(fields[1], "reply lease id")?;
    validate_frame_token(fields[3], "reply request id")?;
    let descriptor_count = parse_usize(fields[5], "reply descriptor count")?;
    let dispatch_status = fields[7]
        .parse::<i64>()
        .map_err(|error| format!("provider worker dispatch status is invalid: {error}"))?;
    if dispatch_status <= 0 {
        return Err(format!(
            "provider worker dispatch was not granted: status {dispatch_status}"
        ));
    }
    let descriptor_roles = parse_role_manifest(fields[9], descriptor_count)?;
    let payload_length = parse_usize(fields[10], "reply payload length")?;
    let adapter_protocol_length = parse_usize(fields[17], "adapter protocol length")?;
    let adapter_protocol = &frame[header_end + 1..];
    if adapter_protocol.len() != adapter_protocol_length {
        return Err("provider worker reply payload length mismatch".to_owned());
    }
    validate_hash_token(fields[11], "reply request payload hash")?;
    validate_payload(adapter_protocol)?;
    let adapter_protocol_hash = fnv1a64_hex(adapter_protocol);
    if fields[18] != adapter_protocol_hash {
        return Err("provider worker adapter protocol hash mismatch".to_owned());
    }
    let output_descriptor_count = parse_usize(fields[12], "output descriptor count")?;
    if output_descriptor_count != received_output_descriptor_count {
        return Err("provider worker output descriptor count mismatch".to_owned());
    }
    let output_descriptor_roles = parse_role_manifest(fields[13], output_descriptor_count)?;
    let output_descriptor_byte_lengths = parse_usize_manifest(
        fields[14],
        output_descriptor_count,
        "output descriptor byte length",
    )?;
    let output_descriptor_hashes = parse_string_manifest(
        fields[15],
        output_descriptor_count,
        "output descriptor hash",
    )?;
    let output_descriptor_modes = parse_string_manifest(
        fields[16],
        output_descriptor_count,
        "output descriptor mode",
    )?;
    validate_output_descriptor_metadata(
        output_descriptor_count,
        &output_descriptor_byte_lengths,
        &output_descriptor_hashes
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        &output_descriptor_modes
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
    )?;
    Ok(ProviderWorkerReplyEnvelope {
        lease_id: fields[1].to_owned(),
        sequence: parse_usize(fields[2], "reply sequence")?,
        request_id: fields[3].to_owned(),
        worker_pid: fields[4]
            .parse::<u32>()
            .map_err(|error| format!("provider worker reply pid is invalid: {error}"))?,
        descriptor_count,
        first_byte_sum: fields[6]
            .parse::<u32>()
            .map_err(|error| format!("provider worker reply byte sum is invalid: {error}"))?,
        dispatch_status,
        request_payload_hash: fields[8].to_owned(),
        descriptor_roles,
        request_payload_length: payload_length,
        payload_hash: fields[11].to_owned(),
        output_descriptor_count,
        output_descriptor_roles,
        output_descriptor_byte_lengths,
        output_descriptor_hashes,
        output_descriptor_modes,
        adapter_protocol: adapter_protocol.to_vec(),
        adapter_protocol_hash,
    })
}

pub(crate) fn render_role_manifest(descriptor_roles: &[&str]) -> String {
    if descriptor_roles.is_empty() {
        "-".to_owned()
    } else {
        descriptor_roles.join(",")
    }
}

fn render_usize_manifest(values: &[usize]) -> String {
    if values.is_empty() {
        "-".to_owned()
    } else {
        values
            .iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join(",")
    }
}

fn render_string_manifest(values: &[&str]) -> String {
    if values.is_empty() {
        "-".to_owned()
    } else {
        values.join(",")
    }
}

fn parse_usize_manifest(
    value: &str,
    expected_count: usize,
    name: &str,
) -> Result<Vec<usize>, String> {
    parse_string_manifest(value, expected_count, name)?
        .iter()
        .map(|value| parse_usize(value, name))
        .collect()
}

fn parse_string_manifest(
    value: &str,
    expected_count: usize,
    name: &str,
) -> Result<Vec<String>, String> {
    let values = if value == "-" {
        Vec::new()
    } else {
        value.split(',').map(str::to_owned).collect::<Vec<_>>()
    };
    if values.len() != expected_count {
        return Err(format!("provider worker {name} manifest count mismatch"));
    }
    Ok(values)
}

fn validate_output_descriptor_metadata(
    count: usize,
    lengths: &[usize],
    hashes: &[&str],
    modes: &[&str],
) -> Result<(), String> {
    if lengths.len() != count || hashes.len() != count || modes.len() != count {
        return Err("provider worker output descriptor metadata count mismatch".to_owned());
    }
    for ((length, hash), mode) in lengths.iter().zip(hashes).zip(modes) {
        if *length == 0 {
            return Err("provider worker output descriptor length must be positive".to_owned());
        }
        validate_hash_token(hash, "output descriptor hash")?;
        validate_frame_token(mode, "output descriptor mode")?;
    }
    Ok(())
}

fn parse_role_manifest(value: &str, expected_count: usize) -> Result<Vec<String>, String> {
    let roles = if value == "-" {
        Vec::new()
    } else {
        value.split(',').map(str::to_owned).collect::<Vec<_>>()
    };
    if roles.len() != expected_count {
        return Err("provider worker descriptor role count mismatch".to_owned());
    }
    let borrowed = roles.iter().map(String::as_str).collect::<Vec<_>>();
    validate_descriptor_roles(&borrowed)?;
    Ok(roles)
}

fn validate_descriptor_roles(descriptor_roles: &[&str]) -> Result<(), String> {
    if descriptor_roles.len() > MAX_PROVIDER_WORKER_DESCRIPTORS {
        return Err("provider worker request has too many descriptor roles".to_owned());
    }
    for role in descriptor_roles {
        if role.is_empty()
            || !role.bytes().all(|byte| {
                byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b':' | b'_' | b'-')
            })
        {
            return Err(format!(
                "provider worker descriptor role `{role}` is invalid"
            ));
        }
    }
    Ok(())
}

pub(crate) fn validate_frame_token(value: &str, name: &str) -> Result<(), String> {
    if value.is_empty() || value.contains(['\t', '\r', '\n']) {
        return Err(format!("provider worker {name} is not frame-safe"));
    }
    Ok(())
}

fn validate_payload(payload: &[u8]) -> Result<(), String> {
    if payload.len() > MAX_PROVIDER_WORKER_PAYLOAD_BYTES {
        return Err("provider worker request payload is too large".to_owned());
    }
    Ok(())
}

fn validate_hash_token(value: &str, name: &str) -> Result<(), String> {
    if value.len() != 18
        || !value.starts_with("0x")
        || !value[2..].bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return Err(format!("provider worker {name} is invalid"));
    }
    Ok(())
}

fn parse_usize(value: &str, name: &str) -> Result<usize, String> {
    value
        .parse::<usize>()
        .map_err(|error| format!("provider worker {name} is invalid: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn envelope_round_trips_opaque_payload_and_ordered_roles() {
        let payload = [0, b'\n', b'\t', 0xff, 17];
        let encoded = encode_provider_worker_request(
            "lease:test",
            3,
            "request.test",
            &payload,
            &["control.model", "input.primary", "output.result"],
        )
        .expect("encode");
        let decoded = decode_provider_worker_request(&encoded, 3).expect("decode");
        assert_eq!(decoded.payload, payload);
        assert_eq!(decoded.payload_hash, fnv1a64_hex(&payload));
        assert_eq!(
            decoded.descriptor_roles,
            ["control.model", "input.primary", "output.result"]
        );
    }

    #[test]
    fn envelope_rejects_payload_or_role_count_tampering() {
        let mut encoded = encode_provider_worker_request(
            "lease:test",
            0,
            "request.test",
            &[1, 2, 3],
            &["input.primary"],
        )
        .expect("encode");
        *encoded.last_mut().expect("payload") ^= 1;
        assert!(decode_provider_worker_request(&encoded, 1)
            .expect_err("hash mismatch")
            .contains("payload hash mismatch"));
        assert!(decode_provider_worker_request(&encoded, 0)
            .expect_err("role count mismatch")
            .contains("descriptor count mismatch"));
    }

    #[test]
    fn reply_round_trips_opaque_payload_and_request_identity() {
        let payload = [0xff, 0, b'\n', 42];
        let request_payload_hash = fnv1a64_hex(&payload);
        let encoded = encode_provider_worker_reply(
            ProviderWorkerReplyIdentity {
                lease_id: "lease:test",
                sequence: 4,
                request_id: "request.test",
                worker_pid: 123,
                descriptor_count: 2,
                first_byte_sum: 46,
                dispatch_status: 5,
                request_payload_hash: &request_payload_hash,
                descriptor_roles: &["input.primary", "output.result"],
                output_descriptor_count: 2,
                output_descriptor_roles: &["output.result", "output.audit"],
                output_descriptor_byte_lengths: &[24, 8],
                output_descriptor_hashes: &["0x1111111111111111", "0x2222222222222222"],
                output_descriptor_modes: &["nuispfd1-result", "protocol-stdout"],
            },
            &payload,
            b"status=ready\n",
        )
        .expect("encode");
        let decoded = decode_provider_worker_reply(&encoded, 2).expect("decode");
        assert_eq!(decoded.request_payload_length, payload.len());
        assert_eq!(decoded.payload_hash, fnv1a64_hex(&payload));
        assert_eq!(decoded.descriptor_roles, ["input.primary", "output.result"]);
        assert_eq!(decoded.dispatch_status, 5);
        assert_eq!(decoded.request_payload_hash, fnv1a64_hex(&payload));
        assert_eq!(
            decoded.output_descriptor_roles,
            ["output.result", "output.audit"]
        );
        assert_eq!(decoded.output_descriptor_byte_lengths, [24, 8]);
        assert_eq!(
            decoded.output_descriptor_hashes,
            ["0x1111111111111111", "0x2222222222222222"]
        );
        assert_eq!(
            decoded.output_descriptor_modes,
            ["nuispfd1-result", "protocol-stdout"]
        );
        assert_eq!(decoded.adapter_protocol, b"status=ready\n");
    }

    #[test]
    fn reply_rejects_non_positive_nuis_dispatch_status() {
        let encoded = encode_provider_worker_reply(
            ProviderWorkerReplyIdentity {
                lease_id: "lease:test",
                sequence: 0,
                request_id: "request.test",
                worker_pid: 123,
                descriptor_count: 0,
                first_byte_sum: 0,
                dispatch_status: -7,
                request_payload_hash: "0x0123456789abcdef",
                descriptor_roles: &[],
                output_descriptor_count: 0,
                output_descriptor_roles: &[],
                output_descriptor_byte_lengths: &[],
                output_descriptor_hashes: &[],
                output_descriptor_modes: &[],
            },
            b"request",
            b"",
        )
        .expect("encode");
        assert!(decode_provider_worker_reply(&encoded, 0)
            .expect_err("negative Nuis status must fail closed")
            .contains("dispatch was not granted"));
    }
}
