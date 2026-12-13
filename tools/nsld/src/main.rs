mod artifact_chain;
mod artifact_chain_actions;
mod assembly;
mod candidate_input;
mod check;
mod check_container;
mod check_core;
mod check_final;
mod check_final_tail;
mod check_object;
mod cli;
mod cli_command_parse;
mod cli_usage;
mod closure;
mod closure_snapshot_helpers;
mod commands;
mod container;
mod container_hashes;
mod container_metadata_bindings;
mod container_model;
mod container_pipeline;
mod container_pipeline_actual;
mod container_pipeline_mismatch;
mod container_pipeline_tables;
mod container_pipeline_verify;
mod container_provider_dispatch;
mod container_render;
mod container_verify;
mod content_hash_cache;
mod context;
mod display;
mod display_check;
mod display_check_issues;
mod display_container;
mod display_container_verify;
mod display_final_executable;
mod display_final_host;
mod display_final_image;
mod display_final_launcher;
mod display_final_macho_admission;
mod display_final_macho_loader_probe;
mod display_final_macho_shell;
mod display_final_output;
mod display_final_output_provider_completion;
mod display_final_output_runtime_dispatch_receipt;
mod display_final_output_selection;
mod display_final_output_trace;
mod display_final_pipeline;
mod display_final_private_image_publication;
mod display_final_registered_loader_probe;
mod display_final_registered_loader_probe_admission;
mod display_final_stage;
mod display_link_tables;
mod display_linker;
mod display_object;
mod display_object_emit;
mod display_object_image;
mod display_prepare;
mod display_text;
mod drive;
mod drive_boundary;
mod drive_fast_path;
mod final_executable_atomic_output;
mod final_executable_bootstrap;
mod final_executable_container_binding;
mod final_executable_container_loader;
mod final_executable_elf_artifact;
mod final_executable_elf_dynamic_plan;
mod final_executable_elf_dynamic_provenance;
mod final_executable_elf_dynamic_provider;
mod final_executable_elf_input;
mod final_executable_elf_layout;
mod final_executable_elf_layout_report;
mod final_executable_elf_loader_probe;
mod final_executable_elf_loader_probe_report;
mod final_executable_elf_materialization;
mod final_executable_elf_materialization_report;
mod final_executable_elf_object;
mod final_executable_elf_publication;
mod final_executable_elf_relocation;
mod final_executable_elf_relocation_report;
mod final_executable_elf_shell;
#[cfg(test)]
mod final_executable_elf_test_fixture;
mod final_executable_emit;
mod final_executable_emit_actual;
mod final_executable_emit_output_verify;
mod final_executable_emit_shape;
mod final_executable_finalizer_registry;
mod final_executable_host;
mod final_executable_image;
mod final_executable_image_actual;
mod final_executable_image_relocation;
mod final_executable_image_stage;
mod final_executable_image_verify;
mod final_executable_launcher;
mod final_executable_launcher_dry_run;
mod final_executable_layout;
mod final_executable_layout_stage;
mod final_executable_loader_probe_runtime;
mod final_executable_macho_admission;
mod final_executable_macho_admission_receipt;
mod final_executable_macho_application;
mod final_executable_macho_artifact;
mod final_executable_macho_input;
mod final_executable_macho_layout;
mod final_executable_macho_loader_probe;
mod final_executable_macho_materialization;
mod final_executable_macho_object;
mod final_executable_macho_platform;
mod final_executable_macho_platform_application;
mod final_executable_macho_publication;
mod final_executable_macho_relocation;
mod final_executable_macho_shell;
mod final_executable_macho_shell_definitions;
mod final_executable_macho_shell_image;
mod final_executable_macho_shell_image_commands;
mod final_executable_macho_shell_image_linkedit;
mod final_executable_macho_shell_image_rewrite;
mod final_executable_macho_shell_image_rewrite_encoding;
mod final_executable_macho_shell_layout;
mod final_executable_macho_shell_linkedit;
mod final_executable_macho_shell_signature;
mod final_executable_macho_shell_signature_validation;
mod final_executable_macho_shell_uuid;
mod final_executable_macho_symbol_resolution;
mod final_executable_output;
mod final_executable_output_backend;
mod final_executable_output_code_asset;
mod final_executable_output_conformance;
mod final_executable_output_handoff;
mod final_executable_output_nsdb_handoff;
mod final_executable_output_selection;
mod final_executable_output_selection_evidence;
mod final_executable_output_summary;
mod final_executable_paths;
mod final_executable_pipeline;
mod final_executable_pipeline_entrypoint;
mod final_executable_pipeline_mismatch;
mod final_executable_pipeline_paths;
mod final_executable_pipeline_render;
mod final_executable_pipeline_snapshot;
mod final_executable_pipeline_status;
mod final_executable_private_image_publication;
mod final_executable_provider_sample;
mod final_executable_registered_loader_probe;
mod final_executable_registered_loader_probe_admission;
mod final_executable_registered_loader_probe_admission_receipt;
mod final_executable_render;
mod final_executable_render_image;
mod final_executable_render_layout;
mod final_executable_summary;
mod final_executable_verify_helpers;
mod final_executable_writer;
mod final_executable_writer_input;
mod final_executable_writer_macho;
mod final_executable_writer_macho_shell;
mod final_stage;
mod final_stage_plan;
mod hash_sha256;
mod json;
mod json_artifacts;
mod json_check;
mod json_check_final;
mod json_check_sections;
mod json_closure;
mod json_container;
mod json_container_fragments;
mod json_container_verify_domains;
mod json_fields;
mod json_final_executable;
mod json_final_fragments;
mod json_final_host;
mod json_final_image;
mod json_final_launcher;
mod json_final_layout;
mod json_final_macho_admission;
mod json_final_macho_loader_probe;
mod json_final_macho_shell;
mod json_final_output;
mod json_final_output_provider_completion;
mod json_final_output_runtime_dispatch_receipt;
mod json_final_output_selection;
mod json_final_pipeline;
mod json_final_private_image_publication;
mod json_final_registered_loader_probe;
mod json_final_registered_loader_probe_admission;
mod json_final_stage;
mod json_fragments;
mod json_object;
mod json_object_emit;
mod json_object_image;
mod json_prepare;
mod link_bundle_pipeline;
mod link_inputs_pipeline;
mod link_units;
mod main_final_executable_commands;
mod main_object_commands;
mod native_entry;
mod object_byte_layout;
mod object_elf_image;
mod object_emit;
mod object_emit_render;
mod object_file_layout;
mod object_identity;
mod object_image_backend;
mod object_image_dry_run;
mod object_image_dry_run_paths;
mod object_image_dry_run_verify;
mod object_image_render;
mod object_layout;
mod object_macho_header;
mod object_macho_image;
mod object_macho_load_commands;
mod object_macho_relocations;
mod object_macho_symbols;
mod object_output;
mod object_plan;
mod object_plan_verify;
mod object_render;
mod object_writer_backend;
mod object_writer_input;
mod object_writer_input_verify;
mod prepare;
mod protocol;
mod reports;
mod reports_check;
mod reports_final;
mod reports_final_launcher;
mod reports_final_macho;
mod reports_final_output;
mod reports_link_inputs;
mod reports_object;
mod seal;
mod toml;
mod toml_read;

