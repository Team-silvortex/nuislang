//! Explicit single-source, synchronous multi-device compilation profile.
use crate::{frontend, registry::NustarPackageManifest, registry_manifest_parse::parse_manifest};
use nuis_device_lab::source::{Operand, SourceProvider, PROVIDERS};
use nuis_semantics::model::{AstModule, NirFunction, NirVisibility};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
use yir_core::{ModRegistry, YirModule};

#[path = "pipeline_device_artifact.rs"]
mod artifact;
pub use artifact::build_device;
#[cfg(test)]
pub(crate) use artifact::write_inputs;
#[path = "pipeline_device_graph.rs"]
mod graph;

pub(crate) type Manifests = BTreeMap<String, NustarPackageManifest>;

pub(crate) struct Device {
    pub manifest: NustarPackageManifest,
    pub provider: &'static SourceProvider,
}

struct BoundFunction {
    device: Device,
    operands: Vec<Operand>,
}

pub(crate) struct Program {
    pub graph: YirModule,
    pub manifests: Manifests,
    pub devices: Vec<Device>,
}

pub(crate) fn catalog() -> Result<BTreeMap<String, Device>, String> {
    let mut catalog = BTreeMap::new();
    for provider in PROVIDERS {
        let manifest = parse_manifest(provider.runtime.manifest, Path::new("<device-profile>"))?;
        let family = manifest.domain_family.clone();
        if !manifest
            .ops
            .contains(&format!("{family}.{}", provider.instruction))
            || provider.resource.split('.').next() != Some(family.as_str())
            || catalog
                .insert(family.clone(), Device { manifest, provider })
                .is_some()
        {
            return Err(format!(
                "invalid or duplicate source registration for {family}"
            ));
        }
    }
    Ok(catalog)
}

pub(crate) fn infrastructure() -> Result<Manifests, String> {
    let mut manifests = Manifests::new();
    for source in [
        include_str!("../../../nustar-packages/cpu.toml"),
        include_str!("../../../nustar-packages/data.toml"),
    ] {
        let m = parse_manifest(source, Path::new("<host-profile>"))?;
        manifests.insert(m.domain_family.clone(), m);
    }
    Ok(manifests)
}

fn validate_module(module: &AstModule) -> Result<(), String> {
    if module.functions.len() != 1
        || !module.externs.is_empty()
        || !module.extern_interfaces.is_empty()
        || !module.consts.is_empty()
        || !module.structs.is_empty()
        || !module.enums.is_empty()
        || !module.type_aliases.is_empty()
        || !module.traits.is_empty()
        || !module.impls.is_empty()
    {
        return Err(format!(
            "device profile requires one function in {}",
            module.unit
        ));
    }
    Ok(())
}

fn scalar_signature(function: &NirFunction) -> Result<(), String> {
    if function.is_async
        || !function.generic_params.is_empty()
        || function.test_name.is_some()
        || function.benchmark_name.is_some()
        || function.params.iter().any(|p| p.ty.render() != "i64")
        || !function
            .return_type
            .as_ref()
            .is_some_and(|ty| ty.render() == "i64")
    {
        return Err(format!(
            "expected synchronous i64 signature for {}",
            function.name
        ));
    }
    Ok(())
}

pub(crate) fn compile(source: &str) -> Result<Program, String> {
    let mut modules = frontend::parse_source_modules(source)?;
    let index = modules
        .iter()
        .position(|m| m.domain == "cpu")
        .ok_or("missing CPU entry module")?;
    let mut host = modules.remove(index);
    validate_module(&host)?;
    let name = host.functions[0].name.clone();
    let mut imports = BTreeSet::new();
    for item in host.uses.drain(..) {
        if !imports.insert((item.domain, item.unit)) {
            return Err("duplicate device import".into());
        }
    }
    let mut providers = catalog()?;
    let mut functions = BTreeMap::new();
    for module in modules {
        validate_module(&module)?;
        let device = providers
            .remove(&module.domain)
            .ok_or_else(|| format!("unregistered or duplicate device domain: {}", module.domain))?;
        if !module.uses.is_empty()
            || !imports.remove(&(module.domain.clone(), module.unit.clone()))
            || !device.manifest.unit_types.contains(&module.unit)
        {
            return Err(format!(
                "unbound device module: {} {}",
                module.domain, module.unit
            ));
        }
        let nir = frontend::lower_ast_to_nir(&module)?;
        let [function] = nir.functions.as_slice() else {
            return Err("expected one device export".into());
        };
        scalar_signature(function)?;
        if function.visibility != NirVisibility::Public
            || function.name == name
            || functions.contains_key(&function.name)
        {
            return Err(format!(
                "expected distinct public device function: {}",
                function.name
            ));
        }
        let operands = (device.provider.lower)(function)?;
        functions.insert(function.name.clone(), BoundFunction { device, operands });
        // Resolve the imported function through the normal signature and type
        // checker. Calls remain NIR calls until the owning provider is bound.
        host.functions.extend(module.functions);
    }
    if functions.is_empty() || !imports.is_empty() {
        return Err("missing device imports or definitions".into());
    }
    let nir = frontend::lower_ast_to_nir(&host)?;
    let entry = nir
        .functions
        .iter()
        .find(|f| f.name == name)
        .ok_or("missing device entry")?;
    scalar_signature(entry)?;
    let mut graph = graph::lower(entry, &functions)?;
    let mut manifests = infrastructure()?;
    let mut registry = ModRegistry::new();
    for m in manifests.values() {
        if !yir_verify::register_static_nustar_semantics(&m.yir_lowering_entry, &mut registry) {
            return Err(format!("unregistered host semantics: {}", m.package_id));
        }
    }
    let mut devices = Vec::new();
    for f in functions.into_values() {
        let device = f.device;
        (device.provider.register)(&mut registry);
        manifests.insert(
            device.manifest.domain_family.clone(),
            device.manifest.clone(),
        );
        devices.push(device);
    }
    devices.sort_by(|a, b| a.manifest.domain_family.cmp(&b.manifest.domain_family));
    crate::lowering::scheduler_contracts::apply_manifest_contracts(&mut graph, &manifests);
    yir_verify::verify_module_with_registry(&graph, &registry)?;
    nuis_runtime::device_image::DeviceFlow::derive(
        &graph,
        devices.iter().map(|d| d.manifest.domain_family.as_str()),
    )?;
    Ok(Program {
        graph,
        devices,
        manifests,
    })
}
