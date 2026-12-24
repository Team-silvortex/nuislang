# The strict projects use required methods but need no synthetic defaults.
trait_marker='declaration-parse: selected nuis/trait_declaration_step_v1'
trait_core=()
for action in keyword name trait-ready open method private-method method-ready \
    fn method-name parameters arrow result-type signature finish; do
    trait_core+=("$trait_marker $action")
done
trait_markers=("${trait_core[@]}" "$trait_marker trait-doc" "$trait_marker method-doc"
    "$trait_marker default-body")

reject_trait() {
    local last
    local -a required=("$trait_marker keyword")
    # Only semantic probes add the module brace; syntax probes test actual EOF.
    if [[ $3 == finish ]]; then
        printf 'mod cpu Main { %s }\n' "$4" >"$work/rejected.ns"
    else
        printf 'mod cpu Main { %s\n' "$4" >"$work/rejected.ns"
    fi
    compare_rejection "$1" "$2" "$5"
    case $3 in
        result-type) required+=("type-parse: selected nuis/type_reference_step_v1 name") ;;
        missing-semicolon) required+=("declaration-parse: selected nuis/signature_step_v1 function empty") ;;
        default-body) required+=("$trait_marker parameters") ;;
    esac
    trace_rejected_pattern "$2" "$trait_marker $3" "${required[@]}"
    if [[ $3 == missing-name || $3 == bad-trait-attribute || $3 == missing-open ]] &&
        grep -Fxq "$trait_marker method" "$work/pattern.log"; then
        echo "method reader started before rejecting the trait header: $4" >&2
        return 1
    fi
    if [[ $3 == default-body ]]; then
        grep -q '^statement-parse: selected nuis/block_step_v1 ' "$work/pattern.log" || {
            echo "missing default body reader for $4" >&2
            return 1
        }
    fi
    last=$(grep -F "$trait_marker " "$work/pattern.log" | tail -1)
    [[ $last == "$trait_marker $3" ]] || {
        echo "wrong last trait action for $4: $last" >&2
        return 1
    }
}

