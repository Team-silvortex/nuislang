//! In-memory view of a linked NSB. Build paths in the capsule are diagnostic
//! strings, not inputs. This layer neither loads a provider nor executes code.
use crate::error::ArtifactError;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

#[cfg(test)]
#[path = "nsb_tests.rs"]
mod tests;

const HEADER: usize = 64;
const CHECKSUM: usize = 56;
const END: &[u8] = b"\n# nuis-nsld-container-end-v1\n";
const ENTRY: &str = "nuis-native-entry-code";
const SLOTS: &str = "nsld-binding-slots";
type Result<T> = std::result::Result<T, ArtifactError>;

#[derive(Debug)]
pub struct Image<'a> {
    pub compiled_artifact: &'a [u8],
    pub backends: Vec<Backend<'a>>,
    /// Older capsules may omit the inline clock; a clocked launch must require it.
    pub clock: Option<crate::ClockProtocol>,
}

#[derive(Debug)]
pub struct Backend<'a> {
    pub domain: &'a str,
    pub family: &'a str,
    pub target: &'a str,
    pub format: &'a str,
    pub bytes: &'a [u8],
}

fn error(reason: &str) -> ArtifactError {
    ArtifactError::new(format!("nsb: {reason}"))
}

/// Nsld v1 section and symbol hashes, distinct from the final image checksum.
pub fn fnv1a64_hex(bytes: &[u8]) -> String {
    let mut hash = 0xcbf29ce484222325_u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("0x{hash:016x}")
}

fn header(bytes: &[u8]) -> Result<usize> {
    let h = bytes
        .get(..HEADER)
        .ok_or_else(|| error("truncated header"))?;
    let u32_at = |p| u32::from_le_bytes(h[p..p + 4].try_into().unwrap());
    let u64_at = |p| u64::from_le_bytes(h[p..p + 8].try_into().unwrap());
    if &h[..8] != b"NUIFIMG\0"
        || u32_at(8) != 1
        || u32_at(12) != HEADER as u32
        || u64_at(32) != HEADER as u64
        || u32_at(16) < 2
    {
        return Err(error("unsupported image header"));
    }
    let alignment = u32_at(20) as usize;
    if !alignment.is_power_of_two() || u64_at(24) != (bytes.len() - HEADER) as u64 {
        return Err(error("invalid payload span or alignment"));
    }
    Ok(alignment)
}

// The reserved last header word covers the final, relocated image. It
// detects corruption, not provenance. Zero denotes an older unsealed image.
fn checksum(bytes: &[u8]) -> [u8; 8] {
    let mut hash = Sha256::new();
    hash.update(&bytes[..CHECKSUM]);
    hash.update(&bytes[HEADER..]);
    hash.finalize()[..8].try_into().unwrap()
}

/// Call only after applying all image relocations.
pub fn seal_image(bytes: &mut [u8]) -> Result<()> {
    header(bytes)?;
    let digest = checksum(bytes);
    if digest == [0; 8] {
        return Err(error("reserved checksum"));
    }
    bytes[CHECKSUM..HEADER].copy_from_slice(&digest);
    Ok(())
}

// Nsld's canonical capsule uses one key per line. Only protocol identifiers,
// counts and offsets are consumed; do not interpret quoted paths or comments.
#[derive(Default)]
struct Row<'a>(BTreeMap<&'a str, &'a str>);

impl<'a> Row<'a> {
    fn id(&self, key: &str) -> Result<&'a str> {
        self.0
            .get(key)
            .and_then(|v| v.strip_prefix('"')?.strip_suffix('"'))
            .filter(|s| !s.is_empty() && !s.contains(['"', '\\']))
            .ok_or_else(|| error(&format!("invalid identifier {key}")))
    }

    fn number(&self, key: &str) -> Result<usize> {
        self.0
            .get(key)
            .and_then(|n| n.parse().ok())
            .ok_or_else(|| error(&format!("invalid integer {key}")))
    }
}

#[derive(Default)]
struct Capsule<'a> {
    root: Row<'a>,
    metadata: Vec<Row<'a>>,
    sections: Vec<Row<'a>>,
    symbols: Vec<Row<'a>>,
    relocations: Vec<Row<'a>>,
    backends: Vec<Row<'a>>,
}

