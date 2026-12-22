# A module header, member readers, and its closing brace all use the same leaf.
module_item_marker='declaration-parse: selected nuis/module_item_step_v1'
module_item_seed=()
for action in doc attribute pub header close struct enum trait impl const type function; do
    module_item_seed+=("$module_item_marker $action")
done
module_item_markers=("${module_item_seed[@]}" "$module_item_marker leading-extern" "$module_item_marker extern")
module_item_showcase=()
for action in header close struct type function; do
    module_item_showcase+=("$module_item_marker $action")
done

reject_module_item() {
    case ${6:-body} in
        pre) printf '%s\n' "$4" ;;
        eof) printf 'mod cpu Main { %s' "$4" ;;
        body) printf 'mod cpu Main { %s }\n' "$4" ;;
    esac >"$work/rejected.ns"
    compare_rejection "$1" "$2" "$5"
    trace_rejected_pattern "$2" "$module_item_marker $3"
}

check_module_item_diagnostics() {
    reject_module_item "$1" "$2" nested-mod 'mod cpu Nested {}' 'nested mod definitions are not allowed in module bodies'
    reject_module_item "$1" "$2" function 'pub mod cpu Nested {}' 'expected `fn`, found identifier `mod`'
    reject_module_item "$1" "$2" function '@doc("x") mod cpu Nested {}' 'expected `fn`, found identifier `mod`'
    reject_module_item "$1" "$2" function 'pub }' 'expected `fn`, found symbol `}`'
    reject_module_item "$1" "$2" function '@doc("x") }' 'expected `fn`, found symbol `}`'
    reject_module_item "$1" "$2" function 'pub pub struct S {}' 'duplicate `pub` visibility modifier'
    reject_module_item "$1" "$2" function '@doc("x") pub @ok pub enum E {}' 'duplicate `pub` visibility modifier'
    reject_module_item "$1" "$2" function '@ ; struct T {}' 'expected identifier, found symbol `;`'
    reject_module_item "$1" "$2" function '@meta("x" struct S {}' 'expected `)`, found identifier `struct`'
    reject_module_item "$1" "$2" struct '@meta((1)) pub struct S {}' 'expected annotation attribute value, found symbol `(`'
    reject_module_item "$1" "$2" const '@tag pub const C: i64 = 1;' 'top-level const currently only supports doc comments or `@doc(...)` annotations'
    reject_module_item "$1" "$2" type 'pub @tag type T = i64;' 'top-level type alias currently only supports doc comments or `@doc(...)` annotations'
    reject_module_item "$1" "$2" trait 'pub @tag trait T {}' 'trait currently only supports doc comments or `@doc(...)` annotations'
    reject_module_item "$1" "$2" impl '@doc("x") impl T for i64 {}' 'expected `impl`, found symbol `@`'
    reject_module_item "$1" "$2" impl 'pub impl T for i64 {}' 'expected `impl`, found identifier `pub`'
    reject_module_item "$1" "$2" impl 'impl T for i64 { pub fn m() {} }' 'impl methods do not support independent `pub` visibility in the current frontend'
    reject_module_item "$1" "$2" struct '@doc("x") pub struct {}' 'expected identifier, found symbol `{`'
    reject_module_item "$1" "$2" enum '@doc("x") pub enum { A }' 'expected identifier, found symbol `{`'
    reject_module_item "$1" "$2" trait '@doc("x") pub trait { }' 'expected identifier, found symbol `{`'
    reject_module_item "$1" "$2" impl 'impl T i64 {}' 'expected `for`, found identifier `i64`'
    reject_module_item "$1" "$2" type '@doc("x") pub type A i64;' 'expected `=`, found identifier `i64`'
    reject_module_item "$1" "$2" const 'pub @doc("x") const X: i64 1;' 'expected `=`, found integer `1`'
    reject_module_item "$1" "$2" function 'pub @doc("x") async struct S {}' 'expected `fn`, found identifier `struct`'
    reject_module_item "$1" "$2" function 'test "label" fn f() {}' 'test declarations now require `test(...) fn ...`'
    reject_module_item "$1" "$2" function 'benchmark "label" fn f() {}' 'benchmark declarations now require `benchmark(...) fn ...`'
    reject_module_item "$1" "$2" function 'structural S {}' 'expected `fn`, found identifier `structural`'
    reject_module_item "$1" "$2" extern 'pub @doc("x") extern "c" fn f();' 'module-level extern declarations currently only support `pub` before `extern`'
    reject_module_item "$1" "$2" extern 'extern "c" @other("x") fn f();' 'extern declarations currently only support `@host_symbol("...")` annotations'
    reject_module_item "$1" "$2" extern 'extern "c" @host_symbol("") fn f();' 'extern declaration annotation `@host_symbol("...")` requires a non-empty host symbol'
    reject_module_item "$1" "$2" extern 'pub extern "c" interface { }' 'expected identifier, found symbol `{`'
    reject_module_item "$1" "$2" leading-extern '@doc("x") pub extern "c" fn f(); mod cpu Main {}' 'module-level extern declarations currently only support `pub` before `extern`' pre
    reject_module_item "$1" "$2" leading-extern 'pub extern "c" @broken fn f(); mod cpu Main {}' 'extern declarations currently only support `@host_symbol("...")` annotations' pre
    reject_module_item "$1" "$2" leading-extern 'extern interface A { wrong } mod cpu Main {}' 'expected `fn`, found identifier `wrong`' pre
    reject_module_item "$1" "$2" header 'pub pub extern fn f(); mod cpu Main {}' 'expected `mod`, found identifier `pub`' pre
    reject_module_item "$1" "$2" header '@tag mod cpu Main {}' 'expected `mod`, found symbol `@`' pre
    reject_module_item "$1" "$2" header '@ ; extern fn f(); mod cpu Main {}' 'expected `mod`, found symbol `@`' pre
    reject_module_item "$1" "$2" header 'use cpu Util; pub struct S {}' 'expected `mod`, found identifier `pub`' pre
    reject_module_item "$1" "$2" function 'pub @doc("x")' 'expected `fn`, found end of input' eof
    reject_module_item "$1" "$2" function '' 'expected `fn`, found end of input' eof
    reject_module_item "$1" "$2" function '@unterminated(1' 'expected `)`, found end of input' eof
    reject_module_item "$1" "$2" extern 'pub extern "c"' 'expected `fn`, found end of input' eof
    reject_module_item "$1" "$2" leading-extern 'extern "c"' 'expected `fn`, found end of input' pre
    echo "module-items: 42 matching diagnostics including malformed prefixes, nested mod and EOF"
}

