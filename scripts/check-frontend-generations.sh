#!/usr/bin/env bash
# Manufacture two generations in a single Cargo target tree, keeping the seeds
# immutable and all evidence private to this run.
set -euo pipefail
parser_tests=0
if [[ ${1:-} == --parser-tests ]]; then
    parser_tests=1
    shift
fi
for gate in "$@"; do
    case "$gate" in
        --showcase-window|--showcase-window-live|--showcase-window-reject-live|\
        --showcase-window-disconnect-live|--showcase-window-completion-live|\
        --showcase-image|--showcase-image-live|--showcase-reload-replay-live) ;;
        *)
            echo "unknown frontend generation check: $gate" >&2
            echo "usage: bash scripts/check-frontend-generations.sh [--parser-tests] [--showcase-window|--showcase-window-live|--showcase-window-reject-live|--showcase-window-disconnect-live|--showcase-window-completion-live|--showcase-image|--showcase-image-live|--showcase-reload-replay-live] ..." >&2
            exit 2
            ;;
    esac
done
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
command -v jq >/dev/null || { echo "jq is required to locate Cargo's actual binary" >&2; exit 1; }
work=$(mktemp -d)
export CARGO_INCREMENTAL=0
unset NUISC_TOKEN_HEX_STAGE0
restore=0
cleanup() {
    local rc=$?
    unset NUISC_TOKEN_HEX_STAGE0
    if [[ $restore == 1 ]]; then
        if ! cargo build --locked -j1 -p nuisc --bin nuisc; then
            echo "failed to restore default build; frozen Rust stage0 retained in $work/stage0" >&2
            exit 1
        fi
    fi
    rm -rf "$work"
    exit "$rc"
}
trap cleanup EXIT

freeze_build() {
    local dest=$1 binary
    mkdir -p "$dest/receipts"
    cargo build --locked -j1 -p nuisc --bin nuisc --message-format=json-render-diagnostics >"$work/cargo.jsonl"
    binary=$(jq -ser 'map(select(.reason == "compiler-artifact" and .target.name == "nuisc" and .executable != null)) | if length == 1 then .[0].executable else error("expected one nuisc binary") end' "$work/cargo.jsonl")
    cp "$binary" "$dest/nuisc"
    cp scripts/bootstrap/capture-seed.sh "$dest/seed"
    chmod +x "$dest/seed"
}
freeze_build "$work/stage0"
restore=1
NUISC_TOKEN_HEX_STAGE0="$work/stage0/seed" freeze_build "$work/gen1"
NUISC_TOKEN_HEX_STAGE0="$work/gen1/seed" freeze_build "$work/gen2"