#[cfg(test)]
macro_rules! declare_test_modules {
    ($($module:ident),+ $(,)?) => {
        $(mod $module;)+
    };
}

#[cfg(test)]
declare_test_modules!(
    main_check_core_tests,
    main_check_final_executable_tests,
    main_check_final_host_tests,
    main_cli_final_executable_tests,
    main_cli_link_artifact_tests,
    main_cli_object_tests,
    main_cli_tests,
    main_closure_tests,
    main_container_domain_assertions,
    main_container_metadata_binding_tests,
    main_container_tests,
    main_container_verify_assertions,
    main_container_verify_tamper,
    main_container_verify_tests,
    main_device_roundtrip_tests,
    main_final_executable_backend_artifact_tests,
    main_final_executable_emit_blocked_tests,
    main_final_executable_emit_drift_tests,
    main_final_executable_emit_tests,
    main_final_executable_frontdoor_tests,
    main_final_executable_image_backend_payload_tests,
    main_final_executable_image_tests,
    main_final_executable_launcher_check_tests,
    main_final_executable_launcher_output_tests,
    main_final_executable_layout_tests,
    main_final_executable_output_nsdb_handoff_tests,
    main_final_executable_output_tests,
    main_final_executable_pipeline_tests,
    main_final_executable_provider_sample_tests,
    main_final_stage_tests,
    main_link_pipeline_tests,
    main_link_table_tests,
    main_sidecar_tests,
    main_test_support,
    main_tests,
    main_toml_tests,
    seal_tests,
);

