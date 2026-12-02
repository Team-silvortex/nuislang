mod artifact_code_asset_contribution_table;
mod artifact_code_asset_identity;
mod artifact_coreml_model;
mod artifact_device_sample;
mod artifact_device_sample_kernel;
mod artifact_device_sample_kernel_project;
mod artifact_device_sample_pixelmagic;
mod artifact_device_sample_pixelmagic_plan;
mod artifact_device_sample_registration;
mod artifact_device_sample_shader_common;
mod artifact_device_sample_shader_metal;
mod artifact_device_sample_shader_metal_fan_out;
mod artifact_device_sample_shader_render;
mod artifact_device_sample_shader_vulkan;
mod artifact_device_sample_shader_vulkan_cuda_fan_out;
mod artifact_device_sample_shader_vulkan_fan_out;
mod artifact_device_sample_witsage;
mod artifact_doctor;
mod artifact_doctor_mirrors;
mod artifact_doctor_render;
mod artifact_host_runner;
mod artifact_launch_binding;
mod artifact_launch_evidence;
mod artifact_materialization;
mod artifact_nsdb_handoff;
mod artifact_nsdb_handoff_binding;
mod artifact_nsdb_handoff_dispatch;
mod artifact_nsdb_handoff_integrity;
mod artifact_nsdb_handoff_render;
mod artifact_nsdb_handoff_request_completion;
mod artifact_nsdb_handoff_signature;
mod artifact_nsdb_handoff_trust_anchor;
mod artifact_nsdb_handoff_trust_registry;
mod artifact_nsdb_replay_cursor;
mod artifact_nsdb_replay_cursor_lineage;
mod artifact_nsdb_replay_cursor_lineage_repair;
mod artifact_provider_metadata;
mod artifact_runtime_command;
mod artifact_runtime_dispatch_receipt;
mod artifact_runtime_persistence;
mod artifact_runtime_provider_results;
mod artifact_runtime_trace;
mod bootstrap_candidate_adapter;
mod bootstrap_candidate_build;
mod bootstrap_candidate_compile_capability;
mod bootstrap_candidate_direct_compile;
mod bootstrap_candidate_fresh_source;
mod bootstrap_candidate_fresh_source_adapter;
mod bootstrap_candidate_preselection;
mod bootstrap_candidate_probe;
mod bootstrap_candidate_structural_pagination;
mod bootstrap_candidate_successor;
mod bootstrap_component_compile_dispatch;
mod bootstrap_component_dispatch;
mod bootstrap_component_image;
mod bootstrap_component_replacement;
mod bootstrap_reproducibility;
mod bootstrap_reproducibility_attestation;
mod bootstrap_status;
mod build_report_command;
mod build_report_nsld_status;
mod build_report_render;
mod build_report_runtime;
mod cli;
mod closure_summary;
mod closure_summary_dispatch_identity;
mod closure_summary_lineage_repair_json;
mod closure_summary_provider_bundle;
mod closure_summary_provider_completion;
mod debug_lineage_repair_command;
mod debug_request_command;
mod debug_resume_command;
mod dev_tensor;
mod dev_tensor_data;
mod dev_tensor_drift;
mod dev_tensor_drift_data;
mod dev_tensor_drift_data_core;
mod dev_tensor_drift_data_language;
mod dev_tensor_drift_data_mainline;
mod dev_tensor_drift_data_runtime;
mod dev_tensor_drift_data_runtime_bootstrap;
mod dev_tensor_drift_data_runtime_bootstrap_evidence;
mod dev_tensor_drift_data_runtime_bootstrap_pagination;
mod dev_tensor_drift_data_runtime_bootstrap_reproducibility;
mod dev_tensor_drift_data_runtime_cffi_object;
mod dev_tensor_drift_data_runtime_cuda;
mod dev_tensor_drift_data_runtime_current;
mod dev_tensor_drift_data_runtime_dev;
mod dev_tensor_drift_data_runtime_dev_lineage;
mod dev_tensor_drift_data_runtime_dispatch_capability;
mod dev_tensor_drift_data_runtime_execution;
mod dev_tensor_drift_data_runtime_galaxy_trust;
mod dev_tensor_drift_data_runtime_mutex;
mod dev_tensor_drift_data_runtime_nsld;
mod dev_tensor_drift_data_runtime_nsld_shell_image;
mod dev_tensor_drift_data_runtime_owned_layout;
mod dev_tensor_drift_data_runtime_provider;
mod dev_tensor_drift_data_runtime_provider_completion;
mod dev_tensor_drift_data_runtime_shader_graph;
mod dev_tensor_drift_data_runtime_std;
mod dev_tensor_drift_data_runtime_vulkan;
mod dev_tensor_hierarchy;
mod dev_tensor_mainline;
mod dev_tensor_manifest;
mod dev_tensor_milestones;
mod dev_tensor_render;
mod dev_tensor_render_protocol;
mod dev_tensor_status;
mod dev_tensor_task_card_lineage;
mod dev_tensor_task_card_lineage_render;
mod digest_sha256;
mod galaxy;
mod galaxy_command;
mod help;
mod json_helpers;
mod json_surface;
mod language_runner;
mod project_imports;
mod project_lock_abi_command;
mod project_surface_command;
mod public_surface;
mod release_check_command;
mod release_check_handoff;
mod run_artifact;
mod runtime_host_yir;
mod scheduler_surface;
mod surface_render;
mod text_helpers;
mod workflow;

