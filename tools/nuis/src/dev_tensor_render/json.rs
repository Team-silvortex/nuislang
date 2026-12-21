use super::Report;
use crate::{
    dev_tensor::DevTensorCell,
    dev_tensor_data::DEV_TENSOR_CELLS,
    dev_tensor_hierarchy::DevTensorHierarchyNode,
    dev_tensor_history as history,
    dev_tensor_render_protocol::{dev_tensor_drift_check_json, dev_tensor_status_protocol_json},
    dev_tensor_status::DEV_TENSOR_STATUS_PROTOCOL,
    dev_tensor_task_card_lineage_render::dev_tensor_task_card_lineage_json_fields,
    json_bool_field, json_field, json_string_array_field, json_usize_field,
    surface_render::append_json_field_strings,
};

pub(super) fn render(report: Report) -> String {
    let Report {
        drift,
        summary,
        coverage,
        hierarchy,
    } = report;
    let cells = DEV_TENSOR_CELLS
        .iter()
        .map(dev_tensor_cell_json)
        .collect::<Vec<_>>();
    let status_protocol = DEV_TENSOR_STATUS_PROTOCOL
        .iter()
        .map(dev_tensor_status_protocol_json)
        .collect::<Vec<_>>();
    let drift_checks = drift
        .checks
        .iter()
        .map(dev_tensor_drift_check_json)
        .collect::<Vec<_>>();
    let mut out = String::from("{");
    append_json_field_strings(
        &mut out,
        vec![
            json_field("kind", "nuis_dev_tensor"),
            json_field("model", "architecture-module-function-progress-tensor"),
            json_field("version", "dev-tensor-v1"),
            json_field(
                "hierarchy_protocol_version",
                hierarchy.hierarchy_protocol_version,
            ),
            json_field("status_protocol_version", hierarchy.status_protocol_version),
            json_field("hierarchy_validation_status", hierarchy.validation.status),
            json_usize_field(
                "hierarchy_validation_node_count",
                hierarchy.validation.node_count,
            ),
            json_usize_field(
                "hierarchy_validation_max_depth",
                hierarchy.validation.max_depth,
            ),
            json_usize_field(
                "hierarchy_validation_error_count",
                hierarchy.validation.error_count,
            ),
            json_field(
                "hierarchy_validation_first_error",
                hierarchy
                    .validation
                    .first_error
                    .as_deref()
                    .unwrap_or("<none>"),
            ),
            json_string_array_field("hierarchy_validation_errors", &hierarchy.validation.errors),
            json_usize_field("axis_count", 3),
            json_field("axis_0", "architecture"),
            json_field("axis_1", "module"),
            json_field("axis_2", "function"),
            json_field("hierarchy_root_status", hierarchy.root.status),
            json_usize_field("hierarchy_root_progress", hierarchy.root.progress),
            json_field(
                "hierarchy_root_weakest_child_path",
                hierarchy
                    .root
                    .weakest_child_path
                    .as_deref()
                    .unwrap_or("<none>"),
            ),
            json_usize_field("architecture_count", summary.architecture_count),
            json_usize_field("module_count", summary.module_count),
            json_usize_field("function_count", summary.function_count),
            json_usize_field("cell_count", summary.cell_count),
            json_usize_field("average_progress", summary.average_progress),
            json_usize_field("bootstrap_critical_count", summary.bootstrap_critical_count),
            json_usize_field(
                "bootstrap_critical_average_progress",
                summary.bootstrap_critical_average_progress,
            ),
            json_field(
                "weakest_bootstrap_architecture",
                summary.weakest_bootstrap_architecture,
            ),
            json_field("weakest_bootstrap_module", summary.weakest_bootstrap_module),
            json_field(
                "weakest_bootstrap_function",
                summary.weakest_bootstrap_function,
            ),
            json_field("weakest_bootstrap_status", summary.weakest_bootstrap_status),
            json_usize_field(
                "weakest_bootstrap_progress",
                summary.weakest_bootstrap_progress,
            ),
            json_field(
                "weakest_bootstrap_closure_role",
                summary.weakest_bootstrap_closure_role,
            ),
            json_field(
                "weakest_bootstrap_evidence",
                summary.weakest_bootstrap_evidence,
            ),
            json_field(
                "weakest_bootstrap_next_step",
                summary.weakest_bootstrap_next_step,
            ),
            json_field(
                "weakest_bootstrap_blocker",
                summary.weakest_bootstrap_blocker,
            ),
            json_field(
                "weakest_bootstrap_next_action",
                summary.weakest_bootstrap_next_action,
            ),
            json_field(
                "weakest_bootstrap_validation_command",
                summary.weakest_bootstrap_validation_command,
            ),
            json_field(
                "weakest_bootstrap_expected_artifact",
                summary.weakest_bootstrap_expected_artifact,
            ),
            json_field(
                "weakest_bootstrap_task_card_protocol",
                summary.weakest_bootstrap_task_card_protocol,
            ),
            json_field(
                "weakest_bootstrap_task_card_source",
                summary.weakest_bootstrap_task_card_source,
            ),
            json_field(
                "weakest_bootstrap_task_card_status",
                summary.weakest_bootstrap_task_card_status,
            ),
            json_bool_field(
                "weakest_bootstrap_task_card_ready",
                summary.weakest_bootstrap_task_card_ready,
            ),
            json_field(
                "weakest_bootstrap_task_card_coordinate",
                &summary.weakest_bootstrap_task_card_coordinate,
            ),
            json_field(
                "weakest_bootstrap_task_card_priority_reason",
                &summary.weakest_bootstrap_task_card_priority_reason,
            ),
            json_field(
                "weakest_bootstrap_task_card_action",
                summary.weakest_bootstrap_task_card_action,
            ),
            json_field(
                "weakest_bootstrap_task_card_command",
                summary.weakest_bootstrap_task_card_command,
            ),
            json_field(
                "weakest_bootstrap_task_card_expected_artifact",
                summary.weakest_bootstrap_task_card_expected_artifact,
            ),
            json_field(
                "weakest_bootstrap_task_card_handoff_mode",
                summary.weakest_bootstrap_task_card_handoff_mode,
            ),
            json_field(
                "weakest_bootstrap_task_card_handoff_coordinate",
                &summary.weakest_bootstrap_task_card_handoff_coordinate,
            ),
            json_field(
                "weakest_bootstrap_task_card_handoff_reason",
                &summary.weakest_bootstrap_task_card_handoff_reason,
            ),
            json_field(
                "weakest_bootstrap_task_card_handoff_action",
                summary.weakest_bootstrap_task_card_handoff_action,
            ),
            json_field(
                "weakest_bootstrap_task_card_handoff_command",
                summary.weakest_bootstrap_task_card_handoff_command,
            ),
            json_field(
                "weakest_bootstrap_task_card_handoff_expected_artifact",
                summary.weakest_bootstrap_task_card_handoff_expected_artifact,
            ),
            json_field("coverage_status", coverage.status),
            json_field("coverage_expected_source", coverage.expected_source),
            json_bool_field(
                "coverage_expected_fallback_used",
                coverage.expected_fallback_used,
            ),
            json_field(
                "coverage_expected_source_error",
                coverage
                    .expected_source_error
                    .as_deref()
                    .unwrap_or("<none>"),
            ),
            json_usize_field("coverage_expected_count", coverage.expected_count),
            json_usize_field("coverage_covered_count", coverage.covered_count),
            json_usize_field("coverage_missing_count", coverage.missing_count),
            json_usize_field(
                "coverage_required_missing_count",
                coverage.required_missing_count,
            ),
            json_usize_field("coverage_orphaned_count", coverage.orphaned_count),
            json_usize_field("coverage_stale_count", coverage.stale_count),
            json_field(
                "coverage_first_gap",
                coverage.first_gap.as_deref().unwrap_or("<none>"),
            ),
            json_string_array_field(
                "coverage_missing_coordinates",
                &coverage.missing_coordinates,
            ),
            json_string_array_field(
                "coverage_orphaned_coordinates",
                &coverage.orphaned_coordinates,
            ),
            json_string_array_field("coverage_stale_coordinates", &coverage.stale_coordinates),
            json_field("manifest_coverage_status", coverage.manifest.status),
            json_field("manifest_coverage_source", coverage.manifest.source),
            json_usize_field(
                "manifest_module_count",
                coverage.manifest.manifest_module_count,
            ),
            json_usize_field(
                "manifest_tracked_module_count",
                coverage.manifest.tracked_manifest_module_count,
            ),
            json_usize_field(
                "manifest_backed_coordinate_count",
                coverage.manifest.manifest_backed_coordinate_count,
            ),
            json_usize_field(
                "manifest_missing_module_count",
                coverage.manifest.manifest_missing_module_count,
            ),
            json_usize_field(
                "manifest_untracked_module_count",
                coverage.manifest.manifest_untracked_module_count,
            ),
            json_field(
                "manifest_first_gap",
                coverage.manifest.first_gap.as_deref().unwrap_or("<none>"),
            ),
            json_string_array_field(
                "manifest_backed_coordinates",
                &coverage.manifest.manifest_backed_coordinates,
            ),
            json_string_array_field(
                "manifest_missing_modules",
                &coverage.manifest.manifest_missing_modules,
            ),
            json_string_array_field(
                "manifest_untracked_modules",
                &coverage.manifest.manifest_untracked_modules,
            ),
            json_field("milestone_coverage_status", coverage.milestone.status),
            json_field("milestone_coverage_source", coverage.milestone.source),
            json_field("milestone_schema", &coverage.milestone.schema),
            json_field(
                "milestone_derived_cache_protocol",
                coverage.milestone.derived_cache_protocol,
            ),
            json_field(
                "milestone_derived_cache_status",
                coverage.milestone.derived_cache_status,
            ),
            json_field(
                "milestone_derived_cache_key",
                &coverage.milestone.derived_cache_key,
            ),
            json_usize_field(
                "milestone_derived_cache_coordinate_count",
                coverage.milestone.derived_cache_coordinate_count,
            ),
            json_usize_field("milestone_count", coverage.milestone.milestone_count),
            json_usize_field(
                "milestone_coordinate_count",
                coverage.milestone.milestone_coordinate_count,
            ),
            json_usize_field(
                "milestone_required_coordinate_count",
                coverage.milestone.milestone_required_coordinate_count,
            ),
            json_usize_field(
                "milestone_missing_coordinate_count",
                coverage.milestone.milestone_missing_coordinate_count,
            ),
            json_usize_field(
                "milestone_untracked_coordinate_count",
                coverage.milestone.milestone_untracked_coordinate_count,
            ),
            json_usize_field(
                "milestone_constant_drift_count",
                coverage.milestone.milestone_constant_drift_count,
            ),
            json_field(
                "milestone_first_gap",
                coverage.milestone.first_gap.as_deref().unwrap_or("<none>"),
            ),
            json_string_array_field(
                "milestone_coordinates",
                &coverage.milestone.milestone_coordinates,
            ),
            json_string_array_field(
                "milestone_missing_coordinates",
                &coverage.milestone.milestone_missing_coordinates,
            ),
            json_string_array_field(
                "milestone_untracked_coordinates",
                &coverage.milestone.milestone_untracked_coordinates,
            ),
            json_string_array_field(
                "milestone_constant_drift_coordinates",
                &coverage.milestone.milestone_constant_drift_coordinates,
            ),
            json_usize_field("drift_check_count", drift.check_count),
            json_usize_field("drift_check_passed_count", drift.passed_count),
            json_usize_field("drift_check_failed_count", drift.failed_count),
            json_field("drift_status", drift.status),
            json_field(
                "drift_first_failed_check",
                drift.first_failed_check.unwrap_or("<none>"),
            ),
            format!("\"drift_checks\":[{}]", drift_checks.join(",")),
            format!(
                "\"session_history\":{{{}}}",
                [
                    json_field("protocol", history::PROTOCOL),
                    json_field("coordinate", history::COORDINATE),
                    json_field("path", history::PATH),
                    json_field("expected_digest", history::DIGEST),
                ]
                .join(",")
            ),
            format!("\"status_protocol\":[{}]", status_protocol.join(",")),
            format!(
                "\"hierarchy\":{}",
                dev_tensor_hierarchy_node_json(&hierarchy.root)
            ),
            format!("\"cells\":[{}]", cells.join(",")),
        ],
    );
    append_json_field_strings(&mut out, dev_tensor_task_card_lineage_json_fields(&summary));
    append_json_field_strings(
        &mut out,
        crate::dev_tensor_mainline::mainline_json_fields(&summary.mainline),
    );
    out.push('}');
    out
}

