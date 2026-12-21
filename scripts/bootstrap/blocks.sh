# The block reader must distinguish a parsed prefix from a failed tail probe.
block_step_marker='statement-parse: selected nuis/block_step_v1'
block_step_markers=()
for action in finish statement keyword try-tail rewind-prefix rewind-error implicit-return control-value; do
    block_step_markers+=("$block_step_marker $action")
done

reject_block() {
    reject_type_list "$1" "$2" "fn f(n: i64) -> i64 $3" "$4" "${5:-}"
}

check_block_diagnostics() {
    local semicolon='expected `;`, found symbol `}`'
    local missing='minimal nuisc frontend expected value, found end of input'
    local target='assignment target is not supported yet'

    reject_block "$1" "$2" '{ let x = 1 }' "$semicolon"
    reject_block "$1" "$2" '{ const x: i64 = 1 }' "$semicolon"
    reject_block "$1" "$2" '{ let mut x = 2; x = 3 }' "$semicolon"
    reject_block "$1" "$2" '{ let mut x = n; x += 2 }' "$semicolon"
    trace_rejected_pattern "$2" "$block_step_marker rewind-error"
    reject_block "$1" "$2" '{ return n }' "$semicolon"
    reject_block "$1" "$2" '{ n n }' 'expected `;`, found identifier `n`'
    trace_rejected_pattern "$2" "$block_step_marker rewind-prefix"
    reject_block "$1" "$2" '{ n; + }' 'found symbol `+`'
    reject_block "$1" "$2" '{ ; }' 'found symbol `;`'
    reject_block "$1" "$2" '{ f(n }' 'expected `)`, found symbol `}`'
    reject_block "$1" "$2" '{ (n + ) }' 'found symbol `)`'
    reject_block "$1" "$2" '{ print(1, 2); n }' 'print requires exactly one argument'
    reject_block "$1" "$2" '{ f(n) = 3; n }' "$target"
    reject_block "$1" "$2" '{ n + 1 = 3; n }' "$target"

    reject_block "$1" "$2" '{ if true { 1 } }' "$semicolon"
    trace_rejected_pattern "$2" "$block_step_marker rewind-error"
    reject_block "$1" "$2" '{ if true { 1 } else { 2 }; n }' "$semicolon"
    trace_rejected_pattern "$2" "$block_step_marker rewind-prefix"
    reject_block "$1" "$2" '{ if true { 1 } else { 2 } n }' "$semicolon"
    reject_block "$1" "$2" '{ if true { return 1 } else { 2 } }' "$semicolon"
    reject_block "$1" "$2" '{ if true { return n; } else 3 }' 'expected `{`, found integer `3`'
    reject_block "$1" "$2" '{ if true n }' 'expected `{`, found identifier `n`'
    reject_block "$1" "$2" '{ if let _ = n { 1 } else { 2 } }' \
        '`if let _ = ...` is irrefutable; use the body directly'
    trace_rejected_pattern "$2" "$block_step_marker rewind-error"

    reject_block "$1" "$2" '{ let x: i64 = if true { n }; x }' \
        '`if` expression currently requires `else`'
    reject_block "$1" "$2" '{ let x: i64 = if true { n n } else { 0 }; x }' \
        'expected `;`, found identifier `n`'
    reject_block "$1" "$2" '{ let x: i64 = if true { 1 } else { return 2 }; x }' "$semicolon"
    reject_block "$1" "$2" '{ let x: i64 = if let _ = n { 1 } else { 2 }; x }' \
        '`if let _ = ...` is irrefutable; use the value directly'
    reject_block "$1" "$2" '{ let x: i64 = if true { f(1 } else { 3 }; x }' \
        'expected `)`, found symbol `}`'

    reject_block "$1" "$2" '{ match n { _ => { n } } n }' "$semicolon"
    trace_rejected_pattern "$2" "$block_step_marker rewind-prefix"
    reject_block "$1" "$2" '{ match n { _ => { n } }; n }' "$semicolon"
    reject_block "$1" "$2" '{ match n { _ => { return 2 } } }' "$semicolon"
    reject_block "$1" "$2" '{ match n { _ => n } }' 'expected `{`, found identifier `n`'
    reject_block "$1" "$2" '{ let x: i64 = match n { _ => { n n } }; x }' \
        'expected `;`, found identifier `n`'
    reject_block "$1" "$2" '{ let x: i64 = match n { 1 => { n }, _ => { f( } }; x }' 'found symbol `}`'

    reject_block "$1" "$2" '{ while true { n } n }' "$semicolon"
    reject_block "$1" "$2" '{ while true { break } n }' "$semicolon"
    reject_block "$1" "$2" '{ loop { continue } n }' "$semicolon"
    reject_block "$1" "$2" '{ loop { if true { n } } }' "$semicolon"
    reject_block "$1" "$2" '{ link v = n; n }' \
        'link statement currently expects `output <expr>`, `input <expr>`, or `marker <expr>`'
    reject_block "$1" "$2" '{ mod cpu Nested {} }' \
        'nested mod definitions are not allowed in function bodies; put this `mod` at top-level'
    reject_block "$1" "$2" '{ |x: i64| -> i64 { x y } }' 'expected `;`, found identifier `y`'
    reject_block "$1" "$2" '{ let g = |x: i64| -> i64 { return x }; n }' "$semicolon"
    reject_block "$1" "$2" '{ if true { print(n); } else { 2 } }' \
        '`if` expression branch currently requires either a tail expression result or terminal loop control'
    reject_block "$1" "$2" 'n' 'expected `{`, found identifier `n`'

    reject_block "$1" "$2" '{' "$missing" eof
    trace_rejected_pattern "$2" "$block_step_marker rewind-error"
    reject_block "$1" "$2" '{ n' 'expected `;`, found end of input' eof
    trace_rejected_pattern "$2" "$block_step_marker rewind-prefix"
    reject_block "$1" "$2" '{ x = 1;' "$missing" eof
    reject_block "$1" "$2" '{ if true {' "$missing" eof
    reject_block "$1" "$2" '{ if true { return 4; }' "$missing" eof
    reject_block "$1" "$2" '{ let x: i64 = if true { 1 } else { 2' 'expected `;`, found end of input' eof
    reject_block "$1" "$2" '{ match n { _ => { n' 'expected `;`, found end of input' eof
    reject_block "$1" "$2" '{ return' "$missing" eof
    reject_block "$1" "$2" '{ let g = |x: i64| -> i64 { x' 'expected `;`, found end of input' eof
    reject_block "$1" "$2" '{ f(' "$missing" eof
    reject_block "$1" "$2" '{ while true { break;' "$missing" eof
    echo "statement-parse: 52 matching block diagnostics including both rewinds and EOF"
}

