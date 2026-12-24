# Shared by manufacturing, the two standalone builds and the real project gate.
nominal_head_marker='declaration-parse: selected nuis/nominal_head_step_v1'
nominal_head_core=()
for kind in struct enum; do
    nominal_head_core+=("$nominal_head_marker $kind keyword" "$nominal_head_marker $kind name")
done
nominal_head_core+=("$nominal_head_marker struct fields" "$nominal_head_marker enum variants")
nominal_head_markers=("${nominal_head_core[@]}")
for kind in struct enum; do
    nominal_head_markers+=("$nominal_head_marker $kind generics" "$nominal_head_marker $kind where")
done

reject_nominal_head() {
    # Leave truncated headers at EOF rather than supplying a synthetic brace.
    printf 'mod cpu Main { pub @doc("head") %s %s\n' "$3" "$5" >"$work/rejected.ns"
    compare_rejection "$1" "$2" "$6"
    trace_rejected_pattern "$2" "$nominal_head_marker $3 $4"
}

check_nominal_bounds() {
    local seed=$1 candidate=$2 kind=$3 body create params
    local -a markers
    if [[ $kind == struct ]]; then
        body='{ value: T }'
        create='Input<i64> { value: 7 }'
    else
        body='{ Value(T), Empty }'
        create='Input.Value(7)'
    fi
    # Both forms must constrain the instantiated type, not just print in a dump.
    for params in '<T: Valid>' '<T> where T: Valid'; do
        printf 'mod cpu Main { trait Valid {} impl Valid for bool {} %s Input%s %s fn main() -> i64 { let x: Input<i64> = %s; return 0; } }\n' \
            "$kind" "$params" "$body" "$create" >"$work/rejected.ns"
        compare_rejection "$seed" "$candidate" 'type `i64` does not satisfy bound `Valid`'
        markers=("$nominal_head_marker $kind generics")
        if [[ $params == *where* ]]; then markers+=("$nominal_head_marker $kind where"); fi
        trace_rejected_pattern "$candidate" "${markers[@]}"
    done
    reject_type_list "$seed" "$candidate" "$kind Input<T> where T: Missing $body" \
        'references unknown generic bound trait `Missing`'
    trace_rejected_pattern "$candidate" "$nominal_head_marker $kind where"
    reject_type_list "$seed" "$candidate" "trait Valid {} $kind Input<T> where U: Valid $body" \
        'where clause references unknown generic parameter `U`'
    trace_rejected_pattern "$candidate" "$nominal_head_marker $kind where"
}

check_nominal_head_diagnostics() {
    local kind
    for kind in struct enum; do
        reject_nominal_head "$1" "$2" "$kind" missing-name '' 'expected identifier, found end of input'
        reject_nominal_head "$1" "$2" "$kind" missing-name 'true {}' 'expected identifier, found identifier `true`'
        reject_nominal_head "$1" "$2" "$kind" missing-name 'false<T> {}' 'expected identifier, found identifier `false`'
        reject_nominal_head "$1" "$2" "$kind" missing-name '{ }' 'expected identifier, found symbol `{`'
        reject_nominal_head "$1" "$2" "$kind" generics 'Box<T,> {}' 'expected identifier, found symbol `>`'
        reject_nominal_head "$1" "$2" "$kind" generics 'Box<T + Bound> {}' 'expected `>`, found symbol `+`'
        reject_nominal_head "$1" "$2" "$kind" generics 'Box<T: Lib.X<(T,U>> {}' 'expected `)`, found symbol `>`'
        reject_nominal_head "$1" "$2" "$kind" missing-body 'Box<T>' 'expected `{`, found end of input'
        reject_nominal_head "$1" "$2" "$kind" missing-body 'Box<T><U> {}' 'expected `{`, found symbol `<`'
        reject_nominal_head "$1" "$2" "$kind" missing-body 'Box<T> whereX T: A {}' 'expected `{`, found identifier `whereX`'
        reject_nominal_head "$1" "$2" "$kind" where 'Box where {}' 'expected identifier, found symbol `{`'
        reject_nominal_head "$1" "$2" "$kind" where 'Box<T> where T: A,' 'expected identifier, found end of input'
        reject_nominal_head "$1" "$2" "$kind" where 'Box<T> where T: A,, {}' 'expected identifier, found symbol `,`'
        reject_nominal_head "$1" "$2" "$kind" where 'Box<T> where T: A + { }' 'expected identifier, found symbol `{`'
        reject_nominal_head "$1" "$2" "$kind" missing-body 'Box<T> where T: A where T: B {}' 'expected `{`, found identifier `where`'
        reject_nominal_head "$1" "$2" "$kind" missing-body 'Box<T> where T: A fn next() {}' 'expected `{`, found identifier `fn`'
        check_nominal_bounds "$1" "$2" "$kind"
    done
    echo "nominal-heads: 32 matching syntax diagnostics and 8 matching bound errors"
}

check_nominal_heads() {
    local stem=nominal_heads base="$work/nominal_heads-stage0/out"
    check_nominal_head_diagnostics "$1" "$2"
    check_list_program "$1" "$2" "$stem" 13 25 39 "${nominal_head_markers[@]}"
    check_frontend_dumps "$1" "$2" "$work/$stem.ns" "$stem" "${nominal_head_markers[@]}"
    grep -Fxq '  pub struct Input<T: Sample, U> where T: Scale + Offset, U: Offset' "$base/$stem.ast.txt"
    grep -Fxq '  pub enum Change<T: Sample + Scale> where T: Offset' "$base/$stem.ast.txt"
    grep -Fxq '  pub struct Change.Multiply<T: Sample + Scale> where T: Offset' "$base/$stem.nir.txt"
    grep -Fq 'let input: Input<i64, i64> = Input<i64, i64>' "$base/$stem.nir.txt"
    echo "nominal-heads: struct and enum bounds, AST, NIR, YIR and LLVM identical; native exits 13/25/39"
}
