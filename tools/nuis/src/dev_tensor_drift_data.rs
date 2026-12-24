use crate::dev_tensor_drift::DevTensorDriftCheckSpec;

#[path = "dev_tensor_drift_data_bootstrap_assignments.rs"]
mod bootstrap_assignments;
#[path = "dev_tensor_drift_data_bootstrap_blocks.rs"]
mod bootstrap_blocks;
#[path = "dev_tensor_drift_data_bootstrap_control.rs"]
mod bootstrap_control;
#[path = "dev_tensor_drift_data_bootstrap_destructure.rs"]
mod bootstrap_destructure;
#[path = "dev_tensor_drift_data_bootstrap_frontend.rs"]
mod bootstrap_frontend;
#[path = "dev_tensor_drift_data_bootstrap_function_heads.rs"]
mod bootstrap_function_heads;
#[path = "dev_tensor_drift_data_bootstrap_links.rs"]
mod bootstrap_links;
#[path = "dev_tensor_drift_data_bootstrap_local_heads.rs"]
mod bootstrap_local_heads;
#[path = "dev_tensor_drift_data_bootstrap_module_headers.rs"]
mod bootstrap_module_headers;
#[path = "dev_tensor_drift_data_bootstrap_module_items.rs"]
mod bootstrap_module_items;
#[path = "dev_tensor_drift_data_bootstrap_nominal_heads.rs"]
mod bootstrap_nominal_heads;
#[path = "dev_tensor_drift_data_bootstrap_primary.rs"]
mod bootstrap_primary;
#[path = "dev_tensor_drift_data_bootstrap_simple.rs"]
mod bootstrap_simple;
#[path = "dev_tensor_drift_data_bootstrap_statement_entry.rs"]
mod bootstrap_statement_entry;
#[path = "dev_tensor_drift_data_bootstrap_trait_declarations.rs"]
mod bootstrap_trait_declarations;
#[path = "dev_tensor_drift_data_bootstrap_type_alias_heads.rs"]
mod bootstrap_type_alias_heads;
#[path = "dev_tensor_drift_data_core.rs"]
mod core;
#[path = "dev_tensor_drift_data_gamma.rs"]
mod gamma;
#[path = "dev_tensor_drift_data_language.rs"]
mod language;
#[path = "dev_tensor_drift_data_mainline.rs"]
mod mainline;
#[path = "dev_tensor_drift_data_recalibration.rs"]
mod recalibration;
#[path = "dev_tensor_drift_data_resource_session.rs"]
mod resource_session;
#[path = "dev_tensor_drift_data_runtime.rs"]
mod runtime;
#[path = "dev_tensor_drift_data_runtime_bootstrap.rs"]
mod runtime_bootstrap;
#[path = "dev_tensor_drift_data_runtime_bootstrap_evidence.rs"]
mod runtime_bootstrap_evidence;
#[path = "dev_tensor_drift_data_runtime_bootstrap_pagination.rs"]
mod runtime_bootstrap_pagination;
#[path = "dev_tensor_drift_data_runtime_bootstrap_reproducibility.rs"]
mod runtime_bootstrap_reproducibility;
#[path = "dev_tensor_drift_data_runtime_cffi_object.rs"]
mod runtime_cffi_object;
#[path = "dev_tensor_drift_data_runtime_cuda.rs"]
mod runtime_cuda;
#[path = "dev_tensor_drift_data_runtime_current.rs"]
mod runtime_current;
#[path = "dev_tensor_drift_data_runtime_dev.rs"]
mod runtime_dev;
#[path = "dev_tensor_drift_data_runtime_dev_lineage.rs"]
mod runtime_dev_lineage;
#[path = "dev_tensor_drift_data_runtime_dispatch_capability.rs"]
mod runtime_dispatch_capability;
#[path = "dev_tensor_drift_data_runtime_execution.rs"]
mod runtime_execution;
#[path = "dev_tensor_drift_data_runtime_galaxy_trust.rs"]
mod runtime_galaxy_trust;
#[path = "dev_tensor_drift_data_runtime_mutex.rs"]
mod runtime_mutex;
#[path = "dev_tensor_drift_data_runtime_nsld.rs"]
mod runtime_nsld;
#[path = "dev_tensor_drift_data_runtime_nsld_shell_image.rs"]
mod runtime_nsld_shell_image;
#[path = "dev_tensor_drift_data_runtime_owned_layout.rs"]
mod runtime_owned_layout;
#[path = "dev_tensor_drift_data_runtime_provider.rs"]
mod runtime_provider;
#[path = "dev_tensor_drift_data_runtime_provider_completion.rs"]
mod runtime_provider_completion;
#[path = "dev_tensor_drift_data_runtime_shader_graph.rs"]
mod runtime_shader_graph;
#[path = "dev_tensor_drift_data_runtime_std.rs"]
mod runtime_std;
#[path = "dev_tensor_drift_data_runtime_vulkan.rs"]
mod runtime_vulkan;
#[path = "dev_tensor_drift_data_window_recovery.rs"]
mod window_recovery;

