# Shared by component manufacture and the per-candidate application gate.
type_reference_marker='type-parse: selected nuis/type_reference_step_v1'
type_reference_markers=()
for action in ref name dot segment arguments tuple optional finish; do
    type_reference_markers+=("$type_reference_marker $action")
done

check_type_reference_diagnostics() {
    # Type heads and required segments after a dot.
    reject_type_list "$1" "$2" 'fn f(x: ref ) {}' \
        'expected identifier, found symbol `)`'
    reject_type_list "$1" "$2" 'struct S { x: ref .Node }' \
        'expected identifier, found symbol `.`'
    reject_type_list "$1" "$2" 'type Alias = T.;' \
        'expected identifier, found symbol `;`'
    reject_type_list "$1" "$2" 'type Alias = ref A..B?;' \
        'expected identifier, found symbol `.`'
    reject_type_list "$1" "$2" 'struct S { x: A.true }' \
        'expected identifier, found identifier `true`'
    reject_type_list "$1" "$2" 'type Alias = ref A.(B);' \
        'expected identifier, found symbol `(`'
    reject_type_list "$1" "$2" 'fn f() -> A.B. {}' \
        'expected identifier, found symbol `{`'
    reject_type_list "$1" "$2" 'fn f(x: ref X.?) {}' \
        'expected identifier, found symbol `?`'
    reject_type_list "$1" "$2" 'fn f<T: ref Lib.>() {}' \
        'expected identifier, found symbol `>`'
    reject_type_list "$1" "$2" 'fn f<T>(x: T) where T: Lib. + A {}' \
        'expected identifier, found symbol `+`'
    reject_type_list "$1" "$2" 'impl X for ref A. {}' \
        'expected identifier, found symbol `{`'
    reject_type_list "$1" "$2" 'enum Packet { X(ref A., Y) }' \
        'expected identifier, found symbol `,`'
    reject_type_list "$1" "$2" 'fn f(x: ref G<Lib.X<ref T.>>) {}' \
        'expected identifier, found symbol `>`'
    reject_type_list "$1" "$2" 'fn f(x: ref Box<ref (T?, ref Node?),>) {}' \
        'expected identifier, found symbol `>`'
    reject_type_list "$1" "$2" 'fn f(x: ref A<(X, Y>.B) {}' \
        'expected `)`, found symbol `>`'

    # A completed type must leave everything after its optional '?' alone.
    reject_type_list "$1" "$2" 'type Alias = ref A??;' \
        'expected `;`, found symbol `?`'
    reject_type_list "$1" "$2" 'type Alias = (A, B)??;' \
        'expected `;`, found symbol `?`'
    reject_type_list "$1" "$2" 'type Alias = ref F<G<T>>??;' \
        'expected `;`, found symbol `?`'
    reject_type_list "$1" "$2" 'type Alias = A?.B;' \
        'expected `;`, found symbol `.`'
    reject_type_list "$1" "$2" 'type Alias = ref G<A>.B?;' \
        'expected `;`, found symbol `.`'
    reject_type_list "$1" "$2" 'type Alias = ref (T,)<U>;' \
        'expected `;`, found symbol `<`'
    reject_type_list "$1" "$2" 'fn f(x: ()?) -> ref Lib.X<T>? ? {}' \
        'expected `{`, found symbol `?`'
    reject_type_list "$1" "$2" 'fn f() { let g = |p: ref A.B. | -> i64 { return 1; }; }' \
        'expected identifier, found symbol `|`'
    reject_type_list "$1" "$2" 'fn f() { let x: ref Lib.X<ref (Y?,)? = null(); }' \
        'expected `>`, found symbol `=`'

    # A failed expression type probe still rewinds to '<'.
    reject_type_list "$1" "$2" 'fn f() -> i64 { return g<ref Lib.X..T?>(1); }' \
        'expected `;`, found identifier `Lib`'
    reject_type_list "$1" "$2" 'fn f() -> i64 { return a.g<ref Lib.X<?>?>(1); }' \
        'expected `;`, found identifier `Lib`'

    # Syntactically complete types continue into ordinary type checking.
    reject_type_list "$1" "$2" 'fn f() { let x: i64? = null(); }' \
        'null() currently requires an expected `ref` type'
    reject_type_list "$1" "$2" 'fn f(p: ref Node?) -> i64 { return *p; }' \
        'unary `*` currently expects `ref Node` operand, found `ref Node?`'
    reject_type_list "$1" "$2" 'fn f() { let x: ref Node? = 4; }' \
        'binding `x` expected type `ref Node?`, found `i64`'
    reject_type_list "$1" "$2" 'enum Packet<T> { A(T), B(T) } fn f(x: ref Packet.A<(i64, bool)>?) {} fn call(b: ref Packet.B<(i64, bool)>?) { f(b); }' \
        'function `f` argument 1 expects `ref Packet.A<Tuple<i64, bool>>?`, found `ref Packet.B<Tuple<i64, bool>>?`'
    reject_type_list "$1" "$2" 'enum Packet<T> { A(T), B(T) } fn f(x: ref Packet.A<(i64, bool)>?) {} fn call(b: ref Packet.A<(bool, i64)>?) { f(b); }' \
        'function `f` argument 1 expects `ref Packet.A<Tuple<i64, bool>>?`, found `ref Packet.A<Tuple<bool, i64>>?`'
    reject_type_list "$1" "$2" 'enum Packet<T> { A(T), B(T) } fn f(x: ref Packet.A<i64>) {} fn call(b: ref Packet.A<i64>?) { f(b); }' \
        'function `f` argument 1 expects `ref Packet.A<i64>`, found `ref Packet.A<i64>?`'
    reject_type_list "$1" "$2" 'fn f(x: ref (ref Node?, i64)?) -> i64 {return 1;} fn call(b: ref (ref Node?, bool)?) -> i64 {return f(b);}' \
        'function `f` argument 1 expects `ref Tuple<ref Node?, i64>?`, found `ref Tuple<ref Node?, bool>?`'

    # No closing tokens supplied by the fixture.
    reject_type_list "$1" "$2" 'fn f(x: ref' \
        'expected identifier, found end of input' eof
    reject_type_list "$1" "$2" 'fn f(x: ref Lib.' \
        'expected identifier, found end of input' eof
    reject_type_list "$1" "$2" 'fn f(x: ref (X, Lib.' \
        'expected identifier, found end of input' eof
    reject_type_list "$1" "$2" 'fn f() -> ref G<Lib.A<ref Node?>' \
        'expected `>`, found end of input' eof
    reject_type_list "$1" "$2" 'type Alias = ref (A, B?' \
        'expected `)`, found end of input' eof
    reject_type_list "$1" "$2" 'type Alias = ref A.B<(T,) >?' \
        'expected `;`, found end of input' eof
    reject_type_list "$1" "$2" 'struct S { x: ref Packet.Item<(ref Node?,)>?' \
        'expected `}`, found end of input' eof
    echo "type-reference: 40 matching diagnostics for paths, modifiers, nested lists, probes and EOF"
}

check_type_references() {
    check_type_reference_diagnostics "$1" "$2"
    check_list_program "$1" "$2" type_reference 49 60 71 "${type_reference_markers[@]}"
    local base="$work/type_reference-stage0/out"
    grep -Fq 'fn weigh(pending: ref Packet.Item<Tuple<i64, ref Node?>>?, pair: Tuple<ref Node, i64>)' "$base/type_reference.ast.txt"
    grep -Fq 'load_value(head)' "$base/type_reference.nir.txt"

    # The middle invocation must propagate Err(73), not treat both '?' as type modifiers.
    check_list_program "$1" "$2" type_reference_try 12 73 26 "${type_reference_markers[@]}"
    base="$work/type_reference_try-stage0/out"
    grep -Fq 'fetch<ref Tuple<ref Node?, Packet.Item<Tuple<i64, i64>>>?>(nil, n)?' "$base/type_reference_try.ast.txt"
    grep -Fq 'Result<ref Tuple<ref Node?, Packet.Item<Tuple<i64, i64>>>?, i64>' "$base/type_reference_try.nir.txt"
    grep -Fq 'variant_is(__nuis_try_result_0, Result.Err)' "$base/type_reference_try.nir.txt"
}
