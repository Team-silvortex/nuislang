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

To recognize comparisons, the candidate calls
[`comparison_op.ns`](../../tools/nuisc/components/comparison_op.ns) with up to
two symbol scalars, not source bytes or AST pointers. The leaf returns no match,
`<`, `<=`, `>` or `>=`. The host checks the returned operator against the
available tokens before advancing the cursor. Trivia already discarded by the lexer
does not separate a pair. The lexer still reads `< /* gap */ =` as two
symbols, which the comparison parser combines into `<=`. Generic argument
lookahead runs before this decision.

The same source supplies `arithmetic_op_v1` for the three
tighter levels in a comparison operand. It takes one symbol scalar and a
level (1 for `^`, 2 for `+` or `-`, 3 for `*`, `/` or `%`). Zero leaves the
cursor in place. Tags 1 through 6 select those operators in order. Rust
checks the spelling and level before consuming a token. A speculative
expression parse can be rolled back
before an assignment, so a trace alone does not establish the final AST.

The candidate calls [`equality_op.ns`](../../tools/nuisc/components/equality_op.ns)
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
pairs of ampersands or pipes. A lone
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

## Infix grouping

The seeded parser does not call the Rust stage0 precedence ladder. For each
recognized incoming operator, [the host stack](../../tools/nuisc/src/frontend/parser_infix_stack.rs)
asks `infix_step_v1` in [`comparison_op.ns`](../../tools/nuisc/components/comparison_op.ns)
whether to shift or reduce. The first symbol of each validated spelling
identifies its level. From weakest to strongest: `||`, `&&`, equality,
comparison, `^`, addition/subtraction, multiplication/division/remainder.
An incoming tighter operator shifts. An equal or weaker one reduces the
pending operator first, then compares again. Thus `a || b && c` groups as
`a || (b && c)` and `a - b - c` as `(a - b) - c`.

Rust owns the cursor, left operands and AST allocation. A delimiter drains
the stack without consuming the delimiter. At most seven pending operators
fit per expression; an invalid decision or overflow is an error, not a retry
with stage0. The 32-level expression nesting limit is separate. The private
decision function shares the comparison component's seed invocation; it
does not change the source language, public ABI or handoff format.

## Deciding what follows a name

The comparison component's `name_suffix_v1` chooses
between a bare name or field, a call, a struct literal, a tentative type
argument list and a cursor restore. It receives the next symbol (or -1 for
a non-symbol or end of input), whether this is a member, whether the parser
allows a literal and the phase of the type argument probe.