check_block_effects() {
    local dir rc
    cp "$root/scripts/bootstrap/fixtures/block_effects.ns" "$work/block_effects.ns"
    build_standalone "$2" effects-candidate block_effects 9 \
        "$block_step_marker rewind-prefix" "$block_step_marker rewind-error"
    build_standalone "$1" effects-stage0 block_effects 9
    compare_handoffs "$work/effects-stage0/out" "$work/effects-candidate/out" block_effects
    cmp "$work/effects-stage0/out/block_effects.ll" "$work/effects-candidate/out/block_effects.ll"
    cmp "$work/effects-stage0/out/nuis.doc-index.json" "$work/effects-candidate/out/nuis.doc-index.json"
    printf PT >"$work/block-tail.expected"
    printf PF >"$work/block-early.expected"
    for dir in "$work/effects-stage0" "$work/effects-candidate"; do
        cmp "$work/block-tail.expected" "$dir/stdout"
        rc=0
        "$dir/out/block_effects" x >"$dir/early.stdout" || rc=$?
        [[ $rc -eq 17 ]] || { echo "block early exit returned $rc, expected 17" >&2; return 1; }
        cmp "$work/block-early.expected" "$dir/early.stdout"
        rc=0
        "$dir/out/block_effects" x y >"$dir/tail.stdout" || rc=$?
        [[ $rc -eq 9 ]] || { echo "block tail returned $rc, expected 9" >&2; return 1; }
        cmp "$work/block-tail.expected" "$dir/tail.stdout"
    done
    echo "statement-parse: both rewinds preserved exactly one prefix write; PT/PF/PT with exits 9/17/9"
}

check_blocks() {
    local base
    check_block_diagnostics "$1" "$2"
    check_list_program "$1" "$2" block_tails 13 28 41 "${block_step_markers[@]}"
    base="$work/block_tails-stage0/out"
    grep -Fq 'let bonus: i64 = if (n == 2) { let part = (n + 1) (part * 2) } else { match n' "$base/block_tails.ast.txt"
    grep -Fq 'return (base + bonus)' "$base/block_tails.ast.txt"
    grep -Fq 'then let bonus: i64 = (part * 2)' "$base/block_tails.nir.txt"
    check_list_program "$1" "$2" block_rewind 16 34 50 "${block_step_markers[@]}"
    base="$work/block_rewind-stage0/out"
    grep -Fq 'arm 1 {}' "$base/block_rewind.ast.txt"
    grep -Fq 'then return (step * 10)' "$base/block_rewind.nir.txt"
    grep -Fq 'return (value * 2)' "$base/block_rewind.nir.txt"
    check_block_effects "$1" "$2"
}
