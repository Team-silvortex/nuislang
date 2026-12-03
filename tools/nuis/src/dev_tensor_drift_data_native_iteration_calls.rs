use crate::dev_tensor_drift::DevTensorDriftCheckSpec;

#[path = "dev_tensor_drift_data_native_iteration_base.rs"]
mod base;
use base::CHECKS;

#[path = "dev_tensor_drift_data_native_typed_scalar_joins.rs"]
mod typed_scalar_joins;

#[path = "dev_tensor_drift_data_native_guarded_scalar_joins.rs"]
mod guarded_scalar_joins;

#[path = "dev_tensor_drift_data_native_computed_scalar_joins.rs"]
mod computed_scalar_joins;

#[path = "dev_tensor_drift_data_native_logical_scalar_joins.rs"]
mod logical_scalar_joins;

#[path = "dev_tensor_drift_data_native_logical_scalar_values.rs"]
mod logical_scalar_values;

#[path = "dev_tensor_drift_data_native_prefixed_scalar_joins.rs"]
mod prefixed_scalar_joins;

#[path = "dev_tensor_drift_data_native_nested_prefix_joins.rs"]
mod nested_prefix_joins;

#[path = "dev_tensor_drift_data_native_record_prefix_joins.rs"]
mod record_prefix_joins;

#[path = "dev_tensor_drift_data_native_discarded_record_prefix.rs"]
mod discarded_record_prefix;

#[path = "dev_tensor_drift_data_native_outer_record_prefix.rs"]
mod outer_record_prefix;

#[path = "dev_tensor_drift_data_native_logical_record_fields.rs"]
mod logical_record_fields;

#[path = "dev_tensor_drift_data_native_direct_record_return.rs"]
mod direct_record_return;

#[path = "dev_tensor_drift_data_native_joined_record_return.rs"]
mod joined_record_return;

#[path = "dev_tensor_drift_data_native_local_record_return.rs"]
mod local_record_return;

#[path = "dev_tensor_drift_data_native_alias_record_return.rs"]
mod alias_record_return;

#[path = "dev_tensor_drift_data_native_origin_record_join.rs"]
mod origin_record_join;

#[path = "dev_tensor_drift_data_native_computed_iteration_print.rs"]
mod computed_iteration_print;

#[path = "dev_tensor_drift_data_native_carry_epoch_print.rs"]
mod carry_epoch_print;

#[path = "dev_tensor_drift_data_native_child_epoch_print.rs"]
mod child_epoch_print;

#[path = "dev_tensor_drift_data_native_field_epoch_print.rs"]
mod field_epoch_print;

#[path = "dev_tensor_drift_data_native_bool_field_epoch_print.rs"]
mod bool_field_epoch_print;

#[path = "dev_tensor_drift_data_native_i32_field_epoch_print.rs"]
mod i32_field_epoch_print;

#[path = "dev_tensor_drift_data_native_f32_field_epoch_print.rs"]
mod f32_field_epoch_print;

#[path = "dev_tensor_drift_data_native_f64_field_epoch_print.rs"]
mod f64_field_epoch_print;

#[path = "dev_tensor_drift_data_native_unary_float_field_epoch_print.rs"]
mod unary_float_field_epoch_print;

#[path = "dev_tensor_drift_data_native_nested_unary_float_field_epoch_print.rs"]
mod nested_unary_float_field_epoch_print;

#[path = "dev_tensor_drift_data_native_binary_float_field_epoch_print.rs"]
mod binary_float_field_epoch_print;

#[path = "dev_tensor_drift_data_native_float_call_field_epoch_print.rs"]
mod float_call_field_epoch_print;

#[path = "dev_tensor_drift_data_native_computed_call_argument_print.rs"]
mod computed_call_argument_print;

#[path = "dev_tensor_drift_data_native_lazy_call_argument_print.rs"]
mod lazy_call_argument_print;

#[path = "dev_tensor_drift_data_native_helper_call_argument_print.rs"]
mod helper_call_argument_print;

#[path = "dev_tensor_drift_data_native_logical_helper_argument_print.rs"]
mod logical_helper_argument_print;

#[path = "dev_tensor_drift_data_native_float_compare_argument_print.rs"]
mod float_compare_argument_print;

#[path = "dev_tensor_drift_data_native_i32_call_argument_print.rs"]
mod i32_call_argument_print;

#[path = "dev_tensor_drift_data_native_logical_i32_call_argument_print.rs"]
mod logical_i32_call_argument_print;

#[path = "dev_tensor_drift_data_native_bool_equality_argument_print.rs"]
mod bool_equality_argument_print;

