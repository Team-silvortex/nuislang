//! Opt-in straight-line device graphs. Only the coordinator owns the call frame.
//! Every worker gets a scalar snapshot and returns its own trace with its value.
use super::*;
use std::{panic::AssertUnwindSafe, sync::mpsc, thread};
use yir_core::ScalarWorker;

struct Receipt {
    value: i64,
    events: Vec<String>,
    lane_events: BTreeMap<String, Vec<String>>,
}

fn compute(
    worker: &dyn ScalarWorker,
    node: &Node,
    resource: &Resource,
    inputs: Vec<(String, i64)>,
    lane: Option<String>,
) -> Result<Receipt, String> {
    let mut local = ExecutionState::default();
    local.current_lane = lane;
    for (key, value) in inputs {
        local.bind_value(key, Value::Int(value));
    }
    let value = worker.execute_scalar(node, resource, &mut local)?;
    Ok(Receipt {
        value,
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
    ) -> Result<Value, String> {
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
        thread::scope(|scope| {
            // The channel is local to this invocation. On any error it is
            // dropped and the scope joins every submitted worker before return.
            let (tx, rx) = mpsc::channel::<(&str, Result<Receipt, String>)>();
            let mut in_flight = BTreeMap::new();
            while !pending.is_empty() {
                // Exhaust ready work before waiting. In particular, publish a
                // returned result through Data even while a peer is blocked.
                let finished = if let Some(name) = ready.pop_last() {
                    let node = self.nodes_by_name[name];
                    let resource = self.resources[&node.resource];
                    let domain = self
                        .registry
                        .lookup(&node.op.module)
                        .ok_or("unregistered worker domain")?;
                    if let Some(worker) = domain.scalar_worker() {
                        self.charge_step()?;
                        let mut inputs = Vec::new();
                        for key in domain.describe(node, resource)?.dependencies {
                            inputs.push((key.clone(), self.state.expect_int(&key)?));
                        }
                        self.record_lane(node, resource);
                        let lane = self.state.current_lane.clone();
                        let sender = tx.clone();
                        worker.submit()?;
                        thread::Builder::new()
                            .spawn_scoped(scope, move || {
                                let receipt = std::panic::catch_unwind(AssertUnwindSafe(|| {
                                    compute(worker, node, resource, inputs, lane)
                                }))
                                .unwrap_or_else(|_| Err(format!("worker panicked: {name}")));
                                let _ = sender.send((name, receipt));
                            })
                            .map_err(|e| format!("start scalar worker: {e}"))?;
                        in_flight.insert(name, worker);
                        continue;
                    }
                    self.execute_named_node(name, &mut delayed)?;
                    reject_remaining_delayed(&delayed)?;
                    if domain.function_exit(node, resource, &self.state)?.is_some() {
                        return Err("early exit is not a scalar worker graph".into());
                    }
                    name
                } else {
                    if in_flight.is_empty() {
                        return Err("stalled scalar graph".into());
                    }
                    let (name, receipt) = rx.recv().map_err(|_| "lost scalar completion")?;
                    let receipt = receipt?;
                    in_flight
                        .remove(name)
                        .ok_or("unexpected scalar completion")?
                        .complete()?;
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
            let result = function.result.as_ref().ok_or("missing scalar result")?;
            self.state.expect_value(&result.node).cloned()
        })
    }
}
