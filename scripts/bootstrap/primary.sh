# One scalar decision before each primary and one after each parenthesis item.
primary_head='expression-parse: selected nuis/primary_step_v1'
primary_paren='expression-parse: selected nuis/primary_paren_v1'
primary_markers=()
for action in integer float text true false name lambda paren if match instantiate; do
    primary_markers+=("$primary_head $action")
done
for action in group comma next trailing finish; do
    primary_markers+=("$primary_paren $action")
done
# Only require the syntax actually used in the strict image and window sources.
primary_showcase=()
for action in integer text true false name lambda paren if match; do
    primary_showcase+=("$primary_head $action")
done
primary_showcase+=("$primary_paren group")

reject_primary() {
    reject_block "$1" "$2" "{ return $4" "$5" "${6:-}"
    trace_rejected_pattern "$2" "$3"
    check_no_unselected_readers "$work/pattern.log"
}

check_primary_diagnostics() {
    local bad="$primary_head unexpected" eof="$primary_head missing" close="$primary_paren missing-close"
    local missing='expected value, found end of input'
    local right='expected `)`, found symbol `]`'
    reject_primary "$1" "$2" "$bad" '-> n; }' 'found symbol `->`'
    reject_primary "$1" "$2" "$bad" '1 + ; }' 'found symbol `;`'
    reject_primary "$1" "$2" "$bad" '(); }' 'found symbol `)`'
    reject_primary "$1" "$2" "$bad" '(, n); }' 'found symbol `,`'
    reject_primary "$1" "$2" "$bad" '(n,,2); }' 'found symbol `,`'
    reject_primary "$1" "$2" "$bad" '(n, 2, ] ; }' 'found symbol `]`'
    reject_primary "$1" "$2" "$bad" '(n + ); }' 'found symbol `)`'
    reject_primary "$1" "$2" "$eof" '' "$missing" eof
    reject_primary "$1" "$2" "$eof" '(' "$missing" eof
    reject_primary "$1" "$2" "$eof" '(n,' "$missing" eof
    reject_primary "$1" "$2" "$close" '(n]; }' "$right"
    reject_primary "$1" "$2" "$close" '(n, 2]; }' "$right"
    reject_primary "$1" "$2" "$close" '(n 2); }' 'expected `)`, found integer `2`'
    reject_primary "$1" "$2" "$close" '(n, 2 n); }' 'expected `)`, found identifier `n`'
    reject_primary "$1" "$2" "$close" '(n' 'expected `)`, found end of input' eof
    reject_primary "$1" "$2" "$close" '(n, 2' 'expected `)`, found end of input' eof
    reject_primary "$1" "$2" "$primary_head instantiate" 'instantiate ; }' 'expected identifier, found symbol `;`'
    reject_primary "$1" "$2" "$primary_head instantiate" 'instantiate true X; }' 'expected identifier, found identifier `true`'
    reject_primary "$1" "$2" "$primary_head instantiate" 'instantiate cpu false; }' 'expected identifier, found identifier `false`'
    reject_primary "$1" "$2" "$primary_head instantiate" 'instantiate cpu' 'expected identifier, found end of input' eof
    reject_primary "$1" "$2" "$primary_head lambda" '|x i64| { x }; }' 'expected `:`, found identifier `i64`'
    reject_primary "$1" "$2" "$primary_head lambda" '|x: i64 { x }; }' 'expected `|`, found symbol `{`'
    reject_primary "$1" "$2" "$primary_head lambda" '|| -> i64 ; }' 'expected `{`, found symbol `;`'
    reject_primary "$1" "$2" "$primary_head lambda" '|x: i64| -> i64 { x + }; }' 'found symbol `}`'
    reject_primary "$1" "$2" "$primary_head if" 'if true { 1 }; }' '`if` expression currently requires `else`'
    reject_primary "$1" "$2" "$primary_head if" 'if let 1 = n { 1 }; }' '`if let` expression currently requires `else`'
    reject_primary "$1" "$2" "$primary_head if" 'if n { 2 } else 3; }' 'expected `{`, found integer `3`'
    reject_primary "$1" "$2" "$primary_head match" 'match n { _ = n }; }' 'expected `>`, found identifier `n`'
    reject_primary "$1" "$2" "$primary_head match" 'match n { _ => 3 }; }' 'expected `{`, found integer `3`'
    reject_primary "$1" "$2" "$primary_head match" 'match n { _ => { n + } }; }' 'found symbol `}`'
    echo "primary: 30 matching diagnostics, including empty groups, missing closers and EOF"
}

# Native packaging adds target contracts outside the function. Compare the
# complete dumps across compilers, and just the function graph across modes.
primary_function_graph() {
    awk '
        /^function-node / { node[$3] = 1 }
        /^function[- ]/ || ($2 in node) || ($1 == "edge" && ($3 in node) && ($4 in node))
        $1 == "cpu.instantiate_unit" && ($2 in node) { instance = 1 }
        END { if (!instance) exit 1 }
    ' "$1"
}

check_primaries() {
    local stem=primary_values lane dir argc rc
    local args=(x y) expected=(45 78 111) labels=(A B C)
    check_primary_diagnostics "$1" "$2"
    check_standalone_pair "$1" "$2" "$stem" "${expected[0]}" "${primary_markers[@]}"
    check_frontend_dumps "$1" "$2" "$work/$stem.ns" "$stem" "${primary_markers[@]}"
    local base="$work/$stem-stage0/out"
    primary_function_graph "$work/$stem-seed.yir" >"$work/primary.dump.graph"
    primary_function_graph "$base/$stem.yir" >"$work/primary.native.graph"
    cmp "$work/primary.dump.graph" "$work/primary.native.graph"
    grep -Fxq '    let unit: Instance<CpuWorker> = instantiate cpu CpuWorker' "$base/$stem.ast.txt"
    grep -Fq 'let pair: Tuple<i64, Tuple<i64>> = Tuple { 0: (|x: i64|' "$base/$stem.ast.txt"
    grep -Fxq '    let bonus: i64 = if first { 2 } else { match n { 2 => { 4 }, _ => { 6 } } }' "$base/$stem.ast.txt"
    grep -Fxq '  fn __lambda_main_0() -> i64' "$base/$stem.nir.txt"
    grep -Fxq '  fn __lambda_main_1(x: i64) -> i64' "$base/$stem.nir.txt"
    for lane in stage0 candidate; do
        dir="$work/$stem-$lane"
        for argc in 0 1 2; do
            if [[ $argc != 0 ]]; then
                rc=0
                "$dir/out/$stem" "${args[@]:0:argc}" >"$dir/stdout" || rc=$?
                [[ $rc == "${expected[argc]}" ]] || { echo "$lane: unexpected primary result: $rc" >&2; return 1; }
            fi
            printf '%s' "${labels[argc]}" >"$work/primary.expected"
            cmp "$work/primary.expected" "$dir/stdout"
        done
    done
    echo "primary: identical AST, NIR, YIR and LLVM; native A/45 B/78 C/111"
}
