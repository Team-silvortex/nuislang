# Sourced by check-token-hex-bootstrap.sh after its cold-build and
# diagnostic helpers are defined. All files live in the gate's private work dir.
reject_declaration_fields() {
    printf 'mod cpu Main { %s fn main() -> i64 { return 0; } }\n' "$3" >"$work/rejected.ns"
    compare_rejection "$1" "$2" "$4"
}

check_imported_declaration_fields() {
    local fixture="$root/scripts/bootstrap/fixtures/declaration_import"
    local dir="$work/decl-import" lane compiler argc rc file
    local args=(x y)
    for lane in stage0 candidate; do
        # The doc index includes the input path. Reuse its spelling, not its cache.
        mkdir -p "$dir/project"
        cp "$fixture"/{main.ns,shapes.ns,nuis.toml} "$dir/project/"
        compiler=$1
        if [[ $lane == candidate ]]; then compiler=$2; fi
        cold_compile "$compiler" "$dir" --packaging-mode native-cpu-llvm
        if [[ $lane == candidate ]]; then
            require_native "$dir"
            grep -Fxq 'declaration-parse: selected nuis/declaration_field_step_v1 pub' "$dir/log"
        elif grep -q '^declaration-parse:' "$dir/log"; then
            echo "stage0 unexpectedly used the native field parser" >&2; return 1
        fi
        for argc in 0 1 2; do
            rc=0
            "$dir/out/declaration_import" "${args[@]:0:argc}" >"$dir/stdout" || rc=$?
            [[ $rc -eq $(((5 + argc) * (10 + argc))) && ! -s "$dir/stdout" ]] || {
                echo "$lane: wrong imported field for $argc arguments: $rc" >&2; return 1
            }
        done
        mv "$dir" "$dir-$lane"
    done
    compare_handoffs "$dir-stage0/out" "$dir-candidate/out" declaration_import
    for file in declaration_import.ll nuis.doc-index.json; do
        cmp "$dir-stage0/out/$file" "$dir-candidate/out/$file"
    done
    grep -Fq '@packet_field field height: i64' "$dir-stage0/out/declaration_import.nir.txt"
    grep -Fq '@packet_field pub field width: i64' "$dir-stage0/out/declaration_import.nir.txt"
    grep -Fq 'field hidden: i64' "$dir-stage0/out/declaration_import.nir.txt"
    grep -Fq 'pub field scale: i64' "$dir-stage0/out/declaration_import.nir.txt"

    mkdir "$dir"
    cp "$fixture"/{shapes.ns,nuis.toml} "$dir/"
    sed 's/size.width/size.height/' "$fixture/main.ns" >"$dir/main.ns"
    compare_rejection "$1" "$2" 'type `Size` has no field `height`' "$dir"
    sed 's/make(n)/SizeAlias { width: n }/' "$fixture/main.ns" >"$dir/main.ns"
    compare_rejection "$1" "$2" 'struct literal `Size` cannot be constructed outside its defining module because it hides 1 private field' "$dir"
    sed 's/scale: factor/hidden: factor/' "$fixture/main.ns" >"$dir/main.ns"
    compare_rejection "$1" "$2" 'struct match pattern `Operation.Paint` references unknown field `hidden`' "$dir"
    echo "declaration-parse: imported record and payload returned 50, 66 and 84; private access, construction and matching rejected"
}

