# The component also exercises its own declarations when gen1 builds gen2.
local_head_marker='statement-parse: selected nuis/local_head_step_v1'
local_head_markers=()
for action in let mut const inferred-pattern typed-pattern annotation initializer; do
    local_head_markers+=("$local_head_marker $action")
done

reject_local_head() {
    local source="struct P { x: i64, y: i64 } fn f(p: P) -> i64 { $3"
    if [[ ${5:-} == eof ]]; then
        reject_type_list "$1" "$2" "$source" "$4" eof
    else
        reject_type_list "$1" "$2" "$source return 0; }" "$4"
    fi
}

check_local_head_diagnostics() {
    reject_local_head "$1" "$2" 'let = 1;' \
        'expected identifier, found symbol `=`'
    reject_local_head "$1" "$2" 'let mut = 1;' \
        'expected identifier, found symbol `=`'
    trace_rejected_pattern "$2" "$local_head_marker mut"
    reject_local_head "$1" "$2" 'const = 1;' \
        'expected identifier, found symbol `=`'
    reject_local_head "$1" "$2" 'let false = 1;' \
        'expected identifier, found identifier `false`'
    reject_local_head "$1" "$2" 'let mut true = 1;' \
        'expected identifier, found identifier `true`'
    reject_local_head "$1" "$2" 'const { x } = p;' \
        'expected identifier, found symbol `{`'
    reject_local_head "$1" "$2" 'const mut x = 1;' \
        'expected `=`, found identifier `x`'
    trace_rejected_pattern "$2" "$local_head_marker const" "$local_head_marker missing-equal"
    reject_local_head "$1" "$2" 'let mut P { x } = p;' \
        'expected `=`, found symbol `{`'
    reject_local_head "$1" "$2" 'let true { x } = p;' \
        'expected identifier, found identifier `true`'
    reject_local_head "$1" "$2" 'let value: = 1;' \
        'expected identifier, found symbol `=`'
    reject_local_head "$1" "$2" 'let mut { x } = p;' \
        'binding `destructuring let source` expected type `mut`, found `P`'
    trace_rejected_pattern "$2" "$local_head_marker typed-pattern"
    reject_local_head "$1" "$2" 'let mut count: ref = 1;' \
        'expected identifier, found symbol `=`'
    reject_local_head "$1" "$2" 'const k: Box<i64,> = 1;' \
        'expected identifier, found symbol `>`'
    reject_local_head "$1" "$2" 'let value: (i64, bool = p;' \
        'expected `)`, found symbol `=`'
    reject_local_head "$1" "$2" 'let x: i64: i64 = 3;' \
        'expected `=`, found symbol `:`'
    trace_rejected_pattern "$2" "$local_head_marker let" "$local_head_marker annotation" "$local_head_marker missing-equal"
    reject_local_head "$1" "$2" 'let value 1;' \
        'expected `=`, found integer `1`'
    reject_local_head "$1" "$2" 'let mut value: i64;' \
        'expected `=`, found symbol `;`'
    reject_local_head "$1" "$2" 'const step: i64 + 1;' \
        'expected `=`, found symbol `+`'
    reject_local_head "$1" "$2" 'let { x }: P = p;' \
        'expected `=`, found symbol `:`'
    trace_rejected_pattern "$2" "$local_head_marker inferred-pattern" "$local_head_marker missing-equal"
    reject_local_head "$1" "$2" 'let P { x } p;' \
        'expected `=`, found identifier `p`'
    reject_local_head "$1" "$2" 'let P<i64> = p;' \
        'expected `{`, found symbol `=`'
    reject_local_head "$1" "$2" 'let {} = p;' \
        'destructuring let pattern requires at least one field'
    reject_local_head "$1" "$2" 'let P { x: n, y: n } = p;' \
        'duplicate binding `n` in destructuring let pattern'
    reject_local_head "$1" "$2" 'let x = ;' \
        'expected instantiate, string, integer, identifier, or grouped expression, found symbol `;`'
    trace_rejected_pattern "$2" "$local_head_marker initializer"
    reject_local_head "$1" "$2" 'let mut n == 2;' \
        'expected instantiate, string, integer, identifier, or grouped expression, found symbol `=`'
    reject_local_head "$1" "$2" 'const k = 1' \
        'expected `;`, found identifier `return`'
    reject_local_head "$1" "$2" 'let { x } = p' \
        'expected `;`, found identifier `return`'
    reject_local_head "$1" "$2" 'let x = 1; x = 2;' \
        'cannot assign to immutable local `x`'
    reject_local_head "$1" "$2" 'const k = 1; k += 2;' \
        'cannot assign to immutable local `k`'
    reject_local_head "$1" "$2" 'let { x } = p; x = 2;' \
        'cannot assign to immutable local `x`'
    reject_local_head "$1" "$2" 'let mut x: i64 = false;' \
        'expected type `i64`, found `bool`'
    reject_local_head "$1" "$2" 'let mut answer = if true { 1 } else { 2 };' \
        '`if` expression let binding `answer` currently requires an explicit type annotation'
    reject_local_head "$1" "$2" 'let' \
        'expected identifier, found end of input' eof
    reject_local_head "$1" "$2" 'let mut' \
        'expected identifier, found end of input' eof
    reject_local_head "$1" "$2" 'const k:' \
        'expected identifier, found end of input' eof
    reject_local_head "$1" "$2" 'let P<i64' \
        'expected `>`, found end of input' eof
    reject_local_head "$1" "$2" 'let mut n: i64' \
        'expected `=`, found end of input' eof
    reject_local_head "$1" "$2" 'let { x }' \
        'expected `=`, found end of input' eof
    reject_local_head "$1" "$2" 'let p =' \
        'minimal nuisc frontend expected value, found end of input' eof
    reject_local_head "$1" "$2" 'const a = 1' \
        'expected `;`, found end of input' eof
    echo "statement-parse: 40 matching local head diagnostics including mutability, '=' and EOF"
}

