//! Exercise the real stream driver and callback state boundary without a device.
use super::*;
use crate::{ApplicationSessionEntries, ApplicationSessionPhase};
use std::collections::BTreeSet;
use std::io;
use std::sync::{Arc, Mutex};
use yir_core::{
    session_input_bytes as input, ExecutionState, FrameSurface, InstructionSemantics, ModRegistry,
    Node, RegisteredMod, Resource, YirModule,
};

enum SelectionEdit {
    Keep,
    Move,
    Clear,
}

// Start on the second byte. Only the update callback can change the selection.
fn module(edit: SelectionEdit) -> YirModule {
    use std::fmt::Write;
    let mut src = String::from("yir 0.1\nresource cpu0 cpu.arm64\n");
    let rows = [
        "prefix_lo",
        "prefix_hi",
        "prefix_len",
        "offset",
        "row_bytes",
        "stride",
        "rows",
    ];
    for role in ["open", "update", "close"] {
        writeln!(src, "function {role} cpu helper").unwrap();
        let prefix = if role == "open" { "" } else { "state." };
        let mut params = vec![format!("{prefix}count")];
        params.extend(
            rows.iter()
                .map(|key| format!("{prefix}source_export_v1.{key}")),
        );
        if role == "update" {
            params.push("delta".into());
        }
        for (i, name) in params.iter().enumerate() {
            writeln!(src, "function-param {role} {name} i64 value {role}_{i}").unwrap();
            writeln!(src, "function-node {role} {role}_{i}").unwrap();
            writeln!(src, "cpu.param_i64 {role}_{i} cpu0 {i}").unwrap();
        }
        let count = if role == "update" {
            src.push_str("function-node update next\ncpu.add next cpu0 update_0 update_8\nedge dep update_0 next\nedge dep update_8 next\n");
            "next".to_owned()
        } else {
            format!("{role}_0")
        };
        let mut slots = [1, 2, 3, 4, 5, 6, 7];
        if role == "update" {
            match edit {
                SelectionEdit::Keep => {}
                SelectionEdit::Move => slots[3] = 8, // delta also sets the offset
                SelectionEdit::Clear => slots.fill(1), // prefix_lo is always zero
            }
        }
        let fields = rows
            .iter()
            .zip(slots)
            .map(|(key, slot)| format!("{key}={role}_{slot}"))
            .collect::<Vec<_>>()
            .join(" ");
        writeln!(
            src,
            "function-node {role} {role}_rows\ncpu.struct {role}_rows cpu0 Rows {fields}"
        )
        .unwrap();
        for i in slots.into_iter().collect::<BTreeSet<_>>() {
            writeln!(src, "edge dep {role}_{i} {role}_rows").unwrap();
        }
        writeln!(
            src,
            "function-node {role} {role}_out\nfunction-result {role} State owned {role}_out"
        )
        .unwrap();
        writeln!(
            src,
            "cpu.struct {role}_out cpu0 State count={count} source_export_v1={role}_rows"
        )
        .unwrap();
        writeln!(
            src,
            "edge dep {count} {role}_out\nedge dep {role}_rows {role}_out"
        )
        .unwrap();
    }
    yir_syntax::parse_module(&src).unwrap()
}

struct ObservedCpu {
    base: ModRegistry,
    effects: Arc<Mutex<Vec<i64>>>,
    frames: Box<dyn Fn(usize) -> Result<usize, &'static str> + Send + Sync>,
}

