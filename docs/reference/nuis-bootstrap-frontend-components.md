# Nuis compiler frontend components

These components run inside an opt-in, Rust-hosted compiler. The
[build and rollback guide](nuis-bootstrap-token-hex.md#reproduce-or-roll-back)
and [generation check](nuis-bootstrap-token-hex.md#seed-the-next-generation)
describe how to exercise them.

## Source scanning

At an ASCII token boundary, the opt-in compiler calls `ascii_token_start_v1`
from [`ascii_identifier.ns`](../../tools/nuisc/components/ascii_identifier.ns).
The first byte and up to two lookahead bytes distinguish an identifier,
number, symbol, quoted string, whitespace, line comment, documentation record
or block comment. Missing lookahead is -1. For example, `/` starts a symbol,
`//` and `///` have different roles, and `/*` enters the nested comment
scanner. The host checks the selected spelling before consuming delimiters.
Rust retains Unicode whitespace handling, scanning inside comments and the
inline WGSL rule. The independent handoff reader uses Rust on every start.

The same module recognizes ASCII identifiers with a letter or underscore
first and digits permitted after the first byte. The scanner receives four source bytes, least significant
first, and a start/continuation flag. It returns the number accepted before
the first nonmatching byte. A partial final window is zero-padded; Rust checks
the count against the actual window and splits only on a UTF-8 boundary. No
source pointer crosses this ABI. Long words span any number of windows.

The same seed compilation supplies `ascii_symbol_v1`. After handling comments
and quoted strings, the lexer sends ASCII punctuation other than underscore
to this leaf with the next source scalar (or -1 at EOF). Tags 1 through 24
select single symbols in ASCII order. Tag 25 selects the adjacent `->` pair.
Rust checks the selected spelling before consuming the second character.
Zero preserves the unexpected-character diagnostic. In `- /* gap */ >` the
lexer produces two symbols. Underscores stay on the identifier path.

After an ASCII digit, [`decimal_span.ns`](../../tools/nuisc/components/decimal_span.ns)
recognizes `[0-9]+(\.[0-9]+)?`. The native function examines four bytes plus a
fifth lookahead byte, consumes at most four, and reports the count and whether
the span is fractional. For `123.4` the fourth byte belongs to the number;
for `123.` or `123..4` it does not. A sign is a separate token; exponent
and radix notation are not added. Fractions keep their original spelling.
Only complete integer spans enter [`decimal_i64.ns`](../../tools/nuisc/components/decimal_i64.ns):
it folds one to four digits at a time and checks the i64 bound before each
multiply and add. Leading zeros have no length limit. On overflow, the host
reports the original digit span, not just the window at which conversion stopped.
Stage0 and the handoff verifier independently convert integer spans in Rust.

After an opening double quote, [`quoted_string.ns`](../../tools/nuisc/components/quoted_string.ns)
finds the first unescaped closing quote. Each four-byte reply either identifies
the delimiter lane or carries one pending-escape bit into the next window.
Backslash runs can cross any number of windows; UTF-8 continuation bytes and
zero padding cannot be mistaken for delimiters. EOF without a real closing
quote still reports `unterminated string literal`. Only after the delimiter is
confirmed does [`string_unescape.ns`](../../tools/nuisc/components/string_unescape.ns)
decode the body. Plain strings bypass the decoder. At the first backslash the
adapter starts sending four UTF-8 bytes at a time; each nine-bit result either
emits a byte (including NUL) or suppresses the backslash and arms the next byte.
Only actual input lanes contribute output or carry. Unknown escapes preserve
the escaped scalar's UTF-8 bytes; only `\n`, `\r` and `\t` map to named
control characters. Rust checks the returned bytes as UTF-8 and resumes after
the closing quote. No string syntax changes.

The ordinary parser and the candidate handoff writer use the selected scanners.
The handoff verifier **always** retokenizes with the Rust reference scanners.
Stage0 and the verifier still decode strings in one Rust pass. Comments and
the contents of inline WGSL blocks also retain their existing rules.

## Operator recognition

At the comparison precedence level, the candidate calls
[`comparison_op.ns`](../../tools/nuisc/components/comparison_op.ns) with up to
two symbol scalars, not source bytes or AST pointers. The leaf returns no match,
`<`, `<=`, `>` or `>=`. The host checks the returned operator against the
available tokens before advancing the cursor, parses the right operand and
builds the same left-associated AST. Trivia already discarded by the lexer
does not separate a pair. The lexer still reads `< /* gap */ =` as two
symbols, which the comparison parser combines into `<=`. Generic argument
lookahead runs before this decision.

The same source supplies a second leaf, `arithmetic_op_v1`, for the three
tighter levels in a comparison operand. It takes one symbol scalar and a
level (1 for `^`, 2 for `+` or `-`, 3 for `*`, `/` or `%`). Zero leaves the
cursor in place. Tags 1 through 6 select those operators in order. Rust
checks the spelling and level before consuming a token and still builds the
left-associated tree. A speculative expression parse can be rolled back
before an assignment, so a trace alone does not establish the final AST.
All three leaves come from one cold seed invocation. This is a private compiler
interface and leaves the bootstrap language subset and stage handoff intact.

The next precedence level calls [`equality_op.ns`](../../tools/nuisc/components/equality_op.ns)
for `==` and `!=`. It uses the same two-symbol input and never consumes a
lone `=` or `!`. For example, `flag = !other;` is an assignment, whereas
`flag == !other` compares against a negated operand. Stage0 recognizes both
relational and equality operators directly from the Rust token slice.

After a potential assignment target the seeded statement parser calls
`assignment_op_v1` from the same equality module. It returns zero for
no match, including `==` and `!=`. Tags 1 through 6 select `=`, `+=`, `-=`,
`*=`, `/=` and `%=` in order. Rust checks the full spelling before advancing,
including the second token when the leaf selects a single `=`. The parser
uses the same selection after a full expression, so `x + 1 = 3;` reaches
the original invalid-target diagnostic through the native leaf. Rust still
checks the target and expands compound assignment. The
`statement-parse` trace distinguishes this selection from expression
lookahead. The two leaves share one seed compilation.

[`logical_op.ns`](../../tools/nuisc/components/logical_op.ns) recognizes
pairs of ampersands or pipes. The AND and OR parser levels consume only their
own operator, so `a || b && c` still groups as `a || (b && c)`. A lone
`|` in a match pattern never goes through the expression parser. Recognition
does not evaluate either operand.

The same module supplies `unary_op_v1` for the start of an operand. The
parser handles the `await` keyword first. For a symbol, tags 1, 2 and 3
select `!`, `-` and `*` respectively. Zero leaves the cursor in place.
Rust checks the selected spelling and parses the operand recursively.
In `a * *p - -b` the infix leaf recognizes multiplication and subtraction,
and the prefix leaf recognizes dereference and numeric negation. Type
checking, overload resolution, evaluation and dereference rules stay in
their existing stages.

## Deciding what follows a name

The third function in the comparison component, `name_suffix_v1`, chooses
between a bare name or field, a call, a struct literal, a tentative type
argument list and a cursor restore. It receives the next symbol (or -1 for
a non-symbol or end of input), whether this is a member, whether the parser
allows a literal and the phase of the type argument probe.

At a name, `<` starts one probe. The Rust parser saves its position, tries
the existing type grammar and reports success or failure to Nuis. A call
can commit the parsed types in either position. A literal can commit them
only on a primary name in a context that permits literals. A failed probe
or any other continuation restores the cursor to `<` so the comparison
parser sees the original tokens. For instance, `keep<i64>(5)` commits
the type argument while `lo < n && n < hi` retains two comparisons.

The host rejects a reply inconsistent with the token, phase or context.
Rust owns the cursor, AST construction, qualified constructor rules and
expression depth limit. The default build retains the Rust decision rule.

## Token handoff

An explicitly built candidate `nuisc` calls the native function in
[`token_hex.ns`](../../tools/nuisc/components/token_hex.ns) when writing the
canonical token handoff during an AOT build. Nuis writes the complete
`nuis-token-stream-v1` header with its LF, including for an empty token
sequence. It also writes every byte of all seven record kinds, including the
label, TAB when present, payload and final LF. Text payloads
are lowercase hex, integers are signed decimal, symbols are unsigned Unicode
scalar values in decimal, and an arrow is just `arrow\n`. Empty text still
gets its TAB and LF.

The private scalar ABI uses selector zero for the header with no payload.
Selectors 1 through 7 keep the token kind IDs of `StdCompilerTokenEmit`.
Rust checks the returned header against the protocol before appending
records. Header and record completion have separate trace lines. The
remaining arguments are the chunk index, numeric value, and next available byte
(-1 for end of input). The low 32 return bits are up to four ASCII bytes in
least-significant-byte-first order; the upper bits request continue (0),
consume one byte (1), or finish (2). Rust checks the cursor, validates and
appends the bytes, and bounds the number of calls by input length plus ten.
The input is never truncated to the bounded stdlib materializer's page size.
No buffers, pointers or allocator cross the boundary, and no additional
application runtime is linked.

## Component selection

Selection belongs to the **compiler builder**, not the application manifest.
The opt-in retains its original `NUISC_TOKEN_HEX_STAGE0` name.
The builder uses ordinary `nuisc compile` for these private leaves. Their
`@export` names remain outside the [v8 allowlist](nuis-bootstrap-language-subset.md)
and `bootstrap-check` still rejects them with `NBS004`.
An ordinary Cargo build still produces the Rust implementation without a
previous Nuis compiler or extra LLVM tools. In both compilers, the independent
Rust reader checks the written payload against source and canonical encoding.
The stage producer identity and on-disk protocol are unchanged. A cache hit
can restore an already verified handoff; it is not evidence of Nuis execution.
The rest of tokenization, parsing and the runtime are not transferred by these components.

### Reusing a frozen seed

Set `NUISC_TOKEN_HEX_STAGE0` to an absolute path to a frozen, host-compatible
`nuisc` outside the build target. During the optional native build on Linux
and macOS, the private seed working directory links `nustar-packages` from
the checkout being built. If the original checkout has gone away, the seed's
existing relative lookup can read those manifests without sharing a compile
cache. A still-visible original registry keeps its usual lookup priority.
The generation recorder checks the directory and index before invoking each
seed. The build still requires the package registry and the host toolchain.