#[path = "dev_tensor_drift_data_native_bool_xor_argument_print.rs"]
mod bool_xor_argument_print;

#[path = "dev_tensor_drift_data_native_i32_arithmetic_argument_print.rs"]
mod i32_arithmetic_argument_print;

#[path = "dev_tensor_drift_data_native_i32_division_argument_print.rs"]
mod i32_division_argument_print;

#[path = "dev_tensor_drift_data_native_i32_literal_argument_print.rs"]
mod i32_literal_argument_print;

#[path = "dev_tensor_drift_data_native_argument_print_registration.rs"]
mod argument_print;

#[path = "dev_tensor_drift_data_native_return_effect_storage_conditional_payload.rs"]
mod return_effect_storage_conditional_payload;

#[path = "dev_tensor_drift_data_native_return_effect_storage_unprojected_payload.rs"]
mod return_effect_storage_unprojected_payload;

#[path = "dev_tensor_drift_data_native_return_effect_storage_projected_payload.rs"]
mod return_effect_storage_projected_payload;

#[path = "dev_tensor_drift_data_native_return_effect_storage_mixed_payload.rs"]
mod return_effect_storage_mixed_payload;

#[path = "dev_tensor_drift_data_native_return_effect_storage_field_payload.rs"]
mod return_effect_storage_field_payload;

#[path = "dev_tensor_drift_data_native_return_effect_storage_payload_calls.rs"]
mod return_effect_storage_payload_calls;

#[path = "dev_tensor_drift_data_native_return_effect_storage_snapshot_returns.rs"]
mod return_effect_storage_snapshot_returns;

#[path = "dev_tensor_drift_data_native_return_effect_storage_epoch_bounds.rs"]
mod return_effect_storage_epoch_bounds;

#[path = "dev_tensor_drift_data_native_return_effect_storage_preheader_bounds.rs"]
mod return_effect_storage_preheader_bounds;

#[path = "dev_tensor_drift_data_native_return_effect_storage_sibling_bounds.rs"]
mod return_effect_storage_sibling_bounds;

#[path = "dev_tensor_drift_data_native_return_effect_storage_bound_calls.rs"]
mod return_effect_storage_bound_calls;

#[path = "dev_tensor_drift_data_native_return_effect_storage_branch_calls.rs"]
mod return_effect_storage_branch_calls;

#[path = "dev_tensor_drift_data_native_return_effect_storage_loop_calls.rs"]
mod return_effect_storage_loop_calls;

#[path = "dev_tensor_drift_data_native_return_effect_storage_helper_calls.rs"]
mod return_effect_storage_helper_calls;

#[path = "dev_tensor_drift_data_native_return_effect_storage_reassignment.rs"]
mod return_effect_storage_reassignment;

#[path = "dev_tensor_drift_data_native_return_effect_storage_candidates.rs"]
mod return_effect_storage_candidates;

#[path = "dev_tensor_drift_data_native_return_effect_storage_prefix.rs"]
mod return_effect_storage_prefix;

#[path = "dev_tensor_drift_data_native_return_effect_storage.rs"]
mod return_effect_storage;

#[path = "dev_tensor_drift_data_native_return_effect_prefix.rs"]
mod return_effect_prefix;

#[path = "dev_tensor_drift_data_native_state_loop_return_parent_mixed.rs"]
mod state_loop_return_parent_mixed;

#[path = "dev_tensor_drift_data_native_state_loop_return_parent_break.rs"]
mod state_loop_return_parent_break;

#[path = "dev_tensor_drift_data_native_state_loop_return_parent_continue.rs"]
mod state_loop_return_parent_continue;

#[path = "dev_tensor_drift_data_native_state_loop_return_parent_steps.rs"]
mod state_loop_return_parent_steps;

#[path = "dev_tensor_drift_data_native_state_loop_return_selected.rs"]
mod state_loop_return_selected;

#[path = "dev_tensor_drift_data_native_state_loop_return_values.rs"]
mod state_loop_return_values;

#[path = "dev_tensor_drift_data_native_state_loop_returns.rs"]
mod state_loop_returns;

#[path = "dev_tensor_drift_data_native_state_loop_parents.rs"]
mod state_loop_parents;

#[path = "dev_tensor_drift_data_native_state_loop_selected.rs"]
mod state_loop_selected;

#[path = "dev_tensor_drift_data_native_state_loop_children.rs"]
mod state_loop_children;

#[path = "dev_tensor_drift_data_native_state_loop_exits.rs"]
mod state_loop_exits;

