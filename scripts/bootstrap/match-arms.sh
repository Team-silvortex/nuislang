# The same list grammar is used by match statements and match expressions.
match_arm_markers=()
for action in pattern guard arrow statement expression comma finish; do
    match_arm_markers+=("statement-parse: selected nuis/match_arm_step_v1 $action")
done

reject_match_arms() {
    local head='fn f(x: i64) -> i64 {'
    case "$3" in
        stmt) reject_type_list "$1" "$2" "$head match x { $4 } return 9; }" "$5" ;;
        expr) reject_type_list "$1" "$2" "$head let n: i64 = match x { $4 }; return n; }" "$5" ;;
        eof)  reject_type_list "$1" "$2" "$head match x { $4" "$5" eof ;;
        *) return 2 ;;
    esac
}

check_match_arm_diagnostics() {
    # Patterns and separators.
    reject_match_arms "$1" "$2" stmt ', _ => {}' \
        'expected `true`, `false`, integer literal, integer range, struct field pattern, or `_` in match arm pattern, found symbol `,`'
    reject_match_arms "$1" "$2" stmt '1 => {},, _ => {}' \
        'expected `true`, `false`, integer literal, integer range, struct field pattern, or `_` in match arm pattern, found symbol `,`'
    reject_match_arms "$1" "$2" stmt '1 => {}; _ => {}' \
        'expected `true`, `false`, integer literal, integer range, struct field pattern, or `_` in match arm pattern, found symbol `;`'
    reject_match_arms "$1" "$2" stmt '_ => {} if true => {}' \
        'expected `=`, found identifier `true`'
    reject_match_arms "$1" "$2" stmt '1 | _ => {}' \
        'minimal `match` does not allow `_` inside multi-pattern arms; use a final standalone `_ => ...` arm'
    reject_match_arms "$1" "$2" stmt '4..=1 => {}' \
        'inclusive match range `4..=1` must have start <= end'
    reject_match_arms "$1" "$2" stmt '1..=flag => {}' \
        'expected integer literal after `..=` in match range pattern, found identifier `flag`'
    reject_match_arms "$1" "$2" stmt '1 || 2 => {}' \
        'expected `=`, found symbol `|`'
    reject_match_arms "$1" "$2" stmt '(1, 2 => {}' \
        'expected `)`, found symbol `=`'
    reject_match_arms "$1" "$2" stmt 'Some() => {}' \
        'payload-style struct match pattern `Some` requires exactly one inner pattern'
    reject_match_arms "$1" "$2" stmt '{ n: } => {}' \
        'expected field binding, literal pattern, nested struct pattern, or `_` in struct match field, found symbol `}`'

    # Arrows, guards and statement bodies.
    reject_match_arms "$1" "$2" stmt '_ -> {}' \
        'expected `=`, found symbol `->`'
    reject_match_arms "$1" "$2" stmt '1 = {}' \
        'expected `>`, found symbol `{`'
    reject_match_arms "$1" "$2" stmt 'true == {}' \
        'expected `>`, found symbol `=`'
    reject_match_arms "$1" "$2" stmt '1 > {}' \
        'expected `=`, found symbol `>`'
    reject_match_arms "$1" "$2" stmt '_ => 1' \
        'expected `{`, found integer `1`'
    reject_match_arms "$1" "$2" stmt '_ => (1)' \
        'expected `{`, found symbol `(`'
    reject_match_arms "$1" "$2" stmt '1 if true if false => {}' \
        'expected `=`, found identifier `if`'
    reject_match_arms "$1" "$2" stmt '1 if => {}' \
        'minimal nuisc frontend expected instantiate, string, integer, identifier, or grouped expression, found symbol `=`'
    reject_match_arms "$1" "$2" stmt '1 if x && => {}' \
        'minimal nuisc frontend expected instantiate, string, integer, identifier, or grouped expression, found symbol `=`'
    reject_match_arms "$1" "$2" stmt '_ if false =, {}' \
        'expected `>`, found symbol `,`'
    reject_match_arms "$1" "$2" stmt '1 if true }' \
        'expected `=`, found symbol `}`'
    reject_match_arms "$1" "$2" stmt '_ => { 42 }' \
        'expected `;`, found symbol `}`'
    reject_match_arms "$1" "$2" stmt '_ => { return 1 }' \
        'expected `;`, found symbol `}`'
    reject_match_arms "$1" "$2" stmt '1 => {} _ => 2' \
        'expected `{`, found integer `2`'
    reject_match_arms "$1" "$2" stmt '1 => {}, _ => { let value: = 1; }' \
        'expected identifier, found symbol `=`'

    # Expression bodies and downstream semantic checks.
    reject_match_arms "$1" "$2" expr '1 if => { 2 }' \
        'minimal nuisc frontend expected instantiate, string, integer, identifier, or grouped expression, found symbol `=`'
    reject_match_arms "$1" "$2" expr '1 if true -> { 0 }' \
        'expected `=`, found symbol `->`'
    reject_match_arms "$1" "$2" expr '1 => { 3 } _ = { 0 }' \
        'expected `>`, found symbol `{`'
    reject_match_arms "$1" "$2" expr '1 => { 4 },, _ => { 5 }' \
        'expected `true`, `false`, integer literal, integer range, struct field pattern, or `_` in match arm pattern, found symbol `,`'
    reject_match_arms "$1" "$2" expr '1 => { match x { _ = { 2 } } }' \
        'expected `>`, found symbol `{`'
    reject_match_arms "$1" "$2" expr '1 => { } _ => { 2 }' \
        '`match` expression arm cannot be empty'
    reject_match_arms "$1" "$2" expr '' \
        '`match` requires at least one arm'
    reject_match_arms "$1" "$2" expr 'true => { 4 } _ => { 1 }' \
        '`match` arm pattern `true`/`false` requires a `bool` scrutinee, found `i64`'
    reject_match_arms "$1" "$2" expr '_ => { 0 } 1 => { 2 }' \
        'minimal `match` currently requires an unguarded `_` to be the final arm'
    reject_match_arms "$1" "$2" expr '1 => { 0 }' \
        'minimal `match` currently requires a final unguarded `_` arm unless the match is explicitly exhaustive over all variants'
    reject_match_arms "$1" "$2" expr '1 => { true } _ => { 2 }' \
        'binding `n` expected type `i64`, found `bool`'

    # EOF while reading a pattern, guard, arrow or block.
    reject_match_arms "$1" "$2" eof '' \
        'unexpected end of input in match arm pattern'
    reject_match_arms "$1" "$2" eof '1' \
        'expected `=`, found end of input'
    reject_match_arms "$1" "$2" eof '1 if' \
        'minimal nuisc frontend expected value, found end of input'
    reject_match_arms "$1" "$2" eof '1 if true' \
        'expected `=`, found end of input'
    reject_match_arms "$1" "$2" eof '1 =' \
        'expected `>`, found end of input'
    reject_match_arms "$1" "$2" eof '1 if true =' \
        'expected `>`, found end of input'
    reject_match_arms "$1" "$2" eof '1 =>' \
        'expected `{`, found end of input'
    reject_match_arms "$1" "$2" eof '1 => {' \
        'minimal nuisc frontend expected value, found end of input'
    reject_match_arms "$1" "$2" eof '1 => { return 9;' \
        'minimal nuisc frontend expected value, found end of input'
    reject_match_arms "$1" "$2" eof '1 => {}' \
        'unexpected end of input in match arm pattern'
    reject_match_arms "$1" "$2" eof '1 => {},' \
        'unexpected end of input in match arm pattern'
    reject_match_arms "$1" "$2" eof '1 => {} _' \
        'expected `=`, found end of input'
    reject_match_arms "$1" "$2" eof '1 => {}, _ if x == 1' \
        'expected `=`, found end of input'
    reject_match_arms "$1" "$2" eof '_ => {} _ =>' \
        'expected `{`, found end of input'
    echo "statement-parse: 51 matching match arm diagnostics across both block grammars"
}

check_match_arms() {
    check_match_arm_diagnostics "$1" "$2"
    check_list_program "$1" "$2" match_arms 14 27 50 "${match_arm_markers[@]}"
    local base="$work/match_arms-stage0/out"
    # A final match alone can be parsed as a tail expression. Exercise a real
    # statement with an empty fallthrough arm as well as a nested value.
    grep -Fq 'let bonus: i64 = match n { 1 | 2 if (n == 1) => { 4 }, 2 => { match n {' "$base/match_arms.ast.txt"
    grep -Fxq '    match n' "$base/match_arms.ast.txt"
    grep -Fxq '      arm 1..=3 if (bonus < 10) {}' "$base/match_arms.ast.txt"
    grep -Fxq '      arm _ return (40 + bonus)' "$base/match_arms.ast.txt"
    grep -Fxq '    return ((n * 10) + bonus)' "$base/match_arms.nir.txt"
}
