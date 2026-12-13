//! Shared framing for static Nustar images. Decoding does not grant execution authority.
use std::path::Path;

pub const NUSTAR_MAGIC: &[u8; 8] = b"NUSTAR01";
pub const NUSTAR_FORMAT_VERSION: u16 = 1;

#[derive(Debug)]
pub struct Binary<'a> {
    pub manifest: &'a str,
    pub abi_tag: &'a str,
    pub machine_arch: &'a str,
    pub machine_os: &'a str,
    pub object_format: &'a str,
    pub calling_abi: &'a str,
    pub implementation_format: &'a str,
    pub implementation_blob: &'a [u8],
    pub implementation_checksum: u32,
}

pub fn decode<'a>(bytes: &'a [u8], source: &Path) -> Result<Binary<'a>, String> {
    let invalid = |reason: &str| format!("{}: {reason}", source.display());
    let header = bytes
        .get(..46)
        .ok_or_else(|| invalid("too short to be a nustar binary"))?;
    if &header[..8] != NUSTAR_MAGIC {
        return Err(invalid("does not start with the nustar binary magic"));
    }
    let version = u16::from_le_bytes(header[8..10].try_into().unwrap());
    if version != NUSTAR_FORMAT_VERSION {
        return Err(invalid(&format!(
            "unsupported nustar format version {version}; expected {NUSTAR_FORMAT_VERSION}"
        )));
    }
    let word = |offset| u32::from_le_bytes(header[offset..offset + 4].try_into().unwrap());
    let mut rest = &bytes[46..];
    let mut segment = |offset| {
        let len = word(offset) as usize;
        let data = rest
            .get(..len)
            .ok_or_else(|| invalid("invalid nustar binary length"))?;
        rest = &rest[len..];
        Ok::<_, String>(data)
    };
    let mut string = |offset, label: &str| {
        std::str::from_utf8(segment(offset)?)
            .map_err(|_| invalid(&format!("invalid utf-8 in {label} segment")))
    };
    let manifest = string(10, "manifest")?;
    let abi_tag = string(14, "ABI tag")?;
    let machine_arch = string(18, "machine arch")?;
    let machine_os = string(22, "machine os")?;
    let object_format = string(26, "object format")?;
    let calling_abi = string(30, "calling ABI")?;
    let implementation_format = string(34, "implementation format")?;
    let implementation_blob = segment(38)?;
    if !rest.is_empty() {
        return Err(invalid("invalid nustar binary length"));
    }
    let implementation_checksum = word(42);
    let actual = checksum(implementation_blob);
    if implementation_checksum != actual {
        return Err(invalid(&format!(
            "mismatched implementation checksum: header={implementation_checksum}, actual={actual}"
        )));
    }
    Ok(Binary {
        manifest,
        abi_tag,
        machine_arch,
        machine_os,
        object_format,
        calling_abi,
        implementation_format,
        implementation_blob,
        implementation_checksum,
    })
}

pub fn checksum(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0u32, |acc, byte| {
        acc.wrapping_mul(16777619).wrapping_add(*byte as u32)
    })
}

pub fn current_machine_arch() -> &'static str {
    match std::env::consts::ARCH {
        "aarch64" => "arm64",
        other => other,
    }
}

pub fn current_machine_os() -> &'static str {
    match std::env::consts::OS {
        "macos" => "darwin",
        other => other,
    }
}

pub fn current_object_format() -> &'static str {
    match std::env::consts::OS {
        "macos" => "mach-o",
        "linux" => "elf",
        "windows" => "coff",
        _ => "unknown",
    }
}

pub fn current_calling_abi() -> &'static str {
    match (current_machine_arch(), current_machine_os()) {
        ("arm64", "darwin") => "aapcs64-darwin",
        ("arm64", _) => "aapcs64",
        ("x86_64", "windows") => "win64",
        ("x86_64", _) => "sysv64",
        _ => "unknown",
    }
}
