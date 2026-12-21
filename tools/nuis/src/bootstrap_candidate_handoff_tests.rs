use super::*;
use nuis_artifact::VerifiedCompilerStagePayload;
use std::time::{SystemTime, UNIX_EPOCH};

const SOURCE: &str =
    "use cpu Helpers;\nmod cpu Main { fn main() -> i64 { return value() + 2 * 3; } }\n";
const HELPER: &str = "mod cpu Helpers { pub fn value() -> i64 { return 7; } }\n";

fn entry_tokens() -> String {
    nuisc::frontend::parse_nuis_ast_with_token_stream(SOURCE)
        .unwrap()
        .0
}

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
        "name = \"demo\"\nentry = \"unit.ns\"\nmodules = [\"unit.ns\", \"helpers.ns\"]\n",
    )
    .unwrap();
    fs::write(dir.join("unit.ns"), SOURCE).unwrap();
    let helper = dir.join("helpers.ns");
    fs::write(&helper, HELPER).unwrap();
    let reference = nuisc::pipeline::compile_project(&dir).unwrap();
    let tokens = entry_tokens();
    let ast = nuisc::render::render_ast(&reference.ast);
    let nir = nuisc::render::render_nir(&reference.nir);
    let yir = nuisc::render::render_yir(&reference.yir);
    let files = [
        (Source, "demo.source.ns", SOURCE),
        (Tokens, "demo.tokens.txt", tokens.as_str()),
        (Ast, "demo.ast.txt", ast.as_str()),
        (Nir, "demo.nir.txt", nir.as_str()),
        (Yir, "demo.yir", yir.as_str()),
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
        assert!(
            error.contains(&format!("candidate `{}` payload differs", stage.as_str())),
            "{error}"
        );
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
        // An unchanged entry can hide drift in the linked project. A failed
        // comparison must not invalidate a previously published candidate.
        fs::write(&helper, HELPER.replace("return 7", "return 9")).unwrap();
        let error = materialize_candidate_handoff(&project, &out, &handoff, &payloads)
            .err()
            .expect("accepted drift in a helper while reusing a candidate directory");
        assert!(error.contains("candidate `nir` payload differs"), "{error}");
        assert_eq!(read_compiler_stage_handoff(&published).unwrap().0, rebuilt);
        assert_eq!(fs::read_to_string(&component).unwrap(), "prior component");
        assert_eq!(fs::read_to_string(&production).unwrap(), "prior production");
        fs::write(&helper, HELPER).unwrap();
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
    check_entry(Some((
        CompilerStageKind::Source,
        &SOURCE.replace("mod cpu", "mod  cpu"),
    )));
}

#[test]
fn candidate_entry_rejects_a_well_formed_but_different_token_stream() {
    check_entry(Some((
        CompilerStageKind::Tokens,
        &entry_tokens().replace("4d61696e", "4d61696c"),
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
        &entry_tokens().replace("symbol\t123", "symbol\t0123"),
    )));
}

#[test]
fn candidate_entry_rejects_a_different_verified_yir_even_with_matching_nir() {
    let alternate =
        nuisc::pipeline::compile_source("mod cpu Main { fn main() -> i64 { return 42; } }\n")
            .unwrap();
    check_entry(Some((
        CompilerStageKind::Yir,
        &nuisc::render::render_yir(&alternate.yir),
    )));
}
