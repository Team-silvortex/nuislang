# Only the fixture and component require documentation and both bound lists.
type_alias_head_marker='declaration-parse: selected nuis/type_alias_head_step_v1'
type_alias_head_core=()
for action in keyword name attributes-done equals target finish; do
    type_alias_head_core+=("$type_alias_head_marker $action")
done
type_alias_head_markers=("${type_alias_head_core[@]}" "$type_alias_head_marker doc"
    "$type_alias_head_marker generics" "$type_alias_head_marker where")

reject_type_alias() {
    local last
    local -a required=("$type_alias_head_marker keyword")
    # Keep truncated declarations at EOF. Semantic probes have a complete main.
    if [[ $3 == finish ]]; then
        printf 'mod cpu Main { %s }\n' "$4" >"$work/rejected.ns"
    else
        printf 'mod cpu Main { %s\n' "$4" >"$work/rejected.ns"
    fi
    compare_rejection "$1" "$2" "$5"
    case $3 in
        generics) required+=("type-parse: selected nuis/generic_parameter_step_v1 name") ;;
        where) required+=("declaration-parse: selected nuis/signature_step_v1 where keyword") ;;
        target) required+=("type-parse: selected nuis/type_reference_step_v1 name") ;;
        missing-semicolon) required+=("type-parse: selected nuis/type_reference_step_v1 finish") ;;
    esac
    trace_rejected_pattern "$2" "$type_alias_head_marker $3" "${required[@]}"
    if [[ $3 == missing-name || $3 == unsupported-attribute ]] &&
        grep -Eq '^(type-parse:|declaration-parse: selected nuis/signature_step_v1 )' "$work/pattern.log"; then
        echo "unexpected type or signature reader before rejecting $4" >&2
        return 1
    fi
    last=$(grep -F "$type_alias_head_marker " "$work/pattern.log" | tail -1)
    [[ $last == "$type_alias_head_marker $3" ]] || {
        echo "wrong last type alias decision for $4: $last" >&2
        return 1
    }
}

