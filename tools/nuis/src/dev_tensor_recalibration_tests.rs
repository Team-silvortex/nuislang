use super::*;

#[test]
fn dev_tensor_recalibration_drift_blocks_ready_cards_without_changing_the_frontier() {
    let clean = dev_tensor_summary_with_drift("clean");
    assert!(clean.weakest_bootstrap_task_card_ready);
    for status in ["drift", "unknown", ""] {
        let blocked = dev_tensor_summary_with_drift(status);
        assert_eq!(blocked.mainline.selected, clean.mainline.selected);
        assert_eq!(blocked.weakest_bootstrap_task_card_status, "blocked");
        assert!(!blocked.weakest_bootstrap_task_card_ready);
        assert!(blocked
            .weakest_bootstrap_task_card_priority_reason
            .contains("evidence drift"));
    }
}

#[test]
fn dev_tensor_recalibration_keeps_scopes_and_preparation_separate() {
    let find = |name| {
        DEV_TENSOR_CELLS
            .iter()
            .find(|c| c.function == name)
            .unwrap()
    };
    let session = find("persistent-application-session");
    assert_eq!((session.status, session.progress), ("active", 60));
    let scalar = find("native-scalar-record-session-profile");
    assert_eq!((scalar.status, scalar.progress), ("stable", 100));
    let resource = find("native-resource-session-callbacks");
    assert_eq!((resource.status, resource.progress), ("active", 95));
    assert!(!scalar.bootstrap_critical && !resource.bootstrap_critical);
    assert!(resource
        .expected_artifact
        .contains("does not prove native frame integration"));
    assert!(resource.evidence.contains("80 events"));
    assert!(resource.evidence.contains("120 alternating events"));
    assert!(resource.evidence.contains("checked Result<State, i64>"));
    assert!(resource.evidence.contains("cleanup_bytes_v1"));
    assert!(resource.evidence.contains("transfer_bytes_v1"));
    assert!(resource.evidence.contains("three nested conditions"));
    assert!(resource.evidence.contains("depth 8 and 32 functions"));
    assert!(resource.evidence.contains("tail_call_owned_struct_return"));
    assert!(resource.evidence.contains("one shared root continuation"));
    assert!(resource.evidence.contains("nonempty else joins"));
    assert!(resource.evidence.contains("six paired-arm paths"));
    assert!(resource
        .evidence
        .contains("explicit i64 let/const scalar shadowing"));
    assert!(resource
        .evidence
        .contains("before NIR merges declarations and assignments"));
    assert!(resource.blocker.contains("rebinding captured values"));
    assert!(resource
        .next_step
        .contains("one projected readback local between guarded stores and a checked return"));
    assert!(resource
        .next_step
        .contains("constructor order, owner availability, selected-only reads"));
    assert!(resource.next_step.contains("terminal cleanup"));
    assert!(resource.evidence.contains("inferred and aliased i64"));
    assert!(resource.evidence.contains("before optimization"));
    assert!(resource.evidence.contains("call_owned_struct"));
    assert!(resource
        .blocker
        .contains("inlined conditional scalar returns now admit ready same-kind i64/bool select"));
    assert!(resource
        .evidence
        .contains("Logical bool arguments now normalize"));
    assert!(resource
        .next_action
        .contains("direct i64 local initialization"));
    assert!(resource
        .evidence
        .contains("Comparison/XOR wrappers now reuse ordered scalar snapshots"));
    assert!(resource
        .evidence
        .contains("XOR and comparisons evaluate both operands"));
    assert!(resource
        .evidence
        .contains("two ready same-kind i64/bool arms"));
    assert!(resource
        .evidence
        .contains("invalid unselected arms under constant predicates"));
    assert!(resource
        .evidence
        .contains("Resource-read arguments now compose"));
    assert!(resource
        .evidence
        .contains("Single-edge resource-read initializers"));
    assert!(resource
        .evidence
        .contains("Nested resource short-circuit trees"));
    assert!(resource
        .evidence
        .contains("exact i64/bool value parameters"));
    assert!(resource.evidence.contains("implicit bool-to-i64 coercion"));
    assert!(resource.evidence.contains("64-argument bound"));
    assert!(resource.evidence.contains("Immutable bool snapshots"));
    assert!(resource.evidence.contains("33-input guard bound"));
    assert!(resource
        .evidence
        .contains("matching canonical i64/bool shadow kinds"));
    assert!(resource
        .evidence
        .contains("Bounded call_bool and call_i64 helpers"));
    assert!(resource
        .evidence
        .contains("Canonical boolean negation now crosses pure resource branch prefixes directly"));
    assert!(resource
        .blocker
        .contains("two consecutive projected readbacks remain outside"));
    assert!(resource
        .evidence
        .contains("Direct inline bool conditions now requeue one hygienic exact-bool snapshot"));
    assert!(resource
        .evidence
        .contains("Direct i64 local initializers now use the same ordered scalar snapshots"));
    assert!(resource.evidence.contains(
        "Returned mixed-State i64 fields now normalize through the shared layout contract"
    ));
    assert!(resource
        .next_action
        .contains("keep the load after all stores"));
    assert!(resource
        .evidence
        .contains("returns widths 9 and 18 while moving the saved pixels"));
    assert!(resource
        .evidence
        .contains("index completion before value entry"));
    assert!(resource.evidence.contains("rejoin at one write"));
    assert!(resource
        .evidence
        .contains("dependent updates produce 47 and 29"));
    assert!(resource.evidence.contains("moved versus copied pixels"));
    assert!(resource.evidence.contains(
        "Direct resource conditions now share the same exact local-record scalar projection proof"
    ));
    assert!(resource.evidence.contains(
        "Direct-condition delivery now asserts exactly one declaration and negated branch replacement"
    ));
    assert!(resource
        .evidence
        .contains("Standalone bool/i64 declarations now reuse the same complete expression proof"));
    assert!(resource
        .evidence
        .contains("Local-record scalar operands now compose inside bounded record constructors"));
    assert!(resource
        .evidence
        .contains("Previously bound record fields now survive earlier lazy fields"));
    assert!(resource
        .evidence
        .contains("Previously bound record fields now use a block-local availability table"));
    assert!(resource
        .evidence
        .contains("Record-valued helper fields now evaluate once into a local value"));
    assert!(resource
        .evidence
        .contains("Nested record literal locals now stage every i64/bool leaf in source order"));
    assert!(resource
        .evidence
        .contains("Helper-returned value-record locals now stage scalar arguments"));
    assert!(resource
        .evidence
        .contains("Borrowed buffer_len now shares exact ref Buffer admission"));
    assert!(resource
        .evidence
        .contains("Direct checked Err i64 expressions now requeue one intact typed snapshot"));
    assert!(resource.evidence.contains("even with no captured Bytes"));
    assert!(resource
        .next_action
        .contains("positive(load_at(pixels, 0))"));
    assert!(resource
        .next_action
        .contains("choose(mode < 3 && load_at(pixels, 0) > 0).value"));
    assert!(resource
        .evidence
        .contains("allocation-free private LLVM value returns"));
    assert!(resource.evidence.contains("1..=64 i64/bool leaves"));
    assert!(resource.evidence.contains("unselected siblings"));
    assert!(resource.evidence.contains("same-kind equality/inequality"));
    assert!(resource.evidence.contains("bool ordering remain rejected"));
    assert!(resource
        .evidence
        .contains("1..=16 i64 fields plus one owned Bytes"));
    assert!(resource
        .evidence
        .contains("successfully closed RGBA8 State"));
    for (name, progress) in [
        ("native-cpu-frame-dispatch", 60),
        ("shader-resource-bindings", 59),
        ("interactive-image-workflow", 40),
        ("lifecycle-failure-resource-safety", 25),
    ] {
        let cell = find(name);
        assert_eq!((cell.status, cell.progress), ("active", progress), "{name}");
        assert!(!cell.bootstrap_critical);
    }
    let transfer = find("compiler-component-ownership-transfer");
    assert_eq!((transfer.status, transfer.progress), ("early", 85));
    assert!(transfer
        .evidence
        .contains("Thirty-four frontend components"));
    assert!(transfer.evidence.contains("24 function head diagnostics"));
    assert!(transfer.evidence.contains("40 nominal head diagnostics"));
    assert!(transfer.evidence.contains("52 type alias diagnostics"));
    assert!(transfer
        .evidence
        .contains("80 trait declaration diagnostics"));
    assert!(transfer.expected_artifact.contains("9392 AST/error"));
    assert!(transfer.expected_artifact.contains("4097 ordered methods"));
    assert!(transfer.expected_artifact.contains("71/66/97"));
    assert!(transfer.expected_artifact.contains("123/125/127"));
    assert!(transfer.expected_artifact.contains("6288 AST/error"));
    assert!(transfer.expected_artifact.contains("25/41/57"));
    assert!(transfer.expected_artifact.contains("5760 AST/error"));
    assert!(transfer.expected_artifact.contains("4992 AST/error"));
    assert!(transfer.expected_artifact.contains("13/25/39"));
    assert!(transfer
        .expected_artifact
        .contains("18 isolated artifact handoffs"));
    assert!(transfer
        .blocker
        .contains("test and benchmark metadata contents"));
    assert!(transfer.blocker.contains("alias expansion"));
    assert!(transfer.blocker.contains("default method specialization"));
    assert!(transfer.next_step.contains("impl declaration"));
    let shader = find("shader-resource-bindings");
    assert!(shader.evidence.contains("uniform 2"));
    assert!(shader.evidence.contains("storage 3"));
    assert!(shader.evidence.contains("ShaderFragmentLayout"));
    assert!(shader.evidence.contains("Unix upload reference"));
    assert!(shader
        .evidence
        .contains("failed output seal after Metal completion"));
    assert!(shader.evidence.contains("process-adapter -7"));
    assert!(shader.evidence.contains("packet hash mismatch"));
    assert!(shader.evidence.contains("retired the worker"));
    assert!(shader.evidence.contains("worker close reply lost"));
    assert!(shader.evidence.contains("uniform 11 and storage 7"));
    assert!(shader.evidence.contains("zero worker sends"));
    assert!(shader
        .evidence
        .contains("40x20 sampling (800 u32, 3200 bytes)"));
    assert!(shader
        .evidence
        .contains("768-element upload failed before dispatch"));
    assert!(shader.evidence.contains("40x20 and 20x40"));
    assert!(shader.evidence.contains("equal lengths and uniforms"));
    assert!(shader.evidence.contains("byte-identical host source"));
    assert!(shader.evidence.contains("miss/hit/miss/hit"));
    assert!(shader.evidence.contains("restored YIR, LLVM and Metal"));
    assert!(shader
        .evidence
        .contains("2/3 -> 11/7 -> 2/3 -> 11/7 in place"));
    assert!(shader.evidence.contains("edited note survived"));
    assert!(shader.evidence.contains("equal-size LLVM change"));
    assert!(shader.evidence.contains("one-bit Metal change"));
    assert!(shader.evidence.contains("kept only nuis.compiled.artifact"));
    assert!(shader.evidence.contains("both 3072-byte uploads"));
    assert!(shader
        .evidence
        .contains("render-table edits before provider contact"));
    assert!(shader.evidence.contains("In-place repair"));
    assert!(shader.evidence.contains("Standalone 11/7 -> 2/3 -> 11/7"));
    assert!(shader
        .evidence
        .contains("excluded both from the 44-file reports"));
    assert!(shader
        .evidence
        .contains("rejected an inconsistent 2/3 render inventory"));
    assert!(shader.evidence.contains("Without repair"));
    assert!(shader.evidence.contains("occupied Metal destination"));
    assert!(shader
        .evidence
        .contains("Four partial manifest writes rolled back"));
    assert!(shader
        .evidence
        .contains("rolled back after shader retirement"));
    assert!(shader
        .evidence
        .contains("All 50 files per installation matched"));
    assert!(shader.evidence.contains("Same-directory retries"));
    assert!(shader
        .evidence
        .contains("matched clean 2/3 Metal deliveries"));
    assert!(shader
        .evidence
        .contains("launched 2/3 installations returned to 11/7"));
    assert!(shader.evidence.contains("four preserved nsdb records"));
    assert!(shader.evidence.contains("49 files unchanged"));
    assert!(shader
        .evidence
        .contains("restoring only the original receipt"));
    assert!(shader.evidence.contains("different shader registration"));
    assert!(shader.evidence.contains("mismatched-input_evidence_hash"));
    assert!(shader
        .evidence
        .contains("lost dispatch 0 before worker submission"));
    assert!(shader
        .evidence
        .contains("one worker send, exact GPU pixels and zero deliveries"));
    assert!(shader
        .evidence
        .contains("two worker sends, one delivery and no event 3 acknowledgement"));
    assert!(shader
        .evidence
        .contains("two deliveries, one Finish(2) and exit 87 per lane"));
    assert!(shader
        .evidence
        .contains("preserving the published pair and all 53 files"));
    assert!(shader
        .evidence
        .contains("both old payloads and their stream at both live checkpoints"));
    assert!(shader
        .evidence
        .contains("Partial replacement receipt writes returned Finish/Finalization (85)"));
    assert!(shader
        .evidence
        .contains("failed final stream rename after both frames and the provider receipt moved"));
    assert!(shader.evidence.contains(
        "Shortening from two frames to one on both lanes failed after retiring frame 1 (85)"
    ));
    assert!(shader
        .evidence
        .contains("Growing from Finish(1) to two frames failed after adding frame 1 (85)"));
    assert!(shader
        .evidence
        .contains("runtime replay path without a live provider"));
    assert!(shader
        .evidence
        .contains("prior same-sized P6 failed at dispatch before frame 0"));
    assert!(shader
        .evidence
        .contains("rejected the stale uniform after exactly one color delivery"));
    assert!(shader
        .validation_command
        .contains("replay_skipping_grayscale"));
    assert!(shader
        .evidence
        .contains("changed only the slot 7 storage digest"));
    assert!(shader
        .validation_command
        .contains("replay_flipping_after_grayscale"));
    assert!(shader.evidence.contains("Finish(3)"));
    assert!(shader
        .validation_command
        .contains("replay_color_gray_mirror"));
    assert!(shader.evidence.contains("Finish(4)"));
    assert!(shader.validation_command.contains("replay_undo_flip"));
    assert!(shader.evidence.contains("Finish(5)"));
    assert!(shader.validation_command.contains("replay_edit_history"));
    assert!(shader.evidence.contains("Finish(6)"));
    assert!(shader.evidence.contains("72 distinct completions"));
    assert!(shader
        .validation_command
        .contains("replay_document_history"));
    assert!(shader
        .validation_command
        .contains("--example reload_replay"));
    assert!(shader.validation_command.contains("reload_history"));
    assert!(shader.evidence.contains("event 9 retained assignment 5"));
    assert!(shader.validation_command.contains("refused_redraw"));
    assert!(shader.evidence.contains("third valid image after refusal"));
    assert!(shader.evidence.contains("84 distinct completions"));
    assert!(shader.evidence.contains("Finish(7)"));
    assert!(shader.next_action.contains("third document"));
    assert!(shader
        .validation_command
        .contains("--showcase-reload-replay-live"));
    assert!(shader
        .validation_command
        .contains("NUIS_TEST_GROW_PROVIDER_STREAM=1"));
    assert!(shader
        .validation_command
        .contains("NUIS_TEST_SHORT_PROVIDER_STREAM=1"));
    assert!(shader
        .validation_command
        .contains("NUIS_TEST_PROVIDER_STREAM_INSTALL=1"));
    assert!(shader
        .validation_command
        .contains("NUIS_TEST_PARTIAL_PROVIDER_RECEIPT=1"));
    assert!(shader
        .validation_command
        .contains("NUIS_TEST_LOST_FINISH_RESTART_GRAY=1"));
    assert!(shader
        .validation_command
        .contains("NUIS_TEST_LOST_FINISH_RESTART=1"));
    assert!(shader
        .validation_command
        .contains("NUIS_TEST_LOST_FINISH=1"));
    assert!(shader
        .validation_command
        .contains("NUIS_TEST_LOST_SECOND_FRAME=1"));
    assert!(shader
        .validation_command
        .contains("failed_redraw_keeps_the_presented_frame_and_committed_edit_only"));
    assert!(shader
        .validation_command
        .contains("NUIS_TEST_LOST_FIRST_FRAME=1"));
    assert!(shader
        .validation_command
        .contains("NUIS_TEST_INTERRUPT_REFRESH=1"));
    assert!(shader
        .validation_command
        .contains("NUIS_TEST_MISMATCH_RECEIPT=1"));
    assert!(shader
        .validation_command
        .contains("NUIS_TEST_WITHHOLD_RECEIPT=1"));
    assert!(shader
        .validation_command
        .contains("provider_runtime_registration"));
    assert!(shader
        .validation_command
        .contains("NUIS_TEST_UPGRADE_ROLLBACK=1"));
    assert!(shader
        .validation_command
        .contains("rejected_render_upgrade_preserves_native_installation"));
    assert!(shader
        .validation_command
        .contains("occupied_upgrade_path_preserves_native_installation"));
    assert!(shader
        .validation_command
        .contains("aot_application_bundle::tests::render_assets"));
    assert!(shader.validation_command.contains("aot_manifest_relocate"));
    assert!(shader
        .validation_command
        .contains("scripts/check-compile-cache-relocation.py"));
    assert!(shader
        .validation_command
        .contains("cache::cache_build_outputs"));
    assert!(shader
        .validation_command
        .contains("cache::cache_restore_native_tests"));
    assert!(shader
        .validation_command
        .contains("reload_binding_slots_match"));
    assert!(shader
        .validation_command
        .contains("reload_grid_is_resolved"));
    assert!(shader
        .validation_command
        .contains("--showcase-reload-grid-live"));
    assert!(shader
        .validation_command
        .contains("--showcase-reload-slots-live"));
    assert!(shader
        .validation_command
        .contains("provider_worker_transport_unix"));
    assert!(shader
        .validation_command
        .contains("provider_execution_metal"));
    assert!(shader
        .validation_command
        .contains("--showcase-reload-gray-live"));
    assert!(shader
        .validation_command
        .contains("--showcase-reload-close-live"));
    assert!(shader
        .validation_command
        .contains("--showcase-reload-reject-live"));
    assert!(find("interactive-image-workflow")
        .evidence
        .contains("unmirrored 24x11 P6"));
    assert!(find("native-cpu-frame-dispatch")
        .evidence
        .contains("window-to-batch"));
    assert!(resource.blocker.contains("provider/device completion"));
    assert!(resource
        .evidence
        .contains("binary-only launch with empty PATH"));
    assert!(resource.evidence.contains("source-free NSB"));
    assert!(scalar.blocker.contains("outside its admission"));
    assert_eq!(
        dev_tensor_summary().bootstrap_critical_average_progress,
        100
    );
}