#[path = "dev_tensor_drift_data_native_state_loop_statements.rs"]
mod state_loop_statements;

#[path = "dev_tensor_drift_data_native_return_i32_i64.rs"]
mod return_i32_i64;

#[path = "dev_tensor_drift_data_native_return_i64_i32.rs"]
mod return_i64_i32;

#[path = "dev_tensor_drift_data_native_return_i32_i32.rs"]
mod return_i32_i32;

#[path = "dev_tensor_drift_data_native_return_i32_float.rs"]
mod return_i32_float;

#[path = "dev_tensor_drift_data_native_return_float_i32.rs"]
mod return_float_i32;

#[path = "dev_tensor_drift_data_native_private_fields.rs"]
mod private_fields;

#[path = "dev_tensor_drift_data_native_retained_private_fields.rs"]
mod retained_private_fields;

#[path = "dev_tensor_drift_data_native_numeric_field_vector.rs"]
mod numeric_field_vector;

#[path = "dev_tensor_drift_data_native_bool_field_vector.rs"]
mod bool_field_vector;

#[path = "dev_tensor_drift_data_native_two_bool_field_vector.rs"]
mod two_bool_field_vector;

#[path = "dev_tensor_drift_data_native_float_owner_field_vector.rs"]
mod float_owner_field_vector;

#[path = "dev_tensor_drift_data_native_cross_width_field_vector.rs"]
mod cross_width_field_vector;

#[path = "dev_tensor_drift_data_native_multi_float_field_vector.rs"]
mod multi_float_field_vector;

#[path = "dev_tensor_drift_data_native_early_fields.rs"]
mod early_fields;

#[path = "dev_tensor_drift_data_native_in_fields.rs"]
mod in_fields;

#[path = "dev_tensor_drift_data_native_nested_in_fields.rs"]
mod nested_in_fields;

#[path = "dev_tensor_drift_data_native_prefix_in_fields.rs"]
mod prefix_in_fields;

#[path = "dev_tensor_drift_data_native_sibling_in_fields.rs"]
mod sibling_in_fields;

#[path = "dev_tensor_drift_data_native_tail_in_fields.rs"]
mod tail_in_fields;

#[path = "dev_tensor_drift_data_native_child_tail_in_fields.rs"]
mod child_tail_in_fields;

#[path = "dev_tensor_drift_data_native_pair_tail_in_fields.rs"]
mod pair_tail_in_fields;

#[path = "dev_tensor_drift_data_native_triple_tail_in_fields.rs"]
mod triple_tail_in_fields;

#[path = "dev_tensor_drift_data_native_quad_tail_in_fields.rs"]
mod quad_tail_in_fields;

#[path = "dev_tensor_drift_data_native_quint_tail_in_fields.rs"]
mod quint_tail_in_fields;

#[path = "dev_tensor_drift_data_native_paired_in_fields.rs"]
mod paired_in_fields;

#[path = "dev_tensor_drift_data_native_exit_prefix.rs"]
mod exit_prefix;

#[path = "dev_tensor_drift_data_native_typed_exit_prefix.rs"]
mod typed_exit_prefix;

#[path = "dev_tensor_drift_data_native_plain_prefix.rs"]
mod plain_prefix;

#[path = "dev_tensor_drift_data_native_plain_tree.rs"]
mod plain_tree;

#[path = "dev_tensor_drift_data_native_plain_const.rs"]
mod plain_const;

#[path = "dev_tensor_drift_data_native_sealed_binding.rs"]
mod sealed_binding;

#[path = "dev_tensor_drift_data_native_stateful_bool.rs"]
mod stateful_bool;

#[path = "dev_tensor_drift_data_native_stateful_fields.rs"]
mod stateful_fields;

#[path = "dev_tensor_drift_data_native_state_routing.rs"]
mod state_routing;

#[path = "dev_tensor_drift_data_native_state_join.rs"]
mod state_join;

#[path = "dev_tensor_drift_data_native_state_skip.rs"]
mod state_skip;

#[path = "dev_tensor_drift_data_native_state_sequence.rs"]
mod state_sequence;

#[path = "dev_tensor_drift_data_native_state_loop.rs"]
mod state_loop;

#[path = "dev_tensor_drift_data_native_state_loop_effects.rs"]
mod state_loop_effects;

#[path = "dev_tensor_drift_data_native_return_cross_float.rs"]
mod return_cross_float;

#[path = "dev_tensor_drift_data_native_return_same_float.rs"]
mod return_same_float;

