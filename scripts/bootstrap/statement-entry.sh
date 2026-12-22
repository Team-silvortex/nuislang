# After a block declines a value tail, exactly one reader owns the statement.
statement_entry_marker='statement-parse: selected nuis/statement_entry_v1'
statement_entry_markers=()
for action in local link control match simple assignment-or-expr; do
    statement_entry_markers+=("$statement_entry_marker $action")
done

check_no_unselected_readers() {
    local probe='^statement-parse: selected nuis/(local_head|control_statement|simple_statement|link_statement)_step_v1 other$'
    if grep -E "$probe" "$@" >&2; then
        echo "unrelated statement reader probed the head" >&2
        return 1
    else
        [[ $? == 1 ]]
    fi
}

reject_entry() {
    reject_block "$1" "$2" "$4" "$5" "${6:-}"
    trace_rejected_pattern "$2" "$statement_entry_marker $3"
    check_no_unselected_readers "$work/pattern.log"
}

check_entry_diagnostics() {
    local nested='nested mod definitions are not allowed in function bodies; put this `mod` at top-level'
    local operand='found symbol `;`' terminator='expected `;`, found symbol `}`'
    reject_entry "$1" "$2" nested-mod '{ mod cpu M {} }' "$nested"
    reject_entry "$1" "$2" nested-mod '{ if true { mod cpu M {} } }' "$nested"
    reject_entry "$1" "$2" nested-mod '{ match n { _ => { mod cpu M {} } } }' "$nested"
    reject_entry "$1" "$2" local '{ let = n; }' 'found symbol `=`'
    reject_entry "$1" "$2" local '{ const x = ; }' "$operand"
    reject_entry "$1" "$2" link '{ link p = send n; }' 'link statement currently expects'
    reject_entry "$1" "$2" control '{ if true ; }' 'expected `{`, found symbol `;`'
    reject_entry "$1" "$2" control '{ while true ; }' 'expected `{`, found symbol `;`'
    reject_entry "$1" "$2" control '{ loop ; }' 'expected `{`, found symbol `;`'
    reject_entry "$1" "$2" match '{ match n { _ = x } return n; }' 'expected `>`'
    reject_entry "$1" "$2" simple '{ return n }' "$terminator"
    reject_entry "$1" "$2" simple '{ break }' "$terminator"
    reject_entry "$1" "$2" simple '{ continue }' "$terminator"
    reject_entry "$1" "$2" simple '{ await ; }' "$operand"
    reject_entry "$1" "$2" assignment-or-expr '{ n += ; }' "$operand"
    reject_entry "$1" "$2" assignment-or-expr '{ n[0] += ; }' "$operand"
    reject_entry "$1" "$2" assignment-or-expr '{ n == ; }' "$operand"
    reject_entry "$1" "$2" assignment-or-expr '{ print(1, 2); }' 'print requires exactly one argument'
    reject_entry "$1" "$2" assignment-or-expr '{ continueX(n);' 'found end of input' eof
    reject_entry "$1" "$2" assignment-or-expr '{' 'found end of input' eof
}

check_statement_entry() {
    local graph="$root/scripts/bootstrap/fixtures/statement_links.ns" lane dir argc rc
    local args=(x y) expected=(9 25 40)

    # A successful speculative parse of a value must bypass the entry entirely.
    printf '%s\n' 'mod cpu Main { fn main() -> i64 { match 1 { _ => { if true { 2 } else { 3 } } } } }' \
        >"$work/entry-tail.ns"
    check_scanners "$2" "$work/entry-tail.ns" "$block_step_marker implicit-return" "$block_step_marker control-value"
    if grep -Fq "$statement_entry_marker " "$work/check.log"; then
        echo "value-only tail was dispatched as a statement" >&2; return 1
    fi

    check_entry_diagnostics "$1" "$2"
    check_frontend_dumps "$1" "$2" "$graph" graph "${statement_entry_markers[@]}" "${link_markers[@]}" \
        "$assignment_statement_marker update" "$assignment_statement_marker print"
    grep -Fxq '    match received' "$work/graph-seed.ast"

    check_standalone_pair "$1" "$2" statement_entry "${expected[0]}" \
        "$statement_entry_marker local" "$statement_entry_marker control" "$statement_entry_marker simple" \
        "$statement_entry_marker match" "$statement_entry_marker assignment-or-expr" \
        "$assignment_statement_marker update" "$assignment_statement_marker call" \
        'statement-parse: selected nuis/match_arm_step_v1 expression' \
        'statement-parse: selected nuis/match_arm_step_v1 statement'
    printf MA >"$work/entry.expected"
    for lane in stage0 candidate; do
        dir="$work/statement_entry-$lane"
        cmp "$work/entry.expected" "$dir/stdout"
        for argc in 1 2; do
            rc=0
            "$dir/out/statement_entry" "${args[@]:0:argc}" >"$dir/args.stdout" || rc=$?
            [[ $rc == "${expected[argc]}" ]] || { echo "$lane: wrong entry result: $rc" >&2; return 1; }
            cmp "$work/entry.expected" "$dir/args.stdout"
        done
    done
    echo "statement-entry: six routes, value-only tail, 20 rejections, Data graph and native MA -> 9/25/40"
}
