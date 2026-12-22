# Each action must be used while reading the component itself, not just a fixture.
control_marker='statement-parse: selected nuis/control_statement_step_v1'
control_markers=()
for action in if if-let while while-let loop finish else-block else-if; do
    control_markers+=("$control_marker $action")
done
if_value_marker='expression-parse: selected nuis/if_expression_step_v1'
if_value_markers=()
for action in condition binding else-block else-if; do
    if_value_markers+=("$if_value_marker $action")
done
# Both missing-else results are valid during a speculative block tail probe.
control_markers+=("${if_value_markers[@]}" "$if_value_marker missing-else" "$if_value_marker missing-let-else")

check_control_diagnostics() {
    local value='minimal nuisc frontend expected instantiate, string, integer, identifier, or grouped expression, found symbol `{`'
    local equal='expected `=`, found identifier `n`'
    local pattern='expected `true`, `false`, integer literal, integer range, struct field pattern, or `_` in match arm pattern, found symbol `=`'
    local if_wildcard='`if let _ = ...` is irrefutable; use the body directly'
    local alternatives='minimal `match` does not allow `_` inside multi-pattern arms; use a final standalone `_ => ...` arm'
    local body='expected `{`, found identifier `n`'
    local missing='minimal nuisc frontend expected value, found end of input'
    local missing_pattern='unexpected end of input in match arm pattern'
    local missing_body='expected `{`, found end of input'

    reject_block "$1" "$2" '{ if {} }' "$value"
    reject_block "$1" "$2" '{ if n {} else while n {} }' 'expected `{`, found identifier `while`'
    trace_rejected_pattern "$2" "$control_marker if" "$control_marker else-block"
    reject_block "$1" "$2" '{ if let true n {} }' "$equal"
    reject_block "$1" "$2" '{ if let = n {} }' "$pattern"
    reject_block "$1" "$2" '{ if let 1 = {} }' "$value"
    reject_block "$1" "$2" '{ if let _ = n {} }' "$if_wildcard"
    reject_block "$1" "$2" '{ if let 1 = n return 2; }' 'expected `{`, found identifier `return`'
    reject_block "$1" "$2" '{ if let 1 | _ = n {} }' "$alternatives"
    reject_block "$1" "$2" '{ if true {} else if {} }' "$value"
    reject_block "$1" "$2" '{ if true {} else if let true n {} }' "$equal"
    reject_block "$1" "$2" '{ if let 1 = n {} else if let _ = n {} }' "$if_wildcard"
    trace_rejected_pattern "$2" "$control_marker if-let" "$control_marker else-if"
    reject_block "$1" "$2" '{ if true {} else if true {} else 3 }' 'expected `{`, found integer `3`'

    reject_block "$1" "$2" '{ while {} }' "$value"
    reject_block "$1" "$2" '{ while true n }' "$body"
    reject_block "$1" "$2" '{ while let = n {} }' "$pattern"
    reject_block "$1" "$2" '{ while let _ = n {} }' '`while let _ = ...` is irrefutable; use `loop` instead'
    trace_rejected_pattern "$2" "$control_marker while-let"
    reject_block "$1" "$2" '{ while let Some(x) n {} }' "$equal"
    reject_block "$1" "$2" '{ while let 1 = {} }' "$value"
    reject_block "$1" "$2" '{ while let 1 = n break; }' 'expected `{`, found identifier `break`'
    reject_block "$1" "$2" '{ while let 1 | _ = n {} }' "$alternatives"
    reject_block "$1" "$2" '{ while let true = f(1 {} }' 'expected `)`, found symbol `{`'
    reject_block "$1" "$2" '{ while let 1 = n { continue } }' 'expected `;`, found symbol `}`'
    reject_block "$1" "$2" '{ loop n }' "$body"
    trace_rejected_pattern "$2" "$control_marker loop"
    reject_block "$1" "$2" '{ if let 1 = n {} else if true {} else loop {} }' 'expected `{`, found identifier `loop`'

    reject_block "$1" "$2" '{ if' "$missing" eof
    reject_block "$1" "$2" '{ if let' "$missing_pattern" eof
    reject_block "$1" "$2" '{ if true {} else' "$missing_body" eof
    reject_block "$1" "$2" '{ if true {} else if' "$missing" eof
    trace_rejected_pattern "$2" "$control_marker else-if"
    reject_block "$1" "$2" '{ if true {} else if let true =' "$missing" eof
    reject_block "$1" "$2" '{ if true {} else if let 1 = n' "$missing_body" eof
    reject_block "$1" "$2" '{ while' "$missing" eof
    reject_block "$1" "$2" '{ while let' "$missing_pattern" eof
    reject_block "$1" "$2" '{ while let 1 =' "$missing" eof
    reject_block "$1" "$2" '{ while let 1 = n' "$missing_body" eof
    trace_rejected_pattern "$2" "$control_marker while-let"
    reject_block "$1" "$2" '{ while let 1 = n { break;' "$missing" eof
    reject_block "$1" "$2" '{ loop' "$missing_body" eof

    reject_block "$1" "$2" '{ let x = if n == 1 { 2 } else if let 2 = n { 3 }; }' '`if let` expression currently requires `else`'
    trace_rejected_pattern "$2" "$if_value_marker else-if" "$if_value_marker missing-let-else"
    reject_block "$1" "$2" '{ let x = if let 1 = n { 2 } else if n == 3 { 4 }; }' '`if` expression currently requires `else`'
    trace_rejected_pattern "$2" "$if_value_marker else-if" "$if_value_marker missing-else"
    reject_block "$1" "$2" '{ return if let 1 = n { 2 } else if let _ = n { 3 } else { 4 }; }' '`if let _ = ...` is irrefutable; use the value directly'
    reject_block "$1" "$2" '{ return if true { n } else if let 2 n { 3 } else { 4 }; }' "$equal"
    reject_block "$1" "$2" '{ return if true { n } else while n {} }' 'expected `{`, found identifier `while`'
    reject_block "$1" "$2" '{ return if let 1 = n { 2 } else if {} }' "$value"
    reject_block "$1" "$2" '{ let x = if let 1 = n { n } else 2; }' 'expected `{`, found integer `2`'
    reject_block "$1" "$2" '{ return if let 1 = n { n } else if let 2 = {} }' "$value"
    reject_block "$1" "$2" '{ return if let' "$missing_pattern" eof
    reject_block "$1" "$2" '{ return if let false = n { 2 }' '`if let` expression currently requires `else`' eof
    reject_block "$1" "$2" '{ return if true { n } else if' "$missing" eof
    reject_block "$1" "$2" '{ return if true { n } else if let 1 = n { n } else' "$missing_body" eof
    echo "control-flow: 36 statement and 12 expression diagnostics match, including chained heads, bindings and EOF"
}

