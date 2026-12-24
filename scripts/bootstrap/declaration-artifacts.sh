declaration_artifact_exit() {
    local program=$1 expected=$2 rc=0
    shift 2
    "$program" "$@" >stdout || rc=$?
    [[ $rc -eq $expected && ! -s stdout ]] || {
        echo "$PWD: $program $* returned $rc, expected $expected and no output" >&2
        return 1
    }
}

# Run in a fresh directory containing just the artifact. Never grant execute
# permission until the restored bytes match the binary from this cold build.
read_declaration_artifact() {
    local reader=$1 original=$2 stem=$3 binary="app/$3"
    "$reader" verify-artifact nuis.compiled.artifact >/dev/null || return 1
    "$reader" unpack-artifact nuis.compiled.artifact app >/dev/null || return 1
    "$reader" verify-artifact app >/dev/null || return 1
    "$reader" verify-build-manifest app/nuis.build.manifest.toml >/dev/null || return 1
    cmp "$original/nuis.compiled.artifact" nuis.compiled.artifact || return 1
    [[ -f $binary && ! -L $binary && ! -x $binary ]] || {
        echo "$PWD: expected a fresh non-executable file at $binary" >&2
        return 1
    }
    cmp "$original/$stem" "$binary" || return 1
    chmod u+x "$binary" || return 1
    if [[ $stem == component ]]; then
        declaration_artifact_exit "$binary" 0
    else
        declaration_artifact_exit "$binary" "$4" || return 1
        declaration_artifact_exit "$binary" "$5" x || return 1
        declaration_artifact_exit "$binary" "$6" x y
    fi
}

check_declaration_artifacts() {
    local module=$1 prefix=$2 code0=$3 code1=$4 code2=$5
    shift 5
    local -a lanes=(stage0 gen1 gen2)
    local base producer consumer stem src dir log marker count=0
    base=$(cd "$work" && pwd)
    for stem in component fixture; do
        src="$root/tools/nuisc/components/$module.ns"
        if [[ $stem == fixture ]]; then src="$root/scripts/bootstrap/fixtures/$module.ns"; fi
        for producer in "${lanes[@]}"; do
            dir="$base/$module-$stem-$producer"
            mkdir -p "$dir/build"
            cp "$src" "$dir/build/$stem.ns"
            ln -s "$root/nustar-packages" "$dir/build/nustar-packages"
            log="$dir/build.log"
            if ! (cd "$dir/build" && NUISC_TRACE_TOKEN_HEX=1 "$base/$producer/nuisc" \
                compile "$stem.ns" out --packaging-mode native-cpu-llvm) >"$log" 2>&1; then
                cat "$log" >&2
                return 1
            fi
            grep -q '^compile_cache: miss ' "$log" || { echo "$dir: not a cold build" >&2; return 1; }
            if [[ $producer == stage0 ]]; then
                if grep -qF "$prefix" "$log"; then
                    echo "$dir: stage0 used the candidate $module reader" >&2
                    return 1
                fi
            else
                for marker in "$@"; do
                    grep -Fxq "$marker" "$log" || { echo "$dir: missing $marker" >&2; return 1; }
                done
            fi
            # Move the source, original binary and compile cache out of reach.
            mv "$dir/build" "$dir/retired"
            for consumer in "${lanes[@]}"; do
                mkdir "$dir/$consumer"
                cp "$dir/retired/out/nuis.compiled.artifact" "$dir/$consumer/"
                (cd "$dir/$consumer" && read_declaration_artifact "$base/$consumer/nuisc" "$dir/retired/out" \
                    "$stem" "$code0" "$code1" "$code2")
                count=$((count + 1))
            done
        done
    done
    echo "${module//_/-}: $count isolated artifact handoffs; self-check 0, fixture $code0/$code1/$code2"
}