pub(crate) use text_helpers::yes_no;

use std::{
    path::{Path, PathBuf},
    thread,
};

#[cfg(test)]
pub(crate) use artifact_doctor::run_build_output_self_check;
pub(crate) use artifact_doctor::{collect_artifact_output_diagnostics, probe_artifact_doctor};
use artifact_doctor_render::append_artifact_output_diagnostic_json_fields;
#[cfg(test)]
pub(crate) use artifact_doctor_render::render_artifact_doctor_json;
use artifact_materialization::{handle_materialize_artifact, handle_unpack_artifact_support};
use artifact_runtime_command::{handle_artifact_doctor, handle_run_artifact};
#[cfg(test)]
pub(crate) use artifact_runtime_command::{
    render_run_artifact_json, resolve_run_artifact_binary_path,
};
use build_report_command::handle_build_report;
#[cfg(test)]
pub(crate) use build_report_render::render_build_report_json;
use galaxy_command::handle_galaxy;
pub(crate) use json_helpers::*;
use json_surface::workflow_contract_json_fields;
#[cfg(test)]
pub(crate) use language_runner::{
    benchmark_run_report_json, collect_language_benchmark_run_report, resolve_runner_clock_domain,
    run_language_benchmarks_for_source_file, run_language_tests_for_source_file,
    wait_for_test_child, RawTestOutcome,
};
use language_runner::{handle_bench, handle_test};
#[cfg(test)]
pub(crate) use project_imports::{
    apply_suggested_project_imports, render_project_imports_apply_json, render_project_imports_json,
};
use project_imports::{handle_project_imports, hidden_manual_only_library_modules_for_project};
use project_lock_abi_command::handle_project_lock_abi;
#[cfg(test)]
pub(crate) use project_lock_abi_command::{find_abi_block_span, upsert_abi_block};
use project_surface_command::{
    handle_project_doctor, handle_project_status, handle_scheduler_view,
};
pub(crate) use project_surface_command::{
    print_project_management_hints, print_scheduler_sample_field,
};
#[cfg(test)]
pub(crate) use project_surface_command::{
    render_project_doctor_json, render_project_status_json, render_scheduler_view_json,
};
pub(crate) use public_surface::{
    describe_public_surface, describe_public_surface_modules, public_surface_json,
    public_surface_records, PublicSurfaceModuleRecord,
};
pub(crate) use release_check_command::handle_release_check;
#[cfg(test)]
pub(crate) use scheduler_surface::project_workflow_json_fields;
pub(crate) use scheduler_surface::{
    append_project_workflow_json_fields, project_plan_domains_json, scheduler_view_domain_record,
    scheduler_view_domain_record_json,
};
use surface_render::append_json_field_strings;
#[cfg(test)]
pub(crate) use workflow::nsld_drive_command_set_for_output_dir;
pub(crate) use workflow::{
    append_json_object_fields, append_workflow_link_plan_json_fields, debug_workflow_brief,
    debug_workflow_samples_brief, default_build_output_dir, handle_workflow,
    json_object_array_field, load_link_plan_for_output_dir, print_workflow_frontdoor_surface,
    project_abi_checks_json, project_domain_registry_checks_json, project_frontdoor_surface,
    project_lowering_checks_json, single_source_frontdoor_surface, toolchain_frontdoor_surface,
    workflow_frontdoor_json_object_field, WorkflowFrontdoorSurface,
};
#[cfg(test)]
pub(crate) use workflow::{
    artifact_doctor_command_for_output_dir, artifact_workflow_brief,
    build_workflow_frontdoor_surface, project_compile_workflow_source_profile,
    recommend_project_workflow_step, render_workflow_json, run_artifact_command_for_output_dir,
    single_source_workflow_source_profile, WorkflowRecommendation,
};
#[cfg(test)]
pub(crate) use workflow::{
    release_check_nsld_drive_command_for_output_dir,
    release_check_nsld_drive_dry_run_command_for_output_dir,
    release_check_nsld_drive_dry_run_json_command_for_output_dir,
    release_check_nsld_drive_json_command_for_output_dir,
    release_check_nsld_drive_until_clean_command_for_output_dir,
    release_check_nsld_drive_until_clean_json_command_for_output_dir,
};

