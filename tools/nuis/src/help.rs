use crate::workflow::{print_workflow_frontdoor_surface, toolchain_frontdoor_surface};

pub(crate) fn print_help() {
    let frontdoor = toolchain_frontdoor_surface();
    println!("nuis toolchain frontdoor");
    print_workflow_frontdoor_surface(&frontdoor);
    println!(
        "  recommended_next_step: {}",
        frontdoor.recommended_next_step
    );
    println!("  recommended_command: {}", frontdoor.recommended_command);
    println!("  recommended_reason: {}", frontdoor.recommended_reason);
    println!("usage:");
    println!();
    println!("  default compile workflow:");
    println!("    nuis workflow [--json] [input.ns|project-dir|nuis.toml]");
    println!("    nuis project-doctor [project-dir|nuis.toml]");
    println!("    nuis check [input.ns|project-dir|nuis.toml]");
    println!(
        "    nuis test [--list] [--ignored|--include-ignored] [--exact] [input.ns|project-dir|nuis.toml] [filter]"
    );
    println!(
        "    nuis bench [--list] [--json] [--exact] [input.ns|project-dir|nuis.toml] [filter]"
    );
    println!(
        "    nuis build [--verbose-cache] [--cpu-abi ABI] [--target TRIPLE] [--packaging-mode MODE] [input.ns|project-dir|nuis.toml] <output-dir>"
    );
    println!("    nsld drive <output-dir>/nuis.build.manifest.toml");
    println!(
        "    nuis build --packaging-mode native-session-aot-bundle:<id> <project-dir> <output-dir>"
    );
    println!("    nuis build --packaging-mode native-session-policy-aot-bundle:<token>:<id> <project-dir> <output-dir>");
    println!("    nuis run-artifact <output-dir> --native-session <id> --open-args <typed-scalars> [--input-file PATH] [--event-args <typed-scalars>] --close-args <typed-scalars> [--presented-frame-output NEW.ppm]");
    println!("      For successive documents, prefix each render event with --event-file INPUT --event-frame-output NEW.ppm instead of using a session-wide output.");
    println!("      Use --event-frame-output NEW.ppm without --event-file to save only that event's frame from the current document.");
    println!("      --export-source NEW snapshots the current source-row selection at this point without invoking a callback or rendering.");
    println!("    nuis run-artifact <output-dir> --native-session <id> --open-args <typed-scalars> --event-input stdin");
    println!("    named native event: --event-command NAME[=VALUE] (bool do_NAME and optional scalar arg_NAME on the registered event)");
    println!("    nsld drive <output-dir>/nuis.build.manifest.toml --json");
    println!("    nsld drive <output-dir>/nuis.build.manifest.toml --apply");
    println!("    nsld drive <output-dir>/nuis.build.manifest.toml --apply --json");
    println!("    nsld drive <output-dir>/nuis.build.manifest.toml --apply --until-clean");
    println!("    nsld drive <output-dir>/nuis.build.manifest.toml --apply --until-clean --json");
    println!(
        "    nuis run-artifact [--json | --export-frame PATH | --window-session ID [--window-events CODEPOINTS] [--window-parent-session ID] [--window-cancel-after-events [--drain-provider]]] <output-dir|binary-path|nuis.compiled.artifact|nuis.build.manifest.toml>"
    );
    println!(
        "    nuis debug-resume [--json] [--break-at TARGET | --break-phase PHASE --break-entry SYMBOL] [--save-cursor PATH] <artifact-output-dir|nuis.build.manifest.toml>"
    );
    println!(
        "    nuis debug-request --request-id REQUEST [--save-cursor PATH] [--json] <artifact-output-dir|nuis.build.manifest.toml>"
    );
    println!(
        "    nuis debug-lineage-repair [--json] <artifact-output-dir|nuis.build.manifest.toml>"
    );
    println!(
        "    nuis release-check [--json] [--cpu-abi ABI] [--target TRIPLE] [input.ns|project-dir|nuis.toml] [output-dir]"
    );
    println!("  general:");
    println!("    nuis status");
    println!("    nuis dev-tensor [--json]");
    println!("    nuis bootstrap-status [--json] [manifest]");
    println!("    nuis bootstrap-build <project-dir|nuis.toml> <output-dir>");
    println!("    nuis bootstrap-candidate-probe <project-dir|nuis.toml> <output-dir>");
    println!("    nuis bootstrap-candidate-build <project-dir|nuis.toml> <output-dir>");
    println!("    nuis bootstrap-candidate-compile-capability <candidate-build-root> <stage0-provider-image> <project-dir|nuis.toml> <fresh-build-output> <output>");
    println!("    nuis bootstrap-candidate-direct-compile <candidate-build-root> <front-end-result-output> <capability-output>");
    println!("    nuis bootstrap-candidate-fresh-source <candidate-build-root> <candidate-successor> <source.ns> <fresh-source-result-output> <fresh-source-capability-output> <nsld-input-output> <materialization-capability-output>");
    println!("    nuis bootstrap-preselect-candidate <aggregate> <attestation> <attester-registry> <attester-registry-sha256> <attestation-challenge-sha256> <authorization> <authorizer-registry> <authorizer-registry-sha256> <authorization-challenge-sha256> <active-state> <transition> <transition-challenge-sha256> <candidate-build-root> <candidate-compile-capability> <preselection-challenge-sha256> <authorizer-id> <environment-id> <preselection-id> <output>");
    println!("    nuis bootstrap-sign-candidate-successor <aggregate> <attestation> <attester-registry> <attester-registry-sha256> <attestation-challenge-sha256> <authorization> <authorizer-registry> <authorizer-registry-sha256> <authorization-challenge-sha256> <active-state> <transition> <transition-challenge-sha256> <candidate-build-root> <candidate-compile-capability-v1> <preselection> <preselection-challenge-sha256> <direct-compile-capability-v2> <front-end-result> <successor-challenge-sha256> <authorizer-id> <environment-id> <successor-id> <output>");
    println!("    nuis bootstrap-reproducibility <project-dir|nuis.toml> <output-dir>");
    println!("    nuis bootstrap-attest-reproducibility <aggregate> <clean-root-0> <clean-root-1> <challenge-sha256> <attester-id> <environment-id> <output>");
    println!("    nuis bootstrap-verify-reproducibility-attestation <aggregate> <attestation> <trust-registry> <registry-sha256> <challenge-sha256>");
    println!("    nuis bootstrap-authorize-component-replacement <aggregate> <attestation> <attester-registry> <attester-registry-sha256> <attestation-challenge-sha256> <authorizer-registry> <authorizer-registry-sha256> <authorization-challenge-sha256> <authorizer-id> <environment-id> <authorization-id> <output>");
    println!("    nuis bootstrap-verify-component-replacement <aggregate> <attestation> <attester-registry> <attester-registry-sha256> <attestation-challenge-sha256> <authorization> <authorizer-registry> <authorizer-registry-sha256> <authorization-challenge-sha256>");
    println!("    nuis bootstrap-activate-component <aggregate> <attestation> <attester-registry> <attester-registry-sha256> <attestation-challenge-sha256> <authorization> <authorizer-registry> <authorizer-registry-sha256> <authorization-challenge-sha256> <output>");
    println!("    nuis bootstrap-rollback-component <aggregate> <attestation> <attester-registry> <attester-registry-sha256> <attestation-challenge-sha256> <authorization> <authorizer-registry> <authorizer-registry-sha256> <authorization-challenge-sha256> <active-state> <transition-challenge-sha256> <authorizer-id> <environment-id> <transition-id> <output>");
    println!("    nuis bootstrap-verify-component-transition <aggregate> <attestation> <attester-registry> <attester-registry-sha256> <attestation-challenge-sha256> <authorization> <authorizer-registry> <authorizer-registry-sha256> <authorization-challenge-sha256> <active-state> <transition> <transition-challenge-sha256>");
    println!("    nuis bootstrap-dispatch-component <aggregate> <attestation> <attester-registry> <attester-registry-sha256> <attestation-challenge-sha256> <authorization> <authorizer-registry> <authorizer-registry-sha256> <authorization-challenge-sha256> <active-state> <transition> <transition-challenge-sha256> <current-component> <current-image> <forward-component> <forward-image> <output>");
    println!("    nuis bootstrap-dispatch-compile <aggregate> <attestation> <attester-registry> <attester-registry-sha256> <attestation-challenge-sha256> <authorization> <authorizer-registry> <authorizer-registry-sha256> <authorization-challenge-sha256> <active-state> <transition> <transition-challenge-sha256> <current-component> <current-image> <forward-component> <forward-image> <project> <fresh-build-output> <output>");
    println!("    nuis bootstrap-diff <stage0-record> <candidate-record> <report>");
    println!("    nuis registry");
    println!("    nuis fmt [input.ns|project-dir|nuis.toml]");
    println!("    nuis bindings <input.ns|project-dir|nuis.toml>");
    println!("  inspection and debug:");
    println!("    nuis dump-ast [input.ns|project-dir|nuis.toml]");
    println!("    nuis dump-nir [input.ns|project-dir|nuis.toml]");
    println!("    nuis dump-yir [input.ns|project-dir|nuis.toml]");
    println!("    nuis workflow [--json] [input.ns|project-dir|nuis.toml]");
    println!("    nuis scheduler-view [--json] [input.ns|project-dir|nuis.toml]");
    println!(
        "    nuis inspect-artifact [--json] <output-dir|nuis.compiled.artifact|nuis.build.manifest.toml>"
    );
    println!("    nuis verify-artifact [--json] <output-dir|nuis.compiled.artifact>");
    println!("    nuis unpack-artifact-support [--json] <output-dir|nuis.compiled.artifact|nuis.build.manifest.toml> <output-dir>");
    println!("    nuis materialize-artifact [--json] <output-dir|nuis.compiled.artifact|nuis.build.manifest.toml> <output-dir>");
    println!("    nuis artifact-doctor [--json] <output-dir|binary-path|nuis.compiled.artifact|nuis.build.manifest.toml>");
    println!("    nuis build-report [--json] <output-dir|binary-path|nuis.compiled.artifact|nuis.build.manifest.toml>");
    println!("    nuis verify-build-manifest <output-dir|nuis.build.manifest.toml>");
    println!();
    println!("  project workflow:");
    println!("    nuis project-doctor [--json] [project-dir|nuis.toml]");
    println!("    nuis project-status [--json] [project-dir|nuis.toml]");
    println!("    nuis project-imports [--json] [--apply-suggested] [project-dir|nuis.toml]");
    println!("    nuis project-lock-abi [project-dir|nuis.toml]");
    println!("  cache:");
    println!(
        "    nuis cache-status [--all] [--verbose-cache] [--json] [input.ns|project-dir|nuis.toml]"
    );
    println!("    nuis clean-cache [--all] [--json] [input.ns|project-dir|nuis.toml]");
    println!("    nuis cache-prune [--all] [--keep N] [--json] [input.ns|project-dir|nuis.toml]");
    println!();
    println!("  release and package:");
    println!("    nuis pack-nustar <package-id> <output.nustar>");
    println!("    nuis inspect-nustar <input.nustar>");
    println!("    nuis loader-contract <package-id>");
    println!();
    println!("  galaxy and framework projects:");
    println!("    nuis galaxy init [project-dir] [--framework <name>]");
    println!("    nuis galaxy check [project-dir|galaxy.toml]");
    println!("    nuis galaxy doctor [project-dir|nuis.toml]");
    println!("    nuis galaxy resolve-deps [project-dir|nuis.toml] --provider-root <dir> [--provider-id <id>] [--provider-kind <kind>] [--trust-registry <file> --trust-state <file>]");
    println!("    nuis galaxy lock-deps [project-dir|nuis.toml]");
    println!("    nuis galaxy verify-lock [project-dir|nuis.toml]");
    println!("    nuis galaxy sync-deps [project-dir|nuis.toml]");
    println!("    nuis galaxy install-deps [project-dir|nuis.toml]");
    println!("    nuis galaxy pack [project-dir|galaxy.toml] [output.galaxy]");
    println!("    nuis galaxy inspect <input.galaxy>");
    println!("    nuis galaxy publish-local [project-dir|galaxy.toml] [output.galaxy]");
    println!("    nuis galaxy list");
    println!("    nuis galaxy install-local <name> [version] [output-dir]");
    println!("    nuis galaxy inspect-local <name> [version]");
    println!("    nuis galaxy verify-local <name> [version]");
    println!("    nuis galaxy remove-local <name> [version]");
    println!();
    println!("  other:");
    println!("    nuis rc <status|start|stop|track|projects|versions> [...]");
}
