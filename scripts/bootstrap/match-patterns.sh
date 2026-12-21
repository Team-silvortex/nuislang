# Both the component's own main and the application must exercise the
# native reader in both positions, including a guard with logical ||.
match_pattern_markers=()
for action in wildcard boolean binding type integer fields field comma end-fields; do
    match_pattern_markers+=("statement-parse: selected nuis/match_pattern_step_v1 $action")
done
for action in arm-more arm-single arm-alternatives field-more field-single field-alternatives; do
    match_pattern_markers+=("statement-parse: selected nuis/match_alternative_v1 $action")
done

trace_rejected_pattern() {
    local rc=0 marker
    NUISC_TRACE_TOKEN_HEX=1 "$1" check "$work/rejected.ns" >"$work/pattern.log" 2>&1 || rc=$?
    [[ $rc -eq 1 ]] || { echo "expected pattern rejection, got $rc" >&2; return 1; }
    shift
    for marker in "$@"; do
        grep -Fxq "$marker" "$work/pattern.log" || {
            echo "missing on pattern rejection: $marker" >&2; return 1;
        }
    done
}

check_match_pattern_diagnostics() {
    local pattern='statement-parse: selected nuis/match_pattern_step_v1'
    local alt='statement-parse: selected nuis/match_alternative_v1'
    local field_error='minimal struct field match patterns do not allow `_` or bindings inside `|` multi-pattern arms; use a standalone binding arm or move the extra condition into a guard'
    reject_match_arms "$1" "$2" stmt '_ | (1) | 2 => {}' \
        'minimal `match` does not allow `_` inside multi-pattern arms; use a final standalone `_ => ...` arm'
    trace_rejected_pattern "$2" "$alt arm-pending-error" "$alt arm-reject"
    reject_match_arms "$1" "$2" stmt '_ | 1 | ) => {}' \
        'expected `true`, `false`, integer literal, integer range, struct field pattern, or `_` in match arm pattern, found symbol `)`'
    reject_match_arms "$1" "$2" stmt '1 | _ | 9..=3 => {}' \
        'inclusive match range `9..=3` must have start <= end'
    reject_match_arms "$1" "$2" expr '(1 | 2) => { 0 }' \
        'expected `)`, found symbol `|`'
    reject_match_arms "$1" "$2" stmt '(1,,2) => {}' \
        'expected `true`, `false`, integer literal, integer range, struct field pattern, or `_` in match arm pattern, found symbol `,`'
    reject_match_arms "$1" "$2" stmt '{ x: name | 1 } => {}' \
        "$field_error"
    reject_match_arms "$1" "$2" stmt '{ x: 1 | (name) } => {}' \
        "$field_error"
    reject_match_arms "$1" "$2" stmt '{ x: _ | 1 | 2 } => {}' \
        "$field_error"
    trace_rejected_pattern "$2" "$alt field-pending-error" "$alt field-reject"
    reject_match_arms "$1" "$2" stmt '{ x: n | 1 | , y: _ } => {}' \
        'expected field binding, literal pattern, nested struct pattern, or `_` in struct match field, found symbol `,`'
    reject_match_arms "$1" "$2" stmt '{ x: 1 || 2 } => {}' \
        'expected field name in struct match pattern, found symbol `|`'
    reject_match_arms "$1" "$2" stmt '{ x: (1,,) } => {}' \
        'expected `true`, `false`, integer literal, integer range, struct field pattern, or `_` in match arm pattern, found symbol `,`'
    trace_rejected_pattern "$2" "$pattern bad-pattern"
    reject_match_arms "$1" "$2" stmt '{ x: 1,, y: _ } => {}' \
        'expected field name in struct match pattern, found symbol `,`'
    reject_match_arms "$1" "$2" stmt '{ true 1 } => {}' \
        'expected `:`, found integer `1`'
    reject_match_arms "$1" "$2" stmt '{ x: Type<T> } => {}' \
        'expected `{` or `(` after nested struct match pattern type'
    trace_rejected_pattern "$2" "$pattern bad-type"
    reject_match_arms "$1" "$2" stmt 'Type<i64> => {}' \
        'expected `{` or `(` after struct match pattern type'
    reject_match_arms "$1" "$2" stmt 'Event.Code(1 | _) => {}' \
        "$field_error"
    reject_match_arms "$1" "$2" stmt 'Event.Code(1, 2) => {}' \
        'expected `)`, found symbol `,`'
    reject_match_arms "$1" "$2" expr 'Event.Val(_) | ) => { 2 }' \
        'expected `true`, `false`, integer literal, integer range, struct field pattern, or `_` in match arm pattern, found symbol `)`'
    reject_match_arms "$1" "$2" stmt '1 | n => {} _ => {}' \
        'minimal match bindings are currently not supported inside multi-pattern arms'
    reject_match_arms "$1" "$2" stmt '1 | 2 if false || => {}' \
        'minimal nuisc frontend expected instantiate, string, integer, identifier, or grouped expression, found symbol `=`'
    reject_match_arms "$1" "$2" stmt '1..2 => {}' \
        'expected `=`, found integer `2`'
    reject_match_arms "$1" "$2" eof '{ x: 1 |' \
        'unexpected end of input in struct match field pattern'
    reject_match_arms "$1" "$2" eof 'A { n: x,' \
        'unexpected end of input in struct match pattern field list'
    reject_match_arms "$1" "$2" eof 'Event.Code(1..=' \
        'unexpected end of input after `..=` in match range pattern'
    reject_match_arms "$1" "$2" eof '(_ ,' \
        'unexpected end of input in match arm pattern'
    reject_match_arms "$1" "$2" eof '1 | _ |' \
        'unexpected end of input in match arm pattern'
    reject_match_arms "$1" "$2" eof 'X<i64> { a: X<' \
        'expected identifier, found end of input'
    reject_type_list "$1" "$2" 'fn f(n: i64) -> i64 { match n { _ => { let n: i64 = false; return n; } } return n; }' \
        'binding `n` expected type `i64`, found `bool`'
    reject_type_list "$1" "$2" 'struct Pair { x: i64, y: i64 } fn f(p: Pair) -> i64 { match p { Pair { x: _, y: y } => { return y; } _ => { return 0; } } }' \
        'struct match pattern field `x: _` is not needed; omit the field instead'
    reject_type_list "$1" "$2" 'enum E { Code(i64) } fn f(e: E) -> i64 { match e { E.Code(1 | 2) => { return 21; } } }' \
        'minimal `match` currently requires a final unguarded `_` arm unless the match is explicitly exhaustive over all variants'
    echo "statement-parse: 30 matching pattern diagnostics including deferred errors, scope and coverage"
}

