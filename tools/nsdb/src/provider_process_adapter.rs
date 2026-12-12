use crate::{
    provider_prepared_input::PreparedProviderInput, provider_request::ProviderRequest,
    provider_sample_artifact::fnv1a64_hex, provider_sample_execute::resolve_provider_payload_path,
};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::SystemTime,
};

pub(crate) const PROVIDER_PROCESS_ADAPTER_CACHE_CONTRACT: &str =
    "nuis-provider-process-adapter-cache-v1";

pub(crate) struct PreparedProviderProcessAdapter {
    source_path: PathBuf,
    executable_path: PathBuf,
    pub(crate) contract: &'static str,
    pub(crate) executable_hash: String,
}

impl PreparedProviderProcessAdapter {
    pub(crate) fn executable_path(&self) -> &Path {
        &self.executable_path
    }
}

pub(crate) struct ResolvedProviderProcessAdapter<'a> {
    image: &'a PreparedProviderProcessAdapter,
    pub(crate) cache_identity: &'a str,
    pub(crate) cache_status: &'static str,
}

impl ResolvedProviderProcessAdapter<'_> {
    pub(crate) fn executable_path(&self) -> &Path {
        self.image.executable_path()
    }

    pub(crate) fn executable_hash(&self) -> &str {
        &self.image.executable_hash
    }

    pub(crate) fn contract(&self) -> &'static str {
        self.image.contract
    }
}

#[derive(Default)]
pub(crate) struct ProviderProcessAdapterCache {
    images: BTreeMap<String, PreparedProviderProcessAdapter>,
}

impl ProviderProcessAdapterCache {
    pub(crate) fn resolve_c(
        &mut self,
        stem: &str,
        source: &str,
        contract: &'static str,
    ) -> Result<ResolvedProviderProcessAdapter<'_>, String> {
        self.resolve_c_with_libraries(stem, source, contract, &[])
    }

    pub(crate) fn resolve_c_with_libraries(
        &mut self,
        stem: &str,
        source: &str,
        contract: &'static str,
        libraries: &[&str],
    ) -> Result<ResolvedProviderProcessAdapter<'_>, String> {
        if libraries.iter().any(|library| {
            library.is_empty()
                || !library
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
        }) {
            return Err("C ABI provider adapter library name is invalid".to_owned());
        }
        let mut identity_features = vec!["abi:c"];
        identity_features.extend(libraries.iter().copied());
        let identity = process_adapter_cache_identity(source, contract, &identity_features);
        let cache_status = if self.images.contains_key(&identity) {
            "hit"
        } else {
            let image = compile_c_process_adapter(stem, source, contract, libraries)?;
            self.images.insert(identity.clone(), image);
            "compiled"
        };
        resolved_process_adapter(&self.images, &identity, cache_status)
    }

    pub(crate) fn resolve_objc(
        &mut self,
        stem: &str,
        source: &str,
        contract: &'static str,
        frameworks: &[&str],
    ) -> Result<ResolvedProviderProcessAdapter<'_>, String> {
        let identity = process_adapter_cache_identity(source, contract, frameworks);
        let cache_status = if self.images.contains_key(&identity) {
            "hit"
        } else {
            let image = compile_objc_process_adapter(stem, source, contract, frameworks)?;
            self.images.insert(identity.clone(), image);
            "compiled"
        };
        resolved_process_adapter(&self.images, &identity, cache_status)
    }
}

fn resolved_process_adapter<'a>(
    images: &'a BTreeMap<String, PreparedProviderProcessAdapter>,
    identity: &str,
    cache_status: &'static str,
) -> Result<ResolvedProviderProcessAdapter<'a>, String> {
    let (cache_identity, image) = images
        .get_key_value(identity)
        .ok_or_else(|| "provider process adapter cache insertion failed".to_owned())?;
    Ok(ResolvedProviderProcessAdapter {
        image,
        cache_identity,
        cache_status,
    })
}

fn process_adapter_cache_identity(source: &str, contract: &str, frameworks: &[&str]) -> String {
    let manifest = format!(
        "contract={contract}\ntarget={}-{}\nframeworks={}\nsource={source}",
        std::env::consts::OS,
        std::env::consts::ARCH,
        frameworks.join(",")
    );
    format!("adapter:{}", fnv1a64_hex(manifest.as_bytes()))
}