check_local_heads() {
    local base
    check_local_head_diagnostics "$1" "$2"
    # A module constant and conditional bindings are not local declarations.
    printf '%s\n' \
        'mod cpu Main {' \
        '  const base: i64 = 7;' \
        '  enum Option { None, Some(i64) }' \
        '  fn read(value: Option) -> i64 {' \
        '    if let Option.Some(payload) = value { return payload; }' \
        '    while let Option.None = value { break; }' \
        '    return base;' \
        '  }' \
        '  fn main() -> i64 { return read(Option.None); }' \
        '}' >"$work/no-locals.ns"
    check_scanners "$2" "$work/no-locals.ns" "$statement_entry_marker control" "$statement_entry_marker simple" \
        'statement-parse: selected nuis/match_pattern_step_v1 payload'
    if grep -Fq "$local_head_marker " "$work/check.log"; then
        echo "module const or conditional let reached the local declaration reader" >&2; return 1;
    fi

    check_list_program "$1" "$2" local_heads 14 22 30 "${local_head_markers[@]}"
    base="$work/local_heads-stage0/out"
    grep -Fq 'const offset = 3' "$base/local_heads.ast.txt"
    grep -Fq 'let Sample<i64> { x, y: _ } = sample' "$base/local_heads.ast.txt"
    grep -Fq 'let { y: shifted } = sample' "$base/local_heads.ast.txt"
    grep -Fq 'let mut total: i64 = (x * scale)' "$base/local_heads.ast.txt"
    grep -Fq 'let mut extra = shifted' "$base/local_heads.ast.txt"
    grep -Fq 'let extra: i64 = (extra + 3)' "$base/local_heads.nir.txt"

    check_list_program "$1" "$2" local_blocks 36 18 21 "${local_head_markers[@]}"
    base="$work/local_blocks-stage0/out"
    grep -Fq 'let mut answer: i64 = if (first == 1) { const weight: i64 = 3' "$base/local_blocks.ast.txt"
    grep -Fq 'then let answer: i64 = (part + start)' "$base/local_blocks.nir.txt"
    grep -Fq 'else let answer: i64 = (part + end)' "$base/local_blocks.nir.txt"
}
