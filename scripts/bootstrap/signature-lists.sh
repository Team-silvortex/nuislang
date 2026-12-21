# Shared by the two-generation seed check and its per-candidate application gate.
signature_marker='declaration-parse: selected nuis/signature_step_v1'
where_markers=()
for action in absent keyword name colon type plus comma finish trailing; do
    where_markers+=("$signature_marker where $action")
done
function_param_markers=()
lambda_param_markers=()
for action in name colon type comma finish empty; do
    function_param_markers+=("$signature_marker function $action")
    lambda_param_markers+=("$signature_marker lambda $action")
done

check_signature_diagnostics() {
    reject_type_list "$1" "$2" 'struct S<T> where {}' \
        'expected identifier, found symbol `{`'
    reject_type_list "$1" "$2" 'enum E<T> where T A { None }' \
        'expected `:`, found identifier `A`'
    reject_type_list "$1" "$2" 'impl<T> A for Item<T> where T: {}' \
        'expected identifier, found symbol `{`'
    reject_type_list "$1" "$2" 'fn f<T>(x: T) -> T where T: A + { return x; }' \
        'expected identifier, found symbol `{`'
    reject_type_list "$1" "$2" 'type Alias<T> where T: A, = T;' \
        'expected identifier, found symbol `=`'
    reject_type_list "$1" "$2" 'fn f<T>(x: T) where T: A,, {}' \
        'expected identifier, found symbol `,`'
    reject_type_list "$1" "$2" 'struct S<T, U> where T: A U: B {}' \
        'expected `{`, found identifier `U`'
    reject_type_list "$1" "$2" 'enum E<T> where T: A, T: B + + C { First }' \
        'expected identifier, found symbol `+`'
    reject_type_list "$1" "$2" 'type Alias<T> where T: A B = T;' \
        'expected `=`, found identifier `B`'
    reject_type_list "$1" "$2" 'struct S<T> where T: Bound<X,> {}' \
        'expected identifier, found symbol `>`'
    reject_type_list "$1" "$2" 'fn f<T>(x: T) where T: F<(U, V> {}' \
        'expected `)`, found symbol `>`'
    reject_type_list "$1" "$2" 'fn f<T>() where true: A {}' \
        'expected identifier, found identifier `true`'

    reject_type_list "$1" "$2" 'fn f(,) {}' \
        'expected identifier, found symbol `,`'
    reject_type_list "$1" "$2" 'fn f(x: i64,) {}' \
        'expected identifier, found symbol `)`'
    reject_type_list "$1" "$2" 'fn f(x i64) {}' \
        'expected `:`, found identifier `i64`'
    reject_type_list "$1" "$2" 'async fn f(x: ) {}' \
        'expected identifier, found symbol `)`'
    reject_type_list "$1" "$2" 'fn f(x: i64 y: i64) {}' \
        'expected `)`, found identifier `y`'
    reject_type_list "$1" "$2" 'trait F { fn f(x: Self,); }' \
        'expected identifier, found symbol `)`'
    reject_type_list "$1" "$2" 'impl F for i64 { fn f(x: i64 + A) {} }' \
        'expected `)`, found symbol `+`'
    reject_type_list "$1" "$2" 'extern "c" fn f(x: i64,,z: bool) -> i64;' \
        'expected identifier, found symbol `,`'
    reject_type_list "$1" "$2" 'extern interface Api { fn f(x: i64 y: i64) -> i64; }' \
        'expected `)`, found identifier `y`'
    reject_type_list "$1" "$2" 'fn f(x: Box<(A, B),>) {}' \
        'expected identifier, found symbol `>`'
    reject_type_list "$1" "$2" 'fn f(x: (A, Box<B>) -> T {}' \
        'expected `)`, found symbol `->`'
    reject_type_list "$1" "$2" 'fn f(true: bool) {}' \
        'expected identifier, found identifier `true`'

    reject_type_list "$1" "$2" 'fn f() { let g = |a: i64,| -> i64 { return a; }; }' \
        'expected identifier, found symbol `|`'
    reject_type_list "$1" "$2" 'fn f() { let g = |a i64| -> i64 { return a; }; }' \
        'expected `:`, found identifier `i64`'
    reject_type_list "$1" "$2" 'fn f() { let g = |a: i64) -> i64 { return a; }; }' \
        'expected `|`, found symbol `)`'
    reject_type_list "$1" "$2" 'fn f() { let g = |a: (A, B), b: F<T,>| -> i64 { return 0; }; }' \
        'expected identifier, found symbol `>`'

    reject_type_list "$1" "$2" 'trait A {} fn f<T>(x: T) -> T where U: A { return x; }' \
        'function `f` where clause references unknown generic parameter `U`'
    reject_type_list "$1" "$2" 'trait A {} trait B {} impl A for i64 {} fn f<T>(x: T) -> T where T: A + B { return x; } fn call() -> i64 { return f<i64>(1); }' \
        'type `i64` does not satisfy bound `B` for function `call` body call `f` generic parameter `T`'
    reject_type_list "$1" "$2" 'trait A {} trait B {} impl A for i64 {} fn f<T>(x: T) -> T where T: A, T: B, { return x; } fn call() -> i64 { return f<i64>(1); }' \
        'type `i64` does not satisfy bound `B` for function `call` body call `f` generic parameter `T`'
    reject_type_list "$1" "$2" 'trait A {} trait B {} impl A for i64 {} fn f<T, U>(x: T, y: U) -> T where T: A, U: B { return x; } fn call() -> i64 { return f<i64, i64>(1, 2); }' \
        'type `i64` does not satisfy bound `B` for function `call` body call `f` generic parameter `U`'
    reject_type_list "$1" "$2" 'trait Combine { fn combine(a: Self, b: Self) -> Self; } fn mix<T, U>(x: T, y: U) -> T where U: Combine { let f = |a: T, b: U| -> T { return a.combine(a); }; return f(x, y); }' \
        'function `mix` body lambda body calls method `combine` on generic parameter `T` without required bound `Combine`'
    reject_type_list "$1" "$2" 'trait Combine { fn combine(a: Self, b: Self) -> Self; } fn mix<T>(x: T) -> T { let f = |a: T| -> T { return a.combine(a); }; return f(x); }' \
        'function `mix` body lambda body calls method `combine` on generic parameter `T` without required bound `Combine`'
    reject_type_list "$1" "$2" 'fn f() { let g = |a: i64| -> i64 { let h = |b: i64| -> i64 { return b; }; return h(a); }; }' \
        'nested or inline lambdas are not supported in the current MVP; bind lambdas with `let name = |...| -> ... { ... };` only'

    reject_type_list "$1" "$2" 'fn f<T>(x: T) -> T where T: A +' \
        'expected identifier, found end of input' eof
    reject_type_list "$1" "$2" 'struct S<T> where T: A,' \
        'expected identifier, found end of input' eof
    reject_type_list "$1" "$2" 'type Alias<T> where T:' \
        'expected identifier, found end of input' eof
    reject_type_list "$1" "$2" 'fn f(x: i64,' \
        'expected identifier, found end of input' eof
    reject_type_list "$1" "$2" 'fn f(x: Box<(A,), B>' \
        'expected `)`, found end of input' eof
    reject_type_list "$1" "$2" 'fn f() { let g = |x: i64,' \
        'expected identifier, found end of input' eof
    reject_type_list "$1" "$2" 'fn f() { let g = |x: i64' \
        'expected `|`, found end of input' eof
    echo "signature-parse: 42 matching diagnostics for predicates, parameters, bounds and EOF"
}

