# Different from assignment_op_v1: this component owns the postfix checkpoint
# and decides what to do with a validated operator or an entire expression.
assignment_statement_marker='statement-parse: selected nuis/assignment_statement_step_v1'
assignment_statement_markers=()
for action in rewind-error rewind-prefix assign update store-index update-index expression call print; do
    assignment_statement_markers+=("$assignment_statement_marker $action")
done

check_assignment_diagnostics() {
    local stmt_marker=$assignment_statement_marker
    local operand='found symbol `;`'
    local terminator='expected `;`, found symbol `}`'
    local eof='minimal nuisc frontend expected value, found end of input'
    local target='assignment target is not supported yet'
    local compound='compound assignment target is not supported yet'

    # A committed operator owns its RHS and semicolon.
    reject_block "$1" "$2" '{ n = ; }' "$operand"
    trace_rejected_pattern "$2" "$stmt_marker assign"
    reject_block "$1" "$2" '{ n += ; }' "$operand"
    trace_rejected_pattern "$2" "$stmt_marker update"
    reject_block "$1" "$2" '{ n[0] = ; }' "$operand"
    trace_rejected_pattern "$2" "$stmt_marker store-index"
    reject_block "$1" "$2" '{ n[0] + /* gap */ = ; }' "$operand"
    trace_rejected_pattern "$2" "$stmt_marker update-index"
    reject_block "$1" "$2" '{ n = f(1, ); x }' 'found symbol `)`'
    reject_block "$1" "$2" '{ n = 3 }' "$terminator"
    reject_block "$1" "$2" '{ n *= 2 }' "$terminator"
    reject_block "$1" "$2" '{ n[0] = 4 }' "$terminator"
    reject_block "$1" "$2" '{ n[0] %= 2 }' "$terminator"
    reject_block "$1" "$2" '{ n =' "$eof" eof
    reject_block "$1" "$2" '{ n /=' "$eof" eof
    reject_block "$1" "$2" '{ n[0] =' "$eof" eof
    reject_block "$1" "$2" '{ n[0] +=' "$eof" eof
    reject_block "$1" "$2" '{ n = 2' 'expected `;`, found end of input' eof
    reject_block "$1" "$2" '{ n[0] -= 4' 'expected `;`, found end of input' eof

    # Malformed postfix probes rewind, then fail in the full expression reader.
    reject_block "$1" "$2" '{ n[] = 1; }' 'found symbol `]`'
    reject_block "$1" "$2" '{ n[1 = 2; }' 'expected `]`, found symbol `=`'
    trace_rejected_pattern "$2" "$stmt_marker rewind-error"
    reject_block "$1" "$2" '{ n[f(0] = 2; }' 'expected `)`, found symbol `]`'
    reject_block "$1" "$2" '{ n[1' 'expected `]`, found end of input' eof
    reject_block "$1" "$2" '{ f(1, }; }' 'found symbol `}`'
    reject_block "$1" "$2" '{ f(n }' 'expected `)`, found symbol `}`'
    reject_block "$1" "$2" '{ f(n) other; }' 'expected `;`, found identifier `other`'
    trace_rejected_pattern "$2" "$stmt_marker rewind-prefix" "$stmt_marker call"
    reject_block "$1" "$2" '{ f(n) + ; }' "$operand"
    reject_block "$1" "$2" '{ n. = 1; }' 'expected identifier, found symbol `=`'
    reject_block "$1" "$2" '{ n.x(1' 'expected `)`, found end of input' eof

    # After a whole expression, only plain = can commit a write.
    reject_block "$1" "$2" '{ n? = 1; }' "$target"
    reject_block "$1" "$2" '{ n + 1 = 4; }' "$target"
    trace_rejected_pattern "$2" "$stmt_marker rewind-prefix" "$stmt_marker late-assign"
    reject_block "$1" "$2" '{ n + 1 = ; }' "$operand"
    reject_block "$1" "$2" '{ n + 1 = 2 }' "$terminator"
    reject_block "$1" "$2" '{ n + 1 += 2; }' 'found symbol `=`'
    reject_block "$1" "$2" '{ !n = 2; }' "$target"
    trace_rejected_pattern "$2" "$stmt_marker rewind-error" "$stmt_marker late-assign"
    reject_block "$1" "$2" '{ n = /* gap */ = 2 = 3; }' "$target"
    trace_rejected_pattern "$2" "$stmt_marker rewind-prefix" "$stmt_marker late-assign"
    reject_block "$1" "$2" '{ n == ; }' "$operand"
    trace_rejected_pattern "$2" "$stmt_marker rewind-prefix"
    reject_block "$1" "$2" '{ n != ; }' "$operand"
    reject_block "$1" "$2" '{ n <= ; }' "$operand"
    reject_block "$1" "$2" '{ n >= ; }' "$operand"
    reject_block "$1" "$2" '{ n ^= 3; }' 'found symbol `=`'
    reject_block "$1" "$2" '{ n === 1; }' 'found symbol `=`'

    # Reject targets after consuming a complete RHS and terminator.
    reject_block "$1" "$2" '{ f(n) = 1; }' "$target"
    reject_block "$1" "$2" '{ f(n) += 1; }' "$compound"
    reject_block "$1" "$2" '{ f(n) = 1 }' "$terminator"
    reject_block "$1" "$2" '{ f(n) *= ; }' "$operand"
    reject_block "$1" "$2" '{ n.len = 1; }' '`.len` is read-only; assignment'
    reject_block "$1" "$2" '{ n.len += 1; }' '`.len` is read-only; compound assignment'
    reject_block "$1" "$2" '{ n.next += 1; }' 'compound assignment target `.next` is not supported yet'
    reject_block "$1" "$2" '{ n.field = 1; }' 'assignment target `.field` is not supported yet'
    reject_block "$1" "$2" '{ n.field *= 2; }' 'compound assignment target `.field` is not supported yet'
    reject_block "$1" "$2" '{ load_at(n) = 1; }' "$target"
    reject_block "$1" "$2" '{ load_at<i64>(n, 0) += 1; }' "$compound"
    reject_block "$1" "$2" '{ (n + n) = 1; }' "$target"
    reject_block "$1" "$2" '{ (n + n) *= 3; }' "$compound"

    # A bare print call is special only in statement position.
    reject_block "$1" "$2" '{ print(); n }' 'print requires exactly one argument'
    trace_rejected_pattern "$2" "$stmt_marker rewind-prefix" "$stmt_marker print"
    reject_block "$1" "$2" '{ print(n, 2); n }' 'print requires exactly one argument'
    reject_block "$1" "$2" '{ print<i64>(n); n }' 'print does not accept explicit generic arguments'
    reject_block "$1" "$2" '{ print<i64>(); n }' 'print does not accept explicit generic arguments'
    reject_block "$1" "$2" '{ print() n }' 'expected `;`, found identifier `n`'
    trace_rejected_pattern "$2" "$stmt_marker rewind-prefix" "$stmt_marker print"
    reject_block "$1" "$2" '{ print(1, 2) = n; }' "$target"
    reject_block "$1" "$2" '{ print(f(1); }' 'expected `)`, found symbol `;`'
    reject_block "$1" "$2" '{ print(n)' 'expected `;`, found end of input' eof

    # Valid syntax still reaches mutability, type and name checks.
    reject_block "$1" "$2" '{ let x = n; x = 1; x }' 'function `f` body cannot assign to immutable local `x`; declare it with `let mut` first'
    reject_block "$1" "$2" '{ let x = n; x += 1; x }' 'function `f` body cannot assign to immutable local `x`; declare it with `let mut` first'
    reject_block "$1" "$2" '{ let mut x = n; x = true; x }' 'binding `x` expected type `i64`, found `bool`'
    reject_block "$1" "$2" '{ let mut x = n; x += true; x }' 'binary `+` expects matching operand types, found `i64` and `bool`'
    reject_block "$1" "$2" '{ absent = n; n }' 'function `f` body cannot assign to unknown local `absent`'
    reject_block "$1" "$2" '{ not_found(n); n }' 'unknown function `not_found`'
    reject_block "$1" "$2" '{ n[0] = 1; n }' 'load/store target expects `ref Buffer` or `Slice<...>`, found `i64`'
    trace_rejected_pattern "$2" "$stmt_marker store-index"
    reject_block "$1" "$2" '{ n[0] += 1; n }' 'load/store target expects `ref Buffer` or `Slice<...>`, found `i64`'
    trace_rejected_pattern "$2" "$stmt_marker update-index"
    reject_block "$1" "$2" '{ if true { n[0] = x } n }' "$terminator"
    reject_block "$1" "$2" '{ let b = if true { f(n) = 3; n } else { n }; b }' "$target"
    echo "assignment-statements: 69 matching diagnostics for failed probes, writes, calls and target checks"
}