#[path = "dev_tensor_drift_data_native_return_float_i64.rs"]
mod return_float_i64;

#[path = "dev_tensor_drift_data_native_return_i64_float.rs"]
mod return_i64_float;

#[path = "dev_tensor_drift_data_native_return_dual_i64.rs"]
mod return_dual_i64;

#[path = "dev_tensor_drift_data_native_return_float_ancestor.rs"]
mod return_float_ancestor;

#[path = "dev_tensor_drift_data_native_return_i32_ancestor.rs"]
mod return_i32_ancestor;

#[path = "dev_tensor_drift_data_native_return_i64_ancestor.rs"]
mod return_i64_ancestor;

#[path = "dev_tensor_drift_data_native_private_event_budget.rs"]
mod private_event_budget;

#[path = "dev_tensor_drift_data_native_private_event_failure.rs"]
mod private_event_failure;

#[path = "dev_tensor_drift_data_native_return_float_pair_mixed_logical.rs"]
mod return_float_pair_mixed_logical;

#[path = "dev_tensor_drift_data_native_return_i64_pair_mixed_logical.rs"]
mod return_i64_pair_mixed_logical;

#[path = "dev_tensor_drift_data_native_aggregate_carries.rs"]
mod aggregate_carries;
#[path = "dev_tensor_drift_data_native_aggregate_rebinding.rs"]
mod aggregate_rebinding;
#[path = "dev_tensor_drift_data_native_aggregate_result_views.rs"]
mod aggregate_result_views;
#[path = "dev_tensor_drift_data_native_aggregate_values.rs"]
mod aggregate_values;
#[path = "dev_tensor_drift_data_artifact_publication.rs"]
mod artifact_publication;
#[path = "dev_tensor_drift_data_native_bool_carries.rs"]
mod bool_carries;
#[path = "dev_tensor_drift_data_native_bool_rebinding.rs"]
mod bool_rebinding;
#[path = "dev_tensor_drift_data_native_caller_records.rs"]
mod caller_records;
#[path = "dev_tensor_drift_data_native_caller_spills.rs"]
mod caller_spills;
#[path = "dev_tensor_drift_data_native_child_invariants.rs"]
mod child_invariants;
#[path = "dev_tensor_drift_data_native_child_logical.rs"]
mod child_logical;
#[path = "dev_tensor_drift_data_native_computed_logical_gates.rs"]
mod computed_logical_gates;
#[path = "dev_tensor_drift_data_native_computed_return_arms.rs"]
mod computed_return_arms;
#[path = "dev_tensor_drift_data_native_computed_return_prints.rs"]
mod computed_return_prints;
#[path = "dev_tensor_drift_data_native_conditional_returns.rs"]
mod conditional_returns;
#[path = "dev_tensor_drift_data_native_continuing_effect_regions.rs"]
mod continuing_effect_regions;
#[path = "dev_tensor_drift_data_native_control_elision.rs"]
mod control_elision;
#[path = "dev_tensor_drift_data_native_counted_returns.rs"]
mod counted_returns;
#[path = "dev_tensor_drift_data_native_effect_join_captures.rs"]
mod effect_join_captures;
#[path = "dev_tensor_drift_data_native_effect_region_exits.rs"]
mod effect_region_exits;
#[path = "dev_tensor_drift_data_native_effect_result_joins.rs"]
mod effect_result_joins;
#[path = "dev_tensor_drift_data_native_effectful_selections.rs"]
mod effectful_selections;
#[path = "dev_tensor_drift_data_native_entry_predicates.rs"]
mod entry_predicates;
#[path = "dev_tensor_drift_data_native_equal_effect_joins.rs"]
mod equal_effect_joins;
#[path = "dev_tensor_drift_data_native_evaluated_scalar_records.rs"]
mod evaluated_scalar_records;
#[path = "dev_tensor_drift_data_native_exit_only_regions.rs"]
mod exit_only_regions;
#[path = "dev_tensor_drift_data_native_iteration_values.rs"]
mod flat_values;
#[path = "dev_tensor_drift_data_native_float_literal_negation.rs"]
mod float_literal_negation;
#[path = "dev_tensor_drift_data_native_float_sign_negation.rs"]
mod float_sign_negation;
#[path = "dev_tensor_drift_data_native_helper_entries.rs"]
mod helper_entries;
#[path = "dev_tensor_drift_data_native_inline_record_args.rs"]
mod inline_record_args;
#[path = "dev_tensor_drift_data_native_inline_return_conditions.rs"]
mod inline_return_conditions;
#[path = "dev_tensor_drift_data_native_literal_loops.rs"]
mod literal_loops;
#[path = "dev_tensor_drift_data_native_literal_print_build.rs"]
mod literal_print_build;
#[path = "dev_tensor_drift_data_native_literal_print_policy.rs"]
mod literal_print_policy;
#[path = "dev_tensor_drift_data_native_literal_snapshots.rs"]
mod literal_snapshots;
#[path = "dev_tensor_drift_data_native_logical_arm_roots.rs"]
mod logical_arm_roots;
#[path = "dev_tensor_drift_data_native_logical_entries.rs"]
mod logical_entries;
#[path = "dev_tensor_drift_data_native_logical_staged_initializers.rs"]
mod logical_staged_initializers;
#[path = "dev_tensor_drift_data_native_logical_trees.rs"]
mod logical_trees;
#[path = "dev_tensor_drift_data_native_iteration_loops.rs"]
mod loop_calls;
#[path = "dev_tensor_drift_data_native_loop_work.rs"]
mod loop_work;
#[path = "dev_tensor_drift_data_native_materialized_record_args.rs"]
mod materialized_record_args;
#[path = "dev_tensor_drift_data_native_one_sided_effect_joins.rs"]
mod one_sided_effect_joins;
#[path = "dev_tensor_drift_data_native_partial_effect_joins.rs"]
mod partial_effect_joins;
#[path = "dev_tensor_drift_data_native_record_joins.rs"]
mod record_joins;
#[path = "dev_tensor_drift_data_native_return_ancestor_logical.rs"]
mod return_ancestor_logical;
#[path = "dev_tensor_drift_data_native_return_i32_pair_mixed_logical.rs"]
mod return_i32_pair_mixed_logical;
#[path = "dev_tensor_drift_data_native_return_logical.rs"]
mod return_logical;
#[path = "dev_tensor_drift_data_native_return_mixed_update_logical.rs"]
mod return_mixed_update_logical;
#[path = "dev_tensor_drift_data_native_return_nested_prefix_mixed_logical.rs"]
mod return_nested_prefix_mixed_logical;
#[path = "dev_tensor_drift_data_native_return_nested_sequential_mixed_logical.rs"]
mod return_nested_sequential_mixed_logical;
#[path = "dev_tensor_drift_data_native_return_prefix_logical.rs"]
mod return_prefix_logical;
#[path = "dev_tensor_drift_data_native_return_prefix_mixed_logical.rs"]
mod return_prefix_mixed_logical;
#[path = "dev_tensor_drift_data_native_return_print_aliases.rs"]
mod return_print_aliases;
#[path = "dev_tensor_drift_data_native_return_print_prefixes.rs"]
mod return_print_prefixes;
#[path = "dev_tensor_drift_data_native_return_sequential_mixed_logical.rs"]
mod return_sequential_mixed_logical;
#[path = "dev_tensor_drift_data_native_return_signals.rs"]
mod return_signals;
#[path = "dev_tensor_drift_data_native_return_suffixes.rs"]
mod return_suffixes;
#[path = "dev_tensor_drift_data_native_return_tree_logical.rs"]
mod return_tree_logical;
#[path = "dev_tensor_drift_data_native_return_update_logical.rs"]
mod return_update_logical;

