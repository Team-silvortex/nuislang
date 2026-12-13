//! Opt-in straight-line device graphs. Only the coordinator owns the call frame.
//! Mutable windows are lent separately from cloneable Data inputs.
use super::*;
use std::{panic::AssertUnwindSafe, sync::mpsc, thread};
use yir_core::{
    glm_profile_for_operation, GlmEffect, GlmUseMode, GlmValueClass, ScalarRetirement, ScalarWorker,
};

#[derive(Debug, PartialEq)]
enum Input {
    Scalar(i64),
    Shared(yir_core::SharedWord),
    Window(yir_core::ReadWindow),
    Routed,
}

fn snapshot(
    node: &Node,
    dependencies: Vec<String>,
    state: &ExecutionState,
) -> Result<Vec<(String, Input)>, String> {
    let profile = glm_profile_for_operation(&node.op);
    if profile.effect != GlmEffect::None
        || profile.result_class != GlmValueClass::Val
        || profile
            .accesses
            .iter()
            .any(|access| access.class != GlmValueClass::Val || access.mode != GlmUseMode::Read)
    {
        return Err(format!(
            "GLM: worker {} requires read-only scalar inputs",
            node.name
        ));
    }
    dependencies
        .into_iter()
        .map(|key| {
            if !profile.accesses.iter().any(|access| access.input == key) {
                return Err(format!("GLM: undeclared worker input {key}"));
            }
            let value = match state.expect_value(&key)? {
                Value::SharedWord(view) => Input::Shared(view.clone()),
                Value::SharedWindows(routes) => Input::Window(routes.for_reader(&node.op.module)?),
                Value::WriteWindowInput => Input::Routed,
                _ => Input::Scalar(state.expect_int(&key)?),
            };
            Ok((key, value))
        })
        .collect()
}

use yir_core::WindowLease;

struct Receipt<'a> {
    value: i64,
    lease: Option<WindowLease<'a>>,
    events: Vec<String>,
    lane_events: BTreeMap<String, Vec<String>>,
}

#[cfg(test)]
#[test]
fn worker_snapshot_only_copies_glm_read_values() {
    let mut state = ExecutionState::default();
    state.bind_value("arg", Value::Int(7));
    state.bind_value("other", Value::Int(42));
    let mut node = Node {
        name: "worker".into(),
        resource: "device0".into(),
        op: yir_core::Operation::parse("cpu.add", vec!["arg".into(), "arg".into()]).unwrap(),
    };
    let copy =
        |node: &Node, key: &str, state: &ExecutionState| snapshot(node, vec![key.into()], state);
    assert_eq!(
        copy(&node, "arg", &state).unwrap(),
        vec![("arg".to_string(), Input::Scalar(7))]
    );
    assert!(copy(&node, "other", &state)
        .unwrap_err()
        .contains("undeclared"));
    for value in [Value::Pointer(Some(1)), Value::OwnedBytes(vec![7])] {
        state.bind_value("arg", value);
        assert!(copy(&node, "arg", &state).is_err());
    }
    let view = yir_core::SharedWord::bytes(vec![7], 0).unwrap();
    state.bind_value("arg", Value::SharedWord(view.clone()));
    assert!(state.expect_int("arg").is_err());
    assert_eq!(
        copy(&node, "arg", &state).unwrap(),
        vec![("arg".into(), Input::Shared(view))]
    );
    for op in ["cpu.move_ptr", "data.output_pipe"] {
        node.op = yir_core::Operation::parse(op, vec!["arg".into()]).unwrap();
        assert!(copy(&node, "arg", &state)
            .unwrap_err()
            .contains("read-only"));
    }
}

fn compute<'a>(
    worker: &dyn ScalarWorker,
    node: &Node,
    resource: &Resource,
    inputs: Vec<(String, Input)>,
    lane: Option<String>,
    mut lease: Option<WindowLease<'a>>,
) -> Result<Receipt<'a>, String> {
    let mut local = ExecutionState::default();
    local.current_lane = lane;
    // Retain the leases through the operation, including blocked completions.
    for (key, input) in &inputs {
        let value = match input {
            Input::Scalar(value) => *value,
            Input::Window(view) => worker.read_window(view.start(), view.words())?,
            Input::Routed => {
                let window = lease.as_ref().ok_or("missing worker window")?;
                worker.read_window(window.start(), window.words())?
            }
            Input::Shared(view) => {
                let value = view.read();
                worker.shared_read(view.kind(), view.index(), value)?;
                value
            }
        };
        local.bind_value(key, Value::Int(value));
    }
    let value = worker.execute_scalar(
        node,
        resource,
        &mut local,
        lease.as_mut().and_then(WindowLease::output),
    )?;
    Ok(Receipt {
        value,
        lease,
        events: local.events,
        lane_events: local.lane_events,
    })
}

