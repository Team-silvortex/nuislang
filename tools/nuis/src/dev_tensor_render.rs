use crate::{
    dev_tensor::{
        dev_tensor_coverage_summary, dev_tensor_drift_summary, dev_tensor_summary_from,
        DevTensorCoverageSummary, DevTensorSummary,
    },
    dev_tensor_drift::DevTensorDriftSummary,
    dev_tensor_hierarchy::{dev_tensor_hierarchy_summary, DevTensorHierarchySummary},
};

mod json;
mod text;

struct Report {
    drift: DevTensorDriftSummary,
    summary: DevTensorSummary,
    coverage: DevTensorCoverageSummary,
    hierarchy: DevTensorHierarchySummary,
}

fn collect() -> Report {
    let drift = dev_tensor_drift_summary();
    let coverage = dev_tensor_coverage_summary();
    let hierarchy = dev_tensor_hierarchy_summary();
    let summary = dev_tensor_summary_from(drift.status, &coverage, &hierarchy);
    Report {
        drift,
        summary,
        coverage,
        hierarchy,
    }
}

pub(crate) fn render_dev_tensor_json() -> String {
    json::render(collect())
}

pub(crate) fn render_dev_tensor_text() -> Vec<String> {
    text::render(collect())
}