check_trait_diagnostics() {
    local trait_docs='trait currently only supports doc comments or `@doc(...)` annotations'
    local method_docs='trait method currently only supports doc comments or `@doc(...)` annotations'
    local public_error='trait methods do not support independent `pub` visibility in the current frontend'
    local mismatch='method `f` in impl `X` for `i64` does not match trait signature'
    reject_trait "$1" "$2" missing-name 'trait' 'expected identifier, found end of input'
    reject_trait "$1" "$2" missing-name 'pub trait {}' 'expected identifier, found symbol `{`'
    reject_trait "$1" "$2" missing-name '@bad trait true {}' 'expected identifier, found identifier `true`'
    reject_trait "$1" "$2" missing-name 'trait false {}' 'expected identifier, found identifier `false`'
    reject_trait "$1" "$2" bad-trait-attribute '@bad trait T {}' "$trait_docs"
    reject_trait "$1" "$2" bad-trait-attribute '@doc("ok") pub @other trait T<> {}' "$trait_docs"
    reject_trait "$1" "$2" bad-trait-attribute '/// D
pub @bad @doc() trait T' "$trait_docs"
    reject_trait "$1" "$2" bad-trait-attribute '@docx trait T { pub fn f(); }' "$trait_docs"
    reject_trait "$1" "$2" missing-open 'trait T' 'expected `{`, found end of input'
    reject_trait "$1" "$2" missing-open 'pub trait T<T> {}' 'expected `{`, found symbol `<`'
    reject_trait "$1" "$2" missing-open 'trait T where T: Bound {}' 'expected `{`, found identifier `where`'
    reject_trait "$1" "$2" missing-open '@doc() trait T;' 'expected `{`, found symbol `;`'
    reject_trait "$1" "$2" method 'trait T { pub pub fn f(); }' 'duplicate `pub` visibility modifier'
    reject_trait "$1" "$2" method 'trait T { @doc() pub @doc() pub fn f(); }' 'duplicate `pub` visibility modifier'
    reject_trait "$1" "$2" method 'trait T { @ ; }' 'expected identifier, found symbol `;`'
    reject_trait "$1" "$2" method 'trait T { @doc("x" fn f() {} }' 'expected `)`, found identifier `fn`'
    reject_trait "$1" "$2" public-method 'trait T { pub fn f(); }' "$public_error"
    reject_trait "$1" "$2" public-method 'trait T { pub @bad fn f(); }' "$public_error"
    reject_trait "$1" "$2" public-method 'trait T { @bad pub @doc() nope }' "$public_error"
    reject_trait "$1" "$2" public-method 'trait T { fn a() {} pub fn b(a: ); }' "$public_error"
    reject_trait "$1" "$2" bad-method-attribute 'trait T { @bad fn f(); }' "$method_docs"
    reject_trait "$1" "$2" bad-method-attribute 'trait T { @doc("ok") @bad nope }' "$method_docs"
    reject_trait "$1" "$2" bad-method-attribute 'trait T { @docx fn f() {} }' "$method_docs"
    reject_trait "$1" "$2" bad-method-attribute 'trait T { fn a(); /// doc
@bad fn true() }' "$method_docs"
    reject_trait "$1" "$2" missing-fn 'trait T {' 'expected `fn`, found end of input'
    reject_trait "$1" "$2" missing-fn 'trait T { /// orphan
}' 'expected `fn`, found symbol `}`'
    reject_trait "$1" "$2" missing-fn 'trait T { @doc("text") }' 'expected `fn`, found symbol `}`'
    reject_trait "$1" "$2" missing-fn 'trait T { async fn a() {} }' 'expected `fn`, found identifier `async`'
    reject_trait "$1" "$2" missing-fn 'trait T { fn a();' 'expected `fn`, found end of input'
    reject_trait "$1" "$2" missing-fn 'trait T { fn a() { 1 }' 'expected `fn`, found end of input'
    reject_trait "$1" "$2" missing-fn 'trait T { fn a() {} ; }' 'expected `fn`, found symbol `;`'
    reject_trait "$1" "$2" missing-fn 'trait T { fn a() -> T; const X = 1; }' 'expected `fn`, found identifier `const`'
    reject_trait "$1" "$2" missing-method-name 'trait T { fn' 'expected identifier, found end of input'
    reject_trait "$1" "$2" missing-method-name 'trait T { fn () {} }' 'expected identifier, found symbol `(`'
    reject_trait "$1" "$2" missing-method-name 'trait T { fn true() {} }' 'expected identifier, found identifier `true`'
    reject_trait "$1" "$2" missing-method-name 'trait T { @doc() fn false; }' 'expected identifier, found identifier `false`'
    reject_trait "$1" "$2" parameters 'trait T { fn f' 'expected `(`, found end of input'
    reject_trait "$1" "$2" parameters 'trait T { fn f<T>() {} }' 'expected `(`, found symbol `<`'
    reject_trait "$1" "$2" parameters 'trait T { fn f(x); }' 'expected `:`, found symbol `)`'
    reject_trait "$1" "$2" parameters 'trait T { fn f(x: T,); }' 'expected identifier, found symbol `)`'
    reject_trait "$1" "$2" parameters 'trait T { fn f(a: T b: U); }' 'expected `)`, found identifier `b`'
    reject_trait "$1" "$2" parameters 'trait T { fn f(a: ref .T); }' 'expected identifier, found symbol `.`'
    reject_trait "$1" "$2" parameters 'trait T { fn f(a: Pair<X,>); }' 'expected identifier, found symbol `>`'
    reject_trait "$1" "$2" parameters 'trait T { fn f(a: (T,U>); }' 'expected `)`, found symbol `>`'
    reject_trait "$1" "$2" result-type 'trait T { fn f() ->' 'expected identifier, found end of input'
    reject_trait "$1" "$2" result-type 'trait T { fn f() -> ; }' 'expected identifier, found symbol `;`'
    reject_trait "$1" "$2" result-type 'trait T { fn f() -> { 7 } }' 'expected identifier, found symbol `{`'
    reject_trait "$1" "$2" result-type 'trait T { fn f() -> ref Lib.false; }' 'expected identifier, found identifier `false`'
    reject_trait "$1" "$2" result-type 'trait T { fn f() -> Pair<X,>; }' 'expected identifier, found symbol `>`'
    reject_trait "$1" "$2" result-type 'trait T { fn f() -> Lib.Box<(T,U>; }' 'expected `)`, found symbol `>`'
    reject_trait "$1" "$2" missing-semicolon 'trait T { fn f()' 'expected `;`, found end of input'
    reject_trait "$1" "$2" missing-semicolon 'trait T { fn f() -> Self }' 'expected `;`, found symbol `}`'
    reject_trait "$1" "$2" missing-semicolon 'trait T { fn f() fn next(); }' 'expected `;`, found identifier `fn`'
    reject_trait "$1" "$2" missing-semicolon 'trait T { fn f() where T: Bound; }' 'expected `;`, found identifier `where`'
    reject_trait "$1" "$2" missing-semicolon 'trait T { fn f() -> X -> T; }' 'expected `;`, found symbol `->`'
    reject_trait "$1" "$2" missing-semicolon 'trait T { fn f() -> T??; }' 'expected `;`, found symbol `?`'
    reject_trait "$1" "$2" default-body 'trait T { fn f() {' 'minimal nuisc frontend expected value, found end of input'
    reject_trait "$1" "$2" default-body 'trait T { fn f() -> T { let x = ; } }' 'minimal nuisc frontend expected instantiate, string, integer, identifier, or grouped expression, found symbol `;`'
    reject_trait "$1" "$2" default-body 'trait T { fn f() { return 1 } }' 'expected `;`, found symbol `}`'
    reject_trait "$1" "$2" default-body 'trait T { fn f() { if true { 1 } else { 2 }' 'expected `;`, found symbol `}`'
    reject_trait "$1" "$2" default-body 'trait T { fn f() { match x { _ => } } }' 'expected `{`, found symbol `}`'
    reject_trait "$1" "$2" default-body 'trait T { fn f() -> T { let x = 2; x + } }' 'minimal nuisc frontend expected instantiate, string, integer, identifier, or grouped expression, found symbol `}`'

    # The whole trait must parse before validating impls or selecting defaults.
    reject_trait "$1" "$2" finish 'trait X { fn needed(x: Self) -> Self; } impl X for i64 {} fn main() -> i64 { return 0; }' \
        'impl `X` for `i64` is missing required trait method `needed`'
    reject_trait "$1" "$2" finish 'trait X { fn ok() {} fn needed(x: Self); } impl X for i64 {} fn main() -> i64 { return 0; }' \
        'impl `X` for `i64` is missing required trait method `needed`'
    reject_trait "$1" "$2" finish 'trait X { fn f(x: Self) -> Self; } impl X for i64 { fn f() -> i64 { 1 } } fn main() -> i64 { return 0; }' \
        "$mismatch"
    reject_trait "$1" "$2" finish 'trait X { fn f(x: Self); } impl X for i64 { fn f(x: bool) {} } fn main() -> i64 { return 0; }' \
        "$mismatch"
    reject_trait "$1" "$2" finish 'trait X { fn f(x: Self) -> Self; } impl X for i64 { fn f(x: i64) -> bool { true } } fn main() -> i64 { return 0; }' \
        "$mismatch"
    reject_trait "$1" "$2" finish 'trait X { fn f(); } impl X for i64 { fn f() -> i64 { 1 } } fn main() -> i64 { return 0; }' \
        "$mismatch"
    reject_trait "$1" "$2" finish 'trait X { fn f(x: Self) -> Self { x } } impl X for i64 { fn f(x: bool) -> i64 { 1 } } fn main() -> i64 { return 0; }' \
        "$mismatch"
    reject_trait "$1" "$2" finish 'trait X { fn f(x: Self) -> Self { x } } impl X for i64 { fn f(x: i64) -> bool { true } } fn main() -> i64 { return 0; }' \
        "$mismatch"
    reject_trait "$1" "$2" finish 'trait X { fn f(x: Self) -> Self { x } } impl X for i64 { fn extra() {} } fn main() -> i64 { return 0; }' \
        'extra impl method `extra` is not declared by trait `X`'
    reject_trait "$1" "$2" finish 'trait X {} impl X for i64 { fn unknown() -> i64 { 1 } } fn main() -> i64 { return 0; }' \
        'extra impl method `unknown` is not declared by trait `X`'
    reject_trait "$1" "$2" finish 'trait X { fn f(x: Self) -> Self { x } } impl X for i64 { fn f(x: i64) -> i64 { 1 } fn f(x: i64) -> i64 { 2 } } fn main() -> i64 { return 0; }' \
        'impl `X` for `i64` declares duplicate method `f`'
    reject_trait "$1" "$2" finish 'trait X { fn f(x: Self) -> Self { missing(x) } } impl X for i64 {} fn main() -> i64 { return 0; }' \
        'unknown function `missing`'
    reject_trait "$1" "$2" finish 'trait X { fn f(x: Self) -> Self { x } } impl X for i64 {} fn main() -> i64 { X.f(1, 2) }' \
        'trait method `X.f` for `i64` expects 1 args, found 2'
    reject_trait "$1" "$2" finish 'trait X { fn f(x: Self) -> Self { x } } impl X for i64 {} fn main() -> i64 { X.none(1) }' \
        'function `main` body calls trait method `X.none`, but trait `X` does not define method `none`'
    reject_trait "$1" "$2" finish 'trait X { fn f(x: Self) -> Self { x } } impl X for i64 {} fn main() -> i64 { X.f(true) }' \
        'function `main` body calls trait method `X.f` for `bool`, but trait `X` has no impl for `bool`'
    reject_trait "$1" "$2" finish 'trait X { fn f() -> Self { 1 } } impl X for i64 {} fn main() -> i64 { X.f<i64>(2) }' \
        'trait method `X.f` does not accept explicit generic arguments when a receiver argument is already present'
    reject_trait "$1" "$2" finish 'trait X { fn f(x: Self) -> Self { x } } impl X for i64 {} impl X for i64 {} fn main() -> i64 { return 0; }' \
        'duplicate impl for trait `X` and type `i64`'
    reject_trait "$1" "$2" finish 'trait X { fn f(x: Self) -> Self; fn g(x: Self) -> Self { X.f(x, x) } } impl X for i64 { fn f(x: i64) -> i64 { x } } fn main() -> i64 { X.g(3) }' \
        'trait method `X.f` for `i64` expects 1 args, found 2'
    echo "trait-declarations: 62 matching syntax diagnostics and 18 matching semantic errors"
}