check_module_items() {
    local stem=module_items lane dir argc rc doc
    local args=(x y) expected=(52 63 74)
    check_module_item_diagnostics "$1" "$2"
    check_standalone_pair "$1" "$2" "$stem" "${expected[0]}" "${module_item_markers[@]}"
    check_frontend_dumps "$1" "$2" "$work/$stem.ns" "$stem" "${module_item_markers[@]}"

    local base="$work/$stem-stage0/out"
    grep -Fxq '  pub extern "c" @host_symbol("argv.count") fn count() -> i64' "$base/$stem.ast.txt"
    grep -Fxq '  pub extern "c" @host_symbol("stdout.write") fn write_label(label: i64) -> i64' "$base/$stem.ast.txt"
    grep -Fxq '  @noinline pub fn score<T: Combine>(left: T, right: T) -> T' "$base/$stem.ast.txt"
    grep -Fxq '    let n: i64 = extern "c" host_argv_count()' "$base/$stem.nir.txt"
    grep -Fxq '    return impl.Combine.for.i64.combine(left, right)' "$base/$stem.nir.txt"
    for doc in '"documented_item_count":7,' \
            'cffi.Main","docs":["Members from the same input, before and after the module header."]' \
            'cffi.Main::OFFSET","docs":["The fixed adjustment."]' \
            'cffi.Main::Input","docs":["The input type."]' \
            'cffi.Main::Sample","docs":["A single input value.","Keep (text), @, pub and } inside an argument."]' \
            'cffi.Main::Mode","docs":["Which adjustment to apply."]' \
            'cffi.Main::Combine","docs":["Combine two values."]' \
            'cffi.Main::score","docs":["Keep the bound on the function."]'; do
        grep -Fq "$doc" "$base/nuis.doc-index.json" || { echo "missing member documentation: $doc" >&2; return 1; }
    done
    printf M >"$work/module.expected"
    for lane in stage0 candidate; do
        dir="$work/$stem-$lane"
        cmp "$work/module.expected" "$dir/stdout"
        for argc in 1 2; do
            rc=0
            "$dir/out/$stem" "${args[@]:0:argc}" >"$dir/args.stdout" || rc=$?
            [[ $rc == "${expected[argc]}" ]] || { echo "$lane: unexpected module result: $rc" >&2; return 1; }
            cmp "$work/module.expected" "$dir/args.stdout"
        done
    done
    echo "module-items: identical AST, NIR, YIR, docs and LLVM; native M with exits 52/63/74"
}

check_module_constants() {
    local stem=module_constants source="$work/module_constants.ns"
    local markers=("$module_item_marker const" "$module_item_marker function" "$primary_head name" "expression-parse: selected nuis/name_suffix_v1 call")
    check_list_program "$1" "$2" "$stem" 7 3 5 "${markers[@]}"
    check_frontend_dumps "$1" "$2" "$source" "$stem" "${markers[@]}"

    # Generation parity alone cannot catch a shared lowering error.
    local base="$work/$stem-stage0/out/$stem"
    grep -Fxq '      then return keep(LIMIT)' "$base.ast.txt"
    grep -Fxq '      then return keep(7)' "$base.nir.txt"
    grep -Fxq '    let LIMIT: i64 = ((keep(7) - n) + 1)' "$base.nir.txt"
    [[ $(grep -Fxc '    if (keep(LIMIT) != LIMIT)' "$base.nir.txt") == 2 ]]

    local prefix='mod cpu Main { const LIMIT: i64 = 7; fn keep(v: i64) -> i64 { return v; }'
    printf '%s fn main() -> i64 { let LIMIT: bool = true; return keep(LIMIT); } }\n' "$prefix" >"$work/rejected.ns"
    compare_rejection "$1" "$2" 'function `keep` argument 1 expects `i64`, found `bool`'
    printf '%s fn main() -> i64 { return keep(MISSING); } }\n' "$prefix" >"$work/rejected.ns"
    compare_rejection "$1" "$2" 'unknown value `MISSING`'
    printf '%s fn main() -> i64 { return keep(LIMIT, 2); } }\n' "$prefix" >"$work/rejected.ns"
    compare_rejection "$1" "$2" 'function `keep` expects 1 args, found 2'
    echo "module-constants: direct, parameter and local exits 7/3/5; matching shadow, unknown and arity errors"
}
