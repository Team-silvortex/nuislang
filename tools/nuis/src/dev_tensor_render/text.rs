use super::Report;
use crate::{
    dev_tensor_data::DEV_TENSOR_CELLS, dev_tensor_hierarchy::DevTensorHierarchyNode,
    dev_tensor_history as history, dev_tensor_status::DEV_TENSOR_STATUS_PROTOCOL,
    dev_tensor_task_card_lineage_render::dev_tensor_task_card_lineage_text_lines,
};

pub(super) fn render(report: Report) -> Vec<String> {
    let Report {
        drift,
        summary,
        coverage,
        hierarchy,
    } = report;
    let mut lines = vec![
        "nuis development tensor".to_owned(),
        "  model: architecture-module-function-progress-tensor".to_owned(),
        "  version: dev-tensor-v1".to_owned(),
        format!(
            "  hierarchy_protocol_version: {}",
            hierarchy.hierarchy_protocol_version
        ),
        format!(
            "  status_protocol_version: {}",
            hierarchy.status_protocol_version
        ),
        format!(
            "  hierarchy_validation_status: {}",
            hierarchy.validation.status
        ),
        format!(
            "  hierarchy_validation_node_count: {}",
            hierarchy.validation.node_count
        ),
        format!(
            "  hierarchy_validation_max_depth: {}",
            hierarchy.validation.max_depth
        ),
        format!(
            "  hierarchy_validation_error_count: {}",
            hierarchy.validation.error_count
        ),
        format!(
            "  hierarchy_validation_first_error: {}",
            hierarchy
                .validation
                .first_error
                .as_deref()
                .unwrap_or("<none>")
        ),
        "  axes: architecture, module, function".to_owned(),
        format!("  hierarchy_root_status: {}", hierarchy.root.status),
        format!("  hierarchy_root_progress: {}", hierarchy.root.progress),
        format!(
            "  hierarchy_root_weakest_child_path: {}",
            hierarchy
                .root
                .weakest_child_path
                .as_deref()
                .unwrap_or("<none>")
        ),
        format!("  architecture_count: {}", summary.architecture_count),
        format!("  module_count: {}", summary.module_count),
        format!("  function_count: {}", summary.function_count),
        format!("  cell_count: {}", summary.cell_count),
        format!("  average_progress: {}", summary.average_progress),
        format!(
            "  bootstrap_critical_count: {}",
            summary.bootstrap_critical_count
        ),
        format!(
            "  bootstrap_critical_average_progress: {}",
            summary.bootstrap_critical_average_progress
        ),
        format!(
            "  weakest_bootstrap_architecture: {}",
            summary.weakest_bootstrap_architecture
        ),
        format!(
            "  weakest_bootstrap_module: {}",
            summary.weakest_bootstrap_module
        ),
        format!(
            "  weakest_bootstrap_function: {}",
            summary.weakest_bootstrap_function
        ),
        format!(
            "  weakest_bootstrap_status: {}",
            summary.weakest_bootstrap_status
        ),
        format!(
            "  weakest_bootstrap_progress: {}",
            summary.weakest_bootstrap_progress
        ),
        format!(
            "  weakest_bootstrap_closure_role: {}",
            summary.weakest_bootstrap_closure_role
        ),
        format!(
            "  weakest_bootstrap_evidence: {}",
            summary.weakest_bootstrap_evidence
        ),
        format!(
            "  weakest_bootstrap_next_step: {}",
            summary.weakest_bootstrap_next_step
        ),
        format!(
            "  weakest_bootstrap_blocker: {}",
            summary.weakest_bootstrap_blocker
        ),
        format!(
            "  weakest_bootstrap_next_action: {}",
            summary.weakest_bootstrap_next_action
        ),
        format!(
            "  weakest_bootstrap_validation_command: {}",
            summary.weakest_bootstrap_validation_command
        ),
        format!(
            "  weakest_bootstrap_expected_artifact: {}",
            summary.weakest_bootstrap_expected_artifact
        ),
        format!(
            "  weakest_bootstrap_task_card_protocol: {}",
            summary.weakest_bootstrap_task_card_protocol
        ),
        format!(
            "  weakest_bootstrap_task_card_source: {}",
            summary.weakest_bootstrap_task_card_source
        ),
        format!(
            "  weakest_bootstrap_task_card_status: {}",
            summary.weakest_bootstrap_task_card_status
        ),
        format!(
            "  weakest_bootstrap_task_card_ready: {}",
            summary.weakest_bootstrap_task_card_ready
        ),
        format!(
            "  weakest_bootstrap_task_card_coordinate: {}",
            summary.weakest_bootstrap_task_card_coordinate
        ),
        format!(
            "  weakest_bootstrap_task_card_priority_reason: {}",
            summary.weakest_bootstrap_task_card_priority_reason
        ),
        format!(
            "  weakest_bootstrap_task_card_action: {}",
            summary.weakest_bootstrap_task_card_action
        ),
        format!(
            "  weakest_bootstrap_task_card_command: {}",
            summary.weakest_bootstrap_task_card_command
        ),
        format!(
            "  weakest_bootstrap_task_card_expected_artifact: {}",
            summary.weakest_bootstrap_task_card_expected_artifact
        ),
        format!(
            "  weakest_bootstrap_task_card_handoff_mode: {}",
            summary.weakest_bootstrap_task_card_handoff_mode
        ),
        format!(
            "  weakest_bootstrap_task_card_handoff_coordinate: {}",
            summary.weakest_bootstrap_task_card_handoff_coordinate
        ),
        format!(
            "  weakest_bootstrap_task_card_handoff_reason: {}",
            summary.weakest_bootstrap_task_card_handoff_reason
        ),
        format!(
            "  weakest_bootstrap_task_card_handoff_action: {}",
            summary.weakest_bootstrap_task_card_handoff_action
        ),
        format!(
            "  weakest_bootstrap_task_card_handoff_command: {}",
            summary.weakest_bootstrap_task_card_handoff_command
        ),
        format!(
            "  weakest_bootstrap_task_card_handoff_expected_artifact: {}",
            summary.weakest_bootstrap_task_card_handoff_expected_artifact
        ),
        format!("  coverage_status: {}", coverage.status),
        format!("  coverage_expected_source: {}", coverage.expected_source),
        format!(
            "  coverage_expected_fallback_used: {}",
            coverage.expected_fallback_used
        ),
        format!(
            "  coverage_expected_source_error: {}",
            coverage
                .expected_source_error
                .as_deref()
                .unwrap_or("<none>")
        ),
        format!("  coverage_expected_count: {}", coverage.expected_count),
        format!("  coverage_covered_count: {}", coverage.covered_count),
        format!("  coverage_missing_count: {}", coverage.missing_count),
        format!(
            "  coverage_required_missing_count: {}",
            coverage.required_missing_count
        ),
        format!("  coverage_orphaned_count: {}", coverage.orphaned_count),
        format!("  coverage_stale_count: {}", coverage.stale_count),
        format!(
            "  coverage_first_gap: {}",
            coverage.first_gap.as_deref().unwrap_or("<none>")
        ),
        format!("  manifest_coverage_status: {}", coverage.manifest.status),
        format!("  manifest_coverage_source: {}", coverage.manifest.source),
        format!(
            "  manifest_module_count: {}",
            coverage.manifest.manifest_module_count
        ),
        format!(
            "  manifest_tracked_module_count: {}",
            coverage.manifest.tracked_manifest_module_count
        ),
        format!(
            "  manifest_backed_coordinate_count: {}",
            coverage.manifest.manifest_backed_coordinate_count
        ),
        format!(
            "  manifest_missing_module_count: {}",
            coverage.manifest.manifest_missing_module_count
        ),
        format!(
            "  manifest_untracked_module_count: {}",
            coverage.manifest.manifest_untracked_module_count
        ),
        format!(
            "  manifest_first_gap: {}",
            coverage.manifest.first_gap.as_deref().unwrap_or("<none>")
        ),
        format!("  milestone_coverage_status: {}", coverage.milestone.status),
        format!("  milestone_coverage_source: {}", coverage.milestone.source),
        format!("  milestone_schema: {}", coverage.milestone.schema),
        format!(
            "  milestone_derived_cache_protocol: {}",
            coverage.milestone.derived_cache_protocol
        ),
        format!(
            "  milestone_derived_cache_status: {}",
            coverage.milestone.derived_cache_status
        ),
        format!(
            "  milestone_derived_cache_key: {}",
            coverage.milestone.derived_cache_key
        ),
        format!(
            "  milestone_derived_cache_coordinate_count: {}",
            coverage.milestone.derived_cache_coordinate_count
        ),
        format!("  milestone_count: {}", coverage.milestone.milestone_count),
        format!(
            "  milestone_coordinate_count: {}",
            coverage.milestone.milestone_coordinate_count
        ),
        format!(
            "  milestone_required_coordinate_count: {}",
            coverage.milestone.milestone_required_coordinate_count
        ),
        format!(
            "  milestone_missing_coordinate_count: {}",
            coverage.milestone.milestone_missing_coordinate_count
        ),
        format!(
            "  milestone_untracked_coordinate_count: {}",
            coverage.milestone.milestone_untracked_coordinate_count
        ),
        format!(
            "  milestone_constant_drift_count: {}",
            coverage.milestone.milestone_constant_drift_count
        ),
        format!(
            "  milestone_first_gap: {}",
            coverage.milestone.first_gap.as_deref().unwrap_or("<none>")
        ),
        format!("  drift_status: {}", drift.status),
        format!("  session_history_protocol: {}", history::PROTOCOL),
        format!("  session_history_coordinate: {}", history::COORDINATE),
        format!("  session_history_path: {}", history::PATH),
        format!("  session_history_expected_digest: {}", history::DIGEST),
        format!("  drift_check_count: {}", drift.check_count),
        format!("  drift_check_passed_count: {}", drift.passed_count),
        format!("  drift_check_failed_count: {}", drift.failed_count),
        format!(
            "  drift_first_failed_check: {}",
            drift.first_failed_check.unwrap_or("<none>")
        ),
    ];
    lines.extend(crate::dev_tensor_mainline::mainline_text_lines(
        &summary.mainline,
    ));
    for coordinate in &coverage.missing_coordinates {
        lines.push(format!("  coverage_missing_coordinate: {coordinate}"));
    }
    for coordinate in &coverage.orphaned_coordinates {
        lines.push(format!("  coverage_orphaned_coordinate: {coordinate}"));
    }
    for coordinate in &coverage.stale_coordinates {
        lines.push(format!("  coverage_stale_coordinate: {coordinate}"));
    }
    for coordinate in &coverage.manifest.manifest_backed_coordinates {
        lines.push(format!("  manifest_backed_coordinate: {coordinate}"));
    }
    for module in &coverage.manifest.manifest_missing_modules {
        lines.push(format!("  manifest_missing_module: {module}"));
    }
    for module in &coverage.manifest.manifest_untracked_modules {
        lines.push(format!("  manifest_untracked_module: {module}"));
    }
    for coordinate in &coverage.milestone.milestone_coordinates {
        lines.push(format!("  milestone_coordinate: {coordinate}"));
    }
    for coordinate in &coverage.milestone.milestone_missing_coordinates {
        lines.push(format!("  milestone_missing_coordinate: {coordinate}"));
    }
    for coordinate in &coverage.milestone.milestone_untracked_coordinates {
        lines.push(format!("  milestone_untracked_coordinate: {coordinate}"));
    }
    for coordinate in &coverage.milestone.milestone_constant_drift_coordinates {
        lines.push(format!(
            "  milestone_constant_drift_coordinate: {coordinate}"
        ));
    }
    for check in &drift.checks {
        lines.push(format!(
            "  drift_check: id={} path={} passed={} missing={}",
            check.id,
            check.path,
            check.passed,
            if check.missing_patterns.is_empty() {
                "<none>".to_owned()
            } else {
                check.missing_patterns.join("|")
            }
        ));
    }
    for entry in DEV_TENSOR_STATUS_PROTOCOL {
        lines.push(format!(
            "  status_protocol: status={} rank={} phase={} terminal={} blocks_bootstrap={}",
            entry.status, entry.rank, entry.phase, entry.terminal, entry.blocks_bootstrap
        ));
    }
    lines.extend(dev_tensor_task_card_lineage_text_lines(&summary));
    push_dev_tensor_hierarchy_text(&mut lines, &hierarchy.root, 1);
    for cell in DEV_TENSOR_CELLS {
        lines.push(format!(
            "  cell: architecture={} module={} function={} status={} progress={} bootstrap_critical={} closure_role={}",
            cell.architecture,
            cell.module,
            cell.function,
            cell.status,
            cell.progress,
            cell.bootstrap_critical,
            cell.closure_role
        ));
        lines.push(format!("    evidence: {}", cell.evidence));
        lines.push(format!("    next_step: {}", cell.next_step));
        lines.push(format!("    blocker: {}", cell.blocker));
        lines.push(format!("    next_action: {}", cell.next_action));
        lines.push(format!(
            "    validation_command: {}",
            cell.validation_command
        ));
        lines.push(format!("    expected_artifact: {}", cell.expected_artifact));
    }
    lines
}

fn push_dev_tensor_hierarchy_text(
    lines: &mut Vec<String>,
    node: &DevTensorHierarchyNode,
    depth: usize,
) {
    let indent = "  ".repeat(depth + 1);
    lines.push(format!(
        "{indent}hierarchy_node: level={} path={} status={} progress={} cells={} weakest={}",
        node.level,
        node.path,
        node.status,
        node.progress,
        node.cell_count,
        node.weakest_child_path.as_deref().unwrap_or("<none>")
    ));
    for child in &node.children {
        push_dev_tensor_hierarchy_text(lines, child, depth + 1);
    }
}