# shellcheck source=bootstrap/type-lists.sh
source "$root/scripts/bootstrap/type-lists.sh"
# shellcheck source=bootstrap/signature-lists.sh
source "$root/scripts/bootstrap/signature-lists.sh"
# shellcheck source=bootstrap/type-reference.sh
source "$root/scripts/bootstrap/type-reference.sh"
# shellcheck source=bootstrap/enum-variants.sh
source "$root/scripts/bootstrap/enum-variants.sh"
# shellcheck source=bootstrap/attribute-arguments.sh
source "$root/scripts/bootstrap/attribute-arguments.sh"
# shellcheck source=bootstrap/match-arms.sh
source "$root/scripts/bootstrap/match-arms.sh"
# shellcheck source=bootstrap/match-patterns.sh
source "$root/scripts/bootstrap/match-patterns.sh"
# shellcheck source=bootstrap/destructure-fields.sh
source "$root/scripts/bootstrap/destructure-fields.sh"
# shellcheck source=bootstrap/statement-entry.sh
source "$root/scripts/bootstrap/statement-entry.sh"
# shellcheck source=bootstrap/primary.sh
source "$root/scripts/bootstrap/primary.sh"
# shellcheck source=bootstrap/module-items.sh
source "$root/scripts/bootstrap/module-items.sh"
# shellcheck source=bootstrap/module-headers.sh
source "$root/scripts/bootstrap/module-headers.sh"
# shellcheck source=bootstrap/function-heads.sh
source "$root/scripts/bootstrap/function-heads.sh"
# shellcheck source=bootstrap/nominal-heads.sh
source "$root/scripts/bootstrap/nominal-heads.sh"
# shellcheck source=bootstrap/type-alias-heads.sh
source "$root/scripts/bootstrap/type-alias-heads.sh"
# shellcheck source=bootstrap/trait-declarations.sh
source "$root/scripts/bootstrap/trait-declarations.sh"
# shellcheck source=bootstrap/declaration-artifacts.sh
source "$root/scripts/bootstrap/declaration-artifacts.sh"
# shellcheck source=bootstrap/local-heads.sh
source "$root/scripts/bootstrap/local-heads.sh"
# shellcheck source=bootstrap/blocks.sh
source "$root/scripts/bootstrap/blocks.sh"
# shellcheck source=bootstrap/control-flow.sh
source "$root/scripts/bootstrap/control-flow.sh"
# shellcheck source=bootstrap/simple-statements.sh
source "$root/scripts/bootstrap/simple-statements.sh"
# shellcheck source=bootstrap/link-statements.sh
source "$root/scripts/bootstrap/link-statements.sh"
# shellcheck source=bootstrap/assignment-statements.sh
source "$root/scripts/bootstrap/assignment-statements.sh"
count=0
for source in tools/nuisc/components/*.ns; do
    name=$(basename "$source" .ns)
    base="$work/stage0/receipts/$name"
    native="$work/gen1/receipts/$name"
    if [[ ! -f "$base/log" || ! -f "$native/log" ]]; then
        echo "missing seed invocation for $name" >&2
        exit 1
    fi
    if grep -Eq '^(token-(scan|decode|handoff)|(expression|statement|declaration|type)-parse):' "$base/log"; then
        echo "stage0 unexpectedly used Nuis frontend components for $name" >&2
        exit 1
    fi
    check_no_unselected_readers "$native/log"
    for marker in "${function_head_core[@]}" "${module_header_core[@]}" \
        "$module_item_marker header" "$module_item_marker close" "$module_item_marker function" \
        'token-scan: selected nuis/ascii_identifier_span_v1' \
        'token-scan: selected nuis/ascii_symbol_v1 symbol' \
        'token-scan: selected nuis/ascii_symbol_v1 arrow' \
        'token-handoff: verified nuis/token_record_chunk_v1 header' \
        'token-handoff: completed nuis/token_record_chunk_v1'; do
        grep -Fxq "$marker" "$native/log" || { echo "missing seed evidence for $name: $marker" >&2; exit 1; }
    done
    if [[ $name == ascii_identifier ]]; then
        grep -Fxq 'expression-parse: selected nuis/unary_op_v1 not' "$native/log" || {
            echo "missing native logical negation while manufacturing $name" >&2; exit 1;
        }
    fi
    if [[ $name == token_hex ]]; then
        grep -Fxq 'expression-parse: selected nuis/unary_op_v1 neg' "$native/log" || {
            echo "missing native numeric negation while manufacturing $name" >&2; exit 1;
        }
    fi
    if [[ $name == comparison_op ]]; then
        for kind in word number symbol quote space line doc; do
            grep -Fxq "token-scan: selected nuis/ascii_token_start_v1 $kind" "$native/log" || {
                echo "missing native token start $kind while manufacturing $name" >&2; exit 1;
            }
        done
        for step in bare call type-args restore; do
            grep -Fxq "expression-parse: selected nuis/name_suffix_v1 $step" "$native/log" || {
                echo "missing native name suffix step $step while manufacturing $name" >&2; exit 1;
            }
        done
        for width in 1 2; do
            grep -Fxq "expression-parse: selected nuis/comparison_op_v1 width=$width" "$native/log" || {
                echo "missing native comparison of width $width while manufacturing $name" >&2; exit 1;
            }
        done
        for op in xor add sub mul div rem; do
            grep -Fxq "expression-parse: selected nuis/arithmetic_op_v1 $op" "$native/log" || {
                echo "missing native $op while manufacturing $name" >&2; exit 1;
            }
        done
        for action in shift reduce-tie reduce-tighter; do
            grep -Fxq "expression-parse: selected nuis/infix_step_v1 $action" "$native/log" || {
                echo "missing native infix $action while manufacturing $name" >&2; exit 1;
            }
        done
    fi
    if [[ $name == postfix ]]; then
        for action in 'step_v1 call' 'step_v1 member' 'member_v1 field' \
            'argument_v1 empty' 'argument_v1 first' 'argument_v1 next' 'argument_v1 finish'; do
            grep -Fxq "expression-parse: selected nuis/postfix_$action" "$native/log" || {
                echo "missing native postfix $action while manufacturing $name" >&2; exit 1;
            }
        done
    fi
    if [[ $name == literal_fields ]]; then
        for action in name colon value comma empty finish trailing; do
            grep -Fxq "expression-parse: selected nuis/literal_field_step_v1 $action" "$native/log" || {
                echo "missing literal field action $action while manufacturing $name" >&2; exit 1;
            }
        done
    fi
    if [[ $name == declaration_fields ]]; then
        for action in doc attribute pub name colon type comma empty finish trailing; do
            grep -Fxq "declaration-parse: selected nuis/declaration_field_step_v1 $action" "$native/log" || {
                echo "missing declaration field action $action while manufacturing $name" >&2; exit 1;
            }
        done
    fi
    if [[ $name == type_lists ]]; then
        for marker in "${type_list_markers[@]}"; do
            grep -Fxq "$marker" "$native/log" || {
                echo "missing type list action while manufacturing $name: $marker" >&2; exit 1;
            }
        done
    fi
    if [[ $name == signature_lists ]]; then
        for marker in "${where_markers[@]}" "${function_param_markers[@]}" "${lambda_param_markers[@]}"; do
            grep -Fxq "$marker" "$native/log" || {
                echo "missing signature action while manufacturing $name: $marker" >&2; exit 1;
            }
        done
    fi
    if [[ $name == type_reference ]]; then
        for marker in "${type_reference_markers[@]}"; do
            grep -Fxq "$marker" "$native/log" || {
                echo "missing type reference action while manufacturing $name: $marker" >&2; exit 1;
            }
        done
    fi
    if [[ $name == enum_variants ]]; then
        for marker in "${enum_variant_markers[@]}"; do
            grep -Fxq "$marker" "$native/log" || {
                echo "missing enum variant action while manufacturing $name: $marker" >&2; exit 1;
            }
        done
    fi
    if [[ $name == attribute_arguments ]]; then
        for marker in "${attribute_argument_markers[@]}"; do
            grep -Fxq "$marker" "$native/log" || {
                echo "missing attribute argument action while manufacturing $name: $marker" >&2; exit 1;
            }
        done
    fi
    if [[ $name == match_arms ]]; then
        for marker in "${match_arm_markers[@]}"; do
            grep -Fxq "$marker" "$native/log" || {
                echo "missing match arm action while manufacturing $name: $marker" >&2; exit 1;
            }
        done
    fi
    if [[ $name == match_patterns ]]; then
        for marker in "${match_pattern_markers[@]}"; do
            grep -Fxq "$marker" "$native/log" || {
                echo "missing match pattern action while manufacturing $name: $marker" >&2; exit 1;
            }
        done
    fi
    if [[ $name == destructure_fields ]]; then
        for marker in "${destructure_field_markers[@]}"; do
            grep -Fxq "$marker" "$native/log" || {
                echo "missing destructuring let action while manufacturing $name: $marker" >&2; exit 1;
            }
        done
    fi
    if [[ $name == module_headers ]]; then
        for marker in "${module_header_seed[@]}"; do
            grep -Fxq "$marker" "$native/log" || {
                echo "missing module header decision while manufacturing $name: $marker" >&2; exit 1;
            }
        done
    fi
    if [[ $name == function_heads ]]; then
        for marker in "${function_head_seed[@]}"; do
            grep -Fxq "$marker" "$native/log" || {
                echo "missing function head decision while manufacturing $name: $marker" >&2; exit 1;
            }
        done
    fi
    if [[ $name == nominal_heads ]]; then
        for marker in "${nominal_head_markers[@]}"; do
            grep -Fxq "$marker" "$native/log" || {
                echo "missing nominal head decision while manufacturing $name: $marker" >&2; exit 1;
            }
        done
    fi
    if [[ $name == type_alias_heads ]]; then
        for marker in "${type_alias_head_markers[@]}"; do
            grep -Fxq "$marker" "$native/log" || {
                echo "missing type alias head decision while manufacturing $name: $marker" >&2; exit 1;
            }
        done
    fi
    if [[ $name == trait_declarations ]]; then
        for marker in "${trait_markers[@]}"; do
            grep -Fxq "$marker" "$native/log" || {
                echo "missing trait declaration decision while manufacturing $name: $marker" >&2; exit 1;
            }
        done
    fi
    if [[ $name == module_items ]]; then
        for marker in "${module_item_seed[@]}"; do
            grep -Fxq "$marker" "$native/log" || {
                echo "missing module member decision while manufacturing $name: $marker" >&2; exit 1;
            }
        done
    fi
    if [[ $name == primary ]]; then
        for marker in "${primary_markers[@]}"; do
            grep -Fxq "$marker" "$native/log" || {
                echo "missing primary decision while manufacturing $name: $marker" >&2; exit 1;
            }
        done
    fi
    if [[ $name == statement_entry ]]; then
        for marker in "${statement_entry_markers[@]}"; do
            grep -Fxq "$marker" "$native/log" || {
                echo "missing statement entry while manufacturing $name: $marker" >&2; exit 1;
            }
        done
    fi
    if [[ $name == local_heads ]]; then
        for marker in "${local_head_markers[@]}"; do
            grep -Fxq "$marker" "$native/log" || {
                echo "missing local declaration action while manufacturing $name: $marker" >&2; exit 1;
            }
        done
    fi
    if [[ $name == blocks ]]; then
        for marker in "${block_step_markers[@]}"; do
            grep -Fxq "$marker" "$native/log" || {
                echo "missing block action while manufacturing $name: $marker" >&2; exit 1;
            }
        done
    fi
    if [[ $name == control_flow ]]; then
        for marker in "${control_markers[@]}"; do
            grep -Fxq "$marker" "$native/log" || {
                echo "missing control flow action while manufacturing $name: $marker" >&2; exit 1;
            }
        done
    fi
    if [[ $name == simple_statements ]]; then
        for marker in "${simple_markers[@]}"; do
            grep -Fxq "$marker" "$native/log" || {
                echo "missing simple statement action while manufacturing $name: $marker" >&2; exit 1;
            }
        done
    fi
    if [[ $name == link_statements ]]; then
        for marker in "${link_markers[@]}"; do
            grep -Fxq "$marker" "$native/log" || {
                echo "missing link action while manufacturing $name: $marker" >&2; exit 1;
            }
        done
    fi
    if [[ $name == assignment_statements ]]; then
        for marker in "${assignment_statement_markers[@]}"; do
            grep -Fxq "$marker" "$native/log" || {
                echo "missing assignment action while manufacturing $name: $marker" >&2; exit 1;
            }
        done
    fi
    if [[ $name == equality_op ]]; then
        for op in eq ne; do
            grep -Fxq "expression-parse: selected nuis/equality_op_v1 $op" "$native/log" || {
                echo "missing native $op while manufacturing $name" >&2; exit 1;
            }
        done
        for op in assign add sub mul div rem; do
            grep -Fxq "statement-parse: selected nuis/assignment_op_v1 $op" "$native/log" || {
                echo "missing native assignment $op while manufacturing $name" >&2; exit 1;
            }
        done
    fi
    if [[ $name == logical_op ]]; then
        for op in and or; do
            grep -Fxq "expression-parse: selected nuis/logical_op_v1 $op" "$native/log" || {
                echo "missing native $op while manufacturing $name" >&2; exit 1;
            }
        done
    fi
    for file in "$name".{source.ns,tokens.txt,ast.txt,nir.txt,yir,ll} nuis.compiler-stage-handoff.toml; do
        cmp "$base/$file" "$native/$file"
    done
    echo "frontend-generations: $name: both seed calls cold, canonical handoff and LLVM identical"
    count=$((count + 1))
done
# shellcheck source=bootstrap/recovered-replay.sh
source "$root/scripts/bootstrap/recovered-replay.sh"
for gen in gen1 gen2; do
    echo "frontend-generations: verifying $gen applications against Rust stage0"
    if [[ $# == 0 ]]; then
        bash scripts/check-token-hex-bootstrap.sh "$work/stage0/nuisc" "$work/$gen/nuisc"
    fi
    # Reuse the frozen compiler images only; every gate owns its cold caches.
    for gate in "$@"; do
        echo "frontend-generations: $gen $gate"
        if [[ $gate == --showcase-reload-replay-live ]]; then
            check_recovered_replay "$work/stage0/nuisc" "$work/$gen/nuisc" "$work/$gen"
            if [[ $gen == gen2 ]]; then
                cmp "$work/gen1/recovered.pair" "$work/gen2/recovered.pair"
                echo "frontend-generations: both recovered replay pairs match stage0 and each other"
                echo "frontend-generations: continuous color/gray/mirror replay matched in both generations"
                echo "frontend-generations: undo restored gray with a fourth independent completion in both generations"
                echo "frontend-generations: undo and reflip matched through draw 3 and diverged at draw 4 in both generations"
                echo "frontend-generations: both histories sampled the replacement and only reflip restored its mirror at Finish(6)"
                echo "frontend-generations: rejected replacements kept the fifth assignment and undo history in both generations"
                echo "frontend-generations: both histories sampled the third document after refusal through Finish(7)"
            fi
        else
            bash scripts/check-token-hex-bootstrap.sh "$work/stage0/nuisc" "$work/$gen/nuisc" "$gate"
        fi
    done
done
bash scripts/bootstrap/check-entry-snapshot.sh \
    "$work/stage0/nuisc" "$work/gen1/nuisc" "$work/gen2/nuisc"
bash scripts/bootstrap/check-link-execution.sh \
    "$work/stage0/nuisc" "$work/gen1/nuisc" "$work/gen2/nuisc"

# Rebuild the test harness with the same frozen predecessor, not its
# single-use capture wrapper. Never count a missing test as a passing lane.
check_parser_tests() {
    local lane=$1 log="$work/$1/parser-tests.log" test
    local prefix='test frontend::parser::'
    echo "frontend-generations: $lane parser tests"
    if ! cargo test --locked -j1 -p nuisc --lib frontend::parser:: -- \
        --test-threads=1 --format pretty --color never >"$log" 2>&1; then
        cat "$log" >&2
        return 1
    fi
    for test in parser_control_tests::if_value_requires_else_for_the_last_head_only \
        parser_function_heads_tests::function_heads_hand_off_generics_without_consuming_parameters \
        parser_function_heads_tests::declaration_metadata_and_attributes_stay_on_their_own_function \
        parser_function_heads_tests::rejected_function_heads_keep_the_seed_diagnostic_cursor \
        parser_nominal_heads_tests::nominal_heads_leave_the_brace_to_the_selected_body \
        parser_nominal_heads_tests::adjacent_nominal_declarations_keep_attributes_bounds_and_payloads \
        parser_nominal_heads_tests::rejected_nominal_heads_consume_only_the_offending_token \
        parser_type_alias_heads_tests::alias_heads_keep_docs_bounds_and_the_unexpanded_target \
        parser_type_alias_heads_tests::alias_target_owns_nested_paths_tuples_and_one_optional_suffix \
        parser_type_alias_heads_tests::alias_errors_preserve_attribute_order_and_the_seed_cursor \
        parser_traits_tests::trait_and_method_docs_preserve_the_ordered_signatures_and_defaults \
        parser_traits_tests::trait_headers_keep_nested_types_and_the_next_declaration \
        parser_traits_tests::trait_errors_preserve_precedence_and_the_seed_cursor \
        parser_traits_tests::long_trait_lists_advance_iteratively_without_leaking_method_state \
        parser_module_headers_tests::header_preserves_import_order_docs_and_the_first_body_token \
        parser_module_headers_tests::adjacent_headers_have_independent_imports_and_preambles \
        parser_module_headers_tests::rejected_headers_consume_only_the_original_offending_token \
        parser_module_headers_tests::long_preambles_are_iterative_and_keep_source_order \
        parser_module_items_tests::mixed_members_keep_metadata_visibility_and_abi \
        parser_module_items_tests::preamble_and_body_end_at_their_own_boundaries \
        parser_module_items_tests::rejected_prefixes_leave_the_diagnostic_at_the_original_token \
        parser_module_items_tests::preview_does_not_consume_or_recurse_through_attributes \
        parser_primary_tests::groups_tuples_and_name_suffixes_keep_distinct_boundaries \
        parser_primary_tests::mixed_values_keep_the_lambdas_and_control_tails_in_their_own_nodes \
        parser_primary_tests::primary_errors_consume_only_the_offending_token \
        parser_primary_tests::tuple_width_is_not_expression_depth \
        parser_statement_entry_tests::mixed_entries_preserve_statement_and_value_trees \
        parser_statement_entry_tests::block_tails_win_before_statement_entry \
        parser_statement_entry_tests::rejected_entries_leave_the_original_cursor_and_no_partial_binding \
        parser_assignment_statements_tests::assignment_effects_fixture_preserves_the_tail_and_both_rewinds \
        parser_assignment_statements_tests::indexed_updates_capture_receiver_then_index_once_per_statement \
        parser_assignment_statements_tests::index_bindings_stay_inside_their_block_and_never_escape_a_failed_probe \
        parser_assignment_statements_tests::incomplete_probes_restore_the_checkpoint_but_committed_writes_never_retry \
        parser_assignment_statements_tests::full_expression_and_print_diagnostics_keep_delimiter_priority \
        parser_link_statements_tests::link_roundtrip_is_the_same_tree_as_explicit_data_calls \
        parser_link_statements_tests::link_errors_consume_bad_delimiters_but_not_unknown_directions \
        parser_simple_statements_tests::executable_loop_keeps_each_exit_in_its_own_guard \
        parser_simple_statements_tests::executable_awaits_keep_statement_and_value_positions \
        parser_simple_statements_tests::await_statement_takes_the_whole_operand_but_tail_await_is_unary; do
        grep -Fxq "$prefix$test ... ok" "$log" || {
            echo "$lane: missing parser test: $test" >&2; return 1;
        }
    done
    for test in parser_control_tests::candidate_control_matches_recursive_seed_tree_errors_and_cursor \
        parser_function_heads_tests::candidate_function_heads_match_seed_ast_diagnostic_and_cursor \
        parser_function_heads_native::tests::replies_cannot_skip_prefixes_names_or_delegate_twice \
        parser_nominal_heads_tests::candidate_nominal_heads_match_seed_ast_diagnostic_and_cursor \
        parser_nominal_heads_native::tests::replies_cannot_repeat_lists_or_cross_body_readers \
        parser_type_alias_heads_tests::candidate_alias_heads_match_seed_ast_diagnostic_and_cursor \
        parser_type_alias_heads_native::tests::replies_cannot_skip_attributes_repeat_lists_or_finish_without_a_target \
        parser_traits_tests::candidate_traits_match_seed_ast_diagnostic_and_cursor \
        parser_traits_native::tests::replies_cannot_skip_prefixes_types_or_cross_method_boundaries \
        parser_module_headers_tests::candidate_headers_match_seed_ast_diagnostic_and_cursor \
        parser_module_headers_native::tests::replies_cannot_skip_imports_steal_docs_or_reenter_preview \
        parser_module_items_tests::candidate_module_items_match_seed_selection_ast_error_and_cursor \
        parser_module_items_native::tests::replies_cannot_skip_prefixes_close_early_or_redirect_members \
        parser_primary_tests::candidate_primaries_match_the_seed_ast_diagnostic_and_cursor \
        parser_primary_native::tests::head_replies_cannot_change_a_token_or_truncate_a_name \
        parser_primary_native::tests::paren_replies_cannot_drop_an_element_or_reopen_a_finished_group \
        parser_statement_entry_tests::candidate_entry_matches_seed_across_block_modes_and_probes \
        parser_statement_entry_native::tests::replies_cannot_redirect_keywords_or_truncate_identifiers \
        parser_assignment_statements_tests::candidate_assignments_match_reference_for_targets_errors_and_cursors \
        parser_assignment_statements_native::tests::replies_cannot_commit_failed_probes_or_change_the_write_kind \
        parser_control_tests::candidate_if_values_match_recursive_seed_at_expression_boundaries \
        parser_control_tests::long_statement_chain_reads_and_folds_without_recursive_dispatch \
        parser_control_tests::long_if_value_chain_keeps_only_one_function_return \
        parser_link_statements_tests::candidate_links_match_seed_at_each_statement_boundary \
        parser_link_statements_native::tests::replies_cannot_change_direction_or_skip_a_boundary \
        parser_simple_statements_tests::candidate_simple_statements_match_seed_in_all_block_modes \
        parser_simple_statements_native::tests::replies_cannot_skip_operands_or_consume_an_unrelated_token; do
        if grep -Fxq "$prefix$test ... ok" "$log"; then
            [[ $lane != stage0 ]] || { echo "stage0 ran a native-only test: $test" >&2; return 1; }
        elif [[ $lane != stage0 ]]; then
            echo "$lane: missing native parser test: $test" >&2
            return 1
        fi
    done
    grep '^test result: ok\.' "$log"
}
if [[ $parser_tests == 1 ]]; then
    check_declaration_artifacts nominal_heads "$nominal_head_marker" 13 25 39 "${nominal_head_markers[@]}"
    check_declaration_artifacts type_alias_heads "$type_alias_head_marker" 25 41 57 "${type_alias_head_markers[@]}"
    check_declaration_artifacts trait_declarations "$trait_marker" 71 66 97 "${trait_markers[@]}"
    check_parser_tests stage0
    NUISC_TOKEN_HEX_STAGE0="$work/stage0/nuisc" check_parser_tests gen1
    NUISC_TOKEN_HEX_STAGE0="$work/gen1/nuisc" check_parser_tests gen2
fi
echo "frontend-generations: verified $count components and both candidates; restoring default compiler"