check_control_flow() {
    local base lane rc dir
    check_control_diagnostics "$1" "$2"

    # Successful expression tails must not be replayed as control statements.
    check_list_program "$1" "$2" control_values 12 26 46 \
        "${if_value_markers[@]}" "$block_step_marker implicit-return"
    if grep -Fq "$control_marker " "$work/check.log" "$work/control_values-candidate/log"; then
        echo "a successful if expression entered the statement reader" >&2
        return 1
    fi
    base="$work/control_values-stage0/out"
    grep -Fq 'let score: i64 = if (n == 1) { 11 } else { match packet' "$base/control_values.ast.txt"
    grep -Fq 'return match score { 11 => { (score + 1) }, _ => { if (score == 24)' "$base/control_values.ast.txt"
    grep -Fq 'then return (score + 1)' "$base/control_values.nir.txt"

    check_list_program "$1" "$2" control_branches 11 24 43 \
        "$control_marker if" "$control_marker if-let" "$control_marker else-if" \
        "$control_marker else-block" "$control_marker finish" "$statement_entry_marker control"
    base="$work/control_branches-stage0/out"
    grep -Fxq '    if (n <= 4)' "$base/control_branches.ast.txt"
    grep -Fxq '      then if ...' "$base/control_branches.ast.txt"
    grep -Fxq '    return 99' "$base/control_branches.nir.txt"
    for lane in stage0 candidate; do
        dir="$work/control_branches-$lane"
        rc=0
        "$dir/out/control_branches" x y z >"$dir/last.stdout" || rc=$?
        [[ $rc -eq 80 && ! -s "$dir/last.stdout" ]] || { echo "$lane: final else-if returned $rc" >&2; return 1; }
        rc=0
        "$dir/out/control_branches" x y z w >"$dir/skip.stdout" || rc=$?
        [[ $rc -eq 99 && ! -s "$dir/skip.stdout" ]] || { echo "$lane: outer fallthrough returned $rc" >&2; return 1; }
    done

    check_list_program "$1" "$2" control_loops 11 23 36 \
        "$control_marker while" "$control_marker while-let" "$control_marker loop"
    base="$work/control_loops-stage0/out"
    grep -Fxq '      do match ...' "$base/control_loops.ast.txt"
    grep -Fxq '    while (i < n)' "$base/control_loops.ast.txt"
    grep -Fxq '      do break' "$base/control_loops.ast.txt"
    grep -Fxq '      do if ...' "$base/control_loops.nir.txt"
    echo "statement-parse: mixed chain 11/24/43/80/99; counted and payload loops 11/23/36"
}