impl RegisteredMod for ObservedCpu {
    fn module_name(&self) -> &'static str {
        "cpu"
    }
    fn describe(&self, node: &Node, resource: &Resource) -> Result<InstructionSemantics, String> {
        self.base.lookup("cpu").unwrap().describe(node, resource)
    }
    fn execute(
        &self,
        node: &Node,
        resource: &Resource,
        state: &mut ExecutionState,
    ) -> Result<Value, String> {
        if node.name == "update_out" {
            let index = {
                let mut effects = self.effects.lock().unwrap();
                effects.push(input::at(0));
                effects.len() - 1
            };
            for _ in 0..(self.frames)(index)? {
                state.record_presented_frame(FrameSurface::from_rgba8(1, 1, b"RGBA".to_vec())?);
            }
        }
        self.base
            .lookup("cpu")
            .unwrap()
            .execute(node, resource, state)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Failure {
    Frame,
    Ack,
    Flush,
}

#[derive(Default)]
struct Sink {
    bytes: Vec<u8>,
    fail: Option<Failure>,
    failed_attempts: usize,
}

impl Write for Sink {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        if (self.fail == Some(Failure::Frame) && data == b"RGBA")
            || (self.fail == Some(Failure::Ack)
                && data.starts_with(b"nuis-event-v1\tevent\t2\t1\t"))
        {
            self.failed_attempts += 1;
            return Err(io::Error::other("blocked write"));
        }
        self.bytes.extend_from_slice(data);
        Ok(data.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        if self.fail == Some(Failure::Flush) && self.bytes.windows(4).any(|b| b == b"RGBA") {
            self.failed_attempts += 1;
            return Err(io::Error::other("blocked flush"));
        }
        Ok(())
    }
}

#[derive(Debug)]
struct Observation {
    result: Result<(), RunFailure>,
    count: Value,
    first_byte: i64,
    effects: Vec<i64>,
    phase: ApplicationSessionPhase,
    remaining: Vec<u8>,
    output: String,
}

fn run(commands: &[u8], frames: Result<usize, &'static str>, fail: Option<Failure>) -> Observation {
    run_session(&module(SelectionEdit::Keep), commands, frames, fail)
}

fn run_session(
    module: &YirModule,
    commands: &[u8],
    frames: Result<usize, &'static str>,
    fail: Option<Failure>,
) -> Observation {
    run_events(module, commands, move |_| frames, fail)
}

fn run_events(
    module: &YirModule,
    commands: &[u8],
    frames: impl Fn(usize) -> Result<usize, &'static str> + Send + Sync + 'static,
    fail: Option<Failure>,
) -> Observation {
    let effects = Arc::new(Mutex::new(vec![]));
    let mut registry = yir_verify::default_registry();
    registry.register(ObservedCpu {
        base: yir_verify::default_registry(),
        effects: effects.clone(),
        frames: Box::new(frames),
    });
    input::scoped(Some(Box::new([10, 20, 30])), || {
        let (mut session, opened) = ApplicationSession::open(
            module,
            &registry,
            ApplicationSessionEntries {
                open: "open",
                event: "update",
                close: "close",
                state_parameter: "state",
            },
            [10, 0, 0, 0, 1, 1, 1, 1]
                .into_iter()
                .map(Value::Int)
                .collect(),
        )
        .unwrap();
        let mut sink = Sink {
            fail,
            ..Default::default()
        };
        let mut remaining = commands;
        let result = drive(
            &mut session,
            &opened,
            &[ScalarKind::I64],
            &[],
            &mut remaining,
            &mut sink,
        );
        assert_eq!(sink.failed_attempts, usize::from(fail.is_some()));
        let Value::Struct(state) = session.state() else {
            panic!("expected scalar aggregate")
        };
        Observation {
            result,
            count: state.fields[0].1.clone(),
            first_byte: input::at(0),
            effects: effects.lock().unwrap().clone(),
            phase: session.phase(),
            remaining: remaining.to_vec(),
            output: String::from_utf8(sink.bytes).unwrap(),
        }
    })
    .unwrap()
}

#[test]
fn zero_frames_distinguish_an_ordinary_event_from_a_consumed_replacement() {
    for (commands, inputs, count) in [
        ("event 3\nclose\n", vec![10], 13),
        ("apply-staged 3\nclose\n", vec![10], 13),
        (
            "stage-selection\napply-staged 3\napply-staged 4\nclose\n",
            vec![20, 10],
            14,
        ),
        (
            // The single 'x' is the explicit payload. The next command follows
            // immediately, and must not see the previously staged byte (20).
            "stage-selection\nreplace 1 3\nxapply-staged 4\nclose\n",
            vec![i64::from(b'x'), 10],
            14,
        ),
    ] {
        let obs = run(commands.as_bytes(), Ok(0), None);
        assert!(obs.result.is_ok(), "{obs:?}");
        assert_eq!(obs.effects, inputs);
        assert_eq!(obs.count, Value::Int(count));
        assert_eq!(obs.first_byte, 10);
        assert_eq!(obs.phase, ApplicationSessionPhase::Closed);
    }
}

const APPLY: &[u8] = b"stage-selection\napply-staged 3\nclose\n";

#[test]
fn replacement_redraw_commits_input_across_an_edit_and_another_redraw() {
    // Mirrors the window event stream: the initial draw, three edit/redraw
    // pairs, a replacement Space carrying one byte, then U and Space.
    let obs = run_events(
        &module(SelectionEdit::Keep),
        b"event 1\nevent 1\nevent 1\nevent 1\nevent 1\nevent 1\nevent 1\nreplace 1 1\n\x2aevent 1\nevent 1\nclose\n",
        |i| Ok(usize::from(matches!(i, 0 | 2 | 4 | 6 | 7 | 9))),
        None,
    );
    assert!(obs.result.is_ok(), "{obs:?}");
    assert_eq!(obs.effects, [10, 10, 10, 10, 10, 10, 10, 42, 42, 42]);
    assert_eq!(obs.first_byte, 42);
    assert_eq!(obs.count, Value::Int(20));
    assert_eq!(obs.output.matches("\tframe\t").count(), 6);
    assert!(obs.output.contains("\tevent\t8\t1\t"));
    assert!(obs.output.contains("\tevent\t9\t0\t"));
    assert!(obs.output.contains("\tevent\t10\t1\t"));
    assert_eq!(obs.output.matches("\tclose\t11\t0\t").count(), 1);
    assert_eq!(obs.phase, ApplicationSessionPhase::Closed);
}

#[test]
fn refused_redraw_consumes_one_input_but_no_frame_before_undo() {
    // The rejected Space sees B and tries to add 100. U and the final
    // redraw must both read A and advance from its committed count.
    let obs = run_events(
        &module(SelectionEdit::Keep),
        b"event 1\nevent 1\nevent 1\nevent 1\nevent 1\nevent 1\nevent 1\n\
          replace 1 1\nAreplace 1 100\nBevent 1\nevent 1\nclose\n",
        |i| Ok(usize::from(matches!(i, 0 | 2 | 4 | 6 | 7 | 10))),
        None,
    );
    assert!(obs.result.is_ok(), "{obs:?}");
    assert_eq!(obs.effects, [10, 10, 10, 10, 10, 10, 10, 65, 66, 65, 65]);
    assert_eq!(obs.first_byte, 65);
    assert_eq!(obs.count, Value::Int(20));
    assert_eq!(obs.output.matches("\tframe\t").count(), 6);
    for (event, frames) in [(8, 1), (9, 0), (10, 0), (11, 1)] {
        let ack = format!("\tevent\t{event}\t{frames}\t");
        assert_eq!(obs.output.matches(&ack).count(), 1, "{obs:?}");
    }
    assert_eq!(obs.output.matches("\tclose\t12\t0\t").count(), 1);
    assert!(obs.remaining.is_empty());
    assert_eq!(obs.phase, ApplicationSessionPhase::Closed);
}

#[test]
fn refused_redraw_allows_a_fresh_replacement_before_undo() {
    // A is accepted, B's attempted +100 is refused. C is a new command,
    // not a retry of B; both subsequent ordinary events must still read C.
    let obs = run_events(
        &module(SelectionEdit::Keep),
        b"event 1\nevent 1\nevent 1\nevent 1\nevent 1\nevent 1\nevent 1\n\
          replace 1 1\nAreplace 1 100\nBreplace 1 1\nCevent 1\nevent 1\nclose\n",
        |i| Ok(usize::from(matches!(i, 0 | 2 | 4 | 6 | 7 | 9 | 11))),
        None,
    );
    assert!(obs.result.is_ok(), "{obs:?}");
    assert_eq!(
        obs.effects,
        [10, 10, 10, 10, 10, 10, 10, 65, 66, 67, 67, 67]
    );
    assert_eq!(obs.first_byte, 67);
    assert_eq!(obs.count, Value::Int(21));
    assert_eq!(obs.output.matches("\tframe\t").count(), 7);
    for (event, frames) in [(8, 1), (9, 0), (10, 1), (11, 0), (12, 1)] {
        let ack = format!("\tevent\t{event}\t{frames}\t");
        assert_eq!(obs.output.matches(&ack).count(), 1, "{obs:?}");
    }
    assert_eq!(obs.output.matches("\tclose\t13\t0\t").count(), 1);
    assert!(obs.remaining.is_empty());
    assert_eq!(obs.phase, ApplicationSessionPhase::Closed);
}

#[test]
fn a_rejected_second_replacement_restores_the_last_accepted_input() {
    let obs = run_events(
        &module(SelectionEdit::Keep),
        b"replace 1 1\nAreplace 1 100\nBevent 2\nclose\n",
        |i| Ok(usize::from(i != 1)),
        None,
    );
    assert!(obs.result.is_ok(), "{obs:?}");
    assert_eq!(obs.effects, [65, 66, 65]);
    assert_eq!(obs.first_byte, 65);
    assert_eq!(obs.count, Value::Int(13));
    assert_eq!(obs.output.matches("\tframe\t").count(), 2);
}

#[test]
fn restaging_replaces_the_snapshot_and_never_requeues_it_after_a_no_frame_apply() {
    // Capture 20, then 30, then move the live selection back to 10.
    let commands = b"stage-selection\nevent 2\nstage-selection\nevent 0\n\
                     apply-staged 1\napply-staged 2\nclose\n";
    let obs = run_session(&module(SelectionEdit::Move), commands, Ok(0), None);
    assert!(obs.result.is_ok(), "{obs:?}");
    // Staging is callback-free. Apply 1 sees 30 but doesn't commit; apply 2
    // is ordinary, seeing 10 and committing its delta instead of replaying.
    assert_eq!(obs.effects, [10, 10, 30, 10]);
    assert_eq!(obs.count, Value::Int(14));
    assert_eq!(obs.first_byte, 10);
    assert_eq!(obs.phase, ApplicationSessionPhase::Closed);
    assert!(obs.output.contains("nuis-event-v1\tclose\t7\t0\t"));
}

#[test]
fn only_explicit_empty_staging_discards_the_captured_selection() {
    let module = module(SelectionEdit::Clear);
    // Both sessions clear the live descriptor and query it. Only the
    // second stages that empty descriptor before trying to apply twice.
    for (stage, first_apply, count) in [("", 20, 16), ("stage-selection\n", 10, 19)] {
        let commands = format!(
            "stage-selection\nevent 2\nexport\n{stage}apply-staged 3\napply-staged 4\nclose\n"
        );
        let obs = run_session(&module, commands.as_bytes(), Ok(0), None);
        assert!(obs.result.is_ok(), "{obs:?}");
        assert!(obs
            .output
            .contains("nuis-event-v1\texport\t3\t0\nnuis-event-v1\texport-end\t3\n"));
        assert_eq!(obs.effects, [10, first_apply, 10]);
        // An empty slot runs an ordinary event and commits its delta even
        // with no frame. A populated slot rolls back that same delta.
        assert_eq!(obs.count, Value::Int(count));
        assert_eq!(obs.first_byte, 10);
        assert_eq!(obs.phase, ApplicationSessionPhase::Closed);
    }
}

#[test]
fn one_frame_commits_both_state_and_input_after_a_successful_reply() {
    let obs = run(APPLY, Ok(1), None);
    assert!(obs.result.is_ok(), "{obs:?}");
    assert_eq!(obs.effects, [20]);
    assert_eq!(obs.count, Value::Int(13));
    assert_eq!(obs.first_byte, 20);
    assert!(obs.output.contains("RGBAnuis-event-v1\tevent\t2\t1\t"));
    assert!(obs.output.contains("nuis-event-v1\tclose\t3\t0\t"));
}

#[test]
fn a_failed_callback_or_multiple_frames_stop_before_reply_and_state_commit() {
    for (frames, reason) in [
        (Err("callback fault"), "callback fault"),
        (Ok(2), "at most one frame"),
    ] {
        let obs = run(APPLY, frames, None);
        assert!(obs.result.unwrap_err().detail.contains(reason));
        assert_eq!(obs.effects, [20]);
        assert_eq!(obs.count, Value::Int(10));
        assert_eq!(obs.first_byte, 10);
        assert_eq!(obs.remaining, b"close\n");
        assert!(!obs.output.contains("\tframe\t"));
        assert!(!obs.output.contains("\tevent\t2\t"));
    }
}

#[test]
fn failed_redraw_keeps_the_presented_frame_and_committed_edit_only() {
    // A presentation, a no-frame edit, then a render that fails inside the callback.
    let obs = run_events(
        &module(SelectionEdit::Keep),
        b"event 3\nevent 5\nevent 100\nclose\n",
        |index| [Ok(1), Ok(0), Err("lost redraw completion")][index],
        None,
    );
    assert!(obs
        .result
        .unwrap_err()
        .detail
        .contains("lost redraw completion"));
    assert_eq!(obs.phase, ApplicationSessionPhase::Faulted);
    assert_eq!(obs.effects, [10, 10, 10]);
    assert_eq!(obs.count, Value::Int(18));
    assert_eq!(obs.remaining, b"close\n");
    assert_eq!(obs.output.matches("\tframe\t").count(), 1);
    assert_eq!(obs.output.matches("\tevent\t").count(), 2);
    assert!(obs.output.contains("RGBAnuis-event-v1\tevent\t1\t1\t"));
    assert!(obs.output.contains("nuis-event-v1\tevent\t2\t0\t"));
    assert!(!obs.output.contains("\tclose\t"));
}

#[test]
fn failed_output_restores_input_but_not_single_frame_state_or_effects() {
    for fail in [Failure::Frame, Failure::Ack, Failure::Flush] {
        let obs = run(APPLY, Ok(1), Some(fail));
        assert!(obs
            .result
            .unwrap_err()
            .detail
            .contains("native event output"));
        assert_eq!(obs.effects, [20]);
        assert_eq!(obs.count, Value::Int(13));
        assert_eq!(obs.first_byte, 10);
        assert_eq!(obs.remaining, b"close\n");
        assert!(obs.output.contains("\tframe\t2\t1\t1\t4\n"));
        assert_eq!(obs.output.contains("RGBA"), fail != Failure::Frame);
        assert_eq!(
            obs.output.contains("\tevent\t2\t1\t"),
            fail == Failure::Flush
        );
        assert!(!obs.output.contains("\tclose\t"));
    }
}