impl<'a> Capsule<'a> {
    fn parse(source: &'a str) -> Result<Self> {
        let mut capsule = Self::default();
        let mut row = Some(&mut capsule.root);
        for line in source
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
        {
            if line.starts_with("[[") {
                let table = match line {
                    "[[metadata_binding]]" => &mut capsule.metadata,
                    "[[section]]" => &mut capsule.sections,
                    "[[loader_symbol]]" => &mut capsule.symbols,
                    "[[relocation]]" => &mut capsule.relocations,
                    "[[backend_artifact_payload]]" => &mut capsule.backends,
                    _ => {
                        row = None;
                        continue;
                    }
                };
                table.push(Row::default());
                row = table.last_mut();
            } else if let Some(fields) = row.as_deref_mut() {
                let (key, value) = line.split_once('=').ok_or_else(|| error("invalid field"))?;
                if fields.0.insert(key.trim(), value.trim()).is_some() {
                    return Err(error("duplicate field"));
                }
            }
        }
        let root = &capsule.root;
        if root.id("schema")? != "nuis-nsld-container-v1"
            || root.number("schema_version")? != 1
            || root.id("container_magic")? != "NUISNSLD"
            || root.number("container_version")? != 1
            || root.id("container_kind")? != "deterministic-hetero-container"
            || root.id("producer")? != "nsld"
            || root.0.get("ready") != Some(&"true")
            || !matches!(
                root.id("loader_readiness")?,
                "self-contained" | "host-assisted"
            )
        {
            return Err(error("unsupported or blocked container"));
        }
        for (key, actual) in [
            ("section_count", capsule.sections.len()),
            ("loader_symbol_count", capsule.symbols.len()),
            ("relocation_count", capsule.relocations.len()),
            ("backend_artifact_payload_count", capsule.backends.len()),
        ] {
            if root.number(key)? != actual {
                return Err(error(&format!("mismatched {key}")));
            }
        }
        Ok(capsule)
    }

    fn clock(&self, source: &str) -> Result<Option<crate::ClockProtocol>> {
        if !self.root.0.contains_key("clock_protocol_inline") {
            return Ok(None);
        }
        let inline = crate::toml::parse_optional_toml_string(source, "clock_protocol_inline")
            .ok_or_else(|| error("invalid inline clock"))?;
        let clock =
            crate::parse_clock_protocol_from_source(&inline, std::path::Path::new("<nsb-clock>"))?;
        let mut roots = self
            .metadata
            .iter()
            .filter(|row| row.id("binding_id").ok() == Some("runtime.clock-root"));
        let root = roots.next().ok_or_else(|| error("missing clock root"))?;
        if roots.next().is_some()
            || self.root.number("metadata_binding_count")? != self.metadata.len()
            || root.id("contract")? != "nuis-clock-protocol-v1"
            || root.id("contract")? != clock.schema
            || root.id("validation_status")? != "verified"
            || root.0.get("required") != Some(&"true")
            || !clock.validation_valid
            || root.number("value_count")? != 1 + clock.domains.len() + clock.edges.len()
            || root.id("value_hash")? != clock.binding_hash()
            || clock.domains.iter().enumerate().any(|(i, d)| d.index != i)
            || clock.edges.iter().enumerate().any(|(i, e)| e.index != i)
        {
            return Err(error("clock root mismatch"));
        }
        Ok(Some(clock))
    }
}

struct Section<'a> {
    kind: &'a str,
    offset: usize,
    bytes: &'a [u8],
}

fn checked_slice(bytes: &[u8], start: usize, size: usize) -> Result<&[u8]> {
    start
        .checked_add(size)
        .and_then(|end| bytes.get(start..end))
        .ok_or_else(|| error("range outside payload"))
}

fn verify_bindings<'a>(
    capsule: &Capsule<'a>,
    sections: &BTreeMap<&'a str, Section<'a>>,
    base: usize,
) -> Result<BTreeSet<&'a str>> {
    let mut symbols = BTreeMap::new();
    let mut dispatch = BTreeSet::new();
    let mut entry_seen = false;
    for symbol in &capsule.symbols {
        let id = symbol.id("section_id")?;
        let section = sections
            .get(id)
            .ok_or_else(|| error("unknown symbol section"))?;
        let offset = symbol.number("offset")?;
        let size = symbol.number("size_bytes")?;
        let (prefix, binding_kind) = match symbol.id("symbol_kind")? {
            "lifecycle-bootstrap"
                if section.kind == ENTRY
                    && !entry_seen
                    && id == capsule.root.id("loader_entry_section_id")? =>
            {
                entry_seen = true;
                (8, "lifecycle-entry-binding")
            }
            "hetero-node-dispatch"
                if section.kind == "hetero-data-segment"
                    || section.kind.ends_with("lowering-sidecar-input") =>
            {
                dispatch.insert(id);
                (0, "hetero-node-binding")
            }
            "native-object-output" if section.kind == "native-object-output" => {
                (0, "native-object-binding")
            }
            _ => return Err(error("invalid loader symbol target")),
        };
        if offset.checked_sub(section.offset) != Some(prefix)
            || size == 0
            || size.checked_add(prefix) != Some(section.bytes.len())
            || symbols
                .insert(symbol.id("symbol_id")?, (offset, binding_kind))
                .is_some()
        {
            return Err(error("invalid or duplicate loader symbol"));
        }
        if symbol.id("payload_hash")? != fnv1a64_hex(&section.bytes[prefix..]) {
            return Err(error("loader symbol hash mismatch"));
        }
    }
    let mut slots = BTreeSet::new();
    for binding in &capsule.relocations {
        let (target, kind) = symbols
            .remove(binding.id("target_symbol_id")?)
            .ok_or_else(|| error("unknown or repeated binding target"))?;
        let section = sections
            .get(binding.id("source_section_id")?)
            .ok_or_else(|| error("unknown binding section"))?;
        let offset = binding.number("source_offset")?;
        let relative = offset
            .checked_sub(section.offset)
            .ok_or_else(|| error("slot before section"))?;
        let bootstrap = kind == "lifecycle-entry-binding";
        let slot_kind = if bootstrap { ENTRY } else { SLOTS };
        if section.kind != slot_kind
            || binding.id("relocation_kind")? != kind
            || (bootstrap && relative != 0)
            || relative % 8 != 0
            || !slots.insert(offset)
            || binding.number("addend")? != 0
        {
            return Err(error("invalid binding slot"));
        }
        let slot = checked_slice(section.bytes, relative, 8)?;
        if slot != ((base + target) as u64).to_le_bytes() {
            return Err(error("binding address mismatch"));
        }
    }
    if !entry_seen || !symbols.is_empty() {
        return Err(error("incomplete loader bindings"));
    }
    Ok(dispatch)
}

