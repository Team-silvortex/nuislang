#!/usr/bin/env bash
# Compare two built compilers without sharing project caches or rebuilding Cargo.
set -euo pipefail
receipt_mode=
if [[ ${NUIS_TEST_WITHHOLD_RECEIPT:-0} == 1 ]]; then receipt_mode=--reload-recovery-pair; fi
if [[ ${NUIS_TEST_MISMATCH_RECEIPT:-0} == 1 ]]; then
    [[ -z $receipt_mode ]] || { echo "choose one receipt fault per run" >&2; exit 2; }
    receipt_mode=--reload-mismatch-pair
fi
if [[ ${NUIS_TEST_INTERRUPT_REFRESH:-0} == 1 ]]; then
    [[ -z $receipt_mode ]] || { echo "choose one receipt fault per run" >&2; exit 2; }
    receipt_mode=--reload-interrupt-pair
fi
if [[ ${NUIS_TEST_LOST_FIRST_FRAME:-0} == 1 ]]; then
    [[ -z $receipt_mode ]] || { echo "choose one receipt fault per run" >&2; exit 2; }
    receipt_mode=--reload-lost-frame-pair
fi
if [[ ${NUIS_TEST_LOST_SECOND_FRAME:-0} == 1 ]]; then
    [[ -z $receipt_mode ]] || { echo "choose one receipt fault per run" >&2; exit 2; }
    receipt_mode=--reload-lost-gray-pair
fi
if [[ ${NUIS_TEST_LOST_FINISH:-0} == 1 ]]; then
    [[ -z $receipt_mode ]] || { echo "choose one receipt fault per run" >&2; exit 2; }
    receipt_mode=--reload-lost-finish-pair
fi
if [[ ${NUIS_TEST_LOST_FINISH_RESTART:-0} == 1 ]]; then
    [[ -z $receipt_mode ]] || { echo "choose one receipt fault per run" >&2; exit 2; }
    receipt_mode=--reload-lost-finish-restart-pair
fi
if [[ ${NUIS_TEST_LOST_FINISH_RESTART_GRAY:-0} == 1 ]]; then
    [[ -z $receipt_mode ]] || { echo "choose one receipt fault per run" >&2; exit 2; }
    receipt_mode=--reload-lost-finish-restart-gray-pair
fi
if [[ ${NUIS_TEST_PARTIAL_PROVIDER_RECEIPT:-0} == 1 ]]; then
    [[ -z $receipt_mode ]] || { echo "choose one receipt fault per run" >&2; exit 2; }
    receipt_mode=--reload-partial-receipt-pair
fi
if [[ ${NUIS_TEST_PROVIDER_STREAM_INSTALL:-0} == 1 ]]; then
    [[ -z $receipt_mode ]] || { echo "choose one receipt fault per run" >&2; exit 2; }
    receipt_mode=--reload-stream-install-pair
fi
if [[ ${NUIS_TEST_SHORT_PROVIDER_STREAM:-0} == 1 ]]; then
    [[ -z $receipt_mode ]] || { echo "choose one receipt fault per run" >&2; exit 2; }
    receipt_mode=--reload-short-stream-install-pair
fi
if [[ ${NUIS_TEST_GROW_PROVIDER_STREAM:-0} == 1 ]]; then
    [[ -z $receipt_mode ]] || { echo "choose one receipt fault per run" >&2; exit 2; }
    receipt_mode=--reload-grow-stream-install-pair
fi
if [[ -n $receipt_mode && ( ${NUIS_TEST_UPGRADE_ROLLBACK:-0} != 1 || ${3:-} != --showcase-reload-slots-live ) ]]; then
    echo "receipt recovery requires NUIS_TEST_UPGRADE_ROLLBACK=1 with --showcase-reload-slots-live" >&2
    exit 2
