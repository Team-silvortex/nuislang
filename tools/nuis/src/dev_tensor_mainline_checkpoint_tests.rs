use super::*;

#[test]
fn headless_checkpoint_evidence_does_not_close_native_frame_dispatch() {
    let active = crate::dev_tensor_data::DEV_TENSOR_CELLS
        .iter()
        .find(|cell| cell.module == "ns-nova" && cell.function == "persistent-application-session")
        .unwrap();
    assert_eq!(active.status, "active");
    assert!(!active.evidence.contains("Previous direct-entry"));
    let session = crate::dev_tensor_history::archive::fields();
    assert!(session.evidence.contains("yir-pack-aot --headless"));
    assert!(session
        .evidence
        .contains("no WindowSession or AppKit dependency"));
    assert!(session.evidence.contains("headless-aot-bundle"));
    assert!(session.evidence.contains("without CPU LLVM generation"));
    assert!(session
        .evidence
        .contains("Manifest-selected check/dump/inspection"));
    assert!(session.evidence.contains("LLVM as not_requested"));
    assert!(session
        .evidence
        .contains("Bounded Buffer-writing callbacks"));
    assert!(session.next_step.contains("buffer-writing callbacks"));
    assert!(session.next_step.contains("build/run-artifact"));
    assert!(session.next_step.contains("scalar helper composition"));
    assert!(session.next_step.contains("scalar loop carries"));
    assert!(session
        .next_step
        .contains("guarded break in bounded buffer-writing callbacks"));
    assert!(session
        .evidence
        .contains("Guarded continue now preserves prefix writes"));
    assert!(session.evidence.contains("matching explicit unit step"));
    assert!(session.evidence.contains("32-guard linear helper growth"));
    assert!(session
        .evidence
        .contains("Loop-local flags reset per iteration"));
    assert!(session
        .evidence
        .contains("Driver-level guarded break now exits before the induction step"));
    assert!(session
        .evidence
        .contains("trillion-iteration bound within 1000 shared fuel"));
    assert!(session
        .next_action
        .contains("break-based packaged application proof"));
    assert!(session.evidence.contains("PixelMagic recolor_run"));
    assert!(session
        .evidence
        .contains("22 native/reference boundary cases"));
    assert!(session
        .evidence
        .contains("five helper invocations, final index 4"));
    assert!(session
        .evidence
        .contains("two exact 76800-byte Metal frames"));
    // Historical checkpoints must remain, but must not freeze the current task's prose.
    assert!(session
        .next_step
        .contains("reduce nested return snapshot carries while preserving observed exits"));
    assert!(session
        .evidence
        .contains("Total scalar input aliases now unlock bounded record captures"));
    // Check the CPU path even when a separate Shader prerequisite ranks first.
    let mut cells = crate::dev_tensor_data::DEV_TENSOR_CELLS.to_vec();
    let shader = cells
        .iter_mut()
        .find(|c| c.function == "shader-resource-bindings")
        .unwrap();
    shader.status = "stable";
    shader.progress = 100;
    let selected = mainline_selection(&cells);
    assert_eq!(selected.status, "ready");
    assert_eq!(
        selected.selected,
        "compiler-toolchain/nuisc/native-cpu-frame-dispatch"
    );
    assert!(selected
        .dependency_path
        .contains(&dev_tensor_coordinate_key(
            active.architecture,
            active.module,
            active.function
        )));
    assert!(session.evidence.contains("108 differential combinations"));
    assert!(session.evidence.contains("5/6/12 and 6/6/12"));
    assert!(session.evidence.contains("48 guarded-return combinations"));
    assert!(session
        .evidence
        .contains("64-field guarded branches use 2/3"));
    assert!(session
        .validation_command
        .contains("native_post_loop_snapshots"));
    assert!(session.evidence.contains("ordered origin pairs"));
    assert!(session.evidence.contains("inner N-4 and outer N-1"));
    assert!(session.validation_command.contains("native_parent_entries"));
    assert!(session
        .validation_command
        .contains("native_joined_preheaders"));
    assert!(session
        .blocker
        .contains("without another proven invariant still needs 65 and rejects"));
    assert!(session.validation_command.contains("return_invariant"));
    assert!(session.validation_command.contains("return_signal"));
    assert!(session.validation_command.contains("return_storage"));
    assert!(session.validation_command.contains("continuation_reads"));
    assert!(session.validation_command.contains("index_recovery"));
    assert!(session.evidence.contains("outer N and inner N-1"));
    assert!(session.next_step.contains("ordinary child exits"));
    assert!(session
        .evidence
        .contains("unread total input-record reconstructions"));
    assert!(session
        .evidence
        .contains("Original admission still rejects future sibling reads"));
    assert!(session
        .blocker
        .contains("Changing record backedges remain bounded"));
    assert!(session
        .validation_command
        .contains("native_checked_child_snapshots"));
    assert!(session
        .validation_command
        .contains("scoped_readonly_record"));
    assert!(session
        .validation_command
        .contains("native_opaque_continue_snapshots"));
    assert!(session.validation_command.contains("record_views"));
    assert!(session
        .validation_command
        .contains("native_partial_child_snapshots"));
    assert!(session.validation_command.contains("dead_record_snapshots"));
    assert!(session
        .validation_command
        .contains("native_observed_child_exit_indices_restore_full_width_state_without_sources"));
    assert!(session
        .validation_command
        .contains("registered_control_identities"));
    assert!(session
        .validation_command
        .contains("compact_record_seed_origins"));
    assert!(session
        .validation_command
        .contains("native_nested_child_exits_restore_full_width_state_without_sources"));
    assert!(session
        .validation_command
        .contains("native_full_width_nested_returns_restore_complete_state_without_sources"));
    assert!(session.evidence.contains("original leading step"));
    assert!(session.validation_command.contains("typed_sparse_nested_"));
    assert!(session
        .validation_command
        .contains("native_materialized_nested_returns_restore_complete_state_without_sources"));
    assert!(session.validation_command.contains("typed_nested_"));
    assert!(session
        .validation_command
        .contains("typed_sparse_branch_snapshots"));
    assert!(session
        .validation_command
        .contains("native_sparse_branch_snapshots_restore_current_versions_without_sources"));
    assert!(session.blocker.contains(
        "Changing nested-loop versions now have bounded fixed-point demand and lexical exit-edge proof"
    ));
    assert!(session
        .validation_command
        .contains("materialized_record_demand"));
    assert!(session
        .validation_command
        .contains("typed_materialized_join_snapshots"));
    assert!(session
        .validation_command
        .contains("native_materialized_join_snapshots_restore_current_versions_without_sources"));
    assert!(session
        .validation_command
        .contains("typed_materialized_loop_snapshots"));
    assert!(session
        .validation_command
        .contains("native_materialized_loop_snapshots_restore_nested_versions_without_sources"));
    assert!(session
        .validation_command
        .contains("typed_sparse_record_carries"));
    assert!(session
        .validation_command
        .contains("native_sparse_typed_record_inputs_restore_complete_seeds_without_sources"));
    assert!(session
        .validation_command
        .contains("native_nested_record_carries_cache_and_restore_exact_paths_without_sources"));
    assert!(session
        .validation_command
        .contains("typed_f64_scoped_record_carries"));
    assert!(session
        .validation_command
        .contains("native_f64_record_carries_cache_and_restore_full_width_maps_without_sources"));
    assert!(session
        .validation_command
        .contains("typed_f32_scoped_record_carries"));
    assert!(session
        .validation_command
        .contains("native_f32_record_carries_cache_and_restore_bit_maps_without_sources"));
    assert!(session
        .validation_command
        .contains("typed_mixed_scoped_record_carries"));
    assert!(session
        .validation_command
        .contains("typed_i32_scoped_record_carries"));
    assert!(session
        .validation_command
        .contains("native_i32_record_carries_cache_and_restore_signed_maps_without_sources"));
    assert!(session
        .validation_command
        .contains("native_mixed_record_carries_cache_and_restore_typed_maps_without_sources"));
    assert!(session
        .evidence
        .contains("guard-default check limited to pure-i64 parameter fields"));
    assert!(session.validation_command.contains(
        "native_branch_record_inputs_cache_and_restore_guarded_branches_without_sources"
    ));
    assert!(session.evidence.contains("Generated scoped flat-i64 record inputs now use explicit per-trip field mappings and all-caller seed proofs"));
    assert!(session.validation_command.contains(
        "native_scoped_record_inputs_cache_and_restore_the_full_mapping_without_sources"
    ));
    assert!(session.evidence.contains(
        "A shared bounded pure-value record codec now serves native helper and callback returns"
    ));
    assert!(session.evidence.contains(
        "Generated non-scoped whole-record capture inputs now cross typed YIR parameters"
    ));
    assert!(session
        .validation_command
        .contains("native_record_inputs_build_cache_and_restore_without_sources"));
    assert!(session
        .blocker
        .contains("Branch-local aliases and identity-preserving snapshot writes now have explicit lexical/version proof"));
    assert!(!session.blocker.contains("nested record carries still lack"));
    assert!(session
        .next_action
        .contains("retain the checked non-scoped record parameter contract"));
    assert!(session
        .validation_command
        .contains("typed_record_arguments_round_trip_through_host_llvm --ignored"));
    assert!(session
        .evidence
        .contains("Branch-local record snapshots now use scope-confined versions"));
    assert!(session
        .evidence
        .contains("Returning non-loop child scopes now admit separate snapshot versions"));
    assert!(session.evidence.contains(
        "Fallthrough record input projection now follows a separate exact-type copy-family proof"
    ));
    assert!(session
        .blocker
        .contains("do not synthesize live join values"));
    assert!(session.blocker.contains(
        "Unproven scoped whole uses, unsupported record layouts and wide branch inputs can still exceed that bound"
    ));
    assert!(session
        .blocker
        .contains("Source-declared 65-leaf namesakes still reject"));
    assert!(session
        .evidence
        .contains("Scoped carry inputs now support complete flat-i64 field seed maps"));
    assert!(session.evidence.contains(
        "Generated scoped partial-record captures now separate parameter snapshot versions from output rebindings"
    ));
    assert!(session.evidence.contains(
        "Entirely unread generated flat-record inputs now leave helper signatures through compiler-private nominal-type, width and result-slot proofs"
    ));
    assert!(session
        .evidence
        .contains("Loop-written record families now admit entry-field reconstruction"));
    assert!(session
        .evidence
        .contains("Loop-local invariant record aliases now expose field demand"));
    assert!(session
        .evidence
        .contains("Generated scoped iteration helpers now opt into invariant field projection"));
    assert!(session
        .evidence
        .contains("four physical iteration arguments instead of 66"));
    assert!(session
        .blocker
        .contains("scoped parameter versioning leaves nested break identities unchanged"));
    assert!(session
        .evidence
        .contains("Same-name branch-local aliases now have independent lexical identities"));
    assert!(session
        .evidence
        .contains("existing outer/parameter writes keep their original identity"));
    assert!(session.next_step.contains("native scalar helpers"));
    assert!(session
        .evidence
        .contains("allocation-free LLVM value returns"));
    assert!(session.evidence.contains("from 13 allocations to 1"));
    assert!(session
        .evidence
        .contains("zero aggregate allocations/drops"));
    assert!(session
        .blocker
        .contains("Scoped iteration targets retain their independent argument maps"));
    assert!(session
        .evidence
        .contains("Straight-line record snapshots now have hygienic version identities"));
    assert!(session
        .evidence
        .contains("Discarded rebound constructors still evaluate checked work"));
    assert!(session
        .evidence
        .contains("Immutable private alias chains now expose exact field demand"));
    assert!(session
        .evidence
        .contains("Private alias branches use two and three physical arguments"));
    assert!(session
        .evidence
        .contains("Forward branch substitution now materializes snapshots"));
    assert!(session
        .evidence
        .contains("Sparse 64-i64 captures now use four private arguments"));
    assert!(session
        .evidence
        .contains("Real 1/6/63/64-slot guarded local probes"));
    assert!(session
        .evidence
        .contains("Private boolean captures use nonnegative 63-bit words"));
    assert!(!session
        .blocker
        .contains("guarded mixed/nested local rebinding remains outside"));
    assert!(session
        .evidence
        .contains("Native scalar helpers now admit bounded mixed/nested scalar return layouts"));
    assert!(session.blocker.contains(
        "conditional-value lowering rejection is repaired through typed guarded helpers"
    ));
    assert!(session.evidence.contains(
        "Guarded local value selections now close the ns-nova image-session lowering gap"
    ));
    assert!(session
        .evidence
        .contains("Reference callback state binding now follows registered field paths"));
    assert!(session
        .evidence
        .contains("chains effectful field expressions in source order"));
    assert!(session.evidence.contains("Scope-aware local hygiene"));
    assert!(session
        .evidence
        .contains("five actual entries instead of six"));
    assert!(session.evidence.contains("51 reachable native functions"));
    assert!(session.evidence.contains("disjoint lexical bindings"));
    assert!(session.evidence.contains("63 to 32 private helpers"));
    assert!(session.evidence.contains("54 reachable native functions"));
    assert!(session
        .evidence
        .contains("Generated-use counting is iterative"));
    assert!(session.evidence.contains("57 reachable native functions"));
    assert!(session
        .evidence
        .contains("full control-composition fixture"));
    assert!(session.evidence.contains("predicates still run once"));
    assert!(session.evidence.contains("Counted value-loop returns now"));
    assert!(session.evidence.contains("counted-returns fixture"));
    assert!(session.evidence.contains("unchanged 64-function bound"));
    assert!(session
        .evidence
        .contains("Trailing-step pure-value counted loops now share"));
    assert!(session
        .evidence
        .contains("Value-admitted functions bypass Buffer rewriting"));
    assert!(session.evidence.contains("trailing-value-loops fixture"));
    assert!(session
        .evidence
        .contains("Guarded break/continue now compose"));
    assert!(session.evidence.contains("private advanced-index recovery"));
    assert!(session.evidence.contains("value-loop-exits fixture"));
    assert!(session
        .evidence
        .contains("Literal nested counted loops now reuse"));
    assert!(session.evidence.contains("literal-loops fixture"));
    assert!(session.evidence.contains("Outer bool carries now"));
    assert!(session.evidence.contains("bool-carries fixture"));
    assert!(session
        .evidence
        .contains("Outer flat-i64 aggregate carries now"));
    assert!(session.evidence.contains("aggregate-carries fixture"));
    assert!(session
        .evidence
        .contains("Iteration-local flat-i64 aggregate rebinding"));
    assert!(session.evidence.contains("declared field order"));
    assert!(session.evidence.contains("aggregate-rebinding fixture"));
    assert!(session.evidence.contains("Iteration-local bool rebinding"));
    assert!(session.evidence.contains("canonical 0/1 private transport"));
    assert!(session.evidence.contains("bool-rebinding fixture"));
    assert!(session
        .evidence
        .contains("Shared callback helper-entry accounting"));
    assert!(session.evidence.contains("loop-free fanout fixture"));
    assert!(session.evidence.contains("neutral guards still cost one"));
    assert!(session.next_step.contains("shared helper-entry accounting"));
    assert!(session
        .evidence
        .contains("Shared callback loop-work reservations"));
    assert!(session.evidence.contains("1,048,576"));
    assert!(session.evidence.contains("early exits do not refund"));
    assert!(session
        .evidence
        .contains("Dependency-ordered iteration calls"));
    assert!(session.evidence.contains("aggregate-loop-calls fixture"));
    assert!(session.evidence.contains("2048 acyclic loop-helper levels"));
    assert!(session
        .evidence
        .contains("Loop reservations are not a total node/time/memory budget"));
    assert!(session
        .evidence
        .contains("Iteration-local flat-i64 helper results"));
    assert!(session.evidence.contains("aggregate-local-values fixture"));
    assert!(session
        .blocker
        .contains("Outer bool carries now have typed private seeds/backedges"));
    assert!(session
        .blocker
        .contains("Literal nested counted bodies now have"));
    assert!(session
        .blocker
        .contains("Leading-step guarded exits now have private advanced-index recovery"));
    assert!(session
        .blocker
        .contains("Trailing-step pure-value loops now have pre-step effects"));
    assert!(session
        .blocker
        .contains("Counted-loop i64/bool/flat-i64 returns now"));
    assert!(session.blocker.contains("Private control-helper expansion"));
    assert!(!session
        .blocker
        .contains("outer flat-i64 aggregate carries still need"));
    assert!(!session.blocker.contains("mutable aggregate rebinding"));
    assert!(!session.blocker.contains("mutable bool/aggregate rebinding"));
    assert!(session
        .evidence
        .contains("completed pure acyclic helper closure"));
    assert!(session.evidence.contains("aggregate-calls fixture"));
    assert!(!session
        .blocker
        .contains("loop-free helper fanout remains unaccounted"));
    assert!(!session
        .blocker
        .contains("shared whole-callback loop-work accounting remains open"));
    assert!(!session
        .blocker
        .contains("loop-bearing helper calls, nested loop bodies"));
    assert!(session
        .evidence
        .contains("Checked iteration-local i64 division/remainder"));
    assert!(session.evidence.contains("aggregate-checked fixture"));
    assert!(!session.blocker.contains("fallible local expressions"));
    assert!(session
        .evidence
        .contains("private scoped iteration helpers and guarded bool predicates"));
    assert!(session.evidence.contains("aggregate-nested fixture"));
    assert!(session.evidence.contains("aggregate-sequences fixture"));
    assert!(session.evidence.contains("aggregate-temporaries fixture"));
    assert!(session
        .evidence
        .contains("independent original-decision-tree oracle"));
    assert!(!session
        .blocker
        .contains("multi-statement carry arms and general rebinding still need"));
    assert!(session
        .evidence
        .contains("only seeded carries escape the iteration"));
    assert!(!session
        .evidence
        .contains("Nested conditional carry-update arms remain fail-closed"));
    assert!(session.evidence.contains("Seven native executable runs"));
    assert!(session
        .evidence
        .contains("Acyclic scalar helper closure now retains real typed YIR/LLVM calls"));
    assert!(session
        .evidence
        .contains("Six additional native executable runs"));
    assert!(session
        .evidence
        .contains("64 reachable functions, 32 call-path functions"));
    assert!(!session.blocker.contains("but helper calls, loops"));
    assert!(session
        .evidence
        .contains("Explicit yir-pack-aot --native-session selection"));
    assert!(session
        .evidence
        .contains("Production native-host regressions"));
    assert!(session
        .evidence
        .contains("reference fuel before native entry"));
    assert!(session
        .validation_command
        .contains("--test native_application_host"));
    assert!(session
        .evidence
        .contains("Strict native value materialization"));
    assert!(session
        .evidence
        .contains("Counted i64 loops now compose with the native scalar helper closure"));
    assert!(session.evidence.contains("65536 iterations per loop"));
    assert!(session
        .evidence
        .contains("plain-chain state instead of a trace-only unit"));
    assert!(session
        .blocker
        .contains("general aggregate calls, resource state"));
    assert!(session
        .evidence
        .contains("Scoped guarded break now reuses the shared"));
    assert!(session.evidence.contains("180 callback cases"));
    assert!(session.evidence.contains("Eleven real trap runs"));
    assert!(session
        .evidence
        .contains("40 cases, including nested-loop scope"));
    assert!(session
        .blocker
        .contains("Nested conditional carry-update arms now use private scoped iteration helpers"));
    assert!(session.evidence.contains("1357 accepted/skipped callbacks"));
    assert!(session
        .evidence
        .contains("shared KeepCurrentValue without new opcodes or ABI"));
    assert!(session
        .evidence
        .contains("2502 accepted/skipped callbacks and 9 real process traps"));
    assert!(session
        .evidence
        .contains("ninth aggregate-one-sided build/cache/standalone fixture"));
    assert!(session
        .evidence
        .contains("1216 accepted/skipped callbacks and 9 real process traps"));
    assert!(session
        .evidence
        .contains("tenth aggregate-compound build/cache/standalone fixture"));
    assert!(session
        .evidence
        .contains("actual volatile comparison counts"));
    assert!(session
        .evidence
        .contains("127 condition nodes and depth 32"));
    assert!(session
        .evidence
        .contains("general YIR verification runs first"));
    assert!(session
        .evidence
        .contains("existing cooperative scalar driver instead of returning trace-only Unit"));
    assert!(session
        .evidence
        .contains("eighth aggregate-conditional build/cache/standalone fixture"));
    assert!(session.evidence.contains("2090 accepted/skipped callbacks"));
    assert!(session.evidence.contains("26 real process traps"));
    assert!(session.evidence.contains("2849 accepted/skipped callbacks"));
    assert!(session.evidence.contains("27 real process traps"));
    assert!(session
        .evidence
        .contains("existing chained-loop preparation"));
    assert!(session
        .evidence
        .contains("Rust debug overflow in the reference CPU scalar path"));
    assert!(session
        .evidence
        .contains("loop presence from callees to callers"));
    assert!(session.evidence.contains("3220 callbacks"));
    assert!(session
        .evidence
        .contains("32 dynamic and four literal invalid cases"));
    assert!(session
        .evidence
        .contains("Ordinary return fields now retain declared names"));
    assert!(session.evidence.contains("1840 callbacks"));
    assert!(session
        .evidence
        .contains("20 dynamic and four literal invalid cases"));
    assert!(session
        .evidence
        .contains("Purity no longer licenses checked arithmetic speculation"));
    assert!(session.evidence.contains("576 inner helper invocations"));
    assert!(session
        .evidence
        .contains("no previous temporary remains live"));
    assert!(session
        .evidence
        .contains("selected excessive-loop case traps"));
    assert!(session
        .evidence
        .contains("Checked flat-i64 branch-helper returns now reuse ordinary call_owned_struct"));
    assert!(session
        .evidence
        .contains("144 callback cases and 288 actual helper invocations"));
    assert!(session
        .evidence
        .contains("Multi-i64 scoped carry returns now reuse parse_scoped_i64_carries"));
    assert!(session
        .evidence
        .contains("counter-only fallback rejects unsupported outer-state updates"));
    assert!(!session
        .blocker
        .contains("multi-i64 scoped carry returns and guarded break"));
    assert!(!session
        .blocker
        .contains("scoped scalar loop-body calls, resource state"));
    assert!(session
        .evidence
        .contains("36 callback cases and 84 actual helper invocations"));
    assert!(session
        .evidence
        .contains("Scoped loop edges now join the same bounded acyclic helper closure"));
    assert!(!session.blocker.contains("dynamic induction and"));
    assert!(session.evidence.contains("1680 runtime induction cases"));
    assert!(session
        .evidence
        .contains("Six unmodified native trap executions"));
    assert!(session
        .validation_command
        .contains("--test native_application_bridge"));
    assert!(session
        .evidence
        .contains("default-AOT image regression now passes its LLVM checkpoint"));
    assert!(session.evidence.contains("zero live native Bytes"));
    assert!(session.evidence.contains("registered function_exit hook"));
    assert!(session
        .validation_command
        .contains("--test owned_cleanup_return"));
    assert!(session.evidence.contains(
        "continue-based PixelMagic image passes ordinary headless build/run-artifact on real M2"
    ));
    assert!(session
        .evidence
        .contains("two statistics plus the private control flag"));
    assert!(session
        .evidence
        .contains("Nested bounded Buffer-writing loops now compose recursively"));
    assert!(session
        .evidence
        .contains("eight-level/four-sibling helper growth"));
    assert!(session.evidence.contains("stale NIR literal propagation"));
    assert!(session.evidence.contains(
        "nested-loop PixelMagic image passes ordinary headless build/run-artifact on real M2"
    ));
    assert!(session
        .evidence
        .contains("packaged row helpers retain their inner pixel loops"));
    assert!(session
        .evidence
        .contains("Branch-local i64 state now composes"));
    assert!(session.evidence.contains("32-branch growth regression"));
    assert!(session
        .validation_command
        .contains("--lib lowering::loop_purity::"));
    assert!(session.evidence.contains("pass through incoming seeds"));
    assert!(session.evidence.contains(
        "branch-carry PixelMagic image passes ordinary headless build/run-artifact on real M2"
    ));
    assert!(session
        .evidence
        .contains("guarded branch-local counting call"));
    assert!(session
        .blocker
        .contains("step-before-break, unstepped continue"));
    assert!(!session
        .blocker
        .contains("native build/run-artifact profile selection remains unproven"));
    assert!(session
        .evidence
        .contains("Native frontdoor regression now proves"));
    assert!(session
        .validation_command
        .contains("--test native_session_workflow"));
    assert!(!session
        .blocker
        .contains("reject cpu.guard_drop_owned_bytes_return"));
    assert!(!session
        .blocker
        .contains("Nested Buffer-writing loops, fresh-local rebinding"));
    assert!(!session
        .blocker
        .contains("branch-local captured-state updates remain outside"));
    assert!(session
        .evidence
        .contains("Multiple i64 scalar carries now compose"));
    assert!(session.evidence.contains("2/3/12-slot"));
    assert!(session.evidence.contains("fill_checkerboard_region_stats"));
    assert!(session.evidence.contains(
        "multi-carry PixelMagic image passes ordinary headless build/run-artifact on real M2"
    ));
    assert!(session.evidence.contains("Implicit unit-main returns"));
    assert!(session
        .evidence
        .contains("Missing declared native entry results"));
    assert!(session
        .blocker
        .contains("ordinary/resource aggregate allocation remains separate"));
    assert!(session
        .evidence
        .contains("One explicit i64 scalar loop carry"));
    assert!(session.evidence.contains("strict i64"));
    assert!(session
        .evidence
        .contains("fill_checkerboard_region_red_count"));
    assert!(session.evidence.contains(
        "carried PixelMagic image passes ordinary headless build/run-artifact on real M2"
    ));
    assert!(!session
        .blocker
        .contains("Scalar accumulators alongside bounded Buffer writes remain outside"));
    assert!(session
        .evidence
        .contains("Scalar-helper branch-local control flow now admits"));
    assert!(session
        .evidence
        .contains("64-branch regression checks linear function growth"));
    assert!(session
        .evidence
        .contains("phase-zero early-return and phase-one inversion"));
    assert!(session.evidence.contains("branch-capable PixelMagic image passes ordinary headless build/run-artifact on real M2 again"));
    assert!(!session
        .blocker
        .contains("control flow inside source scalar helpers remains outside"));
    assert!(session.evidence.contains("Owner-local signature scopes"));
    assert!(session
        .evidence
        .contains("Source-level scalar helper composition now admits"));
    assert!(session
        .evidence
        .contains("real call_i64/call_bool functions"));
    assert!(session
        .evidence
        .contains("4096-function catalog regression"));
    assert!(!session.blocker.contains(
        "General source-level scalar helper composition inside these loops remains outside"
    ));
    assert!(session
        .evidence
        .contains("Branch-local Buffer reads and writes"));
    assert!(session.evidence.contains("one-time condition snapshots"));
    assert!(session.evidence.contains("transitive dependency order"));
    assert!(!session
        .blocker
        .contains("still lack admitted branch-local execution"));
    assert!(session.evidence.contains("two real M2 Metal frames"));
    assert!(session
        .evidence
        .contains("Native/reference tests compare every pixel"));
    assert!(!session
        .blocker
        .contains("acceptance for this new subset is still missing"));
    assert!(session.validation_command.contains("--test buffer_while"));
    assert!(session
        .validation_command
        .contains("--test pixelmagic_buffer_loop"));
    assert!(session
        .validation_command
        .contains("--test headless_image_loop"));
    assert!(session
        .validation_command
        .contains("--test checkpoint_inspection"));
    assert!(session
        .validation_command
        .contains("--test checkpoint_workflow"));
    assert!(session.evidence.contains("36 scalar-loop cases"));
    assert!(!session.blocker.contains("rejected flow-chain descriptor"));
    assert!(session
        .validation_command
        .contains("--test compound_loop_flow"));
    assert!(session.next_action.contains("binary identity"));
    assert!(session.blocker.contains("Windows transport"));
    assert!(session
        .validation_command
        .contains("--test headless_session"));
}