check_type_alias_diagnostics() {
    local doc_error='top-level type alias currently only supports doc comments or `@doc(...)` annotations'
    reject_type_alias "$1" "$2" missing-name 'type' 'expected identifier, found end of input'
    reject_type_alias "$1" "$2" missing-name 'pub type <T> = T;' 'expected identifier, found symbol `<`'
    reject_type_alias "$1" "$2" missing-name '@other type true<T,> = T;' 'expected identifier, found identifier `true`'
    reject_type_alias "$1" "$2" missing-name 'type false = i64;' 'expected identifier, found identifier `false`'
    reject_type_alias "$1" "$2" unsupported-attribute '@tag type A<T,> = T;' "$doc_error"
    reject_type_alias "$1" "$2" unsupported-attribute '@doc("ok") pub @where type A where = Wrong;' "$doc_error"
    reject_type_alias "$1" "$2" unsupported-attribute 'pub @docx type A = ref X.;' "$doc_error"
    reject_type_alias "$1" "$2" unsupported-attribute '/// A
pub @bad @doc("ok") type X' "$doc_error"
    reject_type_alias "$1" "$2" generics 'type A<> = T;' 'expected identifier, found symbol `>`'
    reject_type_alias "$1" "$2" generics 'type A<T,> = T;' 'expected identifier, found symbol `>`'
    reject_type_alias "$1" "$2" generics 'type A<T U> = T;' 'expected `>`, found identifier `U`'
    reject_type_alias "$1" "$2" generics 'type A<T: + Trait> = T;' 'expected identifier, found symbol `+`'
    reject_type_alias "$1" "$2" generics 'type A<T: Lib.Pair<(T,U>> = T;' 'expected `)`, found symbol `>`'
    reject_type_alias "$1" "$2" generics 'type A<T' 'expected `>`, found end of input'
    reject_type_alias "$1" "$2" where 'type A where' 'expected identifier, found end of input'
    reject_type_alias "$1" "$2" where 'type A<T> where T Trait = T;' 'expected `:`, found identifier `Trait`'
    reject_type_alias "$1" "$2" where 'type A<T> where T: Trait, = T;' 'expected identifier, found symbol `=`'
    reject_type_alias "$1" "$2" where 'type A<T> where T: R,, U: S = T;' 'expected identifier, found symbol `,`'
    reject_type_alias "$1" "$2" where 'type A<T> where T: R + = T;' 'expected identifier, found symbol `=`'
    reject_type_alias "$1" "$2" where 'type A<T> where T: Pair<T,> = T;' 'expected identifier, found symbol `>`'
    reject_type_alias "$1" "$2" missing-equals 'type A' 'expected `=`, found end of input'
    reject_type_alias "$1" "$2" missing-equals 'type A<T><U> = T;' 'expected `=`, found symbol `<`'
    reject_type_alias "$1" "$2" missing-equals 'type A<T> whereX T: R = T;' 'expected `=`, found identifier `whereX`'
    reject_type_alias "$1" "$2" missing-equals 'type A<T> where T: R where U: S = T;' 'expected `=`, found identifier `where`'
    reject_type_alias "$1" "$2" missing-equals 'type A<T> where T: R;' 'expected `=`, found symbol `;`'
    reject_type_alias "$1" "$2" missing-equals 'pub type A<T> where T: R, {' 'expected `=`, found symbol `{`'
    reject_type_alias "$1" "$2" target 'type A =' 'expected identifier, found end of input'
    reject_type_alias "$1" "$2" target 'type A = ;' 'expected identifier, found symbol `;`'
    reject_type_alias "$1" "$2" target 'type A == i64;' 'expected identifier, found symbol `=`'
    reject_type_alias "$1" "$2" target 'type A = ref .Node;' 'expected identifier, found symbol `.`'
    reject_type_alias "$1" "$2" target 'type A = ref Lib.false;' 'expected identifier, found identifier `false`'
    reject_type_alias "$1" "$2" target 'type A = Entry<T,>;' 'expected identifier, found symbol `>`'
    reject_type_alias "$1" "$2" target 'type A = ref (Node, X<Y)>?;' 'expected `>`, found symbol `)`'
    reject_type_alias "$1" "$2" target 'type A = ref Lib.Box<(T,U>?;' 'expected `)`, found symbol `>`'
    reject_type_alias "$1" "$2" missing-semicolon 'type A = i64' 'expected `;`, found end of input'
    reject_type_alias "$1" "$2" missing-semicolon 'type A = ref Lib.Pair<(X, Y,), Z>??;' 'expected `;`, found symbol `?`'
    reject_type_alias "$1" "$2" missing-semicolon 'type A<T> = T where T: Trait;' 'expected `;`, found identifier `where`'
    reject_type_alias "$1" "$2" missing-semicolon 'type A = Box<T>.Next;' 'expected `;`, found symbol `.`'
    reject_type_alias "$1" "$2" missing-semicolon 'type A = (i64,) type B = i64;' 'expected `;`, found identifier `type`'
    reject_type_alias "$1" "$2" missing-semicolon 'type A = i64 }' 'expected `;`, found symbol `}`'

    # Only after the declaration closes may alias expansion or bounds fail.
    reject_type_alias "$1" "$2" finish 'trait Bound {} impl Bound for bool {} type A<T: Bound> = T; fn main() -> i64 { let a: A<i64> = 1; return a; }' \
        'type `i64` does not satisfy bound `Bound` for function `main` body local `a` via type alias `A` generic parameter `T`'
    reject_type_alias "$1" "$2" finish 'trait Bound {} impl Bound for bool {} type A<T> where T: Bound = T; fn main() -> i64 { let a: A<i64> = 1; return a; }' \
        'type `i64` does not satisfy bound `Bound` for function `main` body local `a` via type alias `A` generic parameter `T`'
    reject_type_alias "$1" "$2" finish 'type A<T: Missing> = T; fn main() -> i64 { return 0; }' \
        'type alias `A` generic parameter `T` references unknown generic bound trait `Missing`'
    reject_type_alias "$1" "$2" finish 'type A<T> where T: Missing = T; fn main() -> i64 { return 0; }' \
        'type alias `A` where clause for generic parameter `T` references unknown generic bound trait `Missing`'
    reject_type_alias "$1" "$2" finish 'trait Bound {} type A<T> where U: Bound = T; fn main() -> i64 { return 0; }' \
        'type alias `A` where clause references unknown generic parameter `U`'
    reject_type_alias "$1" "$2" finish 'trait Bound {} type A<T: Bound> = T; type B<U> = A<U>; fn main() -> i64 { return 0; }' \
        'type `U` does not satisfy bound `Bound` for type alias `B` target via type alias `A` generic parameter `T`'
    reject_type_alias "$1" "$2" finish 'trait Bound {} type A<T> where T: Bound = T; type B = A<i64>; fn main() -> i64 { return 0; }' \
        'type `i64` does not satisfy bound `Bound` for type alias `B` target via type alias `A` generic parameter `T`'
    reject_type_alias "$1" "$2" finish 'type A<T> = T; type B = A<i64, bool>; fn main() -> i64 { return 0; }' \
        'type alias `A` expects 1 generic argument(s), found 2'
    reject_type_alias "$1" "$2" finish 'type A = A; fn main() -> i64 { return 0; }' \
        'type alias `A` is cyclic'
    reject_type_alias "$1" "$2" finish 'type A = i64; type B = A<i64>; fn main() -> i64 { return 0; }' \
        'type alias `A` expects 0 generic argument(s), found 1'
    reject_type_alias "$1" "$2" finish 'trait Missing {} type A<T> where T: Missing = T; type B = A<i64>; fn main() -> i64 { return 0; }' \
        'type `i64` does not satisfy bound `Missing` for type alias `B` target via type alias `A` generic parameter `T`'
    reject_type_alias "$1" "$2" finish 'type A<T,U> = (T,U); type B = A<i64>; fn main() -> i64 { return 0; }' \
        'type alias `A` expects 2 generic argument(s), found 1'
    echo "type-alias-heads: 40 matching syntax diagnostics and 12 matching semantic errors"
}

