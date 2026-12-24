# A plain fn must appear in every component. Manufacturing function_heads.ns
# additionally exercises both metadata delegates, not just the entry function.
function_head_marker='declaration-parse: selected nuis/function_head_step_v1'
function_head_core=()
for action in fn name parameters; do
    function_head_core+=("$function_head_marker $action")
done
function_head_seed=("${function_head_core[@]}")
for action in test test-call benchmark benchmark-call; do
    function_head_seed+=("$function_head_marker $action")
done
function_head_markers=("${function_head_seed[@]}")
for action in async test-async benchmark-async generics; do
    function_head_markers+=("$function_head_marker $action")
done

reject_function_head() {
    # Do not append a closing brace: two cases must encounter actual EOF.
    printf 'mod cpu Main { %s\n' "$4" >"$work/rejected.ns"
    compare_rejection "$1" "$2" "$5"
    trace_rejected_pattern "$2" "$function_head_marker $3"
}

check_function_head_diagnostics() {
    reject_function_head "$1" "$2" retired-test 'test fn f() {}' 'test declarations now require `test(...) fn ...`'
    reject_function_head "$1" "$2" retired-benchmark 'benchmark async fn f() {}' 'benchmark declarations now require `benchmark(...) fn ...`'
    reject_function_head "$1" "$2" conflict 'test() benchmark() fn f() {}' 'function cannot be both a test and a benchmark'
    reject_function_head "$1" "$2" conflict 'benchmark() test() fn f() {}' 'function cannot be both a test and a benchmark'
    reject_function_head "$1" "$2" conflict 'test() async benchmark() fn f() {}' 'function cannot be both a test and a benchmark'
    reject_function_head "$1" "$2" conflict 'benchmark() async test() fn f() {}' 'function cannot be both a test and a benchmark'
    reject_function_head "$1" "$2" missing-fn 'test() test() fn f() {}' 'expected `fn`, found identifier `test`'
    reject_function_head "$1" "$2" missing-fn 'benchmark() benchmark() fn f() {}' 'expected `fn`, found identifier `benchmark`'
    reject_function_head "$1" "$2" missing-fn 'async async fn f() {}' 'expected `fn`, found identifier `async`'
    reject_function_head "$1" "$2" missing-fn 'async benchmar() fn f() {}' 'expected `fn`, found identifier `benchmar`'
    reject_function_head "$1" "$2" missing-fn 'test() benchmarking() fn f() {}' 'expected `fn`, found identifier `benchmarking`'
    reject_function_head "$1" "$2" missing-fn 'async' 'expected `fn`, found end of input'
    reject_function_head "$1" "$2" missing-name 'fn' 'expected identifier, found end of input'
    reject_function_head "$1" "$2" missing-name 'async fn true() {}' 'expected identifier, found identifier `true`'
    reject_function_head "$1" "$2" missing-name 'fn false() {}' 'expected identifier, found identifier `false`'
    reject_function_head "$1" "$2" missing-name 'fn () {}' 'expected identifier, found symbol `(`'
    reject_function_head "$1" "$2" test-call 'test(bad=2) fn f() {}' 'unknown test metadata key `bad`'
    reject_function_head "$1" "$2" benchmark-call 'benchmark(bad) fn f() {}' 'unknown benchmark metadata flag `bad`'
    reject_function_head "$1" "$2" generics '@test() test() fn f<true>() {}' 'expected identifier, found identifier `true`'
    reject_function_head "$1" "$2" generics '@test() test() fn f<T>(bad) {}' 'choose one test declaration style'
    reject_function_head "$1" "$2" parameters '@benchmark() benchmark() fn f(bad) {}' 'choose one benchmark declaration style'
    reject_function_head "$1" "$2" parameters '@test() benchmark() fn f(bad) {}' 'function `f` cannot be both a test and a benchmark'
    reject_function_head "$1" "$2" parameters 'test() async fn f {}' 'expected `(`, found symbol `{`'
    reject_function_head "$1" "$2" generics 'benchmark() fn f<T,>() {}' 'expected identifier, found symbol `>`'
    echo "function-heads: 24 matching diagnostics including retired forms, mixed prefixes and EOF"
}

check_function_inventory() {
    local source="$work/function_heads.ns" mark
    local seed="$work/function_heads-stage0" candidate="$work/function_heads-candidate"
    "$1" inspect-benchmarks "$source" >"$seed/inventory"
    NUISC_TRACE_TOKEN_HEX=1 "$2" inspect-benchmarks "$source" \
        >"$candidate/inventory" 2>"$candidate/inventory.log" || {
        cat "$candidate/inventory.log" >&2; return 1
    }
    cmp "$seed/inventory" "$candidate/inventory"
    for mark in "${function_head_markers[@]}"; do
        grep -Fxq "$mark" "$candidate/inventory.log" || {
            echo "function-heads: missing during inspect-benchmarks: $mark" >&2; return 1
        }
    done
    # Pin discovery separately from the values returned by ordinary calls.
    grep -Fxq '  benchmark_count: 3' "$seed/inventory"
    grep -E '^  (benchmark:|  (label|async|warmup_iters|measure_iters):)' "$seed/inventory" >"$work/bench.actual"
    printf '%s\n' \
        '  benchmark: cffi::Main::measured' '    label: declared bench' '    async: false' \
        '    warmup_iters: 1' '    measure_iters: 3' \
        '  benchmark: cffi::Main::async_measured' '    label: async_measured' '    async: true' \
        '    warmup_iters: -' '    measure_iters: -' \
        '  benchmark: cffi::Main::bench_by_attribute' '    label: attribute bench' '    async: false' \
        '    warmup_iters: -' '    measure_iters: -' >"$work/bench.expected"
    cmp "$work/bench.expected" "$work/bench.actual"
}

check_function_heads() {
    local stem=function_heads lane stage
    check_function_head_diagnostics "$1" "$2"
    check_standalone_pair "$1" "$2" "$stem" 42 "${function_head_markers[@]}"
    check_frontend_dumps "$1" "$2" "$work/$stem.ns" "$stem" "${function_head_markers[@]}"
    check_function_inventory "$1" "$2"
    local base="$work/$stem-stage0/out"
    for stage in ast nir; do
        grep -Fxq '  @test test("async_checked") async fn async_checked() -> i64' "$base/$stem.$stage.txt"
        grep -Fxq '  @benchmark benchmark("async_measured") async fn async_measured() -> i64' "$base/$stem.$stage.txt"
        grep -Fq 'test("declared test", timeout_ms=3000) fn checked()' "$base/$stem.$stage.txt"
        grep -Fq 'benchmark("declared bench", warmup_iters=1, measure_iters=3) fn measured()' "$base/$stem.$stage.txt"
    done
    grep -Fxq '  pub fn keep<T>(value: T) -> T' "$base/$stem.ast.txt"
    grep -Fxq '    return keep__i64(17)' "$base/$stem.nir.txt"
    printf F >"$work/function-heads.expected"
    for lane in stage0 candidate; do
        cmp "$work/function-heads.expected" "$work/$stem-$lane/stdout"
    done
    echo "function-heads: identical attributes, AST, NIR, YIR and LLVM; async test + benchmark printed F and returned 42"
}