# Only the imported module declares a trait. Exercise both instantiations
# in one binary; the program checks each result before combining them.
check_imported_trait() {
    local dir="$work/trait-import" lane compiler expected argc rc file ty
    local args=(x y)
    for lane in stage0 candidate; do
        # Keep the doc index input path fixed, but never reuse a compile cache.
        mkdir -p "$dir/project"
        cp "$root/scripts/bootstrap/fixtures/trait_import/"{main.ns,scores.ns,nuis.toml} "$dir/project/"
        compiler=$1
        if [[ $lane == candidate ]]; then compiler=$2; fi
        cold_compile "$compiler" "$dir" --packaging-mode native-cpu-llvm
        if [[ $lane == candidate ]]; then
            require_native "$dir"
            for expected in "${trait_markers[@]}"; do
                grep -Fxq "$expected" "$dir/log" || {
                    echo "missing in imported trait: $expected" >&2; return 1;
                }
            done
        elif grep -Fq "$trait_marker " "$dir/log"; then
            echo "stage0 used the candidate trait parser" >&2; return 1
        fi
        for argc in 0 1 2; do
            rc=0
            "$dir/out/trait_import" "${args[@]:0:argc}" >"$dir/stdout" || rc=$?
            [[ $rc -eq $((123 + 2 * argc)) && ! -s "$dir/stdout" ]] || {
                echo "$lane: wrong imported default or override for $argc arguments: $rc" >&2
                return 1
            }
        done
        mv "$dir" "$dir-$lane"
    done
    compare_handoffs "$dir-stage0/out" "$dir-candidate/out" trait_import
    for file in trait_import.ll nuis.doc-index.json; do
        cmp "$dir-stage0/out/$file" "$dir-candidate/out/$file"
    done
    grep -Fq '"path":"cpu.Scores::Steps::total","docs":["Apply both steps in order."]' "$dir-stage0/out/nuis.doc-index.json"
    for ty in i64 Packet; do
        grep -Fxq "    return impl.Steps.for.$ty.read(impl.Steps.for.$ty.advance(impl.Steps.for.$ty.advance(x)))" "$dir-stage0/out/trait_import.nir.txt"
    done
    echo "trait-import: one shared default, separate i64 and Packet implementations; exits 123/125/127"
}