check_declaration_fields() {
    local action lane dir file argc rc
    local args=(x y)
    local declaration_field_markers=()
    for action in doc attribute pub name colon type comma empty finish trailing; do
        declaration_field_markers+=("declaration-parse: selected nuis/declaration_field_step_v1 $action")
    done
    cp "$root/scripts/bootstrap/fixtures/declaration_fields.ns" "$work/declaration_fields.ns"
    check_scanners "$2" "$work/declaration_fields.ns" "${declaration_field_markers[@]}"

    # A mixed fixture alone cannot prove that named variants use the same path.
    printf '%s\n' 'mod cpu Main {' \
        '  enum Command<T> { Start, Move(i64, i64), Paint {' \
        '    /// Field docs.' \
        '    pub @doc("channel") data: T, id: i64, }, Reset {}, Last { x: i64 } }' \
        '  fn main() -> i64 { return 0; }' '}' >"$work/variant-fields.ns"
    check_scanners "$2" "$work/variant-fields.ns" "${declaration_field_markers[@]}"

    reject_declaration_fields "$1" "$2" 'struct Point { , }' 'expected identifier, found symbol `,`'
    reject_declaration_fields "$1" "$2" 'struct Point { true: i64 }' 'expected identifier, found identifier `true`'
    reject_declaration_fields "$1" "$2" 'struct Point { pub }' 'expected identifier, found symbol `}`'
    reject_declaration_fields "$1" "$2" $'struct Point { /// orphan\n }' 'expected identifier, found symbol `}`'
    reject_declaration_fields "$1" "$2" 'struct Point { x i64 }' 'expected `:`, found identifier `i64`'
    reject_declaration_fields "$1" "$2" 'struct Point { pub x: }' 'expected identifier, found symbol `}`'
    reject_declaration_fields "$1" "$2" 'struct Point { x: i64 y: i64 }' 'expected `}`, found identifier `y`'
    reject_declaration_fields "$1" "$2" 'struct Point { x: i64,, y: i64 }' 'expected identifier, found symbol `,`'
    reject_declaration_fields "$1" "$2" 'struct Point { x: Pair<i64,>, }' 'expected identifier, found symbol `>`'
    reject_declaration_fields "$1" "$2" 'struct Point { x: (i64, i64 }' 'expected `)`, found symbol `}`'
    reject_declaration_fields "$1" "$2" 'struct Point { @bad z: i64 }' 'struct `Point` field `z` uses unknown annotation `@bad`'
    reject_declaration_fields "$1" "$2" 'struct Point { @packet_field x: i64 }' 'struct `Point` field `x` annotation `@packet_field` requires parent struct `Point` to also declare `@packet`'
    reject_declaration_fields "$1" "$2" '@packet struct Point { pub @packet_field(1) x: i64 }' 'struct `Point` field `x` annotation `@packet_field` does not take arguments'
    reject_declaration_fields "$1" "$2" 'enum Op { Set { pub x: i64, y: } }' 'expected identifier, found symbol `}`'
    reject_declaration_fields "$1" "$2" 'enum Op { Set { pub x: bool } Go }' 'expected `}`, found identifier `Go`'
    reject_declaration_fields "$1" "$2" 'struct Point { @doc("text",) x: i64 }' 'expected annotation attribute value, found symbol `)`'
    reject_declaration_fields "$1" "$2" 'struct Point { x: i64, @doc("end") }' 'expected identifier, found symbol `}`'
    reject_declaration_fields "$1" "$2" 'struct Point { pub @doc("x") pub x: i64 }' 'duplicate `pub` visibility modifier'
    if NUISC_TRACE_TOKEN_HEX=1 "$2" check "$work/rejected.ns" >"$work/duplicate-pub.log" 2>&1; then
        echo "traced candidate accepted duplicate field visibility" >&2; exit 1
    fi
    grep -Fxq 'declaration-parse: selected nuis/declaration_field_step_v1 duplicate-pub' "$work/duplicate-pub.log"
    printf '%s' 'mod cpu Main { struct Point { pub x: i64,' >"$work/rejected.ns"
    compare_rejection "$1" "$2" 'expected identifier, found end of input'
    printf '%s' 'mod cpu Main { struct Point { x: i64' >"$work/rejected.ns"
    compare_rejection "$1" "$2" 'expected `}`, found end of input'
    echo "declaration-parse: twenty declaration diagnostics identical, including duplicate pub and incomplete fields"

    build_standalone "$2" declarations-candidate declaration_fields 55 "${declaration_field_markers[@]}"
    build_standalone "$1" declarations-stage0 declaration_fields 55
    compare_handoffs "$work/declarations-stage0/out" "$work/declarations-candidate/out" declaration_fields
    for file in declaration_fields.ll nuis.doc-index.json; do
        cmp "$work/declarations-stage0/out/$file" "$work/declarations-candidate/out/$file"
    done
    grep -Fq '@packet_field pub field width: i64' "$work/declarations-stage0/out/declaration_fields.ast.txt"
    grep -Fq 'field payload: Envelope<Size, i64>' "$work/declarations-stage0/out/declaration_fields.ast.txt"
    for lane in declarations-candidate declarations-stage0; do
        dir="$work/$lane"
        [[ ! -s "$dir/stdout" ]] || { echo "$lane: unexpected output" >&2; exit 1; }
        for argc in 1 2; do
            rc=0
            "$dir/out/declaration_fields" "${args[@]:0:argc}" >"$dir/args.stdout" || rc=$?
            [[ $rc -eq $((55 + 13 * argc)) && ! -s "$dir/args.stdout" ]] || {
                echo "$lane: wrong field projection for $argc arguments: $rc" >&2; return 1
            }
        done
    done
    echo "declaration-parse: matching AST, docs and LLVM; nested fields and named variant returned 55, 68 and 81"
    check_imported_declaration_fields "$1" "$2"
}