fi
if [[ $# -lt 2 || $# -gt 3 || ( $# -eq 3 && $3 != --showcase-window && $3 != --showcase-window-live && $3 != --showcase-window-reject-live && $3 != --showcase-window-disconnect-live && $3 != --showcase-window-completion-live && $3 != --showcase-image && $3 != --showcase-image-live && $3 != --showcase-crop && $3 != --showcase-crop-live && $3 != --showcase-batch-live && $3 != --showcase-batch-full-live && $3 != --showcase-tile-live && $3 != --showcase-reload-live && $3 != --showcase-reload-grid-live && $3 != --showcase-reload-slots-live && $3 != --showcase-reload-size-live && $3 != --showcase-reload-gray-live && $3 != --showcase-reload-close-live && $3 != --showcase-reload-reject-live ) ]]; then
    echo "usage: bash scripts/check-token-hex-bootstrap.sh STAGE0 CANDIDATE [--showcase-window|--showcase-window-live|--showcase-window-reject-live|--showcase-window-disconnect-live|--showcase-window-completion-live|--showcase-image|--showcase-image-live|--showcase-crop|--showcase-crop-live|--showcase-batch-live|--showcase-batch-full-live|--showcase-tile-live|--showcase-reload-live|--showcase-reload-grid-live|--showcase-reload-slots-live|--showcase-reload-size-live|--showcase-reload-gray-live|--showcase-reload-close-live|--showcase-reload-reject-live]" >&2
    exit 2
fi
if [[ ${3:-} == *-live && $(uname -s)/$(uname -m) != Darwin/arm64 ]]; then
    echo "the live showcase gates require an Apple Silicon Metal host" >&2
    exit 2
fi
root=$(cd "$(dirname "$0")/.." && pwd)
if [[ -n ${NUISC_LLVM_BIN:-} ]]; then
    llvm=$(cd "$NUISC_LLVM_BIN" && pwd -P)
    [[ -f "$llvm/clang" && -x "$llvm/clang" ]] || { echo "expected executable $llvm/clang" >&2; exit 1; }
    export PATH="$llvm:$PATH"
fi
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
name=argv_runtime_demo
demo="$root/examples/projects/tooling/$name"
# shellcheck source=bootstrap/statement-entry.sh
source "$root/scripts/bootstrap/statement-entry.sh"
marker='token-handoff: completed nuis/token_record_chunk_v1'
header_marker='token-handoff: verified nuis/token_record_chunk_v1 header'
scan_marker='token-scan: selected nuis/ascii_identifier_span_v1'
symbol_marker='token-scan: selected nuis/ascii_symbol_v1 symbol'
arrow_marker='token-scan: selected nuis/ascii_symbol_v1 arrow'
integer_marker='token-scan: selected nuis/decimal_span_v1 integer'
fraction_marker='token-scan: selected nuis/decimal_span_v1 fraction'
quote_marker='token-scan: selected nuis/quoted_string_span_v1'
decode_marker='token-decode: selected nuis/string_unescape_v1'
value_marker='token-decode: selected nuis/decimal_i64_v1 value'
overflow_marker='token-decode: selected nuis/decimal_i64_v1 overflow'
single_comparison='expression-parse: selected nuis/comparison_op_v1 width=1'
paired_comparison='expression-parse: selected nuis/comparison_op_v1 width=2'
equal_marker='expression-parse: selected nuis/equality_op_v1 eq'
unequal_marker='expression-parse: selected nuis/equality_op_v1 ne'
and_marker='expression-parse: selected nuis/logical_op_v1 and'
or_marker='expression-parse: selected nuis/logical_op_v1 or'
arithmetic_markers=()
for op in xor add sub mul div rem; do
    arithmetic_markers+=("expression-parse: selected nuis/arithmetic_op_v1 $op")
done
infix_markers=()
for action in shift reduce-tie reduce-tighter; do
    infix_markers+=("expression-parse: selected nuis/infix_step_v1 $action")
done
showcase_postfix_markers=()
for action in stop member index try; do
    showcase_postfix_markers+=("expression-parse: selected nuis/postfix_step_v1 $action")
done
for action in field qualified method; do
    showcase_postfix_markers+=("expression-parse: selected nuis/postfix_member_v1 $action")
done
for action in empty first next finish; do
    showcase_postfix_markers+=("expression-parse: selected nuis/postfix_argument_v1 $action")
done
postfix_markers=("${showcase_postfix_markers[@]}")
for action in call invoke literal; do
    postfix_markers+=("expression-parse: selected nuis/postfix_step_v1 $action")
done
literal_field_markers=()
for action in name colon value comma empty finish trailing; do
    literal_field_markers+=("expression-parse: selected nuis/literal_field_step_v1 $action")
done
unary_markers=()
for op in not neg deref; do
    unary_markers+=("expression-parse: selected nuis/unary_op_v1 $op")
done
start_markers=()
for kind in word number symbol quote space line doc; do
    start_markers+=("token-scan: selected nuis/ascii_token_start_v1 $kind")
done
block_marker='token-scan: selected nuis/ascii_token_start_v1 block'
name_markers=()
for step in bare call literal type-args restore; do
    name_markers+=("expression-parse: selected nuis/name_suffix_v1 $step")
done
assignment_markers=()
for op in assign add sub mul div rem; do
    assignment_markers+=("statement-parse: selected nuis/assignment_op_v1 $op")
done

cold_compile() {
    local compiler=$1 dir=$2
    shift 2
    if ! NUISC_TRACE_TOKEN_HEX=1 "$compiler" compile "$dir/project" "$dir/out" "$@" >"$dir/log" 2>&1; then
        cat "$dir/log" >&2
        return 1
    fi
    grep -q '^compile_cache: miss ' "$dir/log" || { echo "not a cold build: $dir" >&2; return 1; }
}

require_native() {
    check_no_unselected_readers "$1/log"
    grep -Fxq "$scan_marker" "$1/log" || { echo "no native identifier scan: $1" >&2; return 1; }
    grep -Fxq "$symbol_marker" "$1/log" || { echo "no native symbol scan: $1" >&2; return 1; }
    grep -Fxq "$arrow_marker" "$1/log" || { echo "no native arrow scan: $1" >&2; return 1; }
    grep -Fxq "$integer_marker" "$1/log" || { echo "no native decimal scan: $1" >&2; return 1; }
    grep -Fxq "$value_marker" "$1/log" || { echo "no native integer conversion: $1" >&2; return 1; }
    grep -Fxq "$header_marker" "$1/log" || { echo "no native stream header: $1" >&2; return 1; }
    grep -Fxq "$marker" "$1/log" || { echo "no native encoder invocation: $1" >&2; return 1; }
}

build() {
    local compiler=$1 lane=$2 dir="$work/$2"
    mkdir -p "$dir/project"
    cp "$demo/main.ns" "$demo/nuis.toml" "$dir/project/"
    cold_compile "$compiler" "$dir"
    if [[ "$lane" == candidate* ]]; then
        require_native "$dir"
    elif grep -Eq '^(token-(scan|decode|handoff)|(expression|statement|declaration|type)-parse):' "$dir/log"; then
        echo "rollback compiler unexpectedly used a Nuis frontend component" >&2
        return 1
    fi
    "$compiler" verify-build-manifest "$dir/out/nuis.build.manifest.toml" >/dev/null
    "$dir/out/$name" token-smoke
}

# Checking source does not produce a handoff. A writer-only candidate cannot pass.
mkdir "$work/check-project"
cp "$demo/main.ns" "$demo/nuis.toml" "$work/check-project/"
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
check_scanners "$2" "$work/check-project" "$scan_marker" "$symbol_marker" "$arrow_marker" "$integer_marker" "$value_marker"
cp "$root/examples/projects/task/task_float_context_demo/main.ns" "$work/floats.ns"
check_scanners "$2" "$work/floats.ns" "$integer_marker" "$fraction_marker"
cp "$root/tools/nuisc/components/comparison_op.ns" "$work/comparisons.ns"
check_scanners "$2" "$work/comparisons.ns" "$single_comparison" "$paired_comparison" "${start_markers[@]}"
cp "$root/scripts/bootstrap/fixtures/arithmetic_ops.ns" "$work/arithmetic.ns"
check_scanners "$2" "$work/arithmetic.ns" "${arithmetic_markers[@]}" "$block_marker"
cp "$root/scripts/bootstrap/fixtures/infix_order.ns" "$work/infix_order.ns"
check_scanners "$2" "$work/infix_order.ns" "${infix_markers[@]}"
cp "$root/scripts/bootstrap/fixtures/postfix_chain.ns" "$work/postfix_chain.ns"
check_scanners "$2" "$work/postfix_chain.ns" "${postfix_markers[@]}"
cp "$root/scripts/bootstrap/fixtures/literal_fields.ns" "$work/literal_fields.ns"
check_scanners "$2" "$work/literal_fields.ns" "${literal_field_markers[@]}"
cp "$root/scripts/bootstrap/fixtures/name_suffix.ns" "$work/names.ns"
check_scanners "$2" "$work/names.ns" "${name_markers[@]}"
cp "$root/scripts/bootstrap/fixtures/unary_ops.ns" "$work/unary.ns"
check_scanners "$2" "$work/unary.ns" "${unary_markers[@]}"
cp "$root/tools/nuisc/components/equality_op.ns" "$work/equality.ns"
check_scanners "$2" "$work/equality.ns" "$equal_marker" "$unequal_marker" "${assignment_markers[@]}"
cp "$root/scripts/bootstrap/fixtures/logical_effects.ns" "$work/logical_effects.ns"
check_scanners "$2" "$work/logical_effects.ns" "$and_marker" "$or_marker"
cp "$root/examples/ns/core/hello_world.ns" "$work/plain.ns"
check_scanners "$2" "$work/plain.ns" "$quote_marker"
if grep -Fxq "$decode_marker" "$work/check.log"; then
    echo "plain string unexpectedly ran the escape decoder" >&2
    exit 1
fi
glyph=$(printf '\347\224\273') # U+753B, passed through as an unknown escaped scalar.
printf '%s\n' 'mod cffi Main {' \
    '  extern "c" fn host_stdout_write(text_handle: i64) -> i64;' \
    '  fn main() -> i64 {' \
    '    let wrote: i64 = host_stdout_write(text_handle("abc\"hi\"\\end\tok\r\q\'"$glyph"'\n"));' \
    '    if wrote <= 0 { return 1; } return 0;' '  }' '}' >"$work/quoted.ns"
printf 'abc"hi"\\end\tok\rq\347\224\273\n' >"$work/quoted.expected"
check_scanners "$2" "$work/quoted.ns" "$quote_marker" "$decode_marker"
echo "token-scan: check used native scans and escape decoding without writing a handoff"

# A non-ASCII letter immediately after a full window must remain an error.
printf 'mod cpu Main { fn main() -> i64 { return abcd\303\251; } }\n' >"$work/rejected.ns"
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
compare_rejection "$1" "$2" 'unexpected character'
printf 'mod cpu Main { fn main() -> i64 { return 9223372036854775808.; } }\n' >"$work/rejected.ns"
compare_rejection "$1" "$2" 'integer literal `9223372036854775808` is out of range'
printf '%s\n' 'mod cpu Main { fn main() -> i64 { return -0009223372036854775808; } }' >"$work/rejected.ns"
compare_rejection "$1" "$2" 'integer literal `0009223372036854775808` is out of range'
if NUISC_TRACE_TOKEN_HEX=1 "$2" check "$work/rejected.ns" >"$work/range.log" 2>&1; then
    echo "traced candidate unexpectedly accepted out-of-range integer" >&2
    exit 1
fi
grep -Fxq "$overflow_marker" "$work/range.log" || { echo "missing native integer overflow trace" >&2; exit 1; }
printf '%s' 'mod cpu Main { fn main() { print("abc\"' >"$work/rejected.ns"
compare_rejection "$1" "$2" 'unterminated string literal'
printf '%s\n' 'mod cpu Main { /* one /* two */ }' >"$work/rejected.ns"
compare_rejection "$1" "$2" 'unterminated block comment'
printf '%s\n' 'mod cpu Main { fn main() -> bool { return 1 < /* gap */ = = 2; } }' >"$work/rejected.ns"
compare_rejection "$1" "$2" 'found symbol `=`'
printf '%s\n' 'mod cpu Main { fn main() -> bool { return 1 >; } }' >"$work/rejected.ns"
compare_rejection "$1" "$2" 'found symbol `;`'
# A member cannot consume a literal. A trailing comma cannot commit type arguments.
printf '%s\n' 'mod cpu Main { fn main() -> i64 { return x.field<i64> { value: 1 }; } }' >"$work/rejected.ns"
compare_rejection "$1" "$2" 'found symbol `{`'
printf '%s\n' 'mod cpu Main { fn main() -> i64 { return x<i64,>(1); } }' >"$work/rejected.ns"
compare_rejection "$1" "$2" 'expected `;`, found symbol `,`'
# Valid type syntax followed by the wrong token must also rewind to comparison.
printf '%s\n' 'mod cpu Main { fn main() -> i64 { return x < y > ; } }' >"$work/rejected.ns"
compare_rejection "$1" "$2" 'found symbol `;`'
printf '%s\n' 'mod cpu Main { fn main() -> bool { return a || b && c == d < e ^ f + g * h || ; } }' >"$work/rejected.ns"
compare_rejection "$1" "$2" 'found symbol `;`'
reject_postfix() {
    printf 'mod cpu Main { fn main() -> i64 { return %s; } }\n' "$3" >"$work/rejected.ns"
    compare_rejection "$1" "$2" "$4"
}
reject_postfix "$1" "$2" 'fetch()?.' 'expected identifier, found symbol `;`'
reject_postfix "$1" "$2" 'fetch()?.cells[]' 'found symbol `]`'
reject_postfix "$1" "$2" 'fetch()?.cells[0' 'expected `]`, found symbol `;`'
reject_postfix "$1" "$2" 'factory()(1' 'expected `)`, found symbol `;`'
reject_postfix "$1" "$2" 'fetch()?.read(1 2)' 'expected `)`, found integer `2`'
reject_postfix "$1" "$2" 'factory()(nested(),, 1)' 'found symbol `,`'
reject_postfix "$1" "$2" 'fetch()?.read<i64>(1, )' 'found symbol `)`'
reject_postfix "$1" "$2" 'fetch()?.cells[1].read<i64,>(1)' 'expected `;`, found symbol `,`'
reject_postfix "$1" "$2" 'factory()(x).read<Box<i64>>(k)?.items[i + 1]?.value' 'only immediate lambda invocation'
reject_postfix "$1" "$2" '1?' '`?` currently requires a `Result<Payload, Error>` operand'
echo "expression-parse: ten postfix syntax and lowering diagnostics identical"
reject_literal_fields() {
    printf 'mod cpu Main { struct Pair { x: i64, y: i64 } fn main() -> i64 { let p: Pair = %s; return p.x; } }\n' "$3" >"$work/rejected.ns"
    compare_rejection "$1" "$2" "$4"
}
reject_literal_fields "$1" "$2" 'Pair { , }' 'expected identifier, found symbol `,`'
reject_literal_fields "$1" "$2" 'Pair { true: 1 }' 'expected identifier, found identifier `true`'
reject_literal_fields "$1" "$2" 'Pair { x 1 }' 'expected `:`, found integer `1`'
reject_literal_fields "$1" "$2" 'Pair<i64> { x: }' 'found symbol `}`'
reject_literal_fields "$1" "$2" 'Pair { x: 1 y: 2 }' 'expected `}`, found identifier `y`'
reject_literal_fields "$1" "$2" '(Ns.Pair) { x: 1,, y: 2 }' 'expected identifier, found symbol `,`'
reject_literal_fields "$1" "$2" 'Pair { x: Cell { inner: 1, ], y: 2 }' 'expected identifier, found symbol `]`'
reject_literal_fields "$1" "$2" 'Pair { x: f(1,), y: 2 }' 'found symbol `)`'
reject_literal_fields "$1" "$2" 'Pair { x: 1, y: 2' 'expected `}`, found symbol `;`'
reject_literal_fields "$1" "$2" 'Pair { x: 1, y: 2,' 'expected identifier, found symbol `;`'
reject_literal_fields "$1" "$2" 'Pair { x: 1, x: 2 }' 'struct literal `Pair` duplicates field `x`'
reject_literal_fields "$1" "$2" 'Pair { x: 1, z: 2 }' 'struct `Pair` has no field `z`'
reject_literal_fields "$1" "$2" 'Pair {}' 'struct literal `Pair` must initialize all 2 field(s)'
reject_literal_fields "$1" "$2" 'Pair { x: 1, }' 'struct literal `Pair` must initialize all 2 field(s)'
echo "expression-parse: fourteen struct literal syntax and field diagnostics identical"
# A different parse must not turn an unsupported nested effect into an eager call.
printf '%s\n' 'mod cffi Main {' \
    '  extern "c" fn host_stdout_write(text_handle: i64) -> i64;' \
    '  @noinline fn emit(t: i64) -> bool { return host_stdout_write(t) > 0; }' \
    '  fn main() -> i64 {' \
    '    let flag: bool = emit(text_handle("A"));' \
    '    if flag || !flag && emit(text_handle("P")) == 4 < 6 ^ 9 - 3 * 2 || emit(text_handle("X")) { return 17; }' \
    '    return 1;' '  }' '}' >"$work/rejected.ns"
compare_rejection "$1" "$2" 'short-circuit RHS requires guarded lowering'
for symbol in '^' '+' '-' '*' '/' '%'; do
    printf 'mod cpu Main { fn main() -> i64 { return 1 %s ; } }\n' "$symbol" >"$work/rejected.ns"
    compare_rejection "$1" "$2" 'found symbol `;`'
done
for symbol in '!' '-' '*'; do
    printf 'mod cpu Main { fn main() -> i64 { return %s ; } }\n' "$symbol" >"$work/rejected.ns"
    compare_rejection "$1" "$2" 'found symbol `;`'
done
for expr in '!1' '-true' '*7'; do
    printf 'mod cpu Main { fn main() -> i64 { return %s; } }\n' "$expr" >"$work/rejected.ns"
    compare_rejection "$1" "$2" "unary \`${expr:0:1}\` currently expects"
done
for op in '=' '+=' '-=' '*=' '/=' '%='; do
    printf 'mod cpu Main { fn main() -> i64 { let mut x: i64 = 1; x %s ; return x; } }\n' "$op" >"$work/rejected.ns"
    compare_rejection "$1" "$2" 'found symbol `;`'
done
# The initial postfix probe stops at +. The full expression then meets =.
printf '%s\n' 'mod cpu Main { fn main() -> i64 { let x: i64 = 1; x + 1 = 3; return x; } }' >"$work/rejected.ns"
compare_rejection "$1" "$2" 'assignment target is not supported'
if NUISC_TRACE_TOKEN_HEX=1 "$2" check "$work/rejected.ns" >"$work/assignment.log" 2>&1; then
    echo "traced candidate unexpectedly accepted a binary assignment target" >&2
    exit 1
fi
grep -Fxq 'statement-parse: selected nuis/assignment_op_v1 assign' "$work/assignment.log" || {
    echo "missing native assignment after expression lookahead" >&2; exit 1;
}
for symbol in '=' '!' '&' '|'; do
    printf 'mod cpu Main { fn main() -> bool { return 1 %s 2; } }\n' "$symbol" >"$work/rejected.ns"
    compare_rejection "$1" "$2" "expected \`;\`, found symbol \`$symbol\`"
done
printf '%s\n' 'mod cpu Main { fn main() -> bool { return 1 ! /* gap */ = ; } }' >"$work/rejected.ns"
compare_rejection "$1" "$2" 'found symbol `;`'
for pair in '&&' '||'; do
    printf 'mod cpu Main { fn main() -> bool { return true %s ; } }\n' "$pair" >"$work/rejected.ns"
    compare_rejection "$1" "$2" 'found symbol `;`'
done

build "$2" candidate-a
build "$2" candidate-b
build "$1" rollback
# shellcheck source=bootstrap/standalone.sh
source "$root/scripts/bootstrap/standalone.sh"
compare_handoffs "$work/rollback/out" "$work/candidate-a/out" "$name"
compare_handoffs "$work/candidate-a/out" "$work/candidate-b/out" "$name"
echo "token-hex: two cold native writes and one stage0 rollback; handoffs identical; three CLIs ran"

# Exercise the ordinary writer on the candidate's canonical source. This
# compares full token bytes independently of the fresh-source identity proof.
cp "$root/tests/fixtures/bootstrap/accepted/compiler_candidate_fresh_snapshot.ns" "$work/fresh.ns"
build_standalone "$2" fresh-candidate fresh 7 "$symbol_marker" "$arrow_marker"
build_standalone "$1" fresh-stage0 fresh 7
compare_handoffs "$work/fresh-stage0/out" "$work/fresh-candidate/out" fresh
cmp "$work/fresh.ns" "$work/fresh-candidate/out/fresh.source.ns"
cmp "$work/fresh-stage0/out/fresh.ll" "$work/fresh-candidate/out/fresh.ll"
[[ $(wc -l <"$work/fresh-candidate/out/fresh.tokens.txt") -eq 17 ]] || {
    echo "expected the stream header and 16 canonical tokens" >&2; exit 1;
}
echo "token-scan: canonical fresh snapshot, header and 16 records identical, both binaries returned 7"

build_standalone "$2" float-candidate floats 29 "$fraction_marker"
build_standalone "$1" float-stage0 floats 29 "$fraction_marker"
compare_handoffs "$work/float-stage0/out" "$work/float-candidate/out" floats
echo "token-scan: cold f32/f64 task handoffs identical; both binaries returned 29"

cp "$root/tools/nuisc/components/decimal_i64.ns" "$work/integers.ns"
build_standalone "$2" integer-candidate integers 7
build_standalone "$1" integer-stage0 integers 7
compare_handoffs "$work/integer-stage0/out" "$work/integer-candidate/out" integers
grep -Fxq $'integer\t9223372036854775807' "$work/integer-candidate/out/integers.tokens.txt"
echo "token-decode: cold integer component handoffs identical; both binaries reached i64::MAX and returned 7"

cp "$root/tests/fixtures/bootstrap/accepted/compiler_scanner.ns" "$work/scanner.ns"
build_standalone "$2" scanner-candidate scanner 4
build_standalone "$1" scanner-stage0 scanner 4
compare_handoffs "$work/scanner-stage0/out" "$work/scanner-candidate/out" scanner
echo "token-scan: both compilers preserved the scanner's four-byte span after its enum field"

build_standalone "$2" comparison-candidate comparisons 6 "$single_comparison" "$paired_comparison" "${start_markers[@]}"
build_standalone "$1" comparison-stage0 comparisons 6
compare_handoffs "$work/comparison-stage0/out" "$work/comparison-candidate/out" comparisons
echo "expression-parse: cold comparison component handoffs identical; both binaries returned 6"

build_standalone "$2" arithmetic-candidate arithmetic 23 "${arithmetic_markers[@]}" "$block_marker"
build_standalone "$1" arithmetic-stage0 arithmetic 23
compare_handoffs "$work/arithmetic-stage0/out" "$work/arithmetic-candidate/out" arithmetic
cmp "$work/arithmetic-stage0/out/arithmetic.ll" "$work/arithmetic-candidate/out/arithmetic.ll"
echo "expression-parse: arithmetic and XOR handoffs and LLVM identical; both binaries returned 23"

build_standalone "$2" infix-candidate infix_order 17 "${infix_markers[@]}"
build_standalone "$1" infix-stage0 infix_order 17
compare_handoffs "$work/infix-stage0/out" "$work/infix-candidate/out" infix_order
cmp "$work/infix-stage0/out/infix_order.ll" "$work/infix-candidate/out/infix_order.ll"
printf P >"$work/infix.expected"
for lane in infix-candidate infix-stage0; do
    dir="$work/$lane"
    cmp "$work/infix.expected" "$dir/stdout"
    rc=0
    "$dir/out/infix_order" skip >"$dir/skip.stdout" || rc=$?
    [[ $rc == 17 && ! -s "$dir/skip.stdout" ]] || { echo "$lane did not skip the write" >&2; exit 1; }
done
echo "expression-parse: seven infix levels, matching AST and LLVM; one P or no write, both returned 17"

build_standalone "$2" postfix-candidate postfix_chain 17 "${postfix_markers[@]}"
build_standalone "$1" postfix-stage0 postfix_chain 17
compare_handoffs "$work/postfix-stage0/out" "$work/postfix-candidate/out" postfix_chain
cmp "$work/postfix-stage0/out/postfix_chain.ll" "$work/postfix-candidate/out/postfix_chain.ll"
grep -Fq 'load_at(fetch(data, n)?.refine(n)?.cells, position(n)).add(3).add(' "$work/postfix-stage0/out/postfix_chain.ast.txt"
printf FRI >"$work/postfix.ok"
printf F >"$work/postfix.err"
printf FR >"$work/postfix.inner-err"
for lane in postfix-candidate postfix-stage0; do
    dir="$work/$lane"
    cmp "$work/postfix.ok" "$dir/stdout"
    rc=0
    "$dir/out/postfix_chain" fail >"$dir/failure.stdout" || rc=$?
    [[ $rc == 29 ]] || { echo "$lane failed to propagate Err(29): $rc" >&2; exit 1; }
    cmp "$work/postfix.err" "$dir/failure.stdout"
    rc=0
    "$dir/out/postfix_chain" fail inner >"$dir/inner.stdout" || rc=$?
    [[ $rc == 19 ]] || { echo "$lane failed to propagate Err(19): $rc" >&2; exit 1; }
    cmp "$work/postfix.inner-err" "$dir/inner.stdout"
done
echo "expression-parse: postfix AST and LLVM identical; FRI returned 17, F returned 29 and FR returned 19 without indexing"

build_standalone "$2" fields-candidate literal_fields 47 "${literal_field_markers[@]}"
build_standalone "$1" fields-stage0 literal_fields 47
compare_handoffs "$work/fields-stage0/out" "$work/fields-candidate/out" literal_fields
cmp "$work/fields-stage0/out/literal_fields.ll" "$work/fields-candidate/out/literal_fields.ll"
grep -Fq 'Pair { second: mark(text_handle("B"), 7), first: mark(text_handle("A"), 4) }' "$work/fields-stage0/out/literal_fields.ast.txt"
# Only compile adds the CPU target contract, so compare dump-yir to dump-yir.
for action in dump-ast dump-nir dump-yir bindings; do
    "$1" "$action" "$work/literal_fields.ns" >"$work/fields-stage0/$action"
    "$2" "$action" "$work/literal_fields.ns" >"$work/fields-candidate/$action"
    cmp "$work/fields-stage0/$action" "$work/fields-candidate/$action"
done
grep -Fxq 'package: official.cffi' "$work/fields-stage0/bindings"
grep -Fxq 'package: official.cpu' "$work/fields-stage0/bindings"
printf BA >"$work/fields.expected"
for lane in fields-candidate fields-stage0; do
    dir="$work/$lane"
    cmp "$dir/dump-ast" "$dir/out/literal_fields.ast.txt"
    cmp "$dir/dump-nir" "$dir/out/literal_fields.nir.txt"
    cmp "$work/fields.expected" "$dir/stdout"
    rc=0
    "$dir/out/literal_fields" skip >"$dir/skip.stdout" || rc=$?
    [[ $rc -eq 13 && ! -s "$dir/skip.stdout" ]] || { echo "unexpected literal field effects on skip" >&2; exit 1; }
done
echo "expression-parse: literal fields match AST and LLVM; BA returned 47, skip returned 13 without evaluating fields"

# shellcheck source=bootstrap/declaration-fields.sh
source "$root/scripts/bootstrap/declaration-fields.sh"
check_declaration_fields "$1" "$2"
# shellcheck source=bootstrap/type-lists.sh
source "$root/scripts/bootstrap/type-lists.sh"
check_type_lists "$1" "$2"
# shellcheck source=bootstrap/signature-lists.sh
source "$root/scripts/bootstrap/signature-lists.sh"
check_signature_lists "$1" "$2"
# shellcheck source=bootstrap/type-reference.sh
source "$root/scripts/bootstrap/type-reference.sh"
check_type_references "$1" "$2"
# shellcheck source=bootstrap/enum-variants.sh
source "$root/scripts/bootstrap/enum-variants.sh"
check_enum_variants "$1" "$2"
# shellcheck source=bootstrap/attribute-arguments.sh
source "$root/scripts/bootstrap/attribute-arguments.sh"
check_attribute_arguments "$1" "$2"
# shellcheck source=bootstrap/match-arms.sh
source "$root/scripts/bootstrap/match-arms.sh"
check_match_arms "$1" "$2"
# shellcheck source=bootstrap/match-patterns.sh
source "$root/scripts/bootstrap/match-patterns.sh"
check_match_patterns "$1" "$2"
# shellcheck source=bootstrap/destructure-fields.sh
source "$root/scripts/bootstrap/destructure-fields.sh"
check_destructure_fields "$1" "$2"
# shellcheck source=bootstrap/local-heads.sh
source "$root/scripts/bootstrap/local-heads.sh"
check_local_heads "$1" "$2"
# shellcheck source=bootstrap/blocks.sh
source "$root/scripts/bootstrap/blocks.sh"
check_blocks "$1" "$2"
# shellcheck source=bootstrap/control-flow.sh
source "$root/scripts/bootstrap/control-flow.sh"
check_control_flow "$1" "$2"
# shellcheck source=bootstrap/simple-statements.sh
source "$root/scripts/bootstrap/simple-statements.sh"
check_simple_statements "$1" "$2"
# shellcheck source=bootstrap/link-statements.sh
source "$root/scripts/bootstrap/link-statements.sh"
check_link_statements "$1" "$2"
# shellcheck source=bootstrap/assignment-statements.sh
source "$root/scripts/bootstrap/assignment-statements.sh"
check_assignment_statements "$1" "$2"
check_statement_entry "$1" "$2"
# shellcheck source=bootstrap/primary.sh
source "$root/scripts/bootstrap/primary.sh"
check_primaries "$1" "$2"
# shellcheck source=bootstrap/module-items.sh
source "$root/scripts/bootstrap/module-items.sh"
check_module_items "$1" "$2"
check_module_constants "$1" "$2"

# Matching handoffs alone missed a shared lowering bug: the entry snapshot
# supplied 0 instead of the advanced index 2. Run the ordinary-entry fixture.
cp "$root/tools/nuisc/tests/control_flow_syntax_native/counted_return_entry.ns" "$work/counted_return_entry.ns"
build_standalone "$1" counted-stage0 counted_return_entry 14
build_standalone "$2" counted-candidate counted_return_entry 14 "$block_step_marker statement"
compare_handoffs "$work/counted-stage0/out" "$work/counted-candidate/out" counted_return_entry
cmp "$work/counted-stage0/out/counted_return_entry.ll" "$work/counted-candidate/out/counted_return_entry.ll"
echo "counted return: matching handoffs and LLVM; both binaries returned 14"

build_standalone "$2" names-candidate names 13 "${name_markers[@]}"
build_standalone "$1" names-stage0 names 13
compare_handoffs "$work/names-stage0/out" "$work/names-candidate/out" names
cmp "$work/names-stage0/out/names.ll" "$work/names-candidate/out/names.ll"
echo "expression-parse: calls, literals and comparison lookahead match. Both binaries returned 13"

build_standalone "$2" unary-candidate unary 19 "${unary_markers[@]}"
build_standalone "$1" unary-stage0 unary 19
compare_handoffs "$work/unary-stage0/out" "$work/unary-candidate/out" unary
cmp "$work/unary-stage0/out/unary.ll" "$work/unary-candidate/out/unary.ll"
echo "expression-parse: prefix and infix handoffs and LLVM identical; both binaries returned 19"

build_standalone "$2" equality-candidate equality 12 "$equal_marker" "$unequal_marker" "${assignment_markers[@]}"
build_standalone "$1" equality-stage0 equality 12
compare_handoffs "$work/equality-stage0/out" "$work/equality-candidate/out" equality
echo "expression-parse: mixed equality, comparison, negation and assignment handoffs identical; both binaries returned 12"

build_standalone "$2" logical-candidate logical_effects 0 "$and_marker" "$or_marker"
build_standalone "$1" logical-stage0 logical_effects 0
compare_handoffs "$work/logical-stage0/out" "$work/logical-candidate/out" logical_effects
printf O >"$work/or.expected"
printf A >"$work/and.expected"
for lane in logical-candidate logical-stage0; do
    dir="$work/$lane"
    cmp "$work/or.expected" "$dir/stdout"
    rc=0
    "$dir/out/logical_effects" enabled >"$dir/enabled.stdout" || rc=$?
    [[ $rc == 3 ]] || { echo "enabled logical probe returned $rc, expected 3" >&2; exit 1; }
    cmp "$work/and.expected" "$dir/enabled.stdout"
done
echo "expression-parse: runtime false wrote only O (exit 0); runtime true wrote only A (exit 3)"

build_standalone "$2" quote-candidate quoted 0 "$quote_marker" "$decode_marker"
build_standalone "$1" quote-stage0 quoted 0 "$quote_marker" "$decode_marker"
compare_handoffs "$work/quote-stage0/out" "$work/quote-candidate/out" quoted
cmp "$work/quoted.expected" "$work/quote-candidate/stdout"
cmp "$work/quoted.expected" "$work/quote-stage0/stdout"
echo "token-scan: cold quoted-string handoffs identical; both binaries wrote the expected bytes"

if [[ $# == 2 || $3 == --showcase-reload-gray-live || $3 == --showcase-reload-live ]]; then
    for lane in stage0 candidate; do
        dir="$work/preview-$lane"
        mkdir -p "$dir/project"
        cp "$root/scripts/bootstrap/fixtures/preview_edits/"{main.ns,nuis.toml} "$dir/project/"
        compiler=$1
        if [[ $lane == candidate ]]; then compiler=$2; fi
        cold_compile "$compiler" "$dir" --packaging-mode native-cpu-llvm
        if [[ $lane == candidate ]]; then require_native "$dir"; fi
        "$1" verify-build-manifest "$dir/out/nuis.build.manifest.toml" >/dev/null
        "$dir/out/preview_edits" || { rc=$?; echo "$lane preview edit sequence failed: $rc" >&2; exit 1; }
    done
    compare_handoffs "$work/preview-stage0/out" "$work/preview-candidate/out" preview_edits
    cmp "$work/preview-stage0/out/preview_edits.ll" "$work/preview-candidate/out/preview_edits.ll"
    echo "preview-edits: both native CPU clients passed the same imported edit/undo sequence without a window"
fi

build_showcase() (
    local compiler=$1 dir=$2
    if [[ $3 == --showcase-reload-slots-live || $3 == --showcase-reload-grid-live ]]; then
        # Both the application and the imported PixelMagic shader must be private to this lane.
        local prepare=--prepare
        if [[ $3 == --showcase-reload-grid-live ]]; then prepare=--prepare-grid; fi
        python3 -B "$root/scripts/check-native-window-slots.py" "${4:-$prepare}" "$dir"
        if [[ $compiler == */* && $compiler != /* ]]; then compiler="$PWD/$compiler"; fi
        cd "$dir"
        dir=$PWD
    else
        mkdir -p "$dir/project"
        cp "$demo"/*.ns "$demo"/*.toml "$dir/project/"
    fi
    cold_compile "$compiler" "$dir" --packaging-mode "native-session-aot-bundle:$registration"
    if [[ $3 == --showcase-reload-slots-live || $3 == --showcase-reload-grid-live ]]; then
        cmp "$demo/main.ns" "$dir/project/main.ns"
    fi
)

compare_showcase_pair() {
    local reference=$4 dir=$5 expected
    build_showcase "$2" "$dir" "$3" "${6:-}"
    require_native "$dir"
    grep -Fxq "$quote_marker" "$dir/log" || { echo "no native quote scan in showcase build" >&2; exit 1; }
    grep -Fxq "$single_comparison" "$dir/log" || { echo "no native comparison recognized in showcase build" >&2; exit 1; }
    for expected in "$equal_marker" "$unequal_marker" "$and_marker" "$or_marker" \
            "${infix_markers[@]}" "${showcase_postfix_markers[@]}" "${primary_showcase[@]}" \
            "${module_item_showcase[@]}" \
            "$statement_entry_marker local" "$statement_entry_marker control" "$statement_entry_marker simple" \
            "$statement_entry_marker link" "$statement_entry_marker assignment-or-expr" \
            "$control_marker if" "$control_marker finish" "$if_value_marker condition" \
            "$if_value_marker else-block" "$if_value_marker missing-else" \
            "$simple_marker return" "$simple_marker return-value" "$simple_marker finish" \
            "$link_marker name" "$link_marker annotation" "$link_marker assign" \
            "$link_marker marker" "$link_marker finish" \
            "$assignment_statement_marker store-index" "$assignment_statement_marker call" \
            "$assignment_statement_marker rewind-prefix" \
            'declaration-parse: selected nuis/declaration_field_step_v1 type' \
            'declaration-parse: selected nuis/declaration_field_step_v1 comma' \
            "$enum_variant_marker name" "$enum_variant_marker unit" \
            "$enum_variant_marker comma" "$enum_variant_marker finish" \
            "${function_param_markers[@]}" \
            'type-parse: selected nuis/generic_parameter_step_v1 bound' \
            'type-parse: selected nuis/type_list_step_v1 arguments type' \
            'type-parse: selected nuis/type_list_step_v1 tuple finish' \
            "$type_reference_marker ref" "$type_reference_marker name" \
            "$type_reference_marker arguments" "$type_reference_marker tuple" "$type_reference_marker finish" \
            'expression-parse: selected nuis/literal_field_step_v1 value' \
            'expression-parse: selected nuis/literal_field_step_v1 comma'; do
        grep -Fxq "$expected" "$dir/log" || { echo "missing in showcase build: $expected" >&2; exit 1; }
    done
    "$1" verify-build-manifest "$dir/out/nuis.build.manifest.toml" >/dev/null
    build_showcase "$1" "$reference" "$3" "${6:-}"
    if grep -Eq '^(token-(scan|decode|handoff)|(expression|statement|declaration|type)-parse):' "$reference/log"; then
        echo "showcase stage0 unexpectedly used Nuis frontend components" >&2; exit 1
    fi
    "$1" verify-build-manifest "$reference/out/nuis.build.manifest.toml" >/dev/null
    compare_handoffs "$reference/out" "$dir/out" ns_nova_image_showcase
    cmp "$reference/out/ns_nova_image_showcase.ll" "$dir/out/ns_nova_image_showcase.ll"
}

if [[ $# == 3 ]]; then
    registration=${3#--showcase-}
    registration=${registration%-live}
    registration=${registration%-disconnect}
    registration=${registration%-completion}
    registration=${registration%-close}
    registration=${registration%-gray}
    registration=${registration%-size}
    registration=${registration%-slots}
    registration=${registration%-grid}
    if [[ $registration == batch-full ]]; then registration=batch; fi
    demo="$root/examples/projects/domains/ns_nova_image_showcase"
    if [[ $registration == window-reject || $registration == reload-reject ]]; then
        registration=${registration%-reject}
        variant="$work/$registration-reject-source"
        mkdir "$variant"
        cp "$demo"/*.ns "$demo"/*.toml "$variant/"
        # Keep frame zero intact; only the second draw exceeds the real provider budget.
        extra=' * 128'
        # Reload renders both inputs with phase zero; only committed state advances.
        if [[ $registration == reload ]]; then extra=' + state.frame_index * 257'; fi
        awk -v needle='shader_profile_instance_count("PixelMagicImageSurface") + frame_index;' -v extra="$extra" '
            index($0, needle) { at=index($0, needle)+length(needle)-1; $0=substr($0,1,at-1) extra substr($0,at); n++ }
            { print }
            END { if (n != 1) exit 1 }
        ' "$demo/main.ns" >"$variant/main.ns"
        demo="$variant"
    fi
    dir="$work/showcase-$registration"
    reference="$work/showcase-stage0"
    compare_showcase_pair "$1" "$2" "$3" "$reference" "$dir"
    if [[ $registration == image ]]; then
        for lane in "$reference" "$dir"; do
            if (cd "$lane/out" && unset NUIS_YIR_PROVIDER_DISPATCH_SOCKET NUIS_YIR_PROVIDER_RESULT_STREAM &&
                PATH='' ./ns_nova_image_showcase --application-session image --open-args 640,400,60,0 --close-args 17) >"$lane/no-provider.log" 2>&1; then
                echo "strict image started without a draw provider" >&2
                exit 1
            fi
            grep -Fq 'strict draw requires a live provider; no reference fallback' "$lane/no-provider.log"
            if grep -Eq '^nuis: native_session_(state|completed|draw_event)=' "$lane/no-provider.log"; then
                echo "strict image reported delivery without a draw provider" >&2
                exit 1
            fi
        done
    fi
    echo "token-hex: strict showcase $registration cold handoffs and LLVM identical; both manifests verified by stage0"
    if [[ $3 == --showcase-window-completion-live ]]; then
        bash "$root/scripts/check-native-window-presentation.sh" --completion-pair "$reference/out" "$dir/out"
    elif [[ $3 == --showcase-window-disconnect-live ]]; then
        bash "$root/scripts/check-native-window-presentation.sh" --disconnect-pair "$reference/out" "$dir/out"
    elif [[ $3 == --showcase-window-reject-live ]]; then
        bash "$root/scripts/check-native-window-presentation.sh" --rejection-pair "$reference/out" "$dir/out"
    elif [[ $registration == batch ]]; then
        cargo build --manifest-path "$root/Cargo.toml" --locked -j1 -p nuis --bin nuis
        cargo rustc --manifest-path "$root/Cargo.toml" --locked -j1 -p nuis --example window_wire_probe \
            --features live-window-probes -- --cfg nuis_window_wire_probe
        mkdir "$work/batch-extents"
        front=("${CARGO_TARGET_DIR:-$root/target}/debug/nuis")
        if [[ $3 == --showcase-batch-full-live ]]; then front=(--batch-full); fi
        python3 "$root/scripts/check-native-batch-extents.py" "${front[@]}" \
            "${CARGO_TARGET_DIR:-$root/target}/debug/examples/window_wire_probe" "$reference/out" "$dir/out" "$work/batch-extents"
    elif [[ $3 == --showcase-tile-live ]]; then
        bash "$root/scripts/check-native-window-presentation.sh" --tile-pair "$reference/out" "$dir/out"
    elif [[ $3 == --showcase-reload-gray-live || $registration == crop ]]; then
        for lane in stage0 candidate; do
            batch="$work/batch-$lane"
            mkdir -p "$batch/project"
            cp "$demo"/*.ns "$demo"/*.toml "$batch/project/"
            compiler=$1
            if [[ $lane == candidate ]]; then compiler=$2; fi
            cold_compile "$compiler" "$batch" --packaging-mode native-session-aot-bundle:batch
            if [[ $lane == candidate ]]; then require_native "$batch"; fi
            "$1" verify-build-manifest "$batch/out/nuis.build.manifest.toml" >/dev/null
        done
        compare_handoffs "$work/batch-stage0/out" "$work/batch-candidate/out" ns_nova_image_showcase
        cmp "$work/batch-stage0/out/ns_nova_image_showcase.ll" "$work/batch-candidate/out/ns_nova_image_showcase.ll"
        if [[ $registration == crop ]]; then
            cargo build --manifest-path "$root/Cargo.toml" --locked -j1 -p nuis --bin nuis
            mode=(--provider-free)
            if [[ $3 == --showcase-crop-live ]]; then
                cargo rustc --manifest-path "$root/Cargo.toml" --locked -j1 -p nuis --example window_wire_probe \
                    --features live-window-probes -- --cfg nuis_window_wire_probe
                mode=(--crop-live "${CARGO_TARGET_DIR:-$root/target}/debug/examples/window_wire_probe")
            fi
            python3 "$root/scripts/check-native-batch-extents.py" "${mode[@]}" "${CARGO_TARGET_DIR:-$root/target}/debug/nuis" "$work" \
                "$reference/out" "$dir/out" "$work/batch-stage0/out" "$work/batch-candidate/out"
        else
            bash "$root/scripts/check-native-window-presentation.sh" --batch-pair "$reference/out" "$dir/out" \
                "$work/batch-stage0/out" "$work/batch-candidate/out"
        fi
    elif [[ $3 == --showcase-reload-grid-live ]]; then
        compare_showcase_pair "$1" "$2" "$3" "$reference-tall" "$dir-tall" --prepare-transposed
        bash "$root/scripts/check-native-window-presentation.sh" --reload-grid-pair \
            "$reference/out" "$dir/out" "$reference-tall/out" "$dir-tall/out"
    elif [[ $3 == --showcase-reload-slots-live ]]; then
        python3 -B "$root/scripts/check-native-window-slots.py" --warm-pair "$1" "$2" "$reference" "$dir"
        bash "$root/scripts/check-native-window-presentation.sh" --reload-slots-pair "$reference/restored" "$dir/restored" \
            | tee "$work/before.log"
        # Only these two compiler-owned trees under this gate's mktemp root are discarded.
        mkdir "$work/deliver-stage0" "$work/deliver-candidate"
        cp "$reference/restored/nuis.compiled.artifact" "$work/deliver-stage0/"
        cp "$dir/restored/nuis.compiled.artifact" "$work/deliver-candidate/"
        mv "$reference/previous" "$work/previous-stage0"
        mv "$dir/previous" "$work/previous-candidate"
        rm -rf "$work/showcase-stage0" "$work/showcase-reload"
        [[ ! -e "$reference" && ! -e "$dir" ]]
        nuis=${CARGO_TARGET_DIR:-$root/target}/debug/nuis
        python3 -B "$root/scripts/check-native-window-slots.py" --materialize "$nuis" "$1" "$work/deliver-stage0" "$work/previous-stage0"
        python3 -B "$root/scripts/check-native-window-slots.py" --materialize "$nuis" "$2" "$work/deliver-candidate" "$work/previous-candidate"
        bash "$root/scripts/check-native-window-presentation.sh" --reload-slots-pair \
            "$work/deliver-stage0/image" "$work/deliver-candidate/image" | tee "$work/after.log"
        for phase in before after; do
            grep '^slot-delivery ' "$work/$phase.log" >"$work/$phase.digests"
            [[ $(wc -l <"$work/$phase.digests") -eq 2 ]]
        done
        cmp "$work/before.digests" "$work/after.digests"
        echo "strict reload: standalone materialization preserved both 11/7 shaders, uploads and installed frames"
        if [[ ${NUIS_TEST_UPGRADE_ROLLBACK:-0} == 1 ]]; then
            # Leave the occupied-path controls intact. Each new 11/7 installation
            # receives both the interrupted 2/3 upgrade and its fault-free retry.
            python3 -B "$root/scripts/check-native-window-slots.py" --retry "$nuis" "$1" "$work/deliver-stage0" "$work/previous-stage0"
            python3 -B "$root/scripts/check-native-window-slots.py" --retry "$nuis" "$2" "$work/deliver-candidate" "$work/previous-candidate"
            bash "$root/scripts/check-native-window-presentation.sh" --reload-retry-pair \
                "$work/deliver-stage0" "$work/deliver-candidate"
            # Keep the launched 2/3 trees, including the nsdb files written by the windows.
            python3 -B "$root/scripts/check-native-window-slots.py" --upgrade-launched "$nuis" "$1" "$work/deliver-stage0"
            python3 -B "$root/scripts/check-native-window-slots.py" --upgrade-launched "$nuis" "$2" "$work/deliver-candidate"
            if [[ -n $receipt_mode ]]; then
                bash "$root/scripts/check-native-window-presentation.sh" "$receipt_mode" \
                    "$work/deliver-stage0/retry" "$work/deliver-candidate/retry"
            else
                bash "$root/scripts/check-native-window-presentation.sh" --reload-return-pair \
                    "$work/deliver-stage0/retry" "$work/deliver-candidate/retry" | tee "$work/return.log"
                grep '^slot-delivery ' "$work/return.log" >"$work/return.digests"
                cmp "$work/after.digests" "$work/return.digests"
            fi
        fi
    elif [[ $3 == --showcase-reload-size-live ]]; then
        bash "$root/scripts/check-native-window-presentation.sh" --reload-size-pair "$reference/out" "$dir/out"
    elif [[ $3 == --showcase-reload-live ]]; then
        bash "$root/scripts/check-native-window-presentation.sh" --reload-pair "$reference/out" "$dir/out"
    elif [[ $3 == --showcase-reload-close-live ]]; then
        bash "$root/scripts/check-native-window-presentation.sh" --reload-close-pair "$reference/out" "$dir/out"
    elif [[ $3 == --showcase-reload-reject-live ]]; then
        bash "$root/scripts/check-native-window-presentation.sh" --reload-reject-pair "$reference/out" "$dir/out"
    elif [[ $3 == --showcase-window-live ]]; then
        bash "$root/scripts/check-native-window-presentation.sh" --bundle-pair "$reference/out" "$dir/out"
    elif [[ $3 == --showcase-image-live ]]; then
        NUIS_BOOTSTRAP_STAGE0_IMAGE="$reference/out" NUIS_BOOTSTRAP_CANDIDATE_IMAGE="$dir/out" \
            cargo test --manifest-path "$root/Cargo.toml" --locked -j1 -p nuis --test headless_image_loop \
            strict_image::bootstrap_pair_draws_and_closes -- --exact --ignored --nocapture 2>&1 | tee "$work/live.log"
        grep -Fxq 'strict-image-live: both native deliveries verified' "$work/live.log"
    fi
fi