#[path = "dev_tensor_drift_data_native_return_nested_update_logical.rs"]
mod return_nested_update_logical;

#[path = "dev_tensor_drift_data_native_return_ordered_update_logical.rs"]
mod return_ordered_update_logical;

#[path = "dev_tensor_drift_data_native_return_retention_update_logical.rs"]
mod return_retention_update_logical;
#[path = "dev_tensor_drift_data_native_return_terminal_child_update_logical.rs"]
mod return_terminal_child_update_logical;
#[path = "dev_tensor_drift_data_native_return_trailing_update_logical.rs"]
mod return_trailing_update_logical;
#[path = "dev_tensor_drift_data_native_scalar_aliases.rs"]
mod scalar_aliases;
#[path = "dev_tensor_drift_data_native_scalar_call_fields.rs"]
mod scalar_call_fields;
#[path = "dev_tensor_drift_data_native_scoped_captures.rs"]
mod scoped_captures;
#[path = "dev_tensor_drift_data_native_scoped_record_inputs.rs"]
mod scoped_record_inputs;
#[path = "dev_tensor_drift_data_native_staged_return_effects.rs"]
mod staged_return_effects;
#[path = "dev_tensor_drift_data_native_staging_logical.rs"]
mod staging_logical;
#[path = "dev_tensor_drift_data_native_stored_projections.rs"]
mod stored_projections;
#[path = "dev_tensor_drift_data_native_terminal_continuations.rs"]
mod terminal_continuations;
#[path = "dev_tensor_drift_data_native_terminal_snapshots.rs"]
mod terminal_snapshots;
#[path = "dev_tensor_drift_data_native_top_logical.rs"]
mod top_logical;
#[path = "dev_tensor_drift_data_native_trailing_value_loops.rs"]
mod trailing_value_loops;
#[path = "dev_tensor_drift_data_native_typed_effect_returns.rs"]
mod typed_effect_returns;
#[path = "dev_tensor_drift_data_native_typed_effect_snapshots.rs"]
mod typed_effect_snapshots;
#[path = "dev_tensor_drift_data_native_update_logical.rs"]
mod update_logical;
#[path = "dev_tensor_drift_data_native_value_loop_exits.rs"]
mod value_loop_exits;
#[path = "dev_tensor_drift_data_native_value_transport.rs"]
mod value_transport;

