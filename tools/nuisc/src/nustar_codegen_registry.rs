use std::path::Path;

use yir_core::{ModRegistry, YirModule};
use yir_lower_llvm::BranchEffectLlvmEmitterRegistry;

use crate::registry::NustarPackageManifest;

struct AssembledCodegenRegistries {
    yir: ModRegistry,
    llvm_branch_effects: BranchEffectLlvmEmitterRegistry,
}

pub(crate) fn verify_module_with_loaded_nustar(
    root: &Path,
    module: &YirModule,
    package_ids: &[String],
) -> Result<(), String> {
    let manifests = package_ids
        .iter()
        .map(|id| crate::registry::load_manifest(root, id))
        .collect::<Result<Vec<_>, _>>()?;
    yir_verify::verify_module_with_registry(module, &assemble_semantic_registry(&manifests)?)
}

pub(crate) fn emit_module_with_loaded_nustar(
    root: &Path,
    module: &YirModule,
    package_ids: &[String],
) -> Result<String, String> {
    let manifests = package_ids
        .iter()
        .map(|id| crate::registry::load_manifest(root, id))
        .collect::<Result<Vec<_>, _>>()?;
    let registries = assemble_codegen_registries(&manifests)?;
    yir_lower_llvm::emit_module_with_registries(
        module,
        &registries.yir,
        &registries.llvm_branch_effects,
    )
}

fn assemble_codegen_registries(
    manifests: &[NustarPackageManifest],
) -> Result<AssembledCodegenRegistries, String> {
    let yir = assemble_semantic_registry(manifests)?;
    let mut llvm_branch_effects = BranchEffectLlvmEmitterRegistry::new();
    for manifest in manifests {
        yir_lower_llvm::register_static_nustar_branch_effect_emitters(
            &manifest.yir_lowering_entry,
            &mut llvm_branch_effects,
        );
    }
    Ok(AssembledCodegenRegistries {
        yir,
        llvm_branch_effects,
    })
}

pub(crate) fn assemble_semantic_registry(
    manifests: &[NustarPackageManifest],
) -> Result<ModRegistry, String> {
    let mut yir = ModRegistry::new();
    for manifest in manifests {
        if !crate::lowering::register_manifest_semantics(manifest, &mut yir)
            || yir.lookup(&manifest.domain_family).is_none()
        {
            return Err(format!(
                "loaded nustar package `{}` has no static YIR semantic provider for `{}`",
                manifest.package_id, manifest.yir_lowering_entry
            ));
        }
    }
    Ok(yir)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::NUSTAR_REGISTRY_ROOT;

    #[test]
    fn cpu_manifest_installs_its_branch_effect_emitters() {
        let cpu = crate::registry::load_manifest_for_domain(Path::new(NUSTAR_REGISTRY_ROOT), "cpu")
            .unwrap();
        let registries = assemble_codegen_registries(&[cpu]).unwrap();
        assert!(registries.yir.lookup("cpu").is_some());
        assert!(registries.yir.lookup("shader").is_none());
        assert!(registries.llvm_branch_effects.contains("cpu", "load_value"));
        assert!(registries.llvm_branch_effects.contains("cpu", "free"));
    }

    #[test]
    fn unrelated_manifest_does_not_install_cpu_emitters() {
        let shader =
            crate::registry::load_manifest_for_domain(Path::new(NUSTAR_REGISTRY_ROOT), "shader")
                .unwrap();
        let registries = assemble_codegen_registries(&[shader]).unwrap();
        assert!(registries.yir.lookup("shader").is_some());
        assert!(registries.yir.lookup("cpu").is_none());
        assert!(!registries.llvm_branch_effects.contains("cpu", "load_value"));
    }

    #[test]
    fn unknown_semantic_provider_fails_during_assembly() {
        let mut manifest =
            crate::registry::load_manifest_for_domain(Path::new(NUSTAR_REGISTRY_ROOT), "shader")
                .unwrap();
        manifest.yir_lowering_entry = "probe.yir.lowering.v1".to_owned();
        let error = assemble_codegen_registries(&[manifest])
            .err()
            .expect("unknown provider should fail closed");
        assert!(error.contains("has no static YIR semantic provider"));
        assert!(error.contains("probe.yir.lowering.v1"));
    }

    #[test]
    fn every_indexed_nustar_has_a_static_semantic_provider() {
        let manifests =
            crate::registry::load_all_manifests(Path::new(NUSTAR_REGISTRY_ROOT)).unwrap();
        let registries = assemble_codegen_registries(&manifests).unwrap();
        for module in ["cffi", "cpu", "data", "kernel", "network", "shader"] {
            assert!(
                registries.yir.lookup(module).is_some(),
                "missing semantic registration for {module}"
            );
        }
    }
}