check_type_alias_heads() {
    local stem=type_alias_heads base="$work/type_alias_heads-stage0/out" stage
    check_type_alias_diagnostics "$1" "$2"
    check_list_program "$1" "$2" "$stem" 25 41 57 "${type_alias_head_markers[@]}"
    check_frontend_dumps "$1" "$2" "$work/$stem.ns" "$stem" "${type_alias_head_markers[@]}"
    grep -Fq '"path":"cffi.Main::Reading","docs":["Keep both inline and ordered predicate bounds on the public alias.","The comma in the tuple is not a predicate separator."]' \
        "$base/nuis.doc-index.json"
    for stage in ast nir; do
        grep -Fxq '  pub type Reading<T: Read, U> where T: Scale + Stable, U: Stable = Entry<Tuple<T, U>, T>' "$base/$stem.$stage.txt"
    done
    grep -Fxq '  type Sample = Reading<i64, i64>' "$base/$stem.ast.txt"
    grep -Fq 'let reading: Sample =' "$base/$stem.ast.txt"
    grep -Fxq '  type Sample = Entry<Tuple<i64, i64>, i64>' "$base/$stem.nir.txt"
    grep -Fq 'let reading: Entry<Tuple<i64, i64>, i64> =' "$base/$stem.nir.txt"
    echo "type-alias-heads: checked bounds and expansion; AST, NIR, YIR and LLVM identical; native exits 25/41/57"
}