pub(super) fn checks() -> impl Iterator<Item = &'static DevTensorDriftCheckSpec> {
    // Keep registration order without growing the iterator type with each group.
    [
        CHECKS,
        flat_values::CHECKS,
        return_signals::CHECKS,
        return_suffixes::CHECKS,
        entry_predicates::CHECKS,
        logical_entries::CHECKS,
        logical_arm_roots::CHECKS,
        computed_logical_gates::CHECKS,
        computed_return_arms::CHECKS,
        logical_trees::CHECKS,
        return_print_prefixes::CHECKS,
        return_print_aliases::CHECKS,
        staged_return_effects::CHECKS,
        logical_staged_initializers::CHECKS,
        continuing_effect_regions::CHECKS,
        effect_region_exits::CHECKS,
        exit_only_regions::CHECKS,
        effect_result_joins::CHECKS,
        partial_effect_joins::CHECKS,
        one_sided_effect_joins::CHECKS,
        effect_join_captures::CHECKS,
        equal_effect_joins::CHECKS,
        typed_effect_snapshots::CHECKS,
        float_literal_negation::CHECKS,
        float_sign_negation::CHECKS,
        typed_effect_returns::CHECKS,
        literal_print_policy::CHECKS,
        literal_print_build::CHECKS,
        effectful_selections::CHECKS,
        staging_logical::CHECKS,
        update_logical::CHECKS,
        child_logical::CHECKS,
        top_logical::CHECKS,
        return_logical::CHECKS,
        return_prefix_logical::CHECKS,
        return_tree_logical::CHECKS,
        return_ancestor_logical::CHECKS,
        return_update_logical::CHECKS,
        return_nested_update_logical::CHECKS,
        return_ordered_update_logical::CHECKS,
        return_retention_update_logical::CHECKS,
        return_trailing_update_logical::CHECKS,
        return_terminal_child_update_logical::CHECKS,
        return_mixed_update_logical::CHECKS,
        return_prefix_mixed_logical::CHECKS,
        return_nested_prefix_mixed_logical::CHECKS,
        return_sequential_mixed_logical::CHECKS,
        return_i32_pair_mixed_logical::CHECKS,
        return_i64_pair_mixed_logical::CHECKS,
        return_float_pair_mixed_logical::CHECKS,
        private_event_failure::CHECKS,
        private_event_budget::CHECKS,
        return_i32_ancestor::CHECKS,
        return_i64_ancestor::CHECKS,
        return_float_ancestor::CHECKS,
        return_dual_i64::CHECKS,
        return_i64_float::CHECKS,
        return_i32_i64::CHECKS,
        return_i64_i32::CHECKS,
        return_i32_i32::CHECKS,
        return_i32_float::CHECKS,
        return_float_i32::CHECKS,
        private_fields::CHECKS,
        retained_private_fields::CHECKS,
        numeric_field_vector::CHECKS,
        bool_field_vector::CHECKS,
        two_bool_field_vector::CHECKS,
        float_owner_field_vector::CHECKS,
        cross_width_field_vector::CHECKS,
        multi_float_field_vector::CHECKS,
        early_fields::CHECKS,
        in_fields::CHECKS,
        nested_in_fields::CHECKS,
        prefix_in_fields::CHECKS,
        sibling_in_fields::CHECKS,
        tail_in_fields::CHECKS,
        child_tail_in_fields::CHECKS,
        pair_tail_in_fields::CHECKS,
        triple_tail_in_fields::CHECKS,
        quad_tail_in_fields::CHECKS,
        quint_tail_in_fields::CHECKS,
        paired_in_fields::CHECKS,
        exit_prefix::CHECKS,
        typed_exit_prefix::CHECKS,
        plain_prefix::CHECKS,
        plain_tree::CHECKS,
        plain_const::CHECKS,
        sealed_binding::CHECKS,
        stateful_bool::CHECKS,
        stateful_fields::CHECKS,
        state_routing::CHECKS,
        state_join::CHECKS,
        state_skip::CHECKS,
        state_sequence::CHECKS,
        state_loop::CHECKS,
        state_loop_effects::CHECKS,
        state_loop_statements::CHECKS,
        state_loop_exits::CHECKS,
        state_loop_children::CHECKS,
        state_loop_selected::CHECKS,
        state_loop_parents::CHECKS,
        state_loop_returns::CHECKS,
        state_loop_return_values::CHECKS,
        state_loop_return_selected::CHECKS,
        state_loop_return_parent_steps::CHECKS,
        state_loop_return_parent_continue::CHECKS,
        state_loop_return_parent_break::CHECKS,
        state_loop_return_parent_mixed::CHECKS,
        return_effect_prefix::CHECKS,
        return_effect_storage::CHECKS,
        return_effect_storage_prefix::CHECKS,
        return_effect_storage_candidates::CHECKS,
        return_effect_storage_reassignment::CHECKS,
        return_effect_storage_helper_calls::CHECKS,
        return_effect_storage_loop_calls::CHECKS,
        return_effect_storage_branch_calls::CHECKS,
        return_effect_storage_bound_calls::CHECKS,
        return_effect_storage_sibling_bounds::CHECKS,
        return_effect_storage_preheader_bounds::CHECKS,
        return_effect_storage_epoch_bounds::CHECKS,
        return_effect_storage_snapshot_returns::CHECKS,
        return_effect_storage_payload_calls::CHECKS,
        return_effect_storage_field_payload::CHECKS,
        return_effect_storage_mixed_payload::CHECKS,
        return_effect_storage_projected_payload::CHECKS,
        return_effect_storage_unprojected_payload::CHECKS,
        typed_scalar_joins::CHECKS,
        guarded_scalar_joins::CHECKS,
        computed_scalar_joins::CHECKS,
        logical_scalar_joins::CHECKS,
        logical_scalar_values::CHECKS,
        prefixed_scalar_joins::CHECKS,
        nested_prefix_joins::CHECKS,
        record_prefix_joins::CHECKS,
        discarded_record_prefix::CHECKS,
        outer_record_prefix::CHECKS,
        logical_record_fields::CHECKS,
        direct_record_return::CHECKS,
        joined_record_return::CHECKS,
        local_record_return::CHECKS,
        alias_record_return::CHECKS,
        origin_record_join::CHECKS,
        computed_iteration_print::CHECKS,
        carry_epoch_print::CHECKS,
        child_epoch_print::CHECKS,
        field_epoch_print::CHECKS,
        bool_field_epoch_print::CHECKS,
        i32_field_epoch_print::CHECKS,
        f32_field_epoch_print::CHECKS,
        f64_field_epoch_print::CHECKS,
        unary_float_field_epoch_print::CHECKS,
        nested_unary_float_field_epoch_print::CHECKS,
        binary_float_field_epoch_print::CHECKS,
        float_call_field_epoch_print::CHECKS,
        computed_call_argument_print::CHECKS,
        lazy_call_argument_print::CHECKS,
        helper_call_argument_print::CHECKS,
        logical_helper_argument_print::CHECKS,
        float_compare_argument_print::CHECKS,
        i32_call_argument_print::CHECKS,
        logical_i32_call_argument_print::CHECKS,
        bool_equality_argument_print::CHECKS,
        bool_xor_argument_print::CHECKS,
        i32_arithmetic_argument_print::CHECKS,
        i32_division_argument_print::CHECKS,
        i32_literal_argument_print::CHECKS,
        argument_print::I32_NEGATION_ARGUMENT_PRINT,
        argument_print::I32_WIDENING_ARGUMENT_PRINT,
        argument_print::I64_ARITHMETIC_ARGUMENT_PRINT,
        argument_print::I64_XOR_ARGUMENT_PRINT,
        argument_print::LOCAL_SCALAR_ARGUMENT_PRINT,
        argument_print::EPOCH_LOCAL_PLAN,
        argument_print::EPOCH_LOCAL_ARGUMENT_PRINT,
        argument_print::CHILD_EPOCH_LOCAL_ARGUMENT_PRINT,
        argument_print::PARENT_REENTRY_ARGUMENT_PRINT,
        argument_print::CHILD_PROGRESS_ARGUMENT_PRINT,
        argument_print::PARENT_BOUND_ARGUMENT_PRINT,
        argument_print::FALLIBLE_BOUND_ARGUMENT_PRINT,
        argument_print::STATE_BOUND_ARGUMENT_PRINT,
        argument_print::STATE_BREAK_ARGUMENT_PRINT,
        argument_print::STATE_CONTINUE_ARGUMENT_PRINT,
        argument_print::STATE_MIXED_ARGUMENT_PRINT,
        argument_print::STATE_PREDICATE_ARGUMENT_PRINT,
        argument_print::STATE_SHORT_CIRCUIT_ARGUMENT_PRINT,
        argument_print::STATE_GROUPED_ARGUMENT_PRINT,
        argument_print::STATE_FIELD_EXIT_ARGUMENT_PRINT,
        argument_print::STATE_DIVISION_EXIT_ARGUMENT_PRINT,
        argument_print::STATE_HELPER_EXIT_ARGUMENT_PRINT,
        argument_print::STATE_PARAMETER_EXIT_ARGUMENT_PRINT,
        argument_print::STATE_RECORD_PARAMETER_EXIT_ARGUMENT_PRINT,
        argument_print::STATE_CONTROL_EXIT_ARGUMENT_PRINT,
        argument_print::STATE_CHECKED_CONTROL_EXIT_ARGUMENT_PRINT,
        argument_print::STATE_BRANCH_CONTROL_EXIT_ARGUMENT_PRINT,
        argument_print::STATE_BRANCH_HELPER_EXIT_ARGUMENT_PRINT,
        argument_print::STATE_BRANCH_CHAIN_EXIT_ARGUMENT_PRINT,
        argument_print::STATE_RETURN_GATE_EXIT_ARGUMENT_PRINT,
        argument_print::STATE_RETURN_JOIN_EXIT_ARGUMENT_PRINT,
        argument_print::STATE_RETURN_PREFIX_EXIT_ARGUMENT_PRINT,
        argument_print::STATE_RETURN_PRINT_EXIT_ARGUMENT_PRINT,
        argument_print::STATE_RETURN_NESTED_EXIT_ARGUMENT_PRINT,
        argument_print::STATE_RETURN_RECORD_EXIT_ARGUMENT_PRINT,
        argument_print::STATE_RETURN_LOGICAL_EXIT_ARGUMENT_PRINT,
        argument_print::STATE_RETURN_LOCAL_EXIT_ARGUMENT_PRINT,
        argument_print::STATE_RETURN_EAGER_EXIT_ARGUMENT_PRINT,
        argument_print::DIRECT_EFFECTFUL_RECORDS,
        return_effect_storage_conditional_payload::CHECKS,
        return_cross_float::CHECKS,
        return_same_float::CHECKS,
        return_float_i64::CHECKS,
        return_nested_sequential_mixed_logical::CHECKS,
        computed_return_prints::CHECKS,
        loop_calls::CHECKS,
        loop_work::CHECKS,
        helper_entries::CHECKS,
        bool_rebinding::CHECKS,
        aggregate_rebinding::CHECKS,
        aggregate_values::CHECKS,
        aggregate_values::CAPTURE_CHECKS,
        value_transport::CHECKS,
        scoped_record_inputs::CHECKS,
        scoped_captures::CHECKS,
        aggregate_carries::CHECKS,
        bool_carries::CHECKS,
        literal_loops::CHECKS,
        literal_snapshots::CHECKS,
        value_loop_exits::CHECKS,
        trailing_value_loops::CHECKS,
        counted_returns::CHECKS,
        control_elision::CHECKS,
        terminal_continuations::CHECKS,
        terminal_snapshots::CHECKS,
        record_joins::CHECKS,
        child_invariants::CHECKS,
        scalar_aliases::CHECKS,
        scalar_call_fields::CHECKS,
        evaluated_scalar_records::CHECKS,
        aggregate_result_views::CHECKS,
        inline_record_args::CHECKS,
        materialized_record_args::CHECKS,
        stored_projections::CHECKS,
        caller_records::CHECKS,
        caller_spills::CHECKS,
        conditional_returns::CHECKS,
        inline_return_conditions::CHECKS,
        artifact_publication::CHECKS,
    ]
    .into_iter()
    .flatten()
}

#[cfg(test)]
#[path = "dev_tensor_drift_native_iteration_registration_tests.rs"]
mod tests;