fn dev_tensor_cell_json(cell: &DevTensorCell) -> String {
    let coordinates = vec![
        cell.architecture.to_owned(),
        cell.module.to_owned(),
        cell.function.to_owned(),
    ];
    format!(
        "{{{}}}",
        [
            json_field("architecture", cell.architecture),
            json_field("module", cell.module),
            json_field("function", cell.function),
            json_string_array_field("coordinates", &coordinates),
            json_field("status", cell.status),
            json_usize_field("progress", cell.progress),
            json_bool_field("bootstrap_critical", cell.bootstrap_critical),
            json_field("closure_role", cell.closure_role),
            json_field("evidence", cell.evidence),
            json_field("next_step", cell.next_step),
            json_field("blocker", cell.blocker),
            json_field("next_action", cell.next_action),
            json_field("validation_command", cell.validation_command),
            json_field("expected_artifact", cell.expected_artifact),
        ]
        .join(",")
    )
}

fn dev_tensor_hierarchy_node_json(node: &DevTensorHierarchyNode) -> String {
    let children = node
        .children
        .iter()
        .map(dev_tensor_hierarchy_node_json)
        .collect::<Vec<_>>();
    format!(
        "{{{}}}",
        [
            json_field("level", node.level),
            json_field("name", &node.name),
            json_field("path", &node.path),
            json_field("status", node.status),
            json_usize_field("status_rank", node.status_rank),
            json_usize_field("progress", node.progress),
            json_usize_field("cell_count", node.cell_count),
            json_usize_field("bootstrap_critical_count", node.bootstrap_critical_count),
            json_field(
                "weakest_child_path",
                node.weakest_child_path.as_deref().unwrap_or("<none>"),
            ),
            format!("\"children\":[{}]", children.join(",")),
        ]
        .join(",")
    )
}