At a name, `<` starts one probe. The Rust parser saves its position, runs
the [type list](#generic-and-tuple-lists) and reports syntax success or failure to Nuis. A call
can commit the parsed types in either position. A literal can commit them
only on a primary name in a context that permits literals. A failed probe
or any other continuation restores the cursor to `<` so the comparison
parser sees the original tokens. For instance, `keep<i64>(5)` commits
the type argument while `lo < n && n < hi` retains two comparisons.

The host rejects a reply inconsistent with the token, phase or context.
Rust owns the cursor, AST construction and expression depth limit. The
default build retains the Rust decision rule.

## Postfix chains

After a primary, the candidate asks [`postfix_step_v1`](../../tools/nuisc/components/postfix.ns)
for each continuation, including the final stop. It sees one symbol, the
first scalar of the receiver's name path (-1 if absent), whether the receiver
is a bare name and whether a literal is allowed. Nuis chooses a named call,
invocation of a computed value, member probe, index, `?`, qualified literal
or stop. A stop leaves the token for the caller, including the opening brace
of an `if` block. Only a field preserves a name path.

After a dot the existing name probe resolves optional type arguments.
`postfix_member_v1` distinguishes a field (arity -1), a qualified call and a
method. An ASCII uppercase path head allows a constructor. `Type.new()`
qualifies, but `Type.part.new()` is a method on `Type.part` unless given
arguments. Grouping preserves the receiver: `(x.f)(a)` invokes the value of
`x.f`, unlike the method call `x.f(a)`.

For named calls, computed invocations, methods and qualified calls,
`postfix_argument_v1` chooses an empty list, a first expression, a comma
and another required expression, or the end of the list. It leaves the
closing delimiter to the caller. A missing comma is diagnosed by the caller
expecting `)`; a trailing comma requires an expression even if the next
token is `)`. The argument scope allows literal arguments inside conditions
and restores the outer literal mode on both success and error.

The [host adapter](../../tools/nuisc/src/frontend/parser_postfix.rs) checks
reply tags and operands, advances the cursor and folds AST nodes
left to right. `fetch()?.cells[i]` becomes `load_at(fetch()?.cells, i)`;
the index is part of the success continuation, not a second evaluation of
`fetch`. The same parser handles assignment probes. The independent Rust
stage0 loop is not a fallback for a bad reply. Parsing `factory()(x)` as an
invocation does not enable arbitrary returned callables in lowering.

The [seeded unit tests](../../tools/nuisc/src/frontend/parser_postfix_tests.rs)
also compile the reference loop **for comparison only**. They compare AST
or diagnostic, stopping cursor and restored parser context across 24,336
combinations with literals both enabled and disabled, plus 210 argument
lists including malformed nesting and missing separators. The separate cold
application checks compare complete compiler builds, not two parsers in
one process.

In the [native probe](../../scripts/bootstrap/fixtures/postfix_chain.ns),
`fetch(data, n)?.refine(n)?.cells[position(n)]` has two error exits. The
[frontend](../../tools/nuisc/src/frontend/stmt_lowering_try_nested.rs)
expands the receiver first. Only its success arm can call the next method,
evaluate its arguments or read the borrowed buffer. The caller returns an
owned `Result<i64, i64>`; shared Rust [lowering](../../tools/nuisc/src/lowering/record_try.rs)
guards each stage, without changing the ABI or letting an inlined callee
exit its caller. [Execution tests](../../tools/nuisc/src/lowering/tests_guard_return_postfix.rs)
cover adjacent `??`, a result field, a split local binding, and reversed
node and edge storage. This is not general effect lowering for arbitrary
expressions containing `?`.

## Struct literal fields

After the opening brace in `T { ... }`, `T<A> { ... }` or `Pkg.T { ... }`,
the candidate runs [`literal_field_step_v1`](../../tools/nuisc/components/literal_fields.ns).
It receives the last successful action (zero at entry) and one symbol
(-1 for a non-symbol or EOF). Nuis requests a name, a colon, one complete
expression or a comma. Three other replies stop an empty list, finish after
a value or accept a trailing comma. All leave the closing brace to the
literal. Thus `T { x: 1, }` is valid, but `T { x: f(1,) }` still fails in
the call. A missing comma leaves the next token for the caller expecting `}`.

The [adapter](../../tools/nuisc/src/frontend/parser_literal_fields.rs)
validates the reply before acting on it. Each nested list has its own
pending name and action. Only a complete value appends a field; order and
duplicates survive into the AST. Rust still owns the cursor, token diagnostics,
expression depth, AST storage and semantic checks for duplicate, missing and
unknown fields. Declaration fields use a separate component below.
The Rust list loop is compiled only in stage0 and tests, never as a fallback.

The [parser tests](../../tools/nuisc/src/frontend/parser_literal_fields_tests.rs)
compare 720 list bodies with literals both enabled and disabled, including
the stopping cursor on errors. They also check 512 siblings, the nesting
limit, and the distinction between a literal inside a call and the block
following an `if` condition. The [executable probe](../../scripts/bootstrap/fixtures/literal_fields.ns)
puts a nested generic literal in such a condition. With no extra argument,
the two initializers run once in source order (`BA`, exit 47) even though
the declaration lists `first` before `second`. With `skip` the function
returns 13 before the literal and prints nothing. This tests a guarded
straight-line construction, not general effectful branch-local lowering.

The probe binds a `cffi` source unit and produces `cpu` operations. Inspection
retains both registrations even when the source domain has no YIR ops of
its own. The generation gate compares `bindings` and all three dumps across
compilers. AST and NIR also match the cold build files byte for byte.
YIR is compared separately for inspection and compilation because only
the latter adds the CPU target contract to this standalone source.

## Declaration fields

In the seeded compiler, [`declaration_field_step_v1`](../../tools/nuisc/components/declaration_fields.ns)
drives the fields of `struct S { ... }` and named enum payloads such as
`enum E { Item { ... } }`. The enclosing item consumes both braces. The
component receives the previous action (zero on entry), one token class
(symbol code, -2 for a doc comment, -3 for `pub`, -1 otherwise) and the
current field's public flag. No token or AST pointer crosses the boundary.

Nuis can request a doc comment, an attribute, `pub`, a name, a colon, a
complete type or a comma. It distinguishes an empty list, a final field and
a trailing comma. A prefix commits to a field: `{ pub }` still needs a name.
A second `pub` is rejected without consuming it, even after intervening
attributes. A missing comma leaves the next token for the brace owner.

The [adapter](../../tools/nuisc/src/frontend/parser_declaration_fields.rs)
checks actions and appends a field only after its type succeeds. Attribute
order and duplicate names survive in the AST; field visibility and attributes
do not carry to the next field. [Attribute arguments](#attribute-arguments)
and nested type lists own their commas. Rust retains AST storage and semantic
validation. Tuple variants and patterns do not use the declaration field list.
The Rust list loop is available only in stage0 and tests.

The [tests](../../tools/nuisc/src/frontend/parser_declaration_fields_tests.rs)
compare 4,000 field lists against the Rust loop, including its stopping cursor.
The [generation gate](../../scripts/bootstrap/declaration-fields.sh) also
checks a variant-only source, twenty diagnostics and a [native program](../../scripts/bootstrap/fixtures/declaration_fields.ns).
The program reads annotated dimensions through a nested two-parameter
record, then matches a named payload. With zero, one or two extra arguments
it returns 55, 68 or 81. All three compilers must agree on the cold handoff,
documentation index, LLVM IR and execution results.

The [two-module fixture](../../scripts/bootstrap/fixtures/declaration_import/shapes.ns)
puts a private field before an exported field. Its type alias means `i64` in
the defining module and `bool` in the importer. The [frontend](../../tools/nuisc/src/frontend/module_assembly.rs)
retains the complete layout in NIR, including named enum payloads, but hides
private fields in the importer's lookup table. The [caller](../../scripts/bootstrap/fixtures/declaration_import/main.ns)
multiplies the returned record's `width` by the named payload's `scale`, giving
50, 66 or 84. Reading `height` directly, constructing the record through its
alias and matching the private payload field must all fail identically.

The [installation regression](../../tools/nuis/src/main_tests/artifact_runtime_run_artifact.rs)
also moves the compiled artifact away from the project and build tree. The
original build verifies its field documentation index. The restored native
program runs without it; a checkpoint-bound session must instead restore the
index byte for byte and reject later changes. See the [artifact boundary](nuis-binary-format-protocol.md#3-compiled-artifact).

## Generic and tuple lists

The seeded compiler links two functions from [`type_lists.ns`](../../tools/nuisc/components/type_lists.ns).
Each receives the previous action (zero on entry) and a symbol or -1. The
type-list function also receives a flag for parentheses rather than angles.
Nested lists start fresh and return after their own closing delimiter.

| Source | Nuis decisions | Boundary |
| --- | --- | --- |
| `<T: First + Second, U>` | `generic_parameter_step_v1`: name, colon, bound, plus, comma, finish | A comma requires a name. A colon or plus requires a complete bound. |
| `Box<A, (B, C)>` | `type_list_step_v1`: type, comma, finish | The first type and every type after a comma are required, even before `>`. |
| `()`, `(T)`, `(T,)`, `(T, U)` | Same function, also allowing empty and trailing | Parentheses in a type always form a tuple. An enum's `Empty()` is a zero-field tuple variant, not the unit variant `Empty`. |

The [adapter](../../tools/nuisc/src/frontend/parser_type_lists.rs) checks
each reply before consuming a token. A finish request still requires the
correct closer, so `Box<(T, U>` diagnoses a missing `)`. A syntax failure
in a [name probe](#deciding-what-follows-a-name) can rewind to a comparison;
an invalid component reply cannot. Each element re-enters the
[type reference component](#type-references), as do bounds and
[typed parameters](#signature-lists).
Rust retains tuple expressions, patterns and bound checking. The reference
loops are built only for stage0 and tests.

The [unit tests](../../tools/nuisc/src/frontend/parser_type_lists_tests.rs)
compare the AST or error and stopping cursor for 3,600 lists, with the
reference reader selected at every nesting level. The [generation gate](../../scripts/check-frontend-generations.sh)
requires all fourteen actions when candidate 1 builds this component for
candidate 2. The [application checks](../../scripts/bootstrap/type-lists.sh)
compare 28 diagnostics, cold handoffs, AST and NIR dumps, docs and LLVM.
With zero, one and two extra arguments, the [tuple in a generic record](../../scripts/bootstrap/fixtures/type_lists.ns)
returns 58, 71 and 84; the [generic record in a tuple](../../scripts/bootstrap/fixtures/tuple_types.ns)
returns 34, 47 and 60. Both call an explicitly specialized function and
read the resulting fields, so a matching parse alone is not sufficient.

## Signature lists

The seeded parser calls [`signature_step_v1`](../../tools/nuisc/components/signature_lists.ns)
for optional `where` clauses and typed parameter lists. Its three inputs are
the list end (zero, `)` or `|`), previous action (zero at entry), and the next
symbol or token class (-2 for `where`, -1 for other tokens or EOF).

| Context | Entry and continuation | End |
| --- | --- | --- |
| `where T: A + B, U: C, T: D` | The keyword commits to a predicate. A plus appends a bound to that predicate; a comma starts a new one, even for a repeated name. | Only a comma immediately before `{` may terminate the clause. Without a comma, a type alias can continue with `=`. |
| `fn f(x: T, y: U)` | Functions, trait and impl methods, externs and interface methods accept empty lists or a name, colon and complete type per parameter. | A comma always requires another name, including before `)`. |
| Lambda | The same parameter rules apply after the opening pipe. | Only the matching pipe can close an empty list. |

The [adapter](../../tools/nuisc/src/frontend/parser_signature_lists.rs) validates
each reply before advancing. Rust owns the cursor, token expectations and
AST storage. A nested `(U, T,)` is one [type reference](#type-references). The
enclosing declaration still consumes its own closer, block opener or assignment.
A bad component reply fails instead of invoking the Rust reference loop.
The [parser tests](../../tools/nuisc/src/frontend/parser_signature_lists_tests.rs)
compare syntax trees or errors **and** cursor positions on 4,320 combinations.

The [two-generation gate](../../scripts/check-frontend-generations.sh) requires
candidate 1 to take all 21 site/action combinations when it compiles this
component for candidate 2. The [application gate](../../scripts/bootstrap/signature-lists.sh)
compares 42 rejections, cold handoffs, AST and NIR dumps, docs and LLVM with
stage0. With zero, one and two extra arguments:

- [`where_clauses.ns`](../../scripts/bootstrap/fixtures/where_clauses.ns)
  passes a tuple between two generic parameters. Its field-weighted result is
  48, 61 or 74.
- [`parameter_lists.ns`](../../scripts/bootstrap/fixtures/parameter_lists.ns)
  reads the argument count through a zero-parameter lambda. A two-parameter
  lambda calls a trait method under `where T: Combine`, yielding 48, 57 or 66.

At [lambda expansion](../../tools/nuisc/src/frontend/lambda_expansion_synth.rs),
each lifted function inherits the enclosing function's inline bounds **and**
its ordered `where` predicates. The [bound tests](../../tools/nuisc/src/frontend/tests_higher_order/bounds.rs)
check that another function or a bound on `U` cannot supply a bound for `T`.
Trait satisfaction remains a separate Rust validation step.

## Type references

The seeded parser asks [`type_reference_step_v1`](../../tools/nuisc/components/type_reference.ns)
for one action at a time. It passes the previous action (zero on entry) and
one token class: the symbol value, -2 for the word `ref`, or -1 otherwise,
including EOF. No token buffer or AST pointer crosses this interface.

For `ref Packet.Item<(i64, ref Node?,)>?`:

1. A leading `ref` modifies this type only. The name `Packet` can continue
   with a dot and a required segment. After a dot even `ref` is a name.
2. A named path can open type arguments. A parenthesized head instead
   opens a tuple. Both use the [list component](#generic-and-tuple-lists);
   each child starts a fresh type, including the inner `ref Node?`.
3. A complete head can consume one optional suffix or finish without
   consuming a token. In `fetch<ref T?>(x)?` the second question mark
   belongs to the [postfix expression](#postfix-chains), not to the type.

The [Rust adapter](../../tools/nuisc/src/frontend/parser_type_reference.rs)
checks every reply, reads identifiers, re-enters nested lists and stores
the AST. A [name probe](#deciding-what-follows-a-name) may rewind on syntax
failure. An invalid component reply at any depth restores the checkpoint
and **reports an error**, rather than interpreting `<` as a comparison.
The independent [Rust type reader](../../tools/nuisc/src/frontend/parser_types.rs)
and its recursive lists are compiled only for stage0 and tests. The bare
trait name before `for` in an `impl` is not a type reference. Type resolution,
reference compatibility and lowering have not moved into this component.

The [parser tests](../../tools/nuisc/src/frontend/parser_type_reference_tests.rs)
compare the AST or error and the stopping cursor for 9,216 direct and nested
inputs. Generation two requires all eight actions while generation one
compiles the component itself. The [application checks](../../scripts/bootstrap/type-reference.sh)
compare 40 diagnostics, the cold handoff, AST/NIR dumps, docs and LLVM.
With zero, one and two extra arguments:

- [Qualified reference](../../scripts/bootstrap/fixtures/type_reference.ns)
  passes a null qualified reference alongside a live node in a tuple.
  Reading the node and its sibling yields 49, 60 and 71.
- [Tuple reference and try](../../scripts/bootstrap/fixtures/type_reference_try.ns)
  passes an optional tuple reference as a generic argument. The two success
  paths yield 12 and 26; the middle invocation propagates `Err(73)`.

## Enum variants

The seeded compiler asks [`enum_variant_step_v1`](../../tools/nuisc/components/enum_variants.ns)
for the next action inside an enum body. Its inputs are the previous action
(zero at entry) and one token class: a symbol, -2 for a doc comment, or -1
otherwise, including EOF. The enum declaration consumes the outer braces.

| Input | Decision |
| --- | --- |
| `///` or `@` | Read one prefix. A name is now required, even before `}`. |
| Name | Read an identifier before checking that all prefixes are documentation. |
| `A`, `A()`, `A {}` | Keep unit, empty tuple and empty named payloads distinct. |
| `A(T, U,)`, `B { x: T, }` | Delegate the entire payload to [tuple types](#generic-and-tuple-lists) or [declaration fields](#declaration-fields). |
| After a variant | Consume a comma or finish without advancing. The caller diagnoses a missing comma by expecting `}`. |
| `}` at entry or after a comma | End an empty list or a list with a trailing comma, respectively. |

The [Rust adapter](../../tools/nuisc/src/frontend/parser_enum_variants.rs)
validates each reply before acting, delegates
[attribute arguments](#attribute-arguments), and appends each completed
variant with its own attributes. It does not select a Rust
fallback on a bad reply. The [independent list reader](../../tools/nuisc/src/frontend/parser_items.rs)
is built only for stage0 and tests and uses reference readers for both payload
forms. Constructors, pattern parsing and type checking are unchanged.

The [tests](../../tools/nuisc/src/frontend/parser_enum_variants_tests.rs)
compare AST or error and cursor on 9,600 inputs. Candidate 1 must exercise
all ten actions when compiling this component for candidate 2. The
[CLI gate](../../scripts/bootstrap/enum-variants.sh) checks 36 diagnostics,
ordered docs, cold handoffs and LLVM. With zero, one and two extra arguments,
the [native program](../../scripts/bootstrap/fixtures/enum_variants.ns) selects
`Idle`, `Move` and `Paint` and returns 17, 63 and 87.

## Attribute arguments

After the opening `(` of an annotation, the candidate asks
[`attribute_argument_step_v1`](../../tools/nuisc/components/attribute_arguments.ns)
for the next action. Three scalar inputs carry the previous action (zero at
entry), the current token and one token of lookahead. A word is `-2`, a
symbol uses its scalar value, and everything else, including EOF, is `-1`.
No identifier or string storage crosses the component boundary.

| Action | Effect |
| --- | --- |
| `empty` | Only an immediate `)` closes an empty list. |
| `label` | Consume a word followed by `=`. Even `true` and `false` can be labels. |
| `positional` | Read a value without a label. |
| `named` | Read exactly one value for the pending label, without probing for a second label. |
| `comma` | Require another argument. A trailing comma is not accepted. |
| `finish` | Require the closing `)` after a complete argument. |

The [adapter](../../tools/nuisc/src/frontend/parser_attribute_arguments.rs)
checks the reply before changing the cursor. A bad reply fails compilation;
it cannot select the reference loop. A bad value leaves its token unread,
whereas a missing separator reaches the usual closer diagnostic. The
[Rust reader](../../tools/nuisc/src/frontend/parser_attributes.rs) still
materializes each string, integer, boolean or identifier. The independent
list reader is built only for stage0 and tests. Attribute validation and
the separate `test(...)` and `benchmark(...)` declaration syntax are unchanged.

The [parser tests](../../tools/nuisc/src/frontend/parser_attribute_arguments_tests.rs)
compare AST or error and the final cursor on 12,000 inputs and exercise a
4,097-argument list. The [CLI gate](../../scripts/bootstrap/attribute-arguments.sh)
checks 40 syntax and metadata diagnostics. Both `check` and a cold `compile`
must use all six actions, as must candidate 1 when it builds this component
for candidate 2. The [program](../../scripts/bootstrap/fixtures/attribute_arguments.ns)
preserves documentation order, test and benchmark metadata and the exported
wrapper. It returns 18, 31 and 44 with zero, one and two extra arguments.

## Match arms

[`match_arm_step_v1`](../../tools/nuisc/components/match_arms.ns) drives
the list between the braces of both `match` forms. The caller supplies a
block mode (statement 0, expression 1), the previous action (zero at entry)
and one token (a symbol, `-2` for the word `if`, or `-1` otherwise). Each
nested list starts with fresh state. The caller owns the closing brace.

| Action | Effect |
| --- | --- |
| `pattern` | Read one complete pattern, including any alternatives. |
| `guard` | Consume `if` after a pattern and read one condition. |
| `arrow` | Require `=` and then `>`, preserving the error position for each. |
| `statement` | Read a statement block. A bare tail value is not allowed. |
| `expression` | Read a control-expression block. A tail value is not a function return. |
| `comma` | Consume one optional separator after a complete body. |
| `finish` | Leave `}` unread, including after a trailing comma or at entry. |

The [adapter](../../tools/nuisc/src/frontend/parser_match_arms.rs) rejects
out-of-order replies, a changed block mode and attempts to resume a closed
list. Each completed body takes its own [pattern](#match-patterns) and
optional guard. Rust reads the conditions. The [block component](#block-bodies)
decides whether a body can end with a value.
Only stage0 and tests build the reference list loop. An empty list can be
parsed; the semantic check still rejects a match with no arms.

The [tests](../../tools/nuisc/src/frontend/parser_match_arms_tests.rs)
compare AST or error, cursor and struct-literal mode on 12,800 inputs
and parse 4,097 consecutive arms. Candidate 1 must use all seven actions
to build the next component. The [CLI check](../../scripts/bootstrap/match-arms.sh)
compares 51 diagnostics and requires all seven actions during both `check`
and cold compilation. The [program](../../scripts/bootstrap/fixtures/match_arms.ns)
returns 14, 27 and 50. The second input matches the first pattern but fails
its guard, then enters a nested match. The third input matches the range
in the following statement but fails its guard and returns 50 rather than
falling through to 40. The AST dump retains the guarded empty arm.

For this last statement, the [CPU lowerer](../../tools/nuisc/src/lowering/body_linear.rs)
can join the empty arm's immediate scalar return with a direct return in
the other arm. Only non-optional integer or boolean results qualify. The
condition and both values must use constants, already bound names and
non-failing scalar operators. Calls, resource reads, division, remainder
and extra suffix statements do not qualify for this shortcut.

## Match patterns

The nineteenth [component](../../tools/nuisc/components/match_patterns.ns)
drives both arm and field patterns, including those requested by `if let`
and `while let`. It makes two decisions:

* `match_pattern_step_v1` selects an atom from up to three token classes,
  selects fields, a single payload or a qualified unit after a type, and
  distinguishes a group from a tuple (including a trailing comma). Its
  field-list actions retain the seed's optional separators.
* `match_alternative_v1` advances on a single `|`, never on `||`.
  Each list has independent state. A direct wildcard in a list or a
  direct binding in a field list sets a pending error. The final decision
  waits for all members, so `_ | 1 | )` reports the bad atom first.

For example, `Packet { tag: 1 | 2, value: bound } if bound == 21 || bound == 22`
binds one field and tests another; the guard is not part of the pattern.
`tag: bound | 2` remains invalid. Top-level alternatives with bindings
are parsed but rejected during lowering. A standalone `_` can guard an
arm or ignore a tuple slot or payload; an unnecessary named `field: _`
still has the existing omit-the-field diagnostic.

The [adapter](../../tools/nuisc/src/frontend/parser_match_pattern_native.rs)
owns recursion and AST allocation. Rust [checks each reply](../../tools/nuisc/src/frontend/parser_match_pattern_steps.rs)
before consuming tokens, reads range endpoints, dispatches type references
and formats diagnostics. A bad reply is an error, not a fallback. Only stage0
and tests compile the [reference reader](../../tools/nuisc/src/frontend/parser_match_patterns.rs),
which calls the seed type reader at every depth.

The [parser tests](../../tools/nuisc/src/frontend/parser_match_patterns_tests.rs)
compare AST or diagnostic and cursor on 16,384 arm/field inputs and check a
flat list of 4,097 alternatives. Candidate 1 must trace nine atom/field
actions and six position-specific list actions while building the next
generation. The [CLI gate](../../scripts/bootstrap/match-patterns.sh)
compares 30 additional errors, requires rejection traces, compares cold
handoffs, AST/NIR dumps, docs and LLVM, and runs each executable:

| Fixture | Zero, one, two extra arguments | What changes |
| --- | --- | --- |
| [Patterns](../../scripts/bootstrap/fixtures/match_patterns.ns) | 24, 25, 43 | Range, nested generic fields, guard and fallback |
| [Wildcards](../../scripts/bootstrap/fixtures/match_wildcards.ns) | 21, 42, 88 | Ignored tuple slot, guarded wildcard and empty arm |
| [Variants](../../scripts/bootstrap/fixtures/match_variants.ns) | 41, 42, 43 | Single-variant binding, unit and ignored payload |
| [Payloads](../../scripts/bootstrap/fixtures/match_payloads.ns) | 41, 42, 70 | Inactive record test, active payload alternatives |
| [Single field](../../scripts/bootstrap/fixtures/match_single_field.ns) | 41, 42, 9 | Plain struct via alias, guarded binding and fallback |
| [Scope](../../scripts/bootstrap/fixtures/match_scope.ns) | 63, 68, 73 | Nested shadows, assignments and a payload binding |

These execution checks still depend on Rust lowering. A sole fallback
retains its full statement sequence, not just the first binding. Matching
only a subset of a variant's payload does not cover the entire variant.
The payload syntax of a one-field struct reads its ordinary field, even
through a generic alias. Only enum narrowing introduces a variant test.
The CPU [constructor proof](../../tools/nuisc/src/lowering/core_exprs_variants.rs)
is local to a previously constructed value. It does not authorize eager
projection from an unknown tag or general speculative reads, calls or
checked arithmetic.

## Destructuring let fields

The twentieth [component](../../tools/nuisc/components/destructure_fields.ns)
drives each field list in a destructuring `let`. For example:

```nuis
let Packet {
  row: { sample: Reading<i64> { value: reading, unused: _ }, scale },
  bias, unused: _,
} = p;
```

`destructure_field_step_v1` selects shorthand (`bias`), renaming
(`value: reading`), ignoring (`unused: _`), inferred or typed nesting,
separators and the end of a list. Unlike [match fields](#match-patterns),
commas between fields are required, a final comma is optional and `|`
is not an alternative. Empty patterns are invalid. Only `: _` ignores a
field; it must still exist. No access to it is emitted.

Field keys must be unique within one list. The two `unused` keys above
belong to different lists. Bound names must be unique across the entire
pattern. A repeated key fails before reading its binding. A child list
must parse successfully before its names are checked against the parent,
in source order. The [Rust adapter](../../tools/nuisc/src/frontend/parser_destructure_native.rs)
keeps the sets, cursor, recursive calls and AST. Only the previous action,
two token classes and a collision flag cross into Nuis. Invalid replies
fail without retrying the [seed reader](../../tools/nuisc/src/frontend/parser_destructure.rs).
The [local declaration component](#local-declaration-heads) selects the
outer head. Rust reads the initializer.

[Tests](../../tools/nuisc/src/frontend/parser_destructure_tests.rs) compare
the AST or exact error, cursor and parser mode on 20,480 inputs per
candidate and check a 4,097-field list. Generation one must trace nine
successful actions while compiling this component for generation two.
The [CLI check](../../scripts/bootstrap/destructure-fields.sh) requires
the same actions on both applications, checks three rejection actions,
compares 27 diagnostics, and compares cold handoffs, dumps, docs and LLVM.

| Fixture | Zero, one, two extra arguments | What it checks |
| --- | --- | --- |
| [Fields](../../scripts/bootstrap/fixtures/destructure_fields.ns) | 18, 25, 32 | Generic alias, nested projections and ignored fields |
| [Siblings](../../scripts/bootstrap/fixtures/destructure_siblings.ns) | 21, 37, 53 | Reused keys, renamed bindings and a second statement |

The component's rename and type decisions also exercise [scalar return
lowering](../../tools/nuisc/src/lowering/if_lowering_fallthrough.rs).
Nested guards can return early even when both arms can fall through.
The pure local scalar path shares one continuation, without speculating
calls, resource loads or division/remainder.

## Local declaration heads

The twenty-first [component](../../tools/nuisc/components/local_heads.ns)
selects a declaration at statement entry. For example:

```nuis
const scale: i64 = 7;
let n = host_argv_count();
let sample: Sample<i64> = Point<i64> { x: n, y: n + 3 };
let Sample<i64> { x, y: _ } = sample;
let { y: shifted } = sample;
let mut total: i64 = x * scale;
total += shifted;
```

`local_head_step_v1` distinguishes plain and mutable `let`, local
`const`, and inferred or typed destructuring. At a `let`, a leading
`{` starts an inferred pattern. A word followed by `{` or `<` selects
the type reader **before** the mutability check. Thus `let mut { x }`
still names the type `mut`; it does not make `x` mutable. Only simple
bindings can have a `:` annotation. A local `const` takes a name, not
a pattern. Module constants, `if let` and `while let` use other readers.

The [candidate adapter](../../tools/nuisc/src/frontend/parser_local_heads_native.rs)
passes the previous action and up to three token classes, checks each
reply and delegates [types](#type-references) and [pattern fields](#destructuring-let-fields)
to their own components. A non-declaration consumes nothing. A valid
head consumes exactly one `=`. The [statement reader](../../tools/nuisc/src/frontend/parser_statements.rs)
then parses the initializer and requires `;`. A missing `=` uses the
same token and diagnostic as the [stage0 reader](../../tools/nuisc/src/frontend/parser_local_heads.rs).
An invalid action is an error, not a request to retry in Rust.
Rust owns the cursor, AST storage and type checking.

The [differential tests](../../tools/nuisc/src/frontend/parser_local_heads_tests.rs)
compare the head or error, cursor and parser mode on 12,800 inputs per
candidate. Generation one must trace all eight successful actions while
building this component for generation two. The [CLI check](../../scripts/bootstrap/local-heads.sh)
compares 40 diagnostics, checks the missing-`=` action and isolates
conditional bindings and module constants. It compares cold handoffs,
AST, NIR, YIR, docs, LLVM and native results for both applications:

| Fixture | Zero, one, two extra arguments | What it checks |
| --- | --- | --- |
| [Local heads](../../scripts/bootstrap/fixtures/local_heads.ns) | 14, 22, 30 | Generic alias, both patterns, inferred and annotated locals, reassignment |
| [Local blocks](../../scripts/bootstrap/fixtures/local_blocks.ns) | 36, 18, 21 | Module and local constants, branch-local declarations, expression tails |

## Block bodies

The twenty-second [component](../../tools/nuisc/components/blocks.ns)
selects the next item between braces. In a candidate,
`block_step_v1` gets a block kind, the outcome of an optional expression
probe and one token class. It does not receive pointers into parser state.

| Block kind | For example | Bare `x` just before `}` |
| --- | --- | --- |
| Statements | Loop body, statement `if` or statement `match` arm | Read a statement; a bare value needs `;` |
| Function | Function, method or lambda body | Implicit `Return(Some(x))` |
| Control | Branch of an `if` expression or arm of a `match` expression | `Expr(x)`, not a function exit |

At item entry, `}` finishes the body. A statements-only block never
probes for a tail. In either other kind, `let`, `const`, `link`, `while`,
`loop`, `break`, `continue`, `return` and `mod` go directly to the
statement reader, including when the statement is invalid. Other tokens
start a tentative expression. Only success immediately before `}` commits
its AST. An explicit `return` always remains a function exit.

```nuis
let mut x = n;
x = x + 2;
if n == 3 { return x; }
let bonus: i64 = if n == 1 { 5 } else { 0 };
x + bonus
```

In the assignment, `x` parses but `=` follows: `rewind-prefix`. In the
next line the expression form of `if` requires `else`: `rewind-error`.
Even a failed probe that lands on `}` must rewind. Both actions discard
the tentative result and restore the start of **that item**, not the
opening brace. The statement reader runs once from there and owns the
diagnostic. Neither action creates a second executable copy of the item.

The [adapter](../../tools/nuisc/src/frontend/parser_blocks_native.rs)
checks replies before it publishes a tail or restores a checkpoint.
Rust retains brace consumption, recursion, individual statement readers,
cursor storage and AST allocation. Only stage0 and tests build the
[reference loop](../../tools/nuisc/src/frontend/parser_blocks.rs).
[Tests](../../tools/nuisc/src/frontend/parser_blocks_tests.rs) apply that
loop recursively on the reference side and compare 18,432 inputs per
candidate, including AST or error, cursor, literal mode and expression
depth. A wide block checks 4,096 assignments followed by a tail.

Generation one must use all eight actions while building this component
for generation two. The [CLI check](../../scripts/bootstrap/blocks.sh)
compares 52 diagnostics, requires both rewind traces and checks cold
handoffs, LLVM, docs and native output against stage0.

| Fixture | Zero, one, two extra arguments | What it checks |
| --- | --- | --- |
| [Tails](../../scripts/bootstrap/fixtures/block_tails.ns) | 13, 28, 41 | Assignment, early exit, nested `match` and implicit return |
| [Rewind](../../scripts/bootstrap/fixtures/block_rewind.ns) | 16, 34, 50 | Empty arm, non-final `match`, control value and fallthrough |
| [Effects](../../scripts/bootstrap/fixtures/block_effects.ns) | 9, 17, 9 | Exact stdout `PT`, `PF`, `PT`; no replayed prefix |

**Shared lowering regression.** The block migration originally matched
through LLVM but all three compilers returned 12 instead of 14. The
[loop proof](nuis-native-scalar-loop-snapshots-v1.md#typed-literal-origins)
now accounts for the induction write. The [generation check](../../scripts/check-token-hex-bootstrap.sh)
and [ordinary-entry test](../../tools/nuisc/tests/control_flow_syntax_native/counted_returns.rs)
share the [same source](../../tools/nuisc/tests/control_flow_syntax_native/counted_return_entry.ns).
Each cold build must return 14 (`value = 12`, `index = 2`); the ordinary
test also checks the zero-trip fallback of 8. No parser rule changed.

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
