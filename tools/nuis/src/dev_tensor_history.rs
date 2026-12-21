//! Inert predecessor fields, not part of the current task or its command.
use crate::dev_tensor_drift::DevTensorDriftCheckSpec;

pub(crate) const PROTOCOL: &str = "nuis-dev-tensor-session-history-v1";
pub(crate) const COORDINATE: &str = "standard-library/ns-nova/persistent-application-session";
pub(crate) const PATH: &str = "docs/reference/nuis-development-tensor.session-history-v1.txt";
pub(crate) const DIGEST: &str =
    "file-sha256:69406a29323d6d8fbdc712cb807a3dea2260b258bf44280ec7b604de448d14ee";

pub(crate) const INTEGRITY: DevTensorDriftCheckSpec = DevTensorDriftCheckSpec {
    id: "dev-tensor-session-history-v1-integrity",
    path: PATH,
    required_patterns: &[PROTOCOL, COORDINATE, DIGEST],
};

// Only tests unpack the predecessor chain. Never link it into the CLI or
// evaluate the historical validation commands as part of a current task.
#[cfg(test)]
pub(crate) mod archive {
    use super::*;
    use sha2::{Digest, Sha256};
    use std::{fs, path::Path, sync::OnceLock};

    pub(crate) struct Fields {
        pub(crate) evidence: &'static str,
        pub(crate) next_step: &'static str,
        pub(crate) blocker: &'static str,
        pub(crate) next_action: &'static str,
        pub(crate) validation_command: &'static str,
        pub(crate) expected_artifact: &'static str,
    }

    pub(crate) fn fields() -> Fields {
        static SOURCE: OnceLock<String> = OnceLock::new();
        let source = SOURCE.get_or_init(|| {
            fs::read_to_string(
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../..")
                    .join(PATH),
            )
            .expect("session history")
        });
        let mut sections = source.strip_suffix('\n').unwrap().split("\n\n[");
        assert_eq!(
            sections.next().unwrap(),
            format!("{PROTOCOL}\n{COORDINATE}")
        );
        let mut field = |name: &str| {
            sections
                .next()
                .and_then(|s| s.strip_prefix(&format!("{name}]\n")))
                .unwrap_or_else(|| panic!("missing or out-of-order history field: {name}"))
        };
        let values = Fields {
            evidence: field("evidence"),
            next_step: field("next_step"),
            blocker: field("blocker"),
            next_action: field("next_action"),
            validation_command: field("validation_command"),
            expected_artifact: field("expected_artifact"),
        };
        assert!(sections.next().is_none());
        values
    }

    pub(crate) fn assert_session_lineage(checkpoint: &str, delimiter: &str, hashes: [&str; 6]) {
        let cell = fields();
        let prefix = checkpoint.strip_suffix(" checkpoint").unwrap();
        let values = [
            ("", cell.evidence),
            (" task", cell.next_step),
            (" blocker", cell.blocker),
            (" action", cell.next_action),
            (" validation", cell.validation_command),
            (" artifact", cell.expected_artifact),
        ];
        for ((suffix, value), hash) in values.into_iter().zip(hashes) {
            let marker = format!("{prefix}{suffix} checkpoint: SHA-256 {hash}\n");
            let (_, previous) = value
                .split_once(&marker)
                .unwrap_or_else(|| panic!("missing {marker}"));
            let previous = if suffix == " validation" {
                previous
                    .strip_prefix(&format!(": <<'{delimiter}'\n"))
                    .unwrap()
                    .split_once(&format!("\n{delimiter}"))
                    .unwrap()
                    .0
            } else {
                previous
            };
            assert_eq!(
                format!("{:x}", Sha256::digest(previous.as_bytes())),
                hash,
                "{marker}"
            );
        }
    }
}
