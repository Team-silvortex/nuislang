use super::*;
use nuis_artifact::VerifiedCompilerStagePayload;
use std::time::{SystemTime, UNIX_EPOCH};

const SOURCE: &str = "mod cpu Main {}\n";
const TOKENS: &str =
    "nuis-token-stream-v1\nword\t6d6f64\nword\t637075\nword\t4d61696e\nsymbol\t123\nsymbol\t125\n";
const AST: &str = "ast mod cpu unit Main\n";

fn check_entry(change: Option<(CompilerStageKind, &str)>) {
    use CompilerStageKind::*;
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("nuis_candidate_entry_{nonce}"));
    let out = dir.join("candidate");
    fs::create_dir_all(&out).unwrap();
    fs::write(
        dir.join("nuis.toml"),
        "name = \"demo\"\nentry = \"unit.ns\"\n",
    )
    .unwrap();
    fs::write(dir.join("unit.ns"), SOURCE).unwrap();
    let files = [
        (Source, "demo.source.ns", SOURCE),
        (Tokens, "demo.tokens.txt", TOKENS),
        (Ast, "demo.ast.txt", AST),
        (Nir, "demo.nir.txt", "nir mod cpu unit Main\n"),
        (Yir, "demo.yir", "yir 0.1\n"),
    ];
    // Rebuild even the reference identities, so comparing two hashes copied
    // from the same stage0 handoff would not detect a disagreement.
    let inputs = files.map(|(stage, payload_file, text)| CompilerStagePayloadInput {
        stage,
        payload_file,
        bytes: change
            .filter(|(kind, _)| *kind == stage)
            .map_or(text, |(_, s)| s)
            .as_bytes(),
    });
    let handoff =
        build_compiler_stage_handoff("nuisc-stage0-reference", "cpu", "Main", &inputs).unwrap();
    let payloads = inputs.map(|input| VerifiedCompilerStagePayload {
        stage: input.stage,
        bytes: input.bytes.to_vec(),
    });
    let project = if change.is_some() {
        dir.clone()
    } else {
        dir.join("nuis.toml")
    };
    let result = materialize_candidate_handoff(&project, &out, &handoff, &payloads);
    if let Some((stage, _)) = change {
        let error = result
            .err()
            .unwrap_or_else(|| panic!("accepted mismatched {}", stage.as_str()));
        assert!(error.contains(stage.as_str()), "{error}");
        assert!(fs::read_dir(&out).unwrap().next().is_none());
    } else {
        let rebuilt = result.unwrap();
        assert_eq!(rebuilt.bundle_sha256, handoff.bundle_sha256);
        assert_eq!(rebuilt.producer_id, CANDIDATE_PRODUCER_ID);
        for input in &inputs {
            assert_eq!(fs::read(out.join(input.payload_file)).unwrap(), input.bytes);
        }
        // Publication waits for both adapter invocations.
        let published = out.join(STAGE_HANDOFF_FILE);
        assert!(!published.exists());

        // Reusing an output directory with the very same bytes would leave a
        // perfectly readable *old* handoff during a new adapter attempt.
        fs::write(&published, render_compiler_stage_handoff(&rebuilt)).unwrap();
        read_compiler_stage_handoff(&published).unwrap();
        let component = out.join(COMPILER_COMPONENT_BUILD_FILE);
        let production = out.join(COMPILER_CANDIDATE_PRODUCTION_FILE);
        fs::write(&component, "prior component").unwrap();
        fs::write(&production, "prior production").unwrap();
        let keep = out.join("unrelated");
        fs::write(&keep, "keep").unwrap();
        materialize_candidate_handoff(&project, &out, &handoff, &payloads).unwrap();
        assert!(read_compiler_stage_handoff(&published).is_err());
        assert!(!published.exists() && !component.exists() && !production.exists());
        assert_eq!(fs::read_to_string(&keep).unwrap(), "keep");

        // Failure to retire a marker must stop before the first payload write.
        fs::create_dir(&published).unwrap();
        let entry = out.join(inputs[0].payload_file);
        fs::write(&entry, "untouched").unwrap();
        let error = materialize_candidate_handoff(&project, &out, &handoff, &payloads)
            .err()
            .expect("accepted an obstructed handoff path");
        assert!(error.contains(STAGE_HANDOFF_FILE), "{error}");
        assert!(published.is_dir());
        assert_eq!(fs::read_to_string(entry).unwrap(), "untouched");
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn candidate_entry_matches_the_declared_project_unit() {
    check_entry(None);
}

#[test]
fn candidate_entry_rejects_source_drift_even_when_tokens_match() {
    check_entry(Some((CompilerStageKind::Source, "mod  cpu Main {}\n")));
}

#[test]
fn candidate_entry_rejects_a_well_formed_but_different_token_stream() {
    check_entry(Some((
        CompilerStageKind::Tokens,
        &TOKENS.replace("4d61696e", "4d61696c"),
    )));
}

#[test]
fn candidate_entry_rejects_a_different_ast_with_the_same_module_name() {
    check_entry(Some((
        CompilerStageKind::Ast,
        "use cpu Other\nast mod cpu unit Main\n",
    )));
}

#[test]
fn candidate_entry_rejects_a_different_token_encoding_of_the_same_symbols() {
    check_entry(Some((
        CompilerStageKind::Tokens,
        &TOKENS.replace("symbol\t123", "symbol\t0123"),
    )));
}
