use crate::dev_tensor_drift::DevTensorDriftCheckSpec;

pub(super) const CHECKS: &[DevTensorDriftCheckSpec] = &[
    DevTensorDriftCheckSpec {
        id: "gamma-0.0-ownership-boundary",
        path: "docs/versioning/nuis-gamma-0.0.0-snapshot.md",
        required_patterns: &[
            "nuis-beta-0.20.0-snapshot.md#beta-0209",
            "nuis-bootstrap-frontend-components.md#block-bodies",
            "Rust still owns the cursor",
            "nuis-self-hosting-readiness.md",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "gamma-0.0-validation-paths",
        path: "docs/versioning/nuis-gamma-0.0.0-release-checklist.md",
        required_patterns: &[
            "bash scripts/check-frontend-generations.sh",
            "--showcase-image-live --showcase-window-live",
            "control_flow_syntax_native",
            "memory_compile",
            "nuis-gamma-0.0.0-snapshot.md",
        ],
    },
    DevTensorDriftCheckSpec {
        id: "dev-tensor-session-history-v1-contract",
        path: "docs/reference/nuis-development-tensor.md",
        required_patterns: &[
            crate::dev_tensor_history::PROTOCOL,
            crate::dev_tensor_history::COORDINATE,
            "nuis-development-tensor.session-history-v1.txt",
            "session_history",
            "expected_digest",
            "`file-sha256:`",
        ],
    },
];