#[test]
fn dev_tensor_recalibration_preserves_all_six_complete_direct_entry_fields() {
    use crate::dev_tensor_history as history;
    use sha2::{Digest, Sha256};
    let archive = history::archive::fields();
    let cell = DEV_TENSOR_CELLS
        .iter()
        .find(|c| c.function == "persistent-application-session")
        .unwrap();
    for (name, current, mut previous, hash) in [
        (
            "evidence",
            cell.evidence,
            archive.evidence,
            "94e53aa1c219085ebfdecb7c0f7b29f4eb8ae45873558e45716c0dac02a569ce",
        ),
        (
            "next_step",
            cell.next_step,
            archive.next_step,
            "05562e026b6d32d567a4c1653d6498a10a1ffdeb57e51bced3ed578e3870ac50",
        ),
        (
            "blocker",
            cell.blocker,
            archive.blocker,
            "01a54897cc79dcc229608eaf438b25045e302a90bbce098e9ff4c83658278820",
        ),
        (
            "next_action",
            cell.next_action,
            archive.next_action,
            "b0f9f8ff95477b4cb9dcbfd70f25dad2d7d4902df49c98aeebf1ba826b8947fd",
        ),
        (
            "validation_command",
            cell.validation_command,
            archive.validation_command,
            "7aaa4a65798ce4be6acbc6784d3b4d8479e4beef42c52f1333bb20d39007f57e",
        ),
        (
            "expected_artifact",
            cell.expected_artifact,
            archive.expected_artifact,
            "9a4990f10ddff8e8a6b26a5d36c384ceba0c71401e552d5fbe30d71189ad4754",
        ),
    ] {
        let label = match name {
            "next_step" => "task",
            "next_action" => "action",
            "validation_command" => "validation",
            "expected_artifact" => "artifact",
            other => other,
        };
        let marker = format!("Previous direct-entry {label} checkpoint: SHA-256 {hash}\n");
        assert!(!current.contains("Previous direct-entry"), "{name}");
        assert!(!current.contains('\n'), "{name}");
        if name == "validation_command" {
            previous = previous.strip_prefix("# ").unwrap();
        }
        let previous = previous
            .strip_prefix(&marker)
            .expect("complete predecessor marker");
        let previous = if name == "validation_command" {
            let delimiter = "NUIS_TENSOR_RECALIBRATION_20261113_DIRECT_HISTORY";
            previous
                .strip_prefix(&format!(": <<'{delimiter}'\n"))
                .unwrap()
                .strip_suffix(&format!("\n{delimiter}"))
                .unwrap()
        } else {
            previous
        };
        assert_eq!(
            format!("{:x}", Sha256::digest(previous.as_bytes())),
            hash,
            "{name}"
        );
    }
}
