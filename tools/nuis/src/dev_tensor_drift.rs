use sha2::{Digest, Sha256};
use std::{collections::HashMap, fs, path::Path};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DevTensorDriftCheckSpec {
    pub(crate) id: &'static str,
    pub(crate) path: &'static str,
    pub(crate) required_patterns: &'static [&'static str],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DevTensorDriftCheck {
    pub(crate) id: &'static str,
    pub(crate) path: &'static str,
    pub(crate) passed: bool,
    pub(crate) missing_patterns: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DevTensorDriftSummary {
    pub(crate) check_count: usize,
    pub(crate) passed_count: usize,
    pub(crate) failed_count: usize,
    pub(crate) status: &'static str,
    pub(crate) first_failed_check: Option<&'static str>,
    pub(crate) checks: Vec<DevTensorDriftCheck>,
}

pub(crate) fn dev_tensor_drift_summary<'a>(
    specs: impl IntoIterator<Item = &'a DevTensorDriftCheckSpec>,
) -> DevTensorDriftSummary {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    check_sources(specs, |path| fs::read_to_string(root.join(path)).ok())
}

fn check_sources<'a>(
    specs: impl IntoIterator<Item = &'a DevTensorDriftCheckSpec>,
    mut read: impl FnMut(&str) -> Option<String>,
) -> DevTensorDriftSummary {
    // Keep registration order for reporting, but never read the same file twice
    // in a scan or retain the contents of the entire checkout.
    let mut by_path: HashMap<_, Vec<_>> = HashMap::new();
    let mut checks = Vec::new();
    for spec in specs {
        by_path
            .entry(spec.path)
            .or_default()
            .push((checks.len(), spec.required_patterns));
        checks.push(DevTensorDriftCheck {
            id: spec.id,
            path: spec.path,
            passed: false,
            missing_patterns: Vec::new(),
        });
    }
    for (path, entries) in by_path {
        let source = read(path);
        for (index, patterns) in entries {
            let check = &mut checks[index];
            for &pattern in patterns {
                if !source
                    .as_deref()
                    .is_some_and(|s| matches_evidence(s, pattern))
                {
                    check.missing_patterns.push(pattern.to_owned());
                }
            }
            check.passed = source.is_some() && check.missing_patterns.is_empty();
        }
    }
    let check_count = checks.len();
    let passed_count = checks.iter().filter(|check| check.passed).count();
    let failed_count = check_count.saturating_sub(passed_count);
    let first_failed_check = checks
        .iter()
        .find(|check| !check.passed)
        .map(|check| check.id);
    DevTensorDriftSummary {
        check_count,
        passed_count,
        failed_count,
        status: if failed_count == 0 { "clean" } else { "drift" },
        first_failed_check,
        checks,
    }
}

fn matches_evidence(source: &str, pattern: &str) -> bool {
    match pattern.strip_prefix("file-sha256:") {
        Some(expected) => format!("{:x}", Sha256::digest(source.as_bytes())) == expected,
        None => source.contains(pattern),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dev_tensor_history as history;

    #[test]
    fn each_scan_shares_one_read_per_path_and_reports_failures_in_registration_order() {
        let first = DevTensorDriftCheckSpec {
            id: "first",
            path: "one",
            required_patterns: &["x"],
        };
        let checks = [
            first,
            DevTensorDriftCheckSpec {
                id: "second",
                path: "two",
                ..first
            },
            DevTensorDriftCheckSpec {
                id: "third",
                required_patterns: &["y"],
                ..first
            },
        ];
        let mut reads = HashMap::new();
        let scan = check_sources(&checks, |path| {
            *reads.entry(path.to_owned()).or_insert(0) += 1;
            (path == "one").then(|| "x".to_owned())
        });
        assert_eq!((reads["one"], reads["two"]), (1, 1));
        assert_eq!(scan.first_failed_check, Some("second"));
        assert!(scan.checks[0].passed);
        assert_eq!(scan.checks[1].missing_patterns, ["x"]);
        assert_eq!(scan.checks[2].missing_patterns, ["y"]);
        assert_eq!(scan.failed_count, 2);
        let fresh = check_sources(&checks, |_| Some("xy".to_owned()));
        assert_eq!(fresh.status, "clean");
    }

    #[test]
    fn session_history_rejects_loss_or_edits_even_when_markers_survive() {
        let mut source = fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .join(history::PATH),
        )
        .unwrap();
        let scan =
            |source: Option<String>| check_sources([&history::INTEGRITY], |_| source.clone());
        assert_eq!(scan(Some(source.clone())).status, "clean");
        assert_eq!(scan(None).status, "drift");
        source.pop();
        source.push(' ');
        let changed = scan(Some(source));
        assert_eq!(changed.status, "drift");
        assert_eq!(changed.checks[0].missing_patterns, [history::DIGEST]);
        assert!(!matches_evidence(history::DIGEST, history::DIGEST));
    }
}
