check_scanners() {
    local compiler=$1 input=$2 expected
    shift 2
    if ! NUISC_TRACE_TOKEN_HEX=1 "$compiler" check "$input" >"$work/check.log" 2>&1; then
        cat "$work/check.log" >&2
        return 1
    fi
    check_no_unselected_readers "$work/check.log"
    for expected in "$@"; do
        grep -Fxq "$expected" "$work/check.log" || { echo "missing during check: $expected" >&2; return 1; }
    done
    if grep -q '^token-handoff:' "$work/check.log"; then
        echo "check unexpectedly ran the record writer" >&2
        return 1
    fi
}

check_rejection() {
    local rc=0 source=${4:-$work/rejected.ns}
    (unset NUISC_TRACE_TOKEN_HEX; "$1" check "$source") >"$2" 2>&1 || rc=$?
    if [[ $rc -ne 1 ]]; then
        echo "expected rejection (exit 1), got $rc for: $3" >&2
        return 1
    fi
    grep -Fq "$3" "$2" || { cat "$2" >&2; return 1; }
}
compare_rejection() {
    check_rejection "$1" "$work/reference.error" "$3" "${4:-}"
    check_rejection "$2" "$work/candidate.error" "$3" "${4:-}"
    cmp "$work/reference.error" "$work/candidate.error"
}

# Identical dumps are not enough: require the selected readers on each CLI path.
check_frontend_dumps() {
    local seed=$1 candidate=$2 src=$3 stem=$4 stage expected log
    shift 4
    check_scanners "$candidate" "$src" "$@"
    for stage in ast nir yir; do
        log="$work/$stem-$stage.log"
        NUISC_TRACE_TOKEN_HEX=1 "$seed" "dump-$stage" "$src" \
            >"$work/$stem-seed.$stage" 2>"$log" || { cat "$log" >&2; return 1; }
        if grep -Eq '^(expression|statement|declaration|type)-parse:' "$log"; then
            echo "stage0 used a candidate reader during dump-$stage" >&2; return 1
        fi
        NUISC_TRACE_TOKEN_HEX=1 "$candidate" "dump-$stage" "$src" \
            >"$work/$stem-candidate.$stage" 2>"$log" || { cat "$log" >&2; return 1; }
        check_no_unselected_readers "$log"
        for expected in "$@"; do
            grep -Fxq "$expected" "$log" || {
                echo "$stem: missing during dump-$stage: $expected" >&2; return 1;
            }
        done
        cmp "$work/$stem-seed.$stage" "$work/$stem-candidate.$stage"
    done
}

compare_handoffs() {
    local file
    for file in "$3".{source.ns,tokens.txt,ast.txt,nir.txt,yir} nuis.compiler-stage-handoff.toml; do
        cmp "$1/$file" "$2/$file"
    done
}

# Compile the same portable source without the demo manifest's fixed CPU target.
# A private cwd gives each standalone source build a fresh compile cache.
build_standalone() {
    local compiler dir="$work/$2" stem=$3 expected_rc=$4 lane=$2 scan rc=0
    compiler=$(command -v "$1")
    shift 4
    [[ "$compiler" == /* ]] || compiler="$PWD/$compiler"
    mkdir "$dir"
    if ! (cd "$dir" && NUISC_TRACE_TOKEN_HEX=1 "$compiler" compile "$work/$stem.ns" out --packaging-mode native-cpu-llvm) >"$dir/log" 2>&1; then
        cat "$dir/log" >&2
        return 1
    fi
    grep -q '^compile_cache: miss ' "$dir/log"
    if [[ "$lane" == *-candidate ]]; then
        require_native "$dir"
        for scan in "$@"; do
            grep -Fxq "$scan" "$dir/log" || { echo "missing in $stem build: $scan" >&2; return 1; }
        done
    elif grep -Eq '^(token-(scan|decode|handoff)|(expression|statement|declaration|type)-parse):' "$dir/log"; then
        echo "rollback compiler unexpectedly used a Nuis frontend component" >&2
        return 1
    fi
    "$dir/out/$stem" >"$dir/stdout" || rc=$?
    [[ $rc -eq $expected_rc ]] || { echo "$stem returned $rc, expected $expected_rc" >&2; return 1; }
}

# Each lane must also reproduce its own compiled AST and NIR via the dump commands.
check_standalone_pair() {
    local seed=$1 candidate=$2 stem=$3 expected_rc=$4 lane dir compiler stage
    shift 4
    cp "$root/scripts/bootstrap/fixtures/$stem.ns" "$work/$stem.ns"
    check_scanners "$candidate" "$work/$stem.ns" "$@"
    build_standalone "$candidate" "$stem-candidate" "$stem" "$expected_rc" "$@"
    build_standalone "$seed" "$stem-stage0" "$stem" "$expected_rc"
    local base="$work/$stem-stage0/out" native="$work/$stem-candidate/out"
    compare_handoffs "$base" "$native" "$stem"
    cmp "$base/$stem.ll" "$native/$stem.ll"
    cmp "$base/nuis.doc-index.json" "$native/nuis.doc-index.json"
    for lane in stage0 candidate; do
        dir="$work/$stem-$lane"
        compiler=$seed
        if [[ $lane == candidate ]]; then compiler=$candidate; fi
        for stage in ast nir; do
            "$compiler" "dump-$stage" "$work/$stem.ns" >"$dir/dump-$stage" 2>"$dir/$stage.log" || {
                cat "$dir/$stage.log" >&2; return 1
            }
            cmp "$dir/dump-$stage" "$dir/out/$stem.$stage.txt"
        done
    done
}

# Reuse the same two executables with zero, one and two extra arguments.
check_list_program() {
    local seed=$1 candidate=$2 stem=$3 lane dir argc rc
    local expected=("$4" "$5" "$6")
    local args=(x y)
    shift 6
    check_standalone_pair "$seed" "$candidate" "$stem" "${expected[0]}" "$@"
    for lane in stage0 candidate; do
        dir="$work/$stem-$lane"
        [[ ! -s "$dir/stdout" ]] || { echo "$stem: unexpected stdout" >&2; return 1; }
        for argc in 1 2; do
            rc=0
            "$dir/out/$stem" "${args[@]:0:argc}" >"$dir/args.stdout" || rc=$?
            [[ $rc -eq ${expected[argc]} && ! -s "$dir/args.stdout" ]] || {
                echo "$stem $lane: wrong result for $argc arguments: $rc" >&2; return 1
            }
        done
    done
    echo "standalone: $stem matched AST, NIR, docs and LLVM; exits ${expected[0]}, ${expected[1]}, ${expected[2]}"
}
