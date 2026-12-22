# Only the missing terminator is unreachable while manufacturing a valid seed.
simple_marker='statement-parse: selected nuis/simple_statement_step_v1'
simple_markers=()
for action in return break continue await empty-return return-value finish; do
    simple_markers+=("$simple_marker $action")
done

check_simple_diagnostics() {
    local missing='minimal nuisc frontend expected value, found end of input'
    local expression='minimal nuisc frontend expected instantiate, string, integer, identifier, or grouped expression, found symbol'
    local no_value="$expression "'`;`'
    local closed="$expression "'`}`'
    local end='expected `;`, found end of input'
    local brace='expected `;`, found symbol `}`'
    local sync='`await` is only allowed inside `async fn`'

    reject_block "$1" "$2" '{ return n x; }' 'expected `;`, found identifier `x`'
    trace_rejected_pattern "$2" "$simple_marker return-value" "$simple_marker missing-semicolon"
    reject_block "$1" "$2" '{ return (n; }' 'expected `)`, found symbol `;`'
    reject_block "$1" "$2" '{ return 1 + ; }' "$no_value"
    reject_block "$1" "$2" '{ return }' "$closed"
    reject_block "$1" "$2" '{ return; return }' "$closed"
    trace_rejected_pattern "$2" "$simple_marker empty-return" "$simple_marker return-value"
    reject_block "$1" "$2" '{ if true { return 7 } }' "$brace"
    reject_block "$1" "$2" '{ return await; }' "$no_value"
    reject_block "$1" "$2" '{ return' "$missing" eof
    trace_rejected_pattern "$2" "$simple_marker return" "$simple_marker return-value"
    reject_block "$1" "$2" '{ return 7' "$end" eof
    printf '%s\n' 'mod cpu Main { fn main() -> i64 { return; } }' >"$work/rejected.ns"
    compare_rejection "$1" "$2" 'entry function `main` has a return type but produced no result node'

    reject_block "$1" "$2" '{ break 1; }' 'expected `;`, found integer `1`'
    reject_block "$1" "$2" '{ loop { break } }' "$brace"
    trace_rejected_pattern "$2" "$simple_marker break" "$simple_marker missing-semicolon"
    reject_block "$1" "$2" '{ loop { break return 1; } }' 'expected `;`, found identifier `return`'
    reject_block "$1" "$2" '{ loop { if n == 0 { continue; } break 3; } }' 'expected `;`, found integer `3`'
    reject_block "$1" "$2" '{ loop { break' "$end" eof
    printf '%s\n' 'mod cpu Main { fn main() { break; } }' >"$work/rejected.ns"
    compare_rejection "$1" "$2" '`break` is currently lowered only as terminal loop control'

    reject_block "$1" "$2" '{ continue n; }' 'expected `;`, found identifier `n`'
    reject_block "$1" "$2" '{ while true { continue } }' "$brace"
    trace_rejected_pattern "$2" "$simple_marker continue" "$simple_marker missing-semicolon"
    reject_block "$1" "$2" '{ while true { continue break; } }' 'expected `;`, found identifier `break`'
    reject_block "$1" "$2" '{ loop { if n == 0 { break; } continue 3; } }' 'expected `;`, found integer `3`'
    reject_block "$1" "$2" '{ loop { continue' "$end" eof
    printf '%s\n' 'mod cpu Main { fn main() { continue; } }' >"$work/rejected.ns"
    compare_rejection "$1" "$2" '`continue` is currently lowered only as terminal loop control'

    reject_block "$1" "$2" '{ await; }' "$no_value"
    trace_rejected_pattern "$2" "$block_step_marker rewind-error" "$simple_marker await"
    reject_block "$1" "$2" '{ await (n; }' 'expected `)`, found symbol `;`'
    reject_block "$1" "$2" '{ await n + ; }' "$no_value"
    reject_block "$1" "$2" '{ await await; }' "$no_value"
    reject_block "$1" "$2" '{ await f(1, }' "$closed"
    reject_block "$1" "$2" '{ await f(n) n; }' 'expected `;`, found identifier `n`'
    trace_rejected_pattern "$2" "$block_step_marker rewind-prefix" "$simple_marker await" "$simple_marker missing-semicolon"
    reject_block "$1" "$2" '{ while true { await f() } }' "$brace"
    reject_block "$1" "$2" '{ await f(n); }' "$sync"
    trace_rejected_pattern "$2" "$simple_marker await" "$simple_marker finish"
    reject_block "$1" "$2" '{ await f(n) }' "$sync"
    reject_block "$1" "$2" '{ return await f(); }' "$sync"
    reject_block "$1" "$2" '{ await' "$missing" eof
    reject_block "$1" "$2" '{ await n +' "$missing" eof
    reject_block "$1" "$2" '{ await f(n)' "$end" eof
    printf '%s\n' 'mod cpu Main { async fn main() -> i64 { await unknown(); return 3; } }' >"$work/rejected.ns"
    compare_rejection "$1" "$2" 'unknown function `unknown`'
    echo "simple-statements: 36 matching diagnostics including missing operands, terminators, context and EOF"
}

check_simple_statements() {
    local base lane
    check_simple_diagnostics "$1" "$2"

    check_list_program "$1" "$2" simple_loop 12 27 32 \
        "$simple_marker break" "$simple_marker continue" "$simple_marker return-value" "$simple_marker finish"
    grep -Fxq '    return (total + i)' "$work/simple_loop-stage0/out/simple_loop.ast.txt"

    # Await an async call, then a whole binary expression. A write after the
    # empty return remains in the AST but must not reach stdout.
    check_standalone_pair "$1" "$2" simple_await 0 \
        "$simple_marker await" "$simple_marker empty-return" "$simple_marker finish" "$block_step_marker rewind-prefix"
    base="$work/simple_await-stage0/out/simple_await"
    grep -Fxq '    await signal()' "$base.ast.txt"
    grep -Fxq '    await (host_stdout_write(text_handle("C")) + 3)' "$base.ast.txt"
    grep -Fxq '    return' "$base.nir.txt"
    grep -Fxq '    expr host_stdout_write(text_handle("X"))' "$base.ast.txt"

    check_standalone_pair "$1" "$2" simple_tail 34 \
        "$simple_marker return" "$simple_marker return-value" "$block_step_marker implicit-return"
    if grep -Fxq "$simple_marker await" "$work/check.log" "$work/simple_tail-candidate/log"; then
        echo "expression await entered the statement reader" >&2; return 1
    fi
    base="$work/simple_tail-stage0/out/simple_tail"
    grep -Fxq '    return (await value() + 1)' "$base.ast.txt"
    grep -Fxq '    return (await relay() + 2)' "$base.ast.txt"
    printf BAC >"$work/await.expected"
    printf BT >"$work/tail.expected"
    for lane in stage0 candidate; do
        cmp "$work/await.expected" "$work/simple_await-$lane/stdout"
        cmp "$work/tail.expected" "$work/simple_tail-$lane/stdout"
    done
    echo "simple-statements: loop exits 12/27/32; await statements BAC (0), explicit and tail await BT (34)"
}
