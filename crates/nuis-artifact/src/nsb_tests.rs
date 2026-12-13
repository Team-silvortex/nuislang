use super::*;

fn fixture(change: impl FnOnce(&mut String)) -> Vec<u8> {
    let mut capsule = format!(
        r#"schema = "nuis-nsld-container-v1"
schema_version = 1
container_kind = "deterministic-hetero-container"
producer = "nsld"
ready = true
container_magic = "NUISNSLD"
container_version = 1
loader_readiness = "self-contained"
loader_entry_section_id = "entry"
section_count = 4
loader_symbol_count = 2
relocation_count = 2
backend_artifact_payload_count = 1
payload_size_bytes = 25

[[loader_symbol]]
symbol_id = "start"
symbol_kind = "lifecycle-bootstrap"
section_id = "entry"
offset = 16
size_bytes = 1
payload_hash = "{start}"

[[loader_symbol]]
symbol_id = "work"
symbol_kind = "hetero-node-dispatch"
section_id = "code"
offset = 4
size_bytes = 4
payload_hash = "{code}"

[[relocation]]
relocation_kind = "lifecycle-entry-binding"
target_symbol_id = "start"
source_section_id = "entry"
source_offset = 8
addend = 0

[[relocation]]
relocation_kind = "hetero-node-binding"
target_symbol_id = "work"
source_section_id = "slots"
source_offset = 17
addend = 0

[[backend_artifact_payload]]
payload_id = "backend-artifact:test:portable:unit"
domain_family = "test"
backend_family = "portable"
target_device = "unit"
payload_format = "test-v1"
data_section_id = "code"
role_status = "ready"

[[section]]
order_index = 0
section_id = "host"
section_kind = "compiled-artifact"
payload_hash = "{host}"
offset = 0
size_bytes = 4

[[section]]
order_index = 1
section_id = "code"
section_kind = "hetero-data-segment"
payload_hash = "{code}"
offset = 4
size_bytes = 4

[[section]]
order_index = 2
section_id = "entry"
section_kind = "nuis-native-entry-code"
offset = 8
size_bytes = 9

[[section]]
order_index = 3
section_id = "slots"
section_kind = "nsld-binding-slots"
offset = 17
size_bytes = 8
"#,
        start = fnv1a64_hex(&[1]),
        host = fnv1a64_hex(b"HOST"),
        code = fnv1a64_hex(b"CODE")
    );
    change(&mut capsule);
    let mut bytes = b"NUIFIMG\0".to_vec();
    for word in [1_u32, 64, 2, 16] {
        bytes.extend(word.to_le_bytes());
    }
    bytes.resize(HEADER, 0);
    bytes[32..40].copy_from_slice(&64_u64.to_le_bytes());
    bytes.extend(capsule.as_bytes());
    bytes.extend(END);
    bytes.resize(bytes.len().next_multiple_of(16), 0);
    let base = bytes.len() as u64;
    bytes.extend(b"HOSTCODE");
    bytes.extend((base + 16).to_le_bytes());
    bytes.push(1);
    bytes.extend((base + 4).to_le_bytes());
    let span = (bytes.len() - HEADER) as u64;
    bytes[24..32].copy_from_slice(&span.to_le_bytes());
    seal_image(&mut bytes).unwrap();
    bytes
}

#[test]
fn borrows_host_and_device_without_any_source_paths() {
    let bytes = fixture(|_| {});
    let view = decode_image(&bytes).unwrap();
    assert_eq!(view.compiled_artifact, b"HOST");
    let [backend] = view.backends.as_slice() else {
        panic!()
    };
    assert_eq!(backend.bytes, b"CODE");
    assert_eq!(backend.bytes.as_ptr(), bytes[bytes.len() - 21..].as_ptr());
    assert_eq!(
        (backend.domain, backend.family, backend.target),
        ("test", "portable", "unit")
    );
}

#[test]
fn rejects_truncation_trailing_bytes_and_unsealed_or_changed_images() {
    let bytes = fixture(|_| {});
    for len in 0..bytes.len() {
        assert!(decode_image(&bytes[..len]).is_err());
    }
    let mut extra = bytes.clone();
    extra.push(0);
    assert!(decode_image(&extra).is_err());
    let mut old = bytes.clone();
    old[CHECKSUM..HEADER].fill(0);
    assert!(decode_image(&old).unwrap_err().0.contains("checksum"));
    for index in [40, 56, 75, bytes.len() - 21, bytes.len() - 1] {
        let mut changed = bytes.clone();
        changed[index] ^= 1;
        assert!(decode_image(&changed).unwrap_err().0.contains("checksum"));
    }
}

#[test]
fn rejects_resealed_stale_bytes_and_relocation_targets() {
    let bytes = fixture(|_| {});
    for (index, reason) in [
        (25, "section hash"),
        (21, "section hash"),
        (9, "symbol hash"),
        (8, "binding address"),
    ] {
        let mut changed = bytes.clone();
        changed[bytes.len() - index] ^= 1;
        seal_image(&mut changed).unwrap();
        assert!(decode_image(&changed).unwrap_err().0.contains(reason));
    }
}

#[test]
fn rejects_resealed_inconsistent_directory_without_guessing_a_backend() {
    for (from, to, reason) in [
        ("section_count = 4", "section_count = 5", "section_count"),
        ("order_index = 1", "order_index = 0", "non-contiguous"),
        (
            "size_bytes = 25",
            "size_bytes = 18446744073709551615",
            "payload",
        ),
        ("source_offset = 17", "source_offset = 18", "binding slot"),
        (
            "data_section_id = \"code\"",
            "data_section_id = \"missing\"",
            "unknown backend",
        ),
        (
            "data_section_id = \"code\"",
            "data_section_id = \"host\"",
            "unbound backend",
        ),
        (
            "role_status = \"ready\"",
            "role_status = \"partial\"",
            "unbound backend",
        ),
        (
            "role_status = \"ready\"",
            "role_status = \"ready\"\nrole_status = \"ready\"",
            "duplicate field",
        ),
    ] {
        let bytes = fixture(|s| *s = s.replacen(from, to, 1));
        let err = decode_image(&bytes).unwrap_err();
        assert!(err.0.contains(reason), "{from}: {err}");
    }
    let duplicate = fixture(|s| {
        let row = s
            [s.find("[[backend_artifact_payload]]").unwrap()..s.find("[[section]]").unwrap()]
            .to_owned();
        *s = s.replace(
            "backend_artifact_payload_count = 1",
            "backend_artifact_payload_count = 2",
        );
        s.push_str(&row);
    });
    assert!(decode_image(&duplicate)
        .unwrap_err()
        .0
        .contains("duplicate backend"));
}