check_trait_declarations() {
    local stem=trait_declarations base="$work/trait_declarations-stage0/out"
    local -a actions=("${trait_markers[@]}"
        "declaration-parse: selected nuis/signature_step_v1 function name"
        "type-parse: selected nuis/type_reference_step_v1 name"
        "statement-parse: selected nuis/block_step_v1 implicit-return"
        "statement-parse: selected nuis/block_step_v1 control-value")
    check_trait_diagnostics "$1" "$2"
    check_list_program "$1" "$2" "$stem" 71 66 97 "${actions[@]}"
    check_frontend_dumps "$1" "$2" "$work/$stem.ns" "$stem" "${actions[@]}"
    grep -Fq '"path":"cffi.Main::Score","docs":["Combine a pair through the concrete implementation.","Keep the required and default methods in order."]' "$base/nuis.doc-index.json"
    grep -Fq '"path":"cffi.Main::Score::step","docs":["Required step.","Evaluate the input before applying the offset."]' "$base/nuis.doc-index.json"
    grep -Fxq '    fn step(value: Self, offset: i64) -> Self;' "$base/$stem.ast.txt"
    grep -Fq 'fn score(value: Self, fast: bool) -> Self { let base = Score.step(value, 3); return if fast' "$base/$stem.ast.txt"
    grep -Fxq '    fn bonus(value: Self) -> i64 { return 100 }' "$base/$stem.ast.txt"
    grep -Fxq '    fn finish(value: Self) -> i64;' "$base/$stem.ast.txt"
    grep -Fxq '  fn impl.Score.for.i64.score(value: i64, fast: bool) -> i64' "$base/$stem.nir.txt"
    grep -Fxq '    let base: i64 = impl.Score.for.i64.step(value, 3)' "$base/$stem.nir.txt"
    grep -Fxq '    return (value + 7)' "$base/$stem.nir.txt"
    echo "trait-declarations: ordered signatures, default and override; identical AST, NIR, YIR and LLVM; native exits 71/66/97"
    check_imported_trait "$1" "$2"
}