impl ExecutionEngine<'_> {
    pub(super) fn record_lane(&mut self, node: &Node, resource: &Resource) {
        let lane = self
            .module
            .node_lanes
            .get(&node.name)
            .map(|lane| format!("{}@{}", node.resource, lane))
            .unwrap_or_else(|| resource.kind.family().to_owned());
        self.state.current_lane = Some(lane.clone());
        self.lane_steps.entry(lane).or_default().push(format!(
            "{} @{} -> {}",
            node.op.full_name(),
            node.resource,
            node.name
        ));
    }

    pub(super) fn execute_worker_graph(
        &mut self,
        function: &YirFunction,
        body: &[String],
        writes: Option<&mut yir_core::OrderedWindows>,
    ) -> Result<Value, String> {
        let mut partitions = writes.map(|owner| owner.partition()).unwrap_or_default();
        // Globals are initialized and arguments already bound by the call frame.
        let mut pending: BTreeMap<&str, usize> = body
            .iter()
            .filter(|name| !function.parameters.iter().any(|p| p.node == name.as_str()))
            .map(|name| (name.as_str(), 0))
            .collect();
        let mut successors = BTreeMap::<&str, Vec<&str>>::new();
        for edge in &self.module.edges {
            if pending.contains_key(edge.from.as_str()) {
                if let Some(n) = pending.get_mut(edge.to.as_str()) {
                    *n += 1;
                    successors.entry(&edge.from).or_default().push(&edge.to);
                }
            }
        }
        let mut ready = pending
            .iter()
            .filter_map(|(&name, &n)| (n == 0).then_some(name))
            .collect::<BTreeSet<_>>();
        let mut delayed = BTreeMap::new();
        let mut in_flight = BTreeMap::new();
        let mut result = thread::scope(|scope| {
            let mut staged = BTreeMap::<&str, (&dyn ScalarWorker, WindowLease<'_>)>::new();
            // On abort the channel closes before the scope joins outstanding
            // workers. Late receipts can no longer reach the call frame.
            let (tx, rx) = mpsc::channel::<(&str, Result<Receipt<'_>, String>)>();
            while !pending.is_empty() {
                // Exhaust ready work before waiting. In particular, publish a
                // returned result through Data even while a peer is blocked.
                let next = ready
                    .iter()
                    .rev()
                    .copied()
                    .find(|name| !partitions.blocked(&self.nodes_by_name[*name].op.module));
                let finished = if let Some(name) = next {
                    ready.remove(name);
                    let node = self.nodes_by_name[name];
                    let resource = self.resources[&node.resource];
                    let domain = self
                        .registry
                        .lookup(&node.op.module)
                        .ok_or("unregistered worker domain")?;
                    if let Some(worker) = domain.scalar_worker() {
                        self.charge_step()?;
                        let inputs = snapshot(
                            node,
                            domain.describe(node, resource)?.dependencies,
                            &self.state,
                        )?;
                        let output = if inputs
                            .iter()
                            .any(|(_, input)| matches!(input, Input::Routed))
                        {
                            Some(partitions.take(&node.op.module)?)
                        } else {
                            None
                        };
                        self.record_lane(node, resource);
                        let lane = self.state.current_lane.clone();
                        let sender = tx.clone();
                        worker.submit()?;
                        let launched = thread::Builder::new().spawn_scoped(scope, move || {
                            let receipt = std::panic::catch_unwind(AssertUnwindSafe(|| {
                                compute(worker, node, resource, inputs, lane, output)
                            }))
                            .unwrap_or_else(|_| Err(format!("worker panicked: {name}")));
                            let _ = sender.send((name, receipt));
                        });
                        if let Err(error) = launched {
                            worker.retire(ScalarRetirement::Failed)?;
                            return Err(format!("start scalar worker: {error}"));
                        }
                        in_flight.insert(name, worker);
                        continue;
                    }
                    self.execute_named_node(name, &mut delayed)?;
                    reject_remaining_delayed(&delayed)?;
                    // The clocked Data operation has now accepted the export.
                    // A discarded receipt never reaches this publication point.
                    if !staged.is_empty() && node.op.full_name() == "data.output_pipe" {
                        if let [source] = node.op.args.as_slice() {
                            if let Some((worker, mut lease)) = staged.remove(source.as_str()) {
                                let start = lease.start();
                                if let Some(words) = lease.output() {
                                    worker.publish_window(start, words)?;
                                }
                                partitions.committed(lease);
                            }
                        }
                    }
                    if domain.function_exit(node, resource, &self.state)?.is_some() {
                        return Err("early exit is not a scalar worker graph".into());
                    }
                    name
                } else {
                    if in_flight.is_empty() {
                        return Err("stalled scalar graph".into());
                    }
                    let (name, receipt) = rx.recv().map_err(|_| "lost scalar completion")?;
                    let worker = in_flight
                        .remove(name)
                        .ok_or("unexpected scalar completion")?;
                    let receipt = match receipt {
                        Ok(receipt) => receipt,
                        Err(error) => {
                            worker.retire(ScalarRetirement::Failed)?;
                            return Err(error);
                        }
                    };
                    worker.complete()?;
                    if let Some(window) = receipt.lease {
                        staged.insert(name, (worker, window));
                    }
                    self.state.bind_value(name, Value::Int(receipt.value));
                    self.state.events.extend(receipt.events);
                    for (lane, events) in receipt.lane_events {
                        self.state
                            .lane_events
                            .entry(lane)
                            .or_default()
                            .extend(events);
                    }
                    name
                };
                pending.remove(finished);
                for &successor in successors.get(finished).into_iter().flatten() {
                    let count = pending
                        .get_mut(successor)
                        .ok_or("invalid worker dependency")?;
                    *count -= 1;
                    if *count == 0 {
                        ready.insert(successor);
                    }
                }
            }
            if !partitions.is_empty() || !staged.is_empty() {
                return Err("unpublished exclusive Buffer window".into());
            }
            let result = function.result.as_ref().ok_or("missing scalar result")?;
            self.state.expect_value(&result.node).cloned()
        });
        // No worker still owns an input snapshot here. Completed operations
        // were removed on receipt, so a published result is never retired twice.
        for worker in in_flight.into_values() {
            if let Err(error) = worker.retire(ScalarRetirement::Drained) {
                result = Err(match result {
                    Err(primary) => format!("{primary}; drain failed: {error}"),
                    Ok(_) => error,
                });
            }
        }
        result
    }
}
