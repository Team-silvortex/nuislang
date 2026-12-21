# Candidate ADR: SessionInput Snapshot Binding Across Suspension

**Status: proposed.** This is a semantic decision for review, not an
implemented async feature, an amendment to the [YIR LangRef](yir-langref.md#read-only-session-input)
or a frozen ABI. The synchronous baseline is [`a00c429a`](https://github.com/Team-silvortex/nuislang/commit/a00c429ac6d84a4a8e2ecd45976c4da42a3b92bb).

**Decision proposed:** an activation resumes with the immutable input it
started with. The right to read that input does not confer the right to
commit a result to the current session.

## Why This Matters

Suppose an event reads byte 0 of A = [10, 20] and suspends. A replacement
commits B = [30, 40]. If the event resumes and reads byte 1 from the latest
input, it observes [10, 40], a document that never existed. Looking up the
resuming thread's ambient input could instead yield an unrelated byte or
no input at all. Reading 20 avoids both errors, but publishing the old
event's frame over B would still be wrong.

## Synchronous Baseline

The [current binding](../../crates/yir-core/src/session_input_bytes.rs) scopes
an optional immutable snapshot to a synchronous run on the calling thread.
Nested scopes restore their caller's binding; a new thread does not inherit
it. A read returns an octet as i64, or -1 for absence or an invalid offset.
It exposes neither an address nor an owned Nuis Bytes value.

The [stdin driver](../../crates/yir-runtime-host/src/native_application_session/event_stream.rs)
processes commands serially. Ordinary callbacks see committed input.
`replace` and a populated `apply-staged` temporarily install the candidate.
The [session](../../crates/yir-runtime-host/src/application_session.rs) accepts
replacement State only for one frame, **before** output. Input becomes
current only after the frame, acknowledgement and flush succeed. Zero
frames keep the previous State and input. A callback error or multiple
frames stop delivery without adopting either proposal. An output failure
restores the previous input and stops the driver, but does not undo accepted
State, bytes already written or device work. A flush is not presentation.

These are the existing [stream commit cases](../../crates/yir-runtime-host/src/native_application_session/event_stream_commit_tests.rs).
They do not establish cross-thread restoration or concurrent replacement.
The [scripted driver](../../crates/yir-runtime-host/src/native_application_session/entry.rs)
uses its own delivery boundary, not a stdin flush.

## Proposed Binding

An **activation** is one admitted callback invocation, including its nested
helper calls and any continuations of that invocation. Admission selects
exactly one binding before user code runs:

| Invocation | Input seen throughout the activation |
| --- | --- |
| Ordinary callback, including close | Last committed snapshot at admission, or absence |
| Replacement callback | Its own immutable candidate, not the previous committed input |
| Resume on any execution context | The original activation's binding, including absence |

Suspension is not a new admission. Migration, interleaving and nested
calls cannot rebind the activation. An unrelated task
does not inherit input merely by running on the same worker. A fresh read
of a newer revision requires a new admission. This proposal grants no
implicit binding to detached work and no right to resume after cancellation.

## Proposed Commit Authority

The session owner, not the worker or a device completion, decides whether
an activation may affect the current session. The owner must distinguish
a session lifetime, an activation, its input binding and the accepted
State on which the proposal was based.
These are logical identities, not prescribed fields, counters or wire data.

At each acceptance boundary, validate the proposal and accept it as one
ordered decision relative to competing replacements, cancellation and
close. A check on resume followed by an unguarded write is insufficient.

1. The session lifetime and recipient must still match, and the operation
   must still be authorized for this transition. A retired, cancelled,
   expired or already consumed authorization cannot publish again.
2. Ordinary results require the current input revision and a still-valid
   State base. A replacement instead needs authority for its own candidate
   **and** the committed base it proposes to replace. A competing winner
   makes that base stale. Each accepted replacement establishes a distinct
   input revision even when the bytes are identical. A to B to A does not
   revive the original authority.
3. Staging or attempting a replacement is not a committed revision change.
   A zero-frame rejection alone does not retire the previous revision.
   Conversely, a failed flush cannot revive an old State proposal just
   because the input was restored. Preserve the terminal failure.

State acceptance, input publication, presentation and provider Finish
remain separate decisions. A later step must belong to the accepted
operation, not start a second State commit. Discarding a losing candidate
must never restore its saved base over a newer winner. A retired result may be
drained, never relabelled as current. This does not undo prior effects,
establish whether an unacknowledged write happened or authorize a retry.

## Lifetime And Optimization

Logical retirement prevents new commits. It is not proof that a callback,
worker or device has stopped. A suspended continuation that can resume
still holds its binding. Revoking commit authority must not invalidate an
in-flight read. Reclaim each allocation only once, after its last owner
has released it and all actual readers have finished or drained.
A device using an independent copy need not pin the original snapshot.
Neither a cancellation request nor a [provider drain receipt](nuis-yir-provider-session-drain-v1.md)
alone releases unrelated input, output or presentation storage.

`SessionInputByte` is [LocalReadOnly](../../crates/nuis-semantics/src/model/expr_effects.rs),
not a constant keyed by offset. The [NIR optimization contract](nir-optimization-contract.md)
still applies. Any proposed reuse must prove the same immutable binding
and offset, preserve index evaluation, faults and effects, and respect
control flow. Neither worker identity nor an unchanged offset proves this.
This decision grants no new optimization across suspension or replacement.

## Acceptance Cases Before Adoption

These are proposed checks, **not** results:

| Interleaving | Required observation |
| --- | --- |
| Suspend on A, commit B, resume on a worker bound to C | Read A's second byte (20); reject A's late State and frame; C remains undisturbed |
| Suspend with no attachment, resume on an attached worker | Still read -1 |
| Stage B, reject it with zero frames | Ordinary events still use A; the consumed staged slot is not restored |
| Admit competing replacements from A | Only the authorized winner publishes; the loser cannot restore A over the winner |
| Accept State, then fail frame, ack or flush | Preserve accepted State and prior effects; restore input, stop, do not replay |
| Replace A with B then identical A, or close and reopen | Reject the original completion even if bytes or registration names match |
| Retire while a reader is blocked, then drain twice | No early reuse; last reader releases once; duplicate completion has no effect |
| Compare optimized and unoptimized reads on both sides of replacement | Each activation sees its own bytes and the same index effects |

The contract does not require concurrent callbacks. Serial admission is
valid. Scheduling, propagation mechanisms, representation, memory layout,
YIR encoding and any ABI or protocol changes remain separate decisions.