fn compile_objc_process_adapter(
    stem: &str,
    source: &str,
    contract: &'static str,
    frameworks: &[&str],
) -> Result<PreparedProviderProcessAdapter, String> {
    let nonce = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let stem = format!("nuis-nsdb-{stem}-{}-{nonce}", std::process::id());
    let temp = std::env::temp_dir();
    let source_path = temp.join(format!("{stem}.m"));
    let executable_path = temp.join(stem);
    fs::write(&source_path, source)
        .map_err(|error| format!("failed to materialize provider adapter source: {error}"))?;
    let mut command = Command::new("clang");
    command.args(["-fobjc-arc", "-fblocks"]);
    for framework in frameworks {
        command.args(["-framework", framework]);
    }
    let compile = command
        .arg(&source_path)
        .arg("-o")
        .arg(&executable_path)
        .output()
        .map_err(|error| format!("failed to launch provider adapter compiler: {error}"))?;
    if !compile.status.success() {
        return Err(format!(
            "provider adapter compilation failed: {}",
            String::from_utf8_lossy(&compile.stderr).trim()
        ));
    }
    let executable = fs::read(&executable_path)
        .map_err(|error| format!("failed to hash provider adapter executable: {error}"))?;
    Ok(PreparedProviderProcessAdapter {
        source_path,
        executable_path,
        contract,
        executable_hash: fnv1a64_hex(&executable),
    })
}

fn compile_c_process_adapter(
    stem: &str,
    source: &str,
    contract: &'static str,
    libraries: &[&str],
) -> Result<PreparedProviderProcessAdapter, String> {
    let nonce = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let stem = format!("nuis-nsdb-{stem}-{}-{nonce}", std::process::id());
    let temp = std::env::temp_dir();
    let source_path = temp.join(format!("{stem}.c"));
    let executable_path = temp.join(stem);
    fs::write(&source_path, source)
        .map_err(|error| format!("failed to materialize provider adapter source: {error}"))?;
    let compiler = std::env::var_os("CC").unwrap_or_else(|| "cc".into());
    let mut command = Command::new(compiler);
    command.arg(&source_path).arg("-o").arg(&executable_path);
    for library in libraries {
        command.arg(format!("-l{library}"));
    }
    let compile = command
        .output()
        .map_err(|error| format!("failed to launch C ABI adapter compiler: {error}"))?;
    if !compile.status.success() {
        return Err(format!(
            "C ABI provider adapter compilation failed: {}",
            String::from_utf8_lossy(&compile.stderr).trim()
        ));
    }
    let executable = fs::read(&executable_path)
        .map_err(|error| format!("failed to hash C ABI provider adapter executable: {error}"))?;
    Ok(PreparedProviderProcessAdapter {
        source_path,
        executable_path,
        contract,
        executable_hash: fnv1a64_hex(&executable),
    })
}

impl Drop for PreparedProviderProcessAdapter {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.source_path);
        let _ = fs::remove_file(&self.executable_path);
    }
}

#[cfg(unix)]
pub(crate) fn worker_descriptor_argument(
    input: &PreparedProviderInput,
    descriptor_index: usize,
) -> Result<String, String> {
    match input.worker_adapter_argument().as_deref() {
        Some("path-fd") => Ok(format!("descriptor-path:{descriptor_index}")),
        Some(argument) => argument
            .strip_prefix("carrier-fd:")
            .map(|metadata| format!("descriptor-carrier:{descriptor_index}:{metadata}"))
            .ok_or_else(|| "provider worker adapter input argument is invalid".to_owned()),
        None => Err("provider worker adapter input has no descriptor argument".to_owned()),
    }
}

#[cfg(target_os = "macos")]
pub(crate) fn coreml_worker_arguments(
    request: &ProviderRequest,
    inputs: &[PreparedProviderInput],
    model_path: &Path,
) -> Result<Vec<String>, String> {
    let model = request
        .model_asset
        .as_ref()
        .ok_or_else(|| "CoreML worker request is missing its model descriptor".to_owned())?;
    if inputs.is_empty()
        || inputs.len() != request.input_bindings.len()
        || inputs.len() != model.input_features.len()
    {
        return Err("CoreML worker input feature/binding count mismatch".to_owned());
    }
    let model_path = model_path
        .to_str()
        .ok_or_else(|| "CoreML model path is not UTF-8".to_owned())?;
    let output_shape = request
        .output_comparison
        .as_ref()
        .map(|comparison| comparison.shape.as_slice())
        .unwrap_or(request.buffer.shape.as_slice());
    let mut arguments = vec![
        format!("verified-path:{}:{model_path}", model.content_hash),
        "literal:--multi".to_owned(),
        format!("literal:{}", model.output_feature),
        format!(
            "literal:{}",
            crate::provider_runner_coreml::format_shape(output_shape)
        ),
    ];
    for (index, ((feature, binding), input)) in model
        .input_features
        .iter()
        .zip(&request.input_bindings)
        .zip(inputs)
        .enumerate()
    {
        arguments.push(format!("literal:{feature}"));
        arguments.push(worker_descriptor_argument(input, index)?);
        arguments.push(format!(
            "literal:{}",
            crate::provider_runner_coreml::format_shape(&binding.shape)
        ));
    }
    Ok(arguments)
}