use artifact_chain::*;
use assembly::*;
use check::*;
use cli::{parse_args, Command};
use closure::*;
use commands::*;
use container_pipeline::*;
use context::load_link_input_context;
use display::*;
use drive::run_drive_command;
use final_stage::*;
use json::*;
use link_units::*;
use main_object_commands::run_object_command;
use prepare::*;
pub(crate) use protocol::*;
use std::{env, process};
fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let command = parse_args(env::args().skip(1))?;
    if let Some(result) = run_object_command(&command) {
        return result;
    }
    if candidate_input::run_candidate_input_command(&command)? {
        return Ok(());
    }
    if main_final_executable_commands::run_final_executable_command(&command)? {
        return Ok(());
    }
    if seal::run_seal_command(&command)? {
        return Ok(());
    }

    match command {
        Command::LinkDevice { input } => {
            let plan = nuisc::linker::device_image_plan(&input)?;
            let manifest = &input.join("nuis.build.manifest.toml");
            nsld_prepare_report(manifest, &plan)?;
            nsld_emit_final_stage_plan_report(manifest, &plan)?;
            nsld_emit_final_executable_writer_input_report(manifest, &plan)?;
            nsld_emit_final_executable_layout_plan_report(manifest, &plan)?;
            nsld_emit_final_executable_image_dry_run_report(manifest, &plan)?;
            let output = nsld_emit_final_executable_report(manifest, &plan)?;
            if !output.emitted {
                return Err(format!(
                    "device image emission blocked: {:?}",
                    output.blockers
                ));
            }
            let verified = nsld_verify_final_executable_emit_report(manifest, &plan);
            if !verified.valid {
                return Err(format!(
                    "device image verification failed: {:?}",
                    verified.issues
                ));
            }
        }
        Command::Status => {
            run_status_command();
        }
        Command::Plan { input, json } => {
            run_plan_command(&input, json)?;
        }
        Command::Check { input, json } => {
            run_check_command(&input, json)?;
        }
        Command::CheckNextAction { input, json } => {
            run_check_next_action_command(&input, json)?;
        }
        Command::Drive {
            input,
            json,
            apply,
            until_clean,
        } => {
            run_drive_command(&input, json, apply, until_clean)?;
        }
        Command::ArtifactChain { input, json } => {
            let ctx = load_link_input_context(&input)?;
            let report = nsld_artifact_chain_report(&ctx.manifest, &ctx.plan);
            if json {
                println!("{}", nsld_artifact_chain_report_json(&report));
            } else {
                print_nsld_artifact_chain_report(&report);
            }
        }
        Command::Closure { input, json } => {
            let ctx = load_link_input_context(&input)?;
            let report = nsld_closure_report(&ctx.manifest, &ctx.plan);
            if json {
                println!("{}", nsld_closure_report_json(&report));
            } else {
                print_nsld_closure_report(&report);
            }
        }
        Command::EmitClosure { input, json } => {
            let ctx = load_link_input_context(&input)?;
            let report = nsld_emit_closure_report(&ctx.manifest, &ctx.plan)?;
            if json {
                println!("{}", nsld_closure_emit_report_json(&report));
            } else {
                print_nsld_closure_emit_report(&report);
            }
        }
        Command::VerifyClosure { input, json } => {
            let ctx = load_link_input_context(&input)?;
            let report = nsld_verify_closure_report(&ctx.manifest, &ctx.plan);
            if json {
                println!("{}", nsld_closure_verify_report_json(&report));
            } else {
                print_nsld_closure_verify_report(&report);
            }
            if !report.valid {
                return Err("nsld closure verification failed".to_owned());
            }
        }
        Command::FinalStagePlan { input, json } => {
            let ctx = load_link_input_context(&input)?;
            let report = nsld_final_stage_plan_report(&ctx.manifest, &ctx.plan);
            if json {
                println!("{}", nsld_final_stage_plan_report_json(&report));
            } else {
                print_nsld_final_stage_plan_report(&report);
            }
        }
        Command::EmitFinalStagePlan { input, json } => {
            let ctx = load_link_input_context(&input)?;
            let report = nsld_emit_final_stage_plan_report(&ctx.manifest, &ctx.plan)?;
            if json {
                println!("{}", nsld_final_stage_plan_emit_report_json(&report));
            } else {
                print_nsld_final_stage_plan_emit_report(&report);
            }
        }
        Command::VerifyFinalStagePlan { input, json } => {
            let ctx = load_link_input_context(&input)?;
            let report = nsld_verify_final_stage_plan_report(&ctx.manifest, &ctx.plan);
            if json {
                println!("{}", nsld_final_stage_plan_verify_report_json(&report));
            } else {
                print_nsld_final_stage_plan_verify_report(&report);
            }
            if !report.valid {
                return Err("nsld final-stage plan verification failed".to_owned());
            }
        }
        Command::Prepare { input, json } => {
            let ctx = load_link_input_context(&input)?;
            let report = nsld_prepare_report(&ctx.manifest, &ctx.plan)?;
            if json {
                println!("{}", nsld_prepare_report_json(&report));
            } else {
                print_nsld_prepare_report(&report);
            }
            if !report.valid {
                return Err("nsld prepare failed".to_owned());
            }
        }
        Command::AssemblePlan { input, json } => {
            let ctx = load_link_input_context(&input)?;
            let report = nsld_assemble_plan_report(&ctx.manifest, &ctx.plan);
            if json {
                println!("{}", nsld_assemble_plan_report_json(&report));
            } else {
                print_nsld_assemble_plan_report(&report);
            }
        }
        Command::EmitAssemblePlan { input, json } => {
            let ctx = load_link_input_context(&input)?;
            let report = nsld_emit_assemble_plan_report(&ctx.manifest, &ctx.plan)?;
            if json {
                println!("{}", nsld_assemble_plan_emit_report_json(&report));
            } else {
                print_nsld_assemble_plan_emit_report(&report);
            }
        }
        Command::VerifyAssemblePlan { input, json } => {
            let ctx = load_link_input_context(&input)?;
            let report = nsld_verify_assemble_plan_report(&ctx.manifest, &ctx.plan);
            if json {
                println!("{}", nsld_assemble_plan_verify_report_json(&report));
            } else {
                print_nsld_assemble_plan_verify_report(&report);
            }
            if !report.valid {
                return Err("nsld assemble plan verification failed".to_owned());
            }
        }
        Command::SectionManifest { input, json } => {
            let ctx = load_link_input_context(&input)?;
            let report = nsld_section_manifest_report(&ctx.manifest, &ctx.plan);
            if json {
                println!("{}", nsld_section_manifest_report_json(&report));
            } else {
                print_nsld_section_manifest_report(&report);
            }
        }
        Command::EmitSectionManifest { input, json } => {
            let ctx = load_link_input_context(&input)?;
            let report = nsld_emit_section_manifest_report(&ctx.manifest, &ctx.plan)?;
            if json {
                println!("{}", nsld_section_manifest_emit_report_json(&report));
            } else {
                print_nsld_section_manifest_emit_report(&report);
            }
        }
        Command::VerifySectionManifest { input, json } => {
            let ctx = load_link_input_context(&input)?;
            let report = nsld_verify_section_manifest_report(&ctx.manifest, &ctx.plan);
            if json {
                println!("{}", nsld_section_manifest_verify_report_json(&report));
            } else {
                print_nsld_section_manifest_verify_report(&report);
            }
            if !report.valid {
                return Err("nsld section manifest verification failed".to_owned());
            }
        }
        Command::ContainerPlan { input, json } => {
            let ctx = load_link_input_context(&input)?;
            let report = nsld_container_plan_report(&ctx.manifest, &ctx.plan);
            if json {
                println!("{}", nsld_container_plan_report_json(&report));
            } else {
                print_nsld_container_plan_report(&report);
            }
        }
        Command::EmitContainerPlan { input, json } => {
            let ctx = load_link_input_context(&input)?;
            let report = nsld_emit_container_plan_report(&ctx.manifest, &ctx.plan)?;
            if json {
                println!("{}", nsld_container_plan_emit_report_json(&report));
            } else {
                print_nsld_container_plan_emit_report(&report);
            }
        }
        Command::VerifyContainerPlan { input, json } => {
            let ctx = load_link_input_context(&input)?;
            let report = nsld_verify_container_plan_report(&ctx.manifest, &ctx.plan);
            if json {
                println!("{}", nsld_container_plan_verify_report_json(&report));
            } else {
                print_nsld_container_plan_verify_report(&report);
            }
            if !report.valid {
                return Err("nsld container plan verification failed".to_owned());
            }
        }
        Command::Container { input, json } => {
            let ctx = load_link_input_context(&input)?;
            let report = nsld_container_report(&ctx.manifest, &ctx.plan);
            if json {
                println!("{}", nsld_container_report_json(&report));
            } else {
                print_nsld_container_report(&report);
            }
        }
        Command::EmitContainer { input, json } => {
            let ctx = load_link_input_context(&input)?;
            let report = nsld_emit_container_report(&ctx.manifest, &ctx.plan)?;
            if json {
                println!("{}", nsld_container_emit_report_json(&report));
            } else {
                print_nsld_container_emit_report(&report);
            }
        }
        Command::VerifyContainer { input, json } => {
            let ctx = load_link_input_context(&input)?;
            let report = nsld_verify_container_report(&ctx.manifest, &ctx.plan);
            if json {
                println!("{}", nsld_container_verify_report_json(&report));
            } else {
                print_nsld_container_verify_report(&report);
            }
            if !report.valid {
                return Err("nsld container verification failed".to_owned());
            }
        }
        Command::Bundle { input, json } => {
            let ctx = load_link_input_context(&input)?;
            let report = nsld_link_bundle_report(&ctx.manifest, &ctx.plan);
            if json {
                println!("{}", nsld_link_bundle_report_json(&report));
            } else {
                print_nsld_link_bundle_report(&report);
            }
        }
        Command::EmitBundle { input, json } => {
            let ctx = load_link_input_context(&input)?;
            let report = nsld_emit_link_bundle_report(&ctx.manifest, &ctx.plan)?;
            if json {
                println!("{}", nsld_link_bundle_emit_report_json(&report));
            } else {
                print_nsld_link_bundle_emit_report(&report);
            }
        }
        Command::VerifyBundle { input, json } => {
            let ctx = load_link_input_context(&input)?;
            let report = nsld_verify_link_bundle_report(&ctx.manifest, &ctx.plan);
            if json {
                println!("{}", nsld_link_bundle_verify_report_json(&report));
            } else {
                print_nsld_link_bundle_verify_report(&report);
            }
            if !report.valid {
                return Err("nsld link bundle verification failed".to_owned());
            }
        }
        Command::Units { input, json } => {
            let ctx = load_link_input_context(&input)?;
            let report = nsld_link_unit_report(&ctx.manifest, &ctx.plan);
            if json {
                println!("{}", nsld_link_unit_report_json(&report));
            } else {
                print_nsld_link_unit_report(&report);
            }
        }
        Command::EmitUnits { input, json } => {
            let ctx = load_link_input_context(&input)?;
            let report = nsld_emit_link_units_report(&ctx.manifest, &ctx.plan)?;
            if json {
                println!("{}", nsld_link_units_emit_report_json(&report));
            } else {
                print_nsld_link_units_emit_report(&report);
            }
        }
        Command::VerifyUnits { input, json } => {
            let ctx = load_link_input_context(&input)?;
            let report = nsld_verify_link_units_report(&ctx.manifest, &ctx.plan);
            if json {
                println!("{}", nsld_link_units_verify_report_json(&report));
            } else {
                print_nsld_link_units_verify_report(&report);
            }
            if !report.valid {
                return Err("nsld link unit verification failed".to_owned());
            }
        }
        Command::Inputs { input, json } | Command::EmitInputs { input, json } => {
            let ctx = load_link_input_context(&input)?;
            let report = nsld_emit_link_inputs_report(&ctx.manifest, &ctx.plan)?;
            if json {
                println!("{}", nsld_link_inputs_emit_report_json(&report));
            } else {
                print_nsld_link_inputs_emit_report(&report);
            }
        }
        Command::VerifyInputs { input, json } => {
            let ctx = load_link_input_context(&input)?;
            let report = nsld_verify_link_inputs_report(&ctx.manifest, &ctx.plan);
            if json {
                println!("{}", nsld_link_inputs_verify_report_json(&report));
            } else {
                print_nsld_link_inputs_verify_report(&report);
            }
            if !report.valid {
                return Err("nsld link input verification failed".to_owned());
            }
        }
        _ => unreachable!("object commands are handled before main command dispatch"),
    }
    Ok(())
}
