# Shared by the cold seed check and the two-compiler CLI comparison.
link_marker='statement-parse: selected nuis/link_statement_step_v1'
link_markers=()
for action in name annotation assign output input marker finish; do
    link_markers+=("$link_marker $action")
done

check_link_diagnostics() {
    local direction='link statement currently expects `output <expr>`, `input <expr>`, or `marker <expr>`'
    local empty='minimal nuisc frontend expected instantiate, string, integer, identifier, or grouped expression, found symbol `;`'
    local close='minimal nuisc frontend expected instantiate, string, integer, identifier, or grouped expression, found symbol `}`'
    local missing='minimal nuisc frontend expected value, found end of input'
    local no_semi='expected `;`, found end of input'

    reject_block "$1" "$2" '{ link = output n; }' 'expected identifier, found symbol `=`'
    trace_rejected_pattern "$2" "$link_marker name"
    reject_block "$1" "$2" '{ link true = input n; }' 'expected identifier, found identifier `true`'
    reject_block "$1" "$2" '{ link 7 = marker n; }' 'expected identifier, found integer `7`'
    reject_block "$1" "$2" '{ link' 'expected identifier, found end of input' eof

    reject_block "$1" "$2" '{ link p: = output n; }' 'expected identifier, found symbol `=`'
    reject_block "$1" "$2" '{ link p: Pipe<> = input n; }' 'expected identifier, found symbol `>`'
    trace_rejected_pattern "$2" "$link_marker annotation"
    reject_block "$1" "$2" '{ link p: Pipe<Window<i64> = output n; }' 'expected `>`, found symbol `=`'
    reject_block "$1" "$2" '{ link p: ref X. = output n; }' 'expected identifier, found symbol `=`'
    reject_block "$1" "$2" '{ link p: (i64 bool) = input n; }' 'expected `)`, found identifier `bool`'
    reject_block "$1" "$2" '{ link p: i64: i64 = input n; }' 'expected `=`, found symbol `:`'
    trace_rejected_pattern "$2" "$link_marker annotation" "$link_marker missing-equal"
    reject_block "$1" "$2" '{ link p:' 'expected identifier, found end of input' eof
    reject_block "$1" "$2" '{ link p: Pipe<i64' 'expected `>`, found end of input' eof

    reject_block "$1" "$2" '{ link p output n; }' 'expected `=`, found identifier `output`'
    trace_rejected_pattern "$2" "$link_marker name" "$link_marker missing-equal"
    reject_block "$1" "$2" '{ link p: Pipe<i64> input n; }' 'expected `=`, found identifier `input`'
    reject_block "$1" "$2" '{ link p == output n; }' "$direction"
    trace_rejected_pattern "$2" "$link_marker assign" "$link_marker missing-direction"
    reject_block "$1" "$2" '{ link p' 'expected `=`, found end of input' eof
    reject_block "$1" "$2" '{ link p: i64' 'expected `=`, found end of input' eof

    reject_block "$1" "$2" '{ link p = n; }' "$direction"
    reject_block "$1" "$2" '{ link p = output_pipe(n); }' "$direction"
    reject_block "$1" "$2" '{ link p: Marker = "tag"; }' "$direction"
    reject_block "$1" "$2" '{ link p = ; }' "$direction"
    reject_block "$1" "$2" '{ link p =' "$direction" eof
    trace_rejected_pattern "$2" "$link_marker missing-direction"

    reject_block "$1" "$2" '{ link p = output ; }' "$empty"
    trace_rejected_pattern "$2" "$link_marker output"
    reject_block "$1" "$2" '{ link p = input }' "$close"
    trace_rejected_pattern "$2" "$link_marker input"
    reject_block "$1" "$2" '{ link p = marker ; }' "$empty"
    trace_rejected_pattern "$2" "$link_marker marker"
    reject_block "$1" "$2" '{ link p = output n + ; }' "$empty"
    reject_block "$1" "$2" '{ link p = input look(n, }; }' "$close"
    reject_block "$1" "$2" '{ link p = marker ("tag"; }' 'expected `)`, found symbol `;`'
    reject_block "$1" "$2" '{ link p = output' "$missing" eof
    reject_block "$1" "$2" '{ link p = input' "$missing" eof
    reject_block "$1" "$2" '{ link p = marker' "$missing" eof

    reject_block "$1" "$2" '{ link p = output n }' 'expected `;`, found symbol `}`'
    trace_rejected_pattern "$2" "$link_marker output" "$link_marker missing-semicolon"
    reject_block "$1" "$2" '{ link p: i64 = input x link q = input y; }' 'expected `;`, found identifier `link`'
    trace_rejected_pattern "$2" "$link_marker input" "$link_marker missing-semicolon"
    reject_block "$1" "$2" '{ link p = marker "tag" extra; }' 'expected `;`, found identifier `extra`'
    trace_rejected_pattern "$2" "$link_marker marker" "$link_marker missing-semicolon"
    reject_block "$1" "$2" '{ link p = input x' "$no_semi" eof
    reject_block "$1" "$2" '{ link p = output n' "$no_semi" eof
    reject_block "$1" "$2" '{ link p = marker "tag"' "$no_semi" eof
    reject_block "$1" "$2" '{ if n == 0 { link p = input t } return 1; }' 'expected `;`, found symbol `}`'

    # Valid syntax must still reach the original Data and type checks.
    reject_block "$1" "$2" '{ link p: Marker = marker n; return 0; }' 'data_marker(...) currently expects a string literal'
    trace_rejected_pattern "$2" "$link_marker marker" "$link_marker finish"
    reject_block "$1" "$2" '{ link p: i64 = output n; return 0; }' 'binding `p` expected type `i64`, found `Pipe<i64>`'
    trace_rejected_pattern "$2" "$link_marker output" "$link_marker finish"
    reject_block "$1" "$2" '{ link p: bool = input data_output_pipe(n); return 0; }' 'binding `p` expected type `bool`, found `i64`'
    trace_rejected_pattern "$2" "$link_marker input" "$link_marker finish"
    reject_block "$1" "$2" '{ link p = input n; return 0; }' 'binding `p` requires an explicit type annotation in the current minimal frontend'
    reject_block "$1" "$2" '{ link p: Pipe<i64> = output absent; return n; }' 'unknown value `absent`'
    reject_block "$1" "$2" '{ link p: Marker<i64> = marker "cpu_to_shader"; return n; }' 'invalid type `Marker<i64>`: `Marker<...>` expects a nominal tag type, found `i64`'
    reject_block "$1" "$2" '{ link p: Pipe<Pipe<i64>> = output n; return n; }' 'invalid type `Pipe<Pipe<i64>>`: `Pipe<Pipe<...>>` is not a legal fabric primitive'
    reject_block "$1" "$2" '{ link p = output await f(n); return n; }' '`await` is only allowed inside `async fn`'
    echo "link-statements: 46 matching name, type, direction, payload and terminator diagnostics"
}

check_link_statements() {
    local seed=$1 candidate=$2 src="$root/scripts/bootstrap/fixtures/link_roundtrip.ns"
    check_link_diagnostics "$seed" "$candidate"
    check_frontend_dumps "$seed" "$candidate" "$src" link "$statement_entry_marker link" "${link_markers[@]}"
    grep -Fxq '    let pipe: Pipe<i64> = data_output_pipe((3 + (4 * 5)))' "$work/link-seed.ast"
    grep -Fxq '    let value = data_input_pipe(pipe)' "$work/link-seed.ast"
    grep -Fxq '    let value: i64 = data_input_pipe(pipe)' "$work/link-seed.nir"
    grep -Fxq '    let next: Marker = data_marker("link_next")' "$work/link-seed.nir"
    grep -Fxq '    let out: Pipe<i64> = data_output_pipe(((value + 2) * 2))' "$work/link-seed.nir"
    echo "link-statements: matched AST, NIR and YIR for typed and inferred Data links"
}