pub(crate) fn validate_provider_model_asset(
    output_dir: &Path,
    request: &ProviderRequest,
) -> Result<PathBuf, String> {
    let model = request
        .model_asset
        .as_ref()
        .ok_or_else(|| "CoreML provider request is missing a model asset descriptor".to_owned())?;
    let model_path = resolve_provider_payload_path(output_dir, &model.path)?;
    let model_bytes = fs::read(&model_path).map_err(|error| {
        format!(
            "failed to read provider model asset `{}`: {error}",
            model_path.display()
        )
    })?;
    if model_bytes.len() != model.byte_length || fnv1a64_hex(&model_bytes) != model.content_hash {
        return Err("provider model asset size/hash evidence mismatch".to_owned());
    }
    Ok(model_path)
}

pub(crate) fn validate_provider_code_asset(
    output_dir: &Path,
    request: &ProviderRequest,
) -> Result<PathBuf, String> {
    read_verified_provider_code_asset(output_dir, request).map(|(path, _)| path)
}

pub(crate) fn read_verified_provider_code_asset(
    output_dir: &Path,
    request: &ProviderRequest,
) -> Result<(PathBuf, Vec<u8>), String> {
    let asset = request
        .code_asset
        .as_ref()
        .ok_or_else(|| "provider request is missing a code asset descriptor".to_owned())?;
    let asset_path = resolve_provider_payload_path(output_dir, &asset.path)?;
    let asset_bytes = fs::read(&asset_path).map_err(|error| {
        format!(
            "failed to read provider code asset `{}`: {error}",
            asset_path.display()
        )
    })?;
    if asset_bytes.len() != asset.byte_length || fnv1a64_hex(&asset_bytes) != asset.content_hash {
        return Err("provider code asset size/hash evidence mismatch".to_owned());
    }
    Ok((asset_path, asset_bytes))
}

pub(crate) fn provider_output_manifest(request: &ProviderRequest) -> (Vec<String>, Vec<usize>) {
    request
        .output_bindings
        .iter()
        .map(|binding| (binding.role.clone(), binding.byte_length))
        .unzip()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_identity_binds_source_contract_frameworks_and_target() {
        let base = process_adapter_cache_identity("source-a", "contract-a", &["Foundation"]);
        assert_eq!(
            base,
            process_adapter_cache_identity("source-a", "contract-a", &["Foundation"])
        );
        assert_ne!(
            base,
            process_adapter_cache_identity("source-b", "contract-a", &["Foundation"])
        );
        assert_ne!(
            base,
            process_adapter_cache_identity("source-a", "contract-b", &["Foundation"])
        );
        assert_ne!(
            base,
            process_adapter_cache_identity("source-a", "contract-a", &["Foundation", "CoreML"])
        );
    }

    #[test]
    fn portable_c_adapter_uses_the_same_content_addressed_cache() {
        let mut cache = ProviderProcessAdapterCache::default();
        let first = cache
            .resolve_c(
                "cache-probe",
                "int main(void) { return 0; }",
                "nuis-provider-cache-probe-v1",
            )
            .expect("compile C adapter");
        assert_eq!(first.cache_status, "compiled");
        let first_identity = first.cache_identity.to_owned();
        let second = cache
            .resolve_c(
                "cache-probe",
                "int main(void) { return 0; }",
                "nuis-provider-cache-probe-v1",
            )
            .expect("reuse C adapter");
        assert_eq!(second.cache_status, "hit");
        assert_eq!(second.cache_identity, first_identity);
    }

    #[test]
    fn portable_c_adapter_cache_binds_declared_system_libraries() {
        let plain =
            process_adapter_cache_identity("int main(void) { return 0; }", "contract", &["abi:c"]);
        let with_dl = process_adapter_cache_identity(
            "int main(void) { return 0; }",
            "contract",
            &["abi:c", "dl"],
        );
        assert_ne!(plain, with_dl);

        let mut cache = ProviderProcessAdapterCache::default();
        assert!(cache
            .resolve_c_with_libraries(
                "invalid-library",
                "int main(void) { return 0; }",
                "contract",
                &["../dl"],
            )
            .is_err());
    }
}