check_signature_lists() {
    check_signature_diagnostics "$1" "$2"
    check_list_program "$1" "$2" where_clauses 48 61 74 "${where_markers[@]}" "${function_param_markers[@]}"
    local base="$work/where_clauses-stage0/out"
    grep -Fq 'struct Row<A, B> where A: First + Second, B: Second' "$base/where_clauses.ast.txt"
    grep -Fq 'fn arrange<T, U>(left: T, middle: Tuple<U, T>, right: U) -> Row<T, U> where T: First + Second, U: Second' "$base/where_clauses.ast.txt"
    grep -Fq 'fn arrange__i64__i64(left: i64, middle: Tuple<i64, i64>, right: i64) -> Row<i64, i64>' "$base/where_clauses.nir.txt"

    check_list_program "$1" "$2" parameter_lists 48 57 66 "${function_param_markers[@]}" \
        "${lambda_param_markers[@]}" "$signature_marker where keyword" "$signature_marker where finish"
    base="$work/parameter_lists-stage0/out"
    grep -Fq 'fn combine(left: Self, right: Self) -> Self;' "$base/parameter_lists.ast.txt"
    grep -Fq 'fn mix<T>(left: T, right: T) -> T where T: Combine' "$base/parameter_lists.ast.txt"
    grep -Fq '|a: T, b: T| -> T { return a.combine(b) }' "$base/parameter_lists.ast.txt"
    grep -Fq 'let count = || -> i64' "$base/parameter_lists.ast.txt"
    grep -Fq 'return impl.Combine.for.i64.combine(a, b)' "$base/parameter_lists.nir.txt"
}