/// Validate a complete image and borrow its embedded host and provider data.
/// No layout report, build directory or filesystem resolver is needed.
pub fn decode_image(bytes: &[u8]) -> Result<Image<'_>> {
    let alignment = header(bytes)?;
    let digest = &bytes[CHECKSUM..HEADER];
    if digest == [0; 8] || digest != checksum(bytes) {
        return Err(error("missing or mismatched image checksum"));
    }
    let end = bytes[HEADER..]
        .windows(END.len())
        .position(|w| w == END)
        .map(|n| n + HEADER)
        .ok_or_else(|| error("missing capsule end"))?;
    let source =
        std::str::from_utf8(&bytes[HEADER..end]).map_err(|_| error("invalid capsule UTF-8"))?;
    let capsule = Capsule::parse(source)?;
    let length = end + END.len() - HEADER;
    let aligned = length
        .checked_add(alignment - 1)
        .ok_or_else(|| error("alignment overflow"))?
        & !(alignment - 1);
    let base = HEADER
        .checked_add(aligned)
        .ok_or_else(|| error("payload offset overflow"))?;
    if bytes
        .get(end + END.len()..base)
        .is_none_or(|pad| pad.iter().any(|b| *b != 0))
    {
        return Err(error("invalid capsule padding"));
    }
    let payload = checked_slice(bytes, base, capsule.root.number("payload_size_bytes")?)?;
    let mut sections = BTreeMap::new();
    let mut host = None;
    let mut cursor = 0;
    for (index, row) in capsule.sections.iter().enumerate() {
        let kind = row.id("section_kind")?;
        let id = row.id("section_id")?;
        let offset = row.number("offset")?;
        if row.number("order_index")? != index || offset != cursor {
            return Err(error("non-contiguous section directory"));
        }
        let data = checked_slice(payload, offset, row.number("size_bytes")?)?;
        // Only these two section kinds contain mutable address slots.
        if !matches!(kind, ENTRY | SLOTS) && row.id("payload_hash")? != fnv1a64_hex(data) {
            return Err(error("immutable section hash mismatch"));
        }
        if kind == "compiled-artifact" && (data.is_empty() || host.replace(data).is_some()) {
            return Err(error("invalid or duplicate host artifact"));
        }
        if sections
            .insert(
                id,
                Section {
                    kind,
                    offset,
                    bytes: data,
                },
            )
            .is_some()
        {
            return Err(error("duplicate section id"));
        }
        cursor += data.len();
    }
    if cursor != payload.len() {
        return Err(error("incomplete section directory"));
    }
    let dispatch = verify_bindings(&capsule, &sections, base)?;
    let mut keys = BTreeSet::new();
    let mut backends = Vec::new();
    for row in &capsule.backends {
        let domain = row.id("domain_family")?;
        let family = row.id("backend_family")?;
        let target = row.id("target_device")?;
        if row.id("payload_id")? != format!("backend-artifact:{domain}:{family}:{target}")
            || !keys.insert((domain, family, target))
        {
            return Err(error("invalid or duplicate backend identity"));
        }
        let id = row.id("data_section_id")?;
        let section = sections
            .get(id)
            .ok_or_else(|| error("unknown backend section"))?;
        if row.id("role_status")? != "ready"
            || section.kind != "hetero-data-segment"
            || !dispatch.contains(id)
        {
            return Err(error("unbound backend data"));
        }
        backends.push(Backend {
            domain,
            family,
            target,
            format: row.id("payload_format")?,
            bytes: section.bytes,
        });
    }
    Ok(Image {
        clock: capsule.clock(source)?,
        compiled_artifact: host.ok_or_else(|| error("missing host artifact"))?,
        backends,
    })
}