fn main() -> std::process::ExitCode {
    let result = thread::Builder::new()
        .name("nuis-main".to_owned())
        .stack_size(64 * 1024 * 1024)
        .spawn(run)
        .map_err(|error| format!("failed to start nuis main thread: {error}"))
        .and_then(|handle| match handle.join() {
            Ok(result) => result,
            Err(_) => Err("nuis main thread panicked".to_owned()),
        });
    match result {
        Ok(code) => code,
        Err(error) => {
            eprintln!("{error}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn run() -> Result<std::process::ExitCode, String> {
    match cli::parse_args(std::env::args().skip(1))? {
        cli::CommandKind::Help => {
            print_help();
        }
        cli::CommandKind::Status => {
            let index = nuisc::registry::load_index(std::path::Path::new("nustar-packages"))?;
            let engine = nuisc::engine::default_engine();
            let frontdoor = toolchain_frontdoor_surface();
            println!("nuis toolchain frontdoor");
            print_workflow_frontdoor_surface(&frontdoor);
            println!(
                "  frontdoor_reading_order_contract: {}",
                workflow::FRONTDOOR_READING_ORDER_CONTRACT
            );
            println!(
                "  frontdoor_reading_order: {}",
                workflow::FRONTDOOR_READING_ORDER
            );
            println!(
                "  frontdoor_sample_closure_summary: {}",
                workflow::FRONTDOOR_SAMPLE_CLOSURE_SUMMARY
            );
            println!(
                "  frontdoor_sample_tensor_handoff: {}",
                workflow::FRONTDOOR_SAMPLE_TENSOR_HANDOFF
            );
            println!(
                "  recommended_next_step: {}",
                frontdoor.recommended_next_step
            );
            println!("  recommended_command: {}", frontdoor.recommended_command);
            println!("  recommended_reason: {}", frontdoor.recommended_reason);
            println!("  tool: nuis");
            println!("  compiler_core: nuisc");
            println!("  resident_control: nuis-rc");
            println!("  profile: {}", engine.profile);
            println!("  yir: {}", engine.version);
            println!("  indexed_nustar: {}", index.len());
            println!("  nustar_loading: lazy");
            println!("  external_projects: yalivia, vulpoya");
            let dev_tensor_drift = dev_tensor::dev_tensor_drift_summary();
            let dev_tensor = dev_tensor::dev_tensor_summary_with_drift(dev_tensor_drift.status);
            println!("  dev_tensor_model: architecture-module-function-progress-tensor");
            println!(
                "  dev_tensor_hierarchy_protocol: {}",
                dev_tensor.hierarchy_protocol_version
            );
            println!(
                "  dev_tensor_hierarchy_validation_status: {}",
                dev_tensor.hierarchy_validation_status
            );
            println!(
                "  dev_tensor_hierarchy_validation_node_count: {}",
                dev_tensor.hierarchy_validation_node_count
            );
            println!(
                "  dev_tensor_hierarchy_validation_max_depth: {}",
                dev_tensor.hierarchy_validation_max_depth
            );
            println!(
                "  dev_tensor_hierarchy_validation_error_count: {}",
                dev_tensor.hierarchy_validation_error_count
            );
            println!(
                "  dev_tensor_hierarchy_validation_first_error: {}",
                dev_tensor.hierarchy_validation_first_error
            );
            println!("  dev_tensor_cells: {}", dev_tensor.cell_count);
            println!(
                "  dev_tensor_bootstrap_critical_cells: {}",
                dev_tensor.bootstrap_critical_count
            );
            println!(
                "  dev_tensor_bootstrap_critical_average_progress: {}",
                dev_tensor.bootstrap_critical_average_progress
            );
            println!("  dev_tensor_mainline_goal: {}", dev_tensor.mainline.target);
            println!(
                "  dev_tensor_weakest_bootstrap_architecture: {}",
                dev_tensor.weakest_bootstrap_architecture
            );
            println!(
                "  dev_tensor_weakest_bootstrap_module: {}",
                dev_tensor.weakest_bootstrap_module
            );
            println!(
                "  dev_tensor_weakest_bootstrap_function: {}",
                dev_tensor.weakest_bootstrap_function
            );
            println!(
                "  dev_tensor_weakest_task_card_protocol: {}",
                dev_tensor.weakest_bootstrap_task_card_protocol
            );
            println!(
                "  dev_tensor_weakest_task_card_source: {}",
                dev_tensor.weakest_bootstrap_task_card_source
            );
            println!(
                "  dev_tensor_weakest_task_card_status: {}",
                dev_tensor.weakest_bootstrap_task_card_status
            );
            println!(
                "  dev_tensor_weakest_task_card_ready: {}",
                dev_tensor.weakest_bootstrap_task_card_ready
            );
            println!(
                "  dev_tensor_weakest_task_card_coordinate: {}",
                dev_tensor.weakest_bootstrap_task_card_coordinate
            );
            println!(
                "  dev_tensor_weakest_task_card_action: {}",
                dev_tensor.weakest_bootstrap_task_card_action
            );
            println!(
                "  dev_tensor_weakest_task_card_command: {}",
                dev_tensor.weakest_bootstrap_task_card_command
            );
            println!(
                "  dev_tensor_weakest_task_card_expected_artifact: {}",
                dev_tensor.weakest_bootstrap_task_card_expected_artifact
            );
            println!(
                "  dev_tensor_weakest_task_card_handoff_mode: {}",
                dev_tensor.weakest_bootstrap_task_card_handoff_mode
            );
            println!(
                "  dev_tensor_weakest_task_card_handoff_coordinate: {}",
                dev_tensor.weakest_bootstrap_task_card_handoff_coordinate
            );
            println!(
                "  dev_tensor_weakest_task_card_handoff_action: {}",
                dev_tensor.weakest_bootstrap_task_card_handoff_action
            );
            println!(
                "  dev_tensor_weakest_task_card_handoff_command: {}",
                dev_tensor.weakest_bootstrap_task_card_handoff_command
            );
            println!(
                "  dev_tensor_coverage_status: {}",
                dev_tensor.coverage_status
            );
            println!(
                "  dev_tensor_coverage: {}/{}",
                dev_tensor.coverage_covered_count, dev_tensor.coverage_expected_count
            );
            println!(
                "  dev_tensor_coverage_missing: {}",
                dev_tensor.coverage_missing_count
            );
            println!(
                "  dev_tensor_coverage_orphaned: {}",
                dev_tensor.coverage_orphaned_count
            );
            println!(
                "  dev_tensor_coverage_stale: {}",
                dev_tensor.coverage_stale_count
            );
            println!("  dev_tensor_drift_status: {}", dev_tensor_drift.status);
            println!(
                "  dev_tensor_drift_checks: {}/{}",
                dev_tensor_drift.passed_count, dev_tensor_drift.check_count
            );
            println!(
                "  dev_tensor_drift_first_failed_check: {}",
                dev_tensor_drift.first_failed_check.unwrap_or("<none>")
            );
        }
        cli::CommandKind::DevTensor { json } => handle_dev_tensor(json),
        cli::CommandKind::BootstrapStatus { input, json } => {
            bootstrap_status::handle_bootstrap_status(&input, json)?;
        }
        cli::CommandKind::BootstrapBuild { input, output_dir } => {
            nuisc::run(nuisc::CommandKind::BootstrapBuild { input, output_dir })?;
        }
        cli::CommandKind::BootstrapCandidateProbe { input, output_dir } => {
            bootstrap_candidate_probe::handle_bootstrap_candidate_probe(input, output_dir)?;
        }
        cli::CommandKind::BootstrapCandidateBuild { input, output_dir } => {
            bootstrap_candidate_build::handle_bootstrap_candidate_build(input, output_dir)?;
        }
        cli::CommandKind::BootstrapCandidateCompileCapability(input) => {
            bootstrap_candidate_compile_capability::handle_bootstrap_candidate_compile_capability(
                input,
            )?;
        }
        cli::CommandKind::BootstrapCandidateDirectCompile(input) => {
            bootstrap_candidate_direct_compile::handle_bootstrap_candidate_direct_compile(input)?;
        }
        cli::CommandKind::BootstrapCandidateFreshSource(input) => {
            bootstrap_candidate_fresh_source::handle_bootstrap_candidate_fresh_source(input)?;
        }
        cli::CommandKind::BootstrapPreselectCandidate(input) => {
            bootstrap_candidate_preselection::handle_bootstrap_preselect_candidate(input)?;
        }
        cli::CommandKind::BootstrapSignCandidateSuccessor(input) => {
            bootstrap_candidate_successor::handle_bootstrap_sign_candidate_successor(input)?;
        }
        cli::CommandKind::BootstrapReproducibility { input, output_dir } => {
            bootstrap_reproducibility::handle_bootstrap_reproducibility(input, output_dir)?;
        }
        cli::CommandKind::BootstrapAttestReproducibility {
            aggregate,
            first_root,
            second_root,
            challenge_sha256,
            attester_id,
            environment_id,
            output,
        } => bootstrap_reproducibility_attestation::handle_bootstrap_attest_reproducibility(
            bootstrap_reproducibility_attestation::BootstrapAttestationInput {
                aggregate,
                first_root,
                second_root,
                challenge_sha256,
                attester_id,
                environment_id,
                output,
            },
        )?,
        cli::CommandKind::BootstrapVerifyReproducibilityAttestation {
            aggregate,
            attestation,
            trust_registry,
            registry_sha256,
            challenge_sha256,
        } => bootstrap_reproducibility_attestation::handle_bootstrap_verify_reproducibility_attestation(
            bootstrap_reproducibility_attestation::BootstrapAttestationVerificationInput {
                aggregate,
                attestation,
                trust_registry,
                registry_sha256,
                challenge_sha256,
            },
        )?,
        cli::CommandKind::BootstrapAuthorizeComponentReplacement(input) => {
            bootstrap_component_replacement::handle_bootstrap_authorize_component_replacement(
                input,
            )?
        }
        cli::CommandKind::BootstrapVerifyComponentReplacement(input) => {
            bootstrap_component_replacement::handle_bootstrap_verify_component_replacement(input)?
        }
        cli::CommandKind::BootstrapActivateComponent(input) => {
            bootstrap_component_replacement::handle_bootstrap_activate_component(input)?
        }
        cli::CommandKind::BootstrapRollbackComponent(input) => {
            bootstrap_component_replacement::handle_bootstrap_rollback_component(input)?
        }
        cli::CommandKind::BootstrapVerifyComponentTransition(input) => {
            bootstrap_component_replacement::handle_bootstrap_verify_component_transition(input)?
        }
        cli::CommandKind::BootstrapDispatchComponent(input) => {
            bootstrap_component_dispatch::handle_bootstrap_dispatch_component(input)?
        }
        cli::CommandKind::BootstrapDispatchCompile(input) => {
            bootstrap_component_compile_dispatch::handle_bootstrap_dispatch_compile(input)?
        }
        cli::CommandKind::BootstrapDiff {
            stage0_record,
            candidate_record,
            report,
        } => nuisc::run(nuisc::CommandKind::BootstrapDiff {
            stage0_record,
            candidate_record,
            report,
        })?,
        cli::CommandKind::Registry { json } => {
            nuisc::run(nuisc::CommandKind::Registry { json })?;
        }
        cli::CommandKind::Fmt { input } => {
            nuisc::run(nuisc::CommandKind::Fmt { input })?;
        }
        cli::CommandKind::Bindings { input } => {
            nuisc::run(nuisc::CommandKind::Bindings { input })?;
        }
        cli::CommandKind::PackNustar { package_id, output } => {
            nuisc::run(nuisc::CommandKind::PackNustar { package_id, output })?;
        }
        cli::CommandKind::InspectNustar { input } => {
            nuisc::run(nuisc::CommandKind::InspectNustar { input })?;
        }
        cli::CommandKind::LoaderContract { package_id } => {
            nuisc::run(nuisc::CommandKind::LoaderContract { package_id })?;
        }
        cli::CommandKind::InspectArtifact { input, json } => {
            nuisc::run(nuisc::CommandKind::InspectArtifact { input, json })?;
        }
        cli::CommandKind::VerifyArtifact { input, json } => {
            nuisc::run(nuisc::CommandKind::VerifyArtifact { input, json })?;
        }
        cli::CommandKind::UnpackArtifactSupport {
            input,
            output_dir,
            json,
        } => handle_unpack_artifact_support(input, output_dir, json)?,
        cli::CommandKind::MaterializeArtifact {
            input,
            output_dir,
            json,
        } => handle_materialize_artifact(input, output_dir, json)?,
        cli::CommandKind::ArtifactDoctor { input, json } => handle_artifact_doctor(input, json)?,
        cli::CommandKind::BuildReport { input, json } => handle_build_report(input, json)?,
        cli::CommandKind::VerifyBuildManifest { manifest } => {
            nuisc::run(nuisc::CommandKind::VerifyBuildManifest {
                manifest: resolve_frontdoor_build_manifest_path(&manifest)?,
                json: false,
            })?;
        }
        cli::CommandKind::CacheStatus {
            input,
            all,
            verbose_cache,
            json,
        } => {
            nuisc::run(nuisc::CommandKind::CacheStatus {
                input,
                all,
                verbose_cache,
                json,
            })?;
        }
        cli::CommandKind::CleanCache { input, all, json } => {
            nuisc::run(nuisc::CommandKind::CleanCache { input, all, json })?;
        }
        cli::CommandKind::PruneCache {
            input,
            all,
            keep,
            json,
        } => {
            nuisc::run(nuisc::CommandKind::PruneCache {
                input,
                all,
                keep,
                json,
            })?;
        }
        cli::CommandKind::ReleaseCheck {
            input,
            output_dir,
            cpu_abi,
            target,
            json,
        } => handle_release_check(input, output_dir, cpu_abi, target, json)?,
        cli::CommandKind::Check { input } => handle_check(input)?,
        cli::CommandKind::Test {
            input,
            list,
            ignored_only,
            include_ignored,
            exact,
            filter,
        } => handle_test(input, list, ignored_only, include_ignored, exact, filter)?,
        cli::CommandKind::Bench {
            input,
            list,
            json,
            exact,
            filter,
        } => handle_bench(input, list, json, exact, filter)?,
        cli::CommandKind::Build {
            input,
            output_dir,
            verbose_cache,
            cpu_abi,
            target,
            packaging_mode,
        } => handle_build(
            input,
            output_dir,
            verbose_cache,
            cpu_abi,
            target,
            packaging_mode,
        )?,
        cli::CommandKind::RunArtifact { input, json, frame_output, window_session, application_session, native_session } => {
            if let Some(arguments) = native_session {
                return artifact_runtime_command::handle_run_artifact_with_native_session(input, arguments);
            } else if let Some(script) = application_session {
                return artifact_runtime_command::handle_run_artifact_with_application_script(input, script)
                    .map(artifact_runtime_command::ArtifactRunOutcome::exit_code);
            } else if let Some(options) = window_session {
                return artifact_runtime_command::handle_run_artifact_with_window(input, options)
                    .map(artifact_runtime_command::ArtifactRunOutcome::exit_code);
            } else {
                match frame_output {
                    Some(output) => artifact_runtime_command::handle_run_artifact_with_frame_output(input, json, Some(output))?,
                    None => handle_run_artifact(input, json)?,
                }
            }
        }
        cli::CommandKind::DebugResume {
            input,
            json,
            breakpoint,
            breakpoint_phase,
            breakpoint_entry,
            cursor_output,
        } => debug_resume_command::handle_debug_resume(
            input,
            json,
            breakpoint,
            breakpoint_phase,
            breakpoint_entry,
            cursor_output,
        )?,
        cli::CommandKind::DebugRequest {
            input,
            request_id,
            json,
            cursor_output,
        } => debug_request_command::handle_debug_request(input, request_id, json, cursor_output)?,
        cli::CommandKind::DebugLineageRepair { input, json } => {
            debug_lineage_repair_command::handle_debug_lineage_repair(input, json)?
        }
        cli::CommandKind::DumpAst { input } => handle_dump_ast(input)?,
        cli::CommandKind::DumpNir { input } => handle_dump_nir(input)?,
        cli::CommandKind::DumpYir { input } => handle_dump_yir(input)?,
        cli::CommandKind::Workflow { input, json } => handle_workflow(input, json)?,
        cli::CommandKind::SchedulerView { input, json } => handle_scheduler_view(input, json)?,
        cli::CommandKind::Rc { args } => {
            run_nuis_rc(&args)?;
        }
        cli::CommandKind::ProjectStatus { input, json } => handle_project_status(input, json)?,
        cli::CommandKind::ProjectDoctor { input, json } => handle_project_doctor(input, json)?,
        cli::CommandKind::ProjectImports {
            input,
            json,
            apply_suggested,
        } => handle_project_imports(input, json, apply_suggested)?,
        cli::CommandKind::ProjectLockAbi { input } => handle_project_lock_abi(input)?,
        cli::CommandKind::Galaxy(command) => handle_galaxy(command)?,
    }

    Ok(std::process::ExitCode::SUCCESS)
}

fn handle_check(input: std::path::PathBuf) -> Result<(), String> {
    nuisc::run(nuisc::CommandKind::Check { input })?;
    Ok(())
}

fn sanitize_workflow_path_label(label: &str) -> String {
    let mut out = String::new();
    let mut previous_was_sep = false;
    for ch in label.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            previous_was_sep = false;
        } else if !previous_was_sep {
            out.push('-');
            previous_was_sep = true;
        }
    }
    let trimmed = out.trim_matches('-');
    if trimmed.is_empty() {
        "input".to_owned()
    } else {
        trimmed.to_owned()
    }
}

#[path = "build_command.rs"]
mod build_command;
use build_command::handle_build;

pub(crate) fn resolve_frontdoor_build_manifest_path(input: &Path) -> Result<PathBuf, String> {
    if input.file_name().and_then(|value| value.to_str()) == Some("nuis.build.manifest.toml") {
        return Ok(input.to_path_buf());
    }
    if input.is_dir() {
        let manifest_path = input.join("nuis.build.manifest.toml");
        if manifest_path.is_file() {
            return Ok(manifest_path);
        }
        return Err(format!(
            "`{}` does not contain `nuis.build.manifest.toml`",
            input.display()
        ));
    }
    Err(format!(
        "expected an output directory or `nuis.build.manifest.toml`, got `{}`",
        input.display()
    ))
}

pub(crate) fn success_logs_enabled() -> bool {
    std::env::var_os("NUIS_TEST_QUIET_SUCCESS_LOGS").is_none()
}

fn handle_dev_tensor(json: bool) {
    if json {
        println!("{}", dev_tensor::render_dev_tensor_json());
        return;
    }
    for line in dev_tensor::render_dev_tensor_text() {
        println!("{line}");
    }
}

fn handle_dump_ast(input: std::path::PathBuf) -> Result<(), String> {
    nuisc::run(nuisc::CommandKind::DumpAst { input })?;
    Ok(())
}

fn handle_dump_nir(input: std::path::PathBuf) -> Result<(), String> {
    nuisc::run(nuisc::CommandKind::DumpNir { input })?;
    Ok(())
}

fn handle_dump_yir(input: std::path::PathBuf) -> Result<(), String> {
    nuisc::run(nuisc::CommandKind::DumpYir { input })?;
    Ok(())
}

fn print_help() {
    help::print_help();
}

fn run_nuis_rc(args: &[String]) -> Result<(), String> {
    let status = std::process::Command::new("nuis-rc").args(args).status();
    match status {
        Ok(status) => {
            if status.success() {
                Ok(())
            } else {
                Err(format!(
                    "nuis-rc exited with status {}",
                    status
                        .code()
                        .map(|code| code.to_string())
                        .unwrap_or_else(|| "signal".to_owned())
                ))
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let fallback = std::process::Command::new("cargo")
                .args(["run", "-q", "-p", "nuis-rc", "--"])
                .args(args)
                .status();
            match fallback {
                Ok(status) if status.success() => Ok(()),
                Ok(status) => Err(format!(
                    "failed to run nuis-rc via PATH and cargo fallback exited with status {}",
                    status
                        .code()
                        .map(|code| code.to_string())
                        .unwrap_or_else(|| "signal".to_owned())
                )),
                Err(fallback_error) => Err(format!(
                    "failed to run nuis-rc via PATH ({error}) and cargo fallback ({fallback_error})"
                )),
            }
        }
        Err(error) => Err(format!("failed to run nuis-rc: {error}")),
    }
}

#[cfg(test)]
#[path = "main_tests.rs"]
mod tests;
