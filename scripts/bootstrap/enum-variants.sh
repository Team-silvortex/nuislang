# Shared by cold component manufacture and the per-candidate CLI gate.
enum_variant_marker='declaration-parse: selected nuis/enum_variant_step_v1'
enum_variant_markers=()
for action in doc attribute name unit tuple named comma empty finish trailing; do
    enum_variant_markers+=("$enum_variant_marker $action")
done

check_enum_variant_diagnostics() {
    # A missing separator is diagnosed by the owner of the closing brace.
    reject_type_list "$1" "$2" 'enum E { , }' \
        'expected identifier, found symbol `,`'
    reject_type_list "$1" "$2" 'enum E { A,, B }' \
        'expected identifier, found symbol `,`'
    reject_type_list "$1" "$2" 'enum E { A B }' \
        'expected `}`, found identifier `B`'
    reject_type_list "$1" "$2" 'enum E { A(T) B }' \
        'expected `}`, found identifier `B`'
    reject_type_list "$1" "$2" 'enum E { A { x: T } B }' \
        'expected `}`, found identifier `B`'
    reject_type_list "$1" "$2" 'enum E { A() {} }' \
        'expected `}`, found symbol `{`'
    reject_type_list "$1" "$2" 'enum E { A {} () }' \
        'expected `}`, found symbol `(`'
    reject_type_list "$1" "$2" 'enum E { false }' \
        'expected identifier, found identifier `false`'
    reject_type_list "$1" "$2" 'enum E { A, pub B }' \
        'expected `}`, found identifier `B`'

    # Require the name before checking doc-only attributes, then parse the payload.
    reject_type_list "$1" "$2" $'enum E { A, /// orphan\n}' \
        'expected identifier, found symbol `}`'
    reject_type_list "$1" "$2" $'enum E { A /// next\n B }' \
        'expected `}`, found doc comment "next"'
    reject_type_list "$1" "$2" 'enum E { @doc("dangling") }' \
        'expected identifier, found symbol `}`'
    reject_type_list "$1" "$2" 'enum E { @bad }' \
        'expected identifier, found symbol `}`'
    reject_type_list "$1" "$2" 'enum E { @bad true }' \
        'expected identifier, found identifier `true`'
    reject_type_list "$1" "$2" 'enum E { @bad A(ref .) }' \
        'enum variant currently only supports doc comments or `@doc(...)` annotations'
    reject_type_list "$1" "$2" $'enum E { A, /// ok\n@bad B { x } }' \
        'enum variant currently only supports doc comments or `@doc(...)` annotations'
    reject_type_list "$1" "$2" 'enum E { @doc("x",) A }' \
        'expected annotation attribute value, found symbol `)`'
    reject_type_list "$1" "$2" 'enum E { A, @doc( }' \
        'expected annotation attribute value, found symbol `}`'

    # Preserve nested list errors and ordinary constructor checks.
    reject_type_list "$1" "$2" 'enum E { A { pub pub x: T } }' \
        'duplicate `pub` visibility modifier'
    reject_type_list "$1" "$2" 'enum E { A { x: (T, U), y: } }' \
        'expected identifier, found symbol `}`'
    reject_type_list "$1" "$2" 'enum E { A((T, U), B }' \
        'expected `)`, found symbol `}`'
    reject_type_list "$1" "$2" 'enum E { A } fn f() -> E { return E.A(1); }' \
        'payload-style struct constructor `E.A(...)` requires struct `E.A` to have exactly one field'
    reject_type_list "$1" "$2" 'enum E { A(i64) } fn f() -> E { return E.A(true); }' \
        'binding `value` expected type `i64`, found `bool`'
    reject_type_list "$1" "$2" 'enum E { A { n: i64 } } fn f() -> E { return E.A { v: 4 }; }' \
        'struct `E.A` has no field `v`'

    # Leave input truncated; no implicit closing tokens from the test wrapper.
    reject_type_list "$1" "$2" 'enum E {' \
        'expected identifier, found end of input' eof
    reject_type_list "$1" "$2" 'enum E { A' \
        'expected `}`, found end of input' eof
    reject_type_list "$1" "$2" 'enum E { A,' \
        'expected identifier, found end of input' eof
    reject_type_list "$1" "$2" 'enum E { A, /// pending' \
        'expected identifier, found end of input' eof
    reject_type_list "$1" "$2" 'enum E { @doc("pending")' \
        'expected identifier, found end of input' eof
    reject_type_list "$1" "$2" 'enum E { @bad' \
        'expected identifier, found end of input' eof
    reject_type_list "$1" "$2" 'enum E { A(' \
        'expected identifier, found end of input' eof
    reject_type_list "$1" "$2" 'enum E { A(T,' \
        'expected identifier, found end of input' eof
    reject_type_list "$1" "$2" 'enum E { A(T)' \
        'expected `}`, found end of input' eof
    reject_type_list "$1" "$2" 'enum E { A { n: i64' \
        'expected `}`, found end of input' eof
    reject_type_list "$1" "$2" 'enum E { A { n: i64 }' \
        'expected `}`, found end of input' eof
    reject_type_list "$1" "$2" 'enum E { A { n: i64 },' \
        'expected identifier, found end of input' eof
    echo "declaration-parse: 36 matching enum diagnostics for prefixes, payloads, separators and EOF"
}

check_enum_variants() {
    check_enum_variant_diagnostics "$1" "$2"
    check_list_program "$1" "$2" enum_variants 17 63 87 "${enum_variant_markers[@]}" \
        'type-parse: selected nuis/type_list_step_v1 tuple empty' \
        'type-parse: selected nuis/type_list_step_v1 tuple trailing' \
        'declaration-parse: selected nuis/declaration_field_step_v1 empty' \
        'declaration-parse: selected nuis/declaration_field_step_v1 type'
    local base="$work/enum_variants-stage0/out" stage
    for stage in ast nir; do
        grep -Fxq '    variant Bare' "$base/enum_variants.$stage.txt"
        grep -Fxq '    variant Tuple()' "$base/enum_variants.$stage.txt"
        grep -Fxq '    variant Named {' "$base/enum_variants.$stage.txt"
        grep -Fxq '    variant Many(i64, Tuple<i64, bool>)' "$base/enum_variants.$stage.txt"
    done
    grep -Fq '"docs":["Wait for work.","No payload."]' "$base/nuis.doc-index.json"
    grep -Fq 'return Event.Move<i64> { value: (n + 4) }' "$base/enum_variants.nir.txt"
    grep -Fq 'return Event.Paint<i64> { weight: (n + 4), color: (n + 5) }' "$base/enum_variants.nir.txt"
}
