# Shared by cold component manufacture and the per-candidate CLI gate.
attribute_argument_marker='declaration-parse: selected nuis/attribute_argument_step_v1'
attribute_argument_markers=()
for action in label positional named comma empty finish; do
    attribute_argument_markers+=("$attribute_argument_marker $action")
done

check_attribute_argument_diagnostics() {
    # Missing values, misplaced separators and label lookahead.
    reject_type_list "$1" "$2" '@doc(,)' \
        'expected annotation attribute value, found symbol `,`'
    reject_type_list "$1" "$2" '@doc("x",)' \
        'expected annotation attribute value, found symbol `)`'
    reject_type_list "$1" "$2" '@doc(x,,y)' \
        'expected annotation attribute value, found symbol `,`'
    reject_type_list "$1" "$2" '@doc(key=)' \
        'expected annotation attribute value, found symbol `)`'
    reject_type_list "$1" "$2" '@doc(key=,next)' \
        'expected annotation attribute value, found symbol `,`'
    reject_type_list "$1" "$2" '@doc(key==value)' \
        'expected annotation attribute value, found symbol `=`'
    reject_type_list "$1" "$2" '@doc((true))' \
        'expected annotation attribute value, found symbol `(`'
    reject_type_list "$1" "$2" '@doc(1.5)' \
        'expected annotation attribute value, found float `1.5`'
    reject_type_list "$1" "$2" '@doc(-1)' \
        'expected annotation attribute value, found symbol `-`'
    reject_type_list "$1" "$2" '@doc(->)' \
        'expected annotation attribute value, found symbol `->`'
    reject_type_list "$1" "$2" '@doc(1=true)' \
        'expected `)`, found symbol `=`'
    reject_type_list "$1" "$2" '@doc("x" = true)' \
        'expected `)`, found symbol `=`'
    reject_type_list "$1" "$2" '@doc(a=b=1)' \
        'expected `)`, found symbol `=`'
    reject_type_list "$1" "$2" '@doc(a b)' \
        'expected `)`, found identifier `b`'
    reject_type_list "$1" "$2" '@doc(key=true other=1)' \
        'expected `)`, found identifier `other`'
    reject_type_list "$1" "$2" '@doc(key=true]' \
        'expected `)`, found symbol `]`'

    # The value and the closer keep different EOF diagnostics.
    reject_type_list "$1" "$2" '@doc(' \
        'expected annotation attribute value, found end of file' eof
    reject_type_list "$1" "$2" '@doc(a=' \
        'expected annotation attribute value, found end of file' eof
    reject_type_list "$1" "$2" '@doc("x",' \
        'expected annotation attribute value, found end of file' eof
    reject_type_list "$1" "$2" '@doc(a=1, next=' \
        'expected annotation attribute value, found end of file' eof
    reject_type_list "$1" "$2" '@doc(true' \
        'expected `)`, found end of input' eof
    reject_type_list "$1" "$2" '@doc(x=42' \
        'expected `)`, found end of input' eof

    # The attribute owner still validates metadata after parsing.
    reject_type_list "$1" "$2" '@inline(flag)' \
        'function `main` annotation `@inline` does not take arguments'
    reject_type_list "$1" "$2" '@inline() @noinline()' \
        'function `main` cannot use both `@inline` and `@noinline`'
    reject_type_list "$1" "$2" '@noinline() @noinline' \
        'function `main` repeats annotation `@noinline`'
    reject_type_list "$1" "$2" '@export()' \
        'function `main` annotation `@export` expects exactly one argument: `name = "..."`'
    reject_type_list "$1" "$2" '@export("x")' \
        'function `main` annotation `@export` expects `name = "..."`'
    reject_type_list "$1" "$2" '@export(name="x",name="y")' \
        'function `main` annotation `@export` expects exactly one argument: `name = "..."`'
    reject_type_list "$1" "$2" '@export(name="bad-name")' \
        'function `main` annotation `@export(name = "...")` requires a C-style symbol name'
    reject_type_list "$1" "$2" '@test("x","y")' \
        '`@test(...)` accepts at most one positional string label'
    reject_type_list "$1" "$2" '@test(true)' \
        'expected string label or bare flag in `@test(...)` positional arguments'
    reject_type_list "$1" "$2" '@test(true=1)' \
        'unknown test metadata key `true` in `@test(...)`'
    reject_type_list "$1" "$2" '@test(unknown)' \
        'unknown positional test flag `unknown` in `@test(...)`'
    reject_type_list "$1" "$2" '@test(ignored=other)' \
        'test metadata key `ignored` has unsupported value shape in `@test(...)`'
    reject_type_list "$1" "$2" '@test(ignored, should_fail=true)' \
        'test function `main` (main) cannot be both `ignored` and `should_fail` in the current MVP'
    reject_type_list "$1" "$2" '@test(should_fail=false, reason="why")' \
        'test function `main` (main) can only use `reason="..."` together with `should_fail=true` in the current MVP'
    reject_type_list "$1" "$2" '@benchmark(ignored)' \
        'expected string label in `@benchmark(...)` positional arguments'
    reject_type_list "$1" "$2" '@benchmark(timeout_ms=true)' \
        'benchmark metadata key `timeout_ms` has unsupported value shape in `@benchmark(...)`'
    reject_type_list "$1" "$2" '@benchmark(clock_domain="global")' \
        'benchmark function `main` (main) can only use `clock_domain="..."` together with `timeout_ms=...` in the current MVP'
    reject_type_list "$1" "$2" '@benchmark("x","y")' \
        '`@benchmark(...)` accepts at most one positional string label'
    echo "declaration-parse: 40 matching attribute argument diagnostics for syntax, EOF and metadata"
}

check_attribute_arguments() {
    check_attribute_argument_diagnostics "$1" "$2"
    check_list_program "$1" "$2" attribute_arguments 18 31 44 "${attribute_argument_markers[@]}"
    local base="$work/attribute_arguments-stage0/out"
    local native="$work/attribute_arguments-candidate/out" stage
    for stage in ast nir; do
        grep -Fq '@export(name = "nuis_attribute_score") @noinline pub fn score(n: i64)' "$base/attribute_arguments.$stage.txt"
        grep -Fq '@test(timeout_ms = 37, "score, sample", ignored, should_fail = false) test("score, sample", ignored=true, timeout_ms=37)' "$base/attribute_arguments.$stage.txt"
        grep -Fq 'benchmark("score", warmup_iters=2, measure_iters=3, timeout_ms=64, clock_domain="global", clock_policy="bridge")' "$base/attribute_arguments.$stage.txt"
        grep -Fxq '  fn main() -> i64' "$base/attribute_arguments.$stage.txt"
    done
    grep -Fq '"docs":["Scale the argument count.","Keep commas, equals = and parentheses ()."]' "$base/nuis.doc-index.json"
    grep -Fq 'int64_t nuis_attribute_score(int64_t arg0)' "$base/attribute_arguments_shim.c"
    cmp "$base/attribute_arguments_shim.c" "$native/attribute_arguments_shim.c"
}
