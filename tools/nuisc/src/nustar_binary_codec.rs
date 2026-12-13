use std::{fs, path::Path};

use crate::registry::NustarPackageManifest;
use nuis_artifact::nustar::{
    checksum, current_calling_abi, current_machine_arch, current_machine_os, current_object_format,
};

use super::manifest::{parse_manifest_text, render_manifest, validate_manifest_for_packaging};
use super::{NustarBinary, NUSTAR_FORMAT_VERSION, NUSTAR_MAGIC};

pub fn encode(binary: &NustarBinary) -> Vec<u8> {
    let manifest = render_manifest(&binary.manifest);
    let abi = binary.abi_tag.as_bytes();
    let machine_arch = binary.machine_arch.as_bytes();
    let machine_os = binary.machine_os.as_bytes();
    let object_format = binary.object_format.as_bytes();
    let calling_abi = binary.calling_abi.as_bytes();
    let format = binary.implementation_format.as_bytes();
    let blob = &binary.implementation_blob;

    let mut out = Vec::with_capacity(
        46 + manifest.len()
            + abi.len()
            + machine_arch.len()
            + machine_os.len()
            + object_format.len()
            + calling_abi.len()
            + format.len()
            + blob.len(),
    );
    out.extend_from_slice(NUSTAR_MAGIC);
    out.extend_from_slice(&binary.format_version.to_le_bytes());
    out.extend_from_slice(&(manifest.len() as u32).to_le_bytes());
    out.extend_from_slice(&(abi.len() as u32).to_le_bytes());
    out.extend_from_slice(&(machine_arch.len() as u32).to_le_bytes());
    out.extend_from_slice(&(machine_os.len() as u32).to_le_bytes());
    out.extend_from_slice(&(object_format.len() as u32).to_le_bytes());
    out.extend_from_slice(&(calling_abi.len() as u32).to_le_bytes());
    out.extend_from_slice(&(format.len() as u32).to_le_bytes());
    out.extend_from_slice(&(blob.len() as u32).to_le_bytes());
    out.extend_from_slice(&binary.implementation_checksum.to_le_bytes());
    out.extend_from_slice(manifest.as_bytes());
    out.extend_from_slice(abi);
    out.extend_from_slice(machine_arch);
    out.extend_from_slice(machine_os);
    out.extend_from_slice(object_format);
    out.extend_from_slice(calling_abi);
    out.extend_from_slice(format);
    out.extend_from_slice(blob);
    out
}

pub fn decode(bytes: &[u8], source: &Path) -> Result<NustarBinary, String> {
    let binary = nuis_artifact::nustar::decode(bytes, source)?;
    let manifest = parse_manifest_text(binary.manifest, source)?;
    validate_manifest_for_packaging(&manifest).map_err(|error| {
        format!(
            "`{}` failed manifest ABI packaging validation: {error}",
            source.display()
        )
    })?;

    Ok(NustarBinary {
        manifest,
        format_version: NUSTAR_FORMAT_VERSION,
        abi_tag: binary.abi_tag.into(),
        machine_arch: binary.machine_arch.into(),
        machine_os: binary.machine_os.into(),
        object_format: binary.object_format.into(),
        calling_abi: binary.calling_abi.into(),
        implementation_format: binary.implementation_format.into(),
        implementation_blob: binary.implementation_blob.into(),
        implementation_checksum: binary.implementation_checksum,
    })
}

pub fn write_to_path(path: &Path, binary: &NustarBinary) -> Result<(), String> {
    fs::write(path, encode(binary))
        .map_err(|error| format!("failed to write `{}`: {error}", path.display()))
}

pub fn read_from_path(path: &Path) -> Result<NustarBinary, String> {
    let bytes =
        fs::read(path).map_err(|error| format!("failed to read `{}`: {error}", path.display()))?;
    decode(&bytes, path)
}

pub fn default_binary(
    manifest: NustarPackageManifest,
    implementation_blob: Vec<u8>,
) -> NustarBinary {
    let implementation_checksum = checksum(&implementation_blob);
    NustarBinary {
        manifest,
        format_version: NUSTAR_FORMAT_VERSION,
        abi_tag: "nustar-abi-v1".to_owned(),
        machine_arch: current_machine_arch().to_owned(),
        machine_os: current_machine_os().to_owned(),
        object_format: current_object_format().to_owned(),
        calling_abi: current_calling_abi().to_owned(),
        implementation_format: "nustar-impl-stub-v1".to_owned(),
        implementation_blob,
        implementation_checksum,
    }
}

pub fn machine_abi_matches_host(binary: &NustarBinary) -> bool {
    binary.machine_arch == current_machine_arch()
        && binary.machine_os == current_machine_os()
        && binary.object_format == current_object_format()
        && binary.calling_abi == current_calling_abi()
}
