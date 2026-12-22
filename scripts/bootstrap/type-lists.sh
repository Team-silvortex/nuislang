# Shared by the two-generation seed check and its per-candidate application gate.
parameter_markers=()
for action in name colon bound plus comma finish; do
    parameter_markers+=("type-parse: selected nuis/generic_parameter_step_v1 $action")
done
type_argument_markers=()
for action in type comma finish; do
    type_argument_markers+=("type-parse: selected nuis/type_list_step_v1 arguments $action")
done
tuple_type_markers=()
for action in type comma finish empty trailing; do
    tuple_type_markers+=("type-parse: selected nuis/type_list_step_v1 tuple $action")
done
type_list_markers=("${parameter_markers[@]}" "${type_argument_markers[@]}" "${tuple_type_markers[@]}")

reject_type_list() {
    if [[ ${5:-} == eof ]]; then
        printf 'mod cpu Main { %s' "$3" >"$work/rejected.ns"
    else
        printf 'mod cpu Main { %s fn main() -> i64 { return 0; } }\n' "$3" >"$work/rejected.ns"
    fi
    compare_rejection "$1" "$2" "$4"
}

check_type_list_diagnostics() {
    reject_type_list "$1" "$2" 'struct Empty<> {}' 'expected identifier, found symbol `>`'
    reject_type_list "$1" "$2" 'enum E<T,> { A }' 'expected identifier, found symbol `>`'
    reject_type_list "$1" "$2" 'type Alias<T U> = T;' 'expected `>`, found identifier `U`'
    reject_type_list "$1" "$2" 'fn f<T: >(t: T) -> T { return t; }' 'expected identifier, found symbol `>`'
    reject_type_list "$1" "$2" 'impl<T: First + > I for T {}' 'expected identifier, found symbol `>`'
    reject_type_list "$1" "$2" 'struct S<T + Copy> {}' 'expected `>`, found symbol `+`'
    reject_type_list "$1" "$2" 'struct S<T: One: Two> {}' 'expected `>`, found symbol `:`'
    reject_type_list "$1" "$2" 'struct S<T: A<X,>> {}' 'expected identifier, found symbol `>`'
    reject_type_list "$1" "$2" 'type Alias = Box<>;' 'expected identifier, found symbol `>`'
    reject_type_list "$1" "$2" 'type Alias = Box<i64,>;' 'expected identifier, found symbol `>`'
    reject_type_list "$1" "$2" 'type Alias = Box<(i64,),>;' 'expected identifier, found symbol `>`'
    reject_type_list "$1" "$2" 'struct A { item: Outer<Inner<i64>, (i64, bool>, rest: bool }' 'expected `)`, found symbol `>`'
    reject_type_list "$1" "$2" 'struct A { item: (Box<i64), rest: i64 }' 'expected `>`, found symbol `)`'
    reject_type_list "$1" "$2" 'enum E<T> { A(,T) }' 'expected identifier, found symbol `,`'
    reject_type_list "$1" "$2" 'enum E { A(i64,,) }' 'expected identifier, found symbol `,`'
    reject_type_list "$1" "$2" 'type Alias = (i64 bool);' 'expected `)`, found identifier `bool`'
    reject_type_list "$1" "$2" 'struct S { item: F<A B>, rest: i64 }' 'expected `>`, found identifier `B`'
    reject_type_list "$1" "$2" 'fn f() -> i64 { return h<(i64,),>(1); }' 'expected `;`, found symbol `,`'
    reject_type_list "$1" "$2" 'fn f() -> i64 { return x.field<(T, U),>(1); }' 'expected `;`, found symbol `,`'
    reject_type_list "$1" "$2" 'type Alias = Box<ref >;' 'expected identifier, found symbol `>`'
    reject_type_list "$1" "$2" 'struct S<true> {}' 'expected identifier, found identifier `true`'
    reject_type_list "$1" "$2" 'type Alias = Box<T, (ref U?, (X,),),, V>;' 'expected identifier, found symbol `,`'
    reject_type_list "$1" "$2" 'trait First {} trait Second {} impl First for i64 {} fn f<T: First + Second>(x: T) -> T { return x; } fn test() -> i64 { return f<i64>(4); }' 'type `i64` does not satisfy bound `Second` for function `test` body call `f` generic parameter `T`'
    reject_type_list "$1" "$2" 'fn f() -> i64 { let t: (i64,) = (1, 2); return 0; }' 'tuple literal `Tuple` expects 2 generic argument(s), found 1'
    reject_type_list "$1" "$2" 'fn f() -> i64 { let t: (i64, bool) = (1, 2); return 0; }' 'binding `1` expected type `bool`, found `i64`'
    reject_type_list "$1" "$2" 'struct S<T: A +' 'expected identifier, found end of input' eof
    reject_type_list "$1" "$2" 'type Alias = Outer<(T, U)' 'expected `>`, found end of input' eof
    reject_type_list "$1" "$2" 'type Alias = (T,' 'expected identifier, found end of input' eof
    echo "type-parse: 28 matching diagnostics including bound, tuple, separator and probe errors"
}

check_type_lists() {
    check_type_list_diagnostics "$1" "$2"
    # No tuple type annotation here: the enum payload itself must use the component.
    printf '%s\n' 'mod cpu Main { enum E { Empty(), Single(i64), Pair(i64, bool,) } fn main() -> i64 { return 0; } }' >"$work/tuple-variants.ns"
    check_scanners "$2" "$work/tuple-variants.ns" "${tuple_type_markers[@]}"

    check_list_program "$1" "$2" type_lists 58 71 84 "${type_list_markers[@]}"
    local base="$work/type_lists-stage0/out"
    grep -Fq 'struct Box<T: First + Second, U>' "$base/type_lists.ast.txt"
    grep -Fq 'head<i64, Tuple<i64, i64>>(value)' "$base/type_lists.ast.txt"
    grep -Fq 'item: Box<i64, Tuple<i64, i64>>) -> i64' "$base/type_lists.nir.txt"

    check_list_program "$1" "$2" tuple_types 34 47 60 "${type_argument_markers[@]}" \
        'type-parse: selected nuis/type_list_step_v1 tuple trailing' \
        'expression-parse: selected nuis/name_suffix_v1 restore'
    base="$work/tuple_types-stage0/out"
    grep -Fq 'if (n < (1 + 0))' "$base/tuple_types.ast.txt"
    grep -Fq 'keep<Tuple<Pair<i64, i64>, Tuple<i64>>>(p)' "$base/tuple_types.ast.txt"
    grep -Fq 'input: Tuple<Pair<i64, i64>, Tuple<i64>>) -> Tuple<Pair<i64, i64>, Tuple<i64>>' "$base/tuple_types.nir.txt"
}
