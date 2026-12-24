# Only the first occurrence of each validated action is traced in a process.
module_header_marker='declaration-parse: selected nuis/module_header_step_v1'
module_header_core=()
for action in preview mod domain unit open; do
    module_header_core+=("$module_header_marker $action")
done
module_header_imports=("${module_header_core[@]}")
for action in use use-domain use-unit use-end; do
    module_header_imports+=("$module_header_marker $action")
done
module_header_seed=("${module_header_imports[@]}" "$module_header_marker leading-doc" "$module_header_marker after-use-doc")
module_header_markers=("${module_header_seed[@]}" "$module_header_marker extern" "$module_header_marker trailing-doc")

reject_module_header() {
    printf '%s\n' "$4" >"$work/rejected.ns"
    compare_rejection "$1" "$2" "$5"
    trace_rejected_pattern "$2" "$module_header_marker $3"
}

check_module_header_diagnostics() {
    reject_module_header "$1" "$2" missing-mod '/// docs only' 'expected `mod`, found end of input'
    reject_module_header "$1" "$2" missing-name 'use' 'expected identifier, found end of input'
    reject_module_header "$1" "$2" missing-name 'use true Main;' 'expected identifier, found identifier `true`'
    reject_module_header "$1" "$2" missing-name 'use cpu ;' 'expected identifier, found symbol `;`'
    reject_module_header "$1" "$2" missing-semi 'use cpu Main' 'expected `;`, found end of input'
    reject_module_header "$1" "$2" missing-semi 'use cpu Main mod cpu Main {}' 'expected `;`, found identifier `mod`'
    reject_module_header "$1" "$2" missing-mod $'use cpu Main; /// closed\nuse cpu CpuWorker; mod cpu Main {}' 'expected `mod`, found identifier `use`'
    reject_module_header "$1" "$2" missing-mod 'extern fn f() -> i64; use cpu Main;' 'expected `mod`, found identifier `use`'
    reject_module_header "$1" "$2" extern $'extern fn f() -> i64; /// invalid\npub extern fn g() -> i64; mod cpu Main {}' 'module-level extern declarations currently only support `pub` before `extern`'
    reject_module_header "$1" "$2" missing-mod '@doc("not a comment") mod cpu Main {}' 'expected `mod`, found symbol `@`'
    reject_module_header "$1" "$2" missing-mod 'module cpu Main {}' 'expected `mod`, found identifier `module`'
    reject_module_header "$1" "$2" missing-name 'mod false Main {}' 'expected identifier, found identifier `false`'
    reject_module_header "$1" "$2" missing-name 'mod cpu {' 'expected identifier, found symbol `{`'
    reject_module_header "$1" "$2" missing-open 'mod cpu Main' 'expected `{`, found end of input'
    reject_module_header "$1" "$2" missing-open 'mod cpu Main ;' 'expected `{`, found symbol `;`'
    reject_module_header "$1" "$2" open 'mod cpu Main {} mod cpu Second {}' 'unexpected trailing tokens after module'
    echo "module-headers: 16 matching diagnostics including split imports, decorated externs and EOF"
}

check_module_headers() {
    local stem=module_headers lane dir argc rc stage
    local args=(x y) expected=(11 21 31)
    check_module_header_diagnostics "$1" "$2"
    check_standalone_pair "$1" "$2" "$stem" "${expected[0]}" "${module_header_markers[@]}"
    check_frontend_dumps "$1" "$2" "$work/$stem.ns" "$stem" "${module_header_markers[@]}"

    local base="$work/$stem-stage0/out"
    # Pin order and ownership independently of agreement between the compilers.
    printf '%s\n' 'use data FabricPlane' 'use cpu CpuWorker' >"$work/imports.expected"
    for stage in ast nir; do
        grep '^use ' "$base/$stem.$stage.txt" >"$work/imports.observed"
        cmp "$work/imports.expected" "$work/imports.observed"
    done
    grep -Fq 'cffi.Main","docs":["Before imports.","After imports.","After externs."]' "$base/nuis.doc-index.json"
    grep -Fq 'cffi.Main::main","docs":["Count through the preamble."]' "$base/nuis.doc-index.json"
    grep -Fxq '    let n: i64 = extern "c" host_argv_count()' "$base/$stem.nir.txt"
    grep -Fxq '    let written: i64 = extern "c" host_stdout_write(extern "c" host_text_handle("H"))' "$base/$stem.nir.txt"
    printf H >"$work/header.expected"
    for lane in stage0 candidate; do
        dir="$work/$stem-$lane"
        cmp "$work/header.expected" "$dir/stdout"
        for argc in 1 2; do
            rc=0
            "$dir/out/$stem" "${args[@]:0:argc}" >"$dir/args.stdout" || rc=$?
            [[ $rc == "${expected[argc]}" ]] || { echo "$lane: unexpected header result: $rc" >&2; return 1; }
            cmp "$work/header.expected" "$dir/args.stdout"
        done
    done
    echo "module-headers: ordered imports, docs, AST, NIR, YIR and LLVM identical; native H with exits 11/21/31"
}