pub(crate) fn dev_tensor_drift_checks() -> impl Iterator<Item = &'static DevTensorDriftCheckSpec> {
    core::DEV_TENSOR_CORE_DRIFT_CHECKS
        .iter()
        .chain(language::DEV_TENSOR_LANGUAGE_DRIFT_CHECKS.iter())
        .chain(mainline::mainline_drift_checks())
        .chain(runtime_nsld::DEV_TENSOR_RUNTIME_NSLD_DRIFT_CHECKS.iter())
        .chain(runtime_nsld_shell_image::DEV_TENSOR_RUNTIME_NSLD_SHELL_IMAGE_DRIFT_CHECKS.iter())
        .chain(runtime::DEV_TENSOR_RUNTIME_DRIFT_CHECKS.iter())
        .chain(runtime_bootstrap::DEV_TENSOR_RUNTIME_BOOTSTRAP_DRIFT_CHECKS.iter())
        .chain(bootstrap_frontend::CHECKS.iter())
        .chain(bootstrap_destructure::CHECKS.iter())
        .chain(bootstrap_local_heads::CHECKS.iter())
        .chain(bootstrap_blocks::CHECKS.iter())
        .chain(bootstrap_control::CHECKS.iter())
        .chain(bootstrap_simple::CHECKS.iter())
        .chain(bootstrap_links::CHECKS.iter())
        .chain(bootstrap_assignments::CHECKS.iter())
        .chain(bootstrap_statement_entry::CHECKS.iter())
        .chain(bootstrap_primary::CHECKS.iter())
        .chain(bootstrap_module_items::CHECKS.iter())
        .chain(bootstrap_module_headers::CHECKS.iter())
        .chain(bootstrap_function_heads::CHECKS.iter())
        .chain(bootstrap_nominal_heads::CHECKS.iter())
        .chain(bootstrap_type_alias_heads::CHECKS.iter())
        .chain(bootstrap_trait_declarations::CHECKS.iter())
        .chain(runtime_current::DEV_TENSOR_RUNTIME_CURRENT_DRIFT_CHECKS.iter())
        .chain(runtime_bootstrap_reproducibility::DEV_TENSOR_RUNTIME_BOOTSTRAP_REPRODUCIBILITY_DRIFT_CHECKS.iter())
        .chain(runtime_bootstrap_evidence::DEV_TENSOR_RUNTIME_BOOTSTRAP_EVIDENCE_DRIFT_CHECKS.iter())
        .chain(runtime_bootstrap_pagination::DEV_TENSOR_RUNTIME_BOOTSTRAP_PAGINATION_DRIFT_CHECKS.iter())
        .chain(runtime_cffi_object::DEV_TENSOR_RUNTIME_CFFI_OBJECT_DRIFT_CHECKS.iter())
        .chain(runtime_cuda::DEV_TENSOR_RUNTIME_CUDA_DRIFT_CHECKS.iter())
        .chain(runtime_dispatch_capability::DEV_TENSOR_RUNTIME_DISPATCH_CAPABILITY_DRIFT_CHECKS.iter())
        .chain(runtime_execution::DEV_TENSOR_RUNTIME_EXECUTION_DRIFT_CHECKS.iter())
        .chain(runtime_galaxy_trust::DEV_TENSOR_RUNTIME_GALAXY_TRUST_DRIFT_CHECKS.iter())
        .chain(runtime_owned_layout::DEV_TENSOR_RUNTIME_OWNED_LAYOUT_DRIFT_CHECKS.iter())
        .chain(runtime_provider::DEV_TENSOR_RUNTIME_PROVIDER_DRIFT_CHECKS.iter())
        .chain(runtime_provider_completion::DEV_TENSOR_RUNTIME_PROVIDER_COMPLETION_DRIFT_CHECKS.iter())
        .chain(window_recovery::CHECKS.iter())
        .chain(runtime_vulkan::DEV_TENSOR_RUNTIME_VULKAN_DRIFT_CHECKS.iter())
        .chain(runtime_shader_graph::DEV_TENSOR_RUNTIME_SHADER_GRAPH_DRIFT_CHECKS.iter())
        .chain(runtime_std::DEV_TENSOR_RUNTIME_STD_DRIFT_CHECKS.iter())
        .chain(runtime_mutex::DEV_TENSOR_RUNTIME_MUTEX_DRIFT_CHECKS.iter())
        .chain(runtime_dev::DEV_TENSOR_RUNTIME_DEV_DRIFT_CHECKS.iter())
        .chain(runtime_dev_lineage::DEV_TENSOR_RUNTIME_DEV_LINEAGE_DRIFT_CHECKS.iter())
        .chain(recalibration::CHECKS.iter())
        .chain(resource_session::checks())
        .chain(std::iter::once(&crate::dev_tensor_history::INTEGRITY))
        .chain(gamma::CHECKS.iter())
}
