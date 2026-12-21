# The seed must exercise these actions while compiling its own successor.
destructure_field_marker='statement-parse: selected nuis/destructure_field_step_v1'
destructure_field_markers=()
for action in field shorthand colon rename ignore nested typed comma finish; do
    destructure_field_markers+=("$destructure_field_marker $action")
done

reject_destructure() {
    local source="struct P { x: i64 } fn f(p: P) -> i64 { let $3"
    if [[ ${5:-} == eof ]]; then
        reject_type_list "$1" "$2" "$source" "$4" eof
    else
        reject_type_list "$1" "$2" "$source = p; return 0; }" "$4"
    fi
}

check_destructure_diagnostics() {
    reject_destructure "$1" "$2" '{}' \
        'destructuring let pattern requires at least one field'
    reject_destructure "$1" "$2" 'P { x: {} }' \
        'nested destructuring let pattern requires at least one field'
    reject_destructure "$1" "$2" '{ x: Box<i64> {} }' \
        'nested destructuring let pattern requires at least one field'
    reject_destructure "$1" "$2" '{ x: _, x: }' \
        'duplicate field `x` in destructuring let pattern'
    trace_rejected_pattern "$2" "$destructure_field_marker duplicate-field"
    reject_destructure "$1" "$2" '{ p: { x, x: n } }' \
        'duplicate field `x` in destructuring let pattern'
    reject_destructure "$1" "$2" '{ x, y: x }' \
        'duplicate binding `x` in destructuring let pattern'
    trace_rejected_pattern "$2" "$destructure_field_marker duplicate-binding"
    reject_destructure "$1" "$2" '{ x: y, y z }' \
        'duplicate binding `y` in destructuring let pattern'
    reject_destructure "$1" "$2" '{ x: { a: n }, y: Box<i64> { b: n } }' \
        'duplicate binding `n` in destructuring let pattern'
    reject_destructure "$1" "$2" '{ b, a, p: { a, b } }' \
        'duplicate binding `a` in destructuring let pattern'
    reject_destructure "$1" "$2" '{ x, p: P { y: x, z: n, n } }' \
        'duplicate binding `n` in destructuring let pattern'
    reject_destructure "$1" "$2" '{ x, p: { y: x z } }' \
        'expected `}`, found identifier `z`'
    reject_destructure "$1" "$2" '{ x y }' \
        'expected `}`, found identifier `y`'
    reject_destructure "$1" "$2" '{ x,, y }' \
        'expected identifier, found symbol `,`'
    reject_destructure "$1" "$2" '{ true: x }' \
        'expected identifier, found identifier `true`'
    reject_destructure "$1" "$2" '{ x: true }' \
        'expected identifier, `_`, or nested destructuring pattern, found identifier `true`'
    trace_rejected_pattern "$2" "$destructure_field_marker bad-binding"
    reject_destructure "$1" "$2" '{ x: 17 }' \
        'expected identifier, `_`, or nested destructuring pattern, found integer `17`'
    reject_destructure "$1" "$2" '{ x: }' \
        'expected identifier, `_`, or nested destructuring pattern, found symbol `}`'
    reject_destructure "$1" "$2" '{ x: a | b }' \
        'expected `}`, found symbol `|`'
    reject_destructure "$1" "$2" '{ x: _ { y } }' \
        'expected `}`, found symbol `{`'
    reject_destructure "$1" "$2" '{ x: Box<i64,> { y } }' \
        'expected identifier, found symbol `>`'
    reject_destructure "$1" "$2" '{ x: Box<i64> }' \
        'expected `{`, found symbol `}`'
    reject_destructure "$1" "$2" '{ x:' \
        'expected identifier, `_`, or nested destructuring pattern, found end of input' eof
    reject_destructure "$1" "$2" '{ x,' \
        'expected identifier, found end of input' eof
    reject_destructure "$1" "$2" '{ x: P { y }' \
        'expected `}`, found end of input' eof
    reject_destructure "$1" "$2" '{ x: Box<' \
        'expected identifier, found end of input' eof
    reject_destructure "$1" "$2" '{ missing: _ }' \
        'type `P` has no field `missing` for destructuring let'
    reject_destructure "$1" "$2" '{ x: P { x } }' \
        'nested destructuring field `x` expects `P`, found `i64`'
    echo "statement-parse: 27 matching destructuring let diagnostics including nested collisions and EOF"
}

check_destructure_fields() {
    local base
    check_destructure_diagnostics "$1" "$2"
    check_list_program "$1" "$2" destructure_fields 18 25 32 "${destructure_field_markers[@]}"
    base="$work/destructure_fields-stage0/out"
    grep -Fq 'let Packet { row: { sample: Reading<i64> { value: reading, unused: _ }, scale }, bias, unused: _ } = p' "$base/destructure_fields.ast.txt"
    grep -Fq 'let reading: i64 = p.row.sample.value' "$base/destructure_fields.nir.txt"
    grep -Fq 'let scale: i64 = p.row.scale' "$base/destructure_fields.nir.txt"
    if grep -Eq '^cpu\.field .* unused$' "$base/destructure_fields.yir"; then
        echo "ignored field was projected" >&2; return 1
    fi

    check_list_program "$1" "$2" destructure_siblings 21 37 53 "${destructure_field_markers[@]}"
    base="$work/destructure_siblings-stage0/out"
    grep -Fq 'let { end: { y, x: weight }, start: Point { x, y: _ } } = edge' "$base/destructure_siblings.ast.txt"
    grep -Fq 'let weight: i64 = edge.end.x' "$base/destructure_siblings.nir.txt"
    grep -Fq 'let again: i64 = edge.start.x' "$base/destructure_siblings.nir.txt"
}