check_match_patterns() {
    local pattern='statement-parse: selected nuis/match_pattern_step_v1' base
    check_match_pattern_diagnostics "$1" "$2"
    check_list_program "$1" "$2" match_patterns 24 25 43 "${match_pattern_markers[@]}" "$pattern range"
    base="$work/match_patterns-stage0/out"
    grep -Fq '1 | 2..=3 => { 20 }' "$base/match_patterns.ast.txt"
    grep -Fq 'Packet<Inner> { header: { tag: 1 | 2, ready: true }, value: bound } if ((bound == 21) || (bound == 22))' "$base/match_patterns.ast.txt"
    grep -Fq 'then let bound: i64 = p.value' "$base/match_patterns.nir.txt"

    check_list_program "$1" "$2" match_wildcards 21 42 88 "$pattern wildcard" \
        "$pattern paren" "$pattern group" "$pattern element" "$pattern trailing"
    base="$work/match_wildcards-stage0/out"
    grep -Fq '(_, value) if (value == 20)' "$base/match_wildcards.ast.txt"
    grep -Fq '_ if (n == 2)' "$base/match_wildcards.ast.txt"
    grep -Fq 'let answer: i64 = (value + 5)' "$base/match_wildcards.nir.txt"

    check_list_program "$1" "$2" match_variants 41 42 43 "$pattern unit" \
        "$pattern payload" "$pattern binding" "$pattern wildcard"
    base="$work/match_variants-stage0/out"
    grep -Fq 'Packet.Number(inner)' "$base/match_variants.ast.txt"
    grep -Fq 'Event.Code(_)' "$base/match_variants.ast.txt"
    grep -Fq 'let inner: i64 = variant_field(packet, Packet.Number, value)' "$base/match_variants.nir.txt"

    check_list_program "$1" "$2" match_payloads 41 42 70 "$pattern payload" "$pattern unit" \
        'statement-parse: selected nuis/match_alternative_v1 arm-alternatives' \
        'statement-parse: selected nuis/match_alternative_v1 field-alternatives'
    base="$work/match_payloads-stage0/out"
    grep -Fq 'Event.Idle {  } | Event.Code(1 | 2)' "$base/match_payloads.ast.txt"
    grep -Eq '^cpu\.variant_field .* Event\.Code value$' "$base/match_payloads.yir"
    if grep -Eq '^cpu\.variant_field .* Event\.Pair tag$' "$base/match_payloads.yir"; then
        echo "an inactive variant emitted a payload test" >&2; return 1
    fi

    check_list_program "$1" "$2" match_single_field 41 42 9 "$pattern payload" "$pattern binding" \
        'statement-parse: selected nuis/match_alternative_v1 field-alternatives'
    base="$work/match_single_field-stage0/out"
    grep -Fq 'Just<i64>(payload) if (payload == 2)' "$base/match_single_field.ast.txt"
    grep -Fq 'if ((p.value == 0) || (p.value == 1))' "$base/match_single_field.nir.txt"
    grep -Eq '^cpu\.field .* value$' "$base/match_single_field.yir"
    if grep -Eq '^cpu\.variant_(field|is) ' "$base/match_single_field.yir"; then
        echo "plain single-field struct used an enum projection" >&2; return 1
    fi

    check_list_program "$1" "$2" match_scope 63 68 73 "$pattern wildcard" "$pattern binding"
}