check_assignment_statements() {
    local stem=assignment_effects lane dir rc
    check_assignment_diagnostics "$1" "$2"
    check_standalone_pair "$1" "$2" "$stem" 30 \
        "${assignment_statement_markers[@]}" "${assignment_markers[@]}" "$equal_marker"
    local base="$work/$stem-stage0/out" index
    grep -Fxq '    total = (total + (n * 2))' "$base/$stem.ast.txt"
    grep -Fxq '    expr store_at(buf, slot(n), payload(total))' "$base/$stem.ast.txt"
    index=$(sed -n 's/^    let \([^ :]*\) = slot(n)$/\1/p' "$base/$stem.ast.txt")
    [[ -n $index && $index != *$'\n'* ]]
    grep -Fxq "    expr store_at(buf, $index, (load_at(buf, $index) + payload(n)))" "$base/$stem.ast.txt"
    grep -Fxq "    let $index: i64 = slot(n)" "$base/$stem.nir.txt"
    grep -Fxq '    expr (!gate(n))' "$base/$stem.ast.txt"
    grep -Fxq '    expr (n == bump(n))' "$base/$stem.ast.txt"
    grep -Fxq '    print 123' "$base/$stem.nir.txt"

    # A and C separate the plain and compound stores. Each must run I then V once.
    printf 'AIVCIV123\nGBZ' >"$work/assign.expected"
    for lane in stage0 candidate; do
        dir="$work/$stem-$lane"
        cmp "$work/assign.expected" "$dir/stdout"
        rc=0
        "$dir/out/$stem" x >"$dir/one.stdout" || rc=$?
        [[ $rc == 38 ]] || { echo "$lane: expected 38, got $rc" >&2; return 1; }
        cmp "$work/assign.expected" "$dir/one.stdout"
        rc=0
        "$dir/out/$stem" x y >"$dir/two.stdout" || rc=$?
        [[ $rc == 18 ]] || { echo "$lane: expected 18, got $rc" >&2; return 1; }
        cmp "$work/assign.expected" "$dir/two.stdout"
    done
    echo "assignment-statements: identical AST, NIR, YIR and LLVM; AIVCIV123/LF/GBZ with exits 30/38/18"

    # A second index evaluation selects a different cell. The RHS overwrites
    # the first, so a late load would also give the wrong result (97, not 17).
    check_standalone_pair "$1" "$2" assignment_writeback 17 \
        "$assignment_statement_marker update-index" "$assignment_statement_marker store-index"
    printf 'IV' >"$work/writeback.expected"
    for lane in stage0 candidate; do
        cmp "$work/writeback.expected" "$work/assignment_writeback-$lane/stdout"
    done
    echo "assignment-statements: one index before one RHS (IV); updated the original cell from 10 to 17"

    check_standalone_pair "$1" "$2" assignment_places 0 \
        "$assignment_statement_marker update-index" "$assignment_statement_marker store-index"
    # B/S mark the borrowed receiver and the slice offset. Only the final,
    # explicit read/write pair is allowed to call the index twice.
    printf 'BIVSIVIVIVIVIIV' >"$work/places.expected"
    for lane in stage0 candidate; do
        cmp "$work/places.expected" "$work/assignment_places-$lane/stdout"
    done
    echo "assignment-statements: borrowed receiver, slice offset, five operations and explicit calls verified"
}
