//! A device only commits after the corresponding Data output succeeds.
use super::*;
use yir_core::{ExecutionState, FunctionParameterContract, InstructionSemantics, Node, Resource};

use std::collections::BTreeMap;

struct Step {
    timestamp: String,
    output: String,
    parents: BTreeSet<String>,
    phase: Phase,
}

#[derive(PartialEq)]
enum Phase {
    Ready,
    Submitted,
    Completed,
    Committed,
}

pub(super) struct Tick {
    steps: BTreeMap<String, Step>,
    join: Option<String>,
    joined: bool,
    events: Vec<String>,
    pub(super) observer: Option<Observer>,
}

impl Tick {
    pub(super) fn load(
        graph: &YirModule,
        host: &nuis_artifact::NuisCompiledArtifact,
        clock: &ClockProtocol,
    ) -> Result<Self, String> {
        if !clock.validation_valid
            || clock.mode != "heterogeneous-lifecycle-clock"
            || clock.lifecycle_tick_policy != host.lifecycle.tick_policy
            || clock.default_time_mode != host.envelope.default_time_mode
            || !host
                .lifecycle
                .hook_surface
                .iter()
                .any(|hook| hook == "on_scheduler_tick")
        {
            return Err("incompatible device clock".into());
        }
        for domain in &clock.domains {
            let family = &domain.domain_family;
            let metadata = format!(
                "family={family};domain={};kind={};epoch={};resolution={};bridge={}",
                domain.clock_domain_id,
                domain.clock_kind,
                domain.clock_epoch_kind,
                domain.clock_resolution,
                domain.clock_bridge_default
            );
            if domain.lifecycle_hook != "on_scheduler_tick"
                || !clock.edges.iter().any(|e| {
                    e.source == "nustar.clock_bridge_default"
                        && e.from == "global.clock.root.v1"
                        && e.to == domain.clock_domain_id
                        && e.relation == domain.clock_bridge_default
                })
                || !graph.nodes.iter().any(|n| {
                    n.name == format!("scheduler_contract_{family}_clock_type")
                        && n.op.full_name() == "cpu.text"
                        && n.op.args.as_slice() == [metadata.as_str()]
                })
            {
                return Err(format!("wrong clock for {family}"));
            }
        }
        let flow = DeviceFlow::derive(
            graph,
            clock.domains.iter().map(|d| d.domain_family.as_str()),
        )?;
        let steps = flow
            .order
            .iter()
            .enumerate()
            .map(|(i, family)| {
                (
                    family.clone(),
                    Step {
                        timestamp: format!("t{:04}.{family}", i + 1),
                        output: flow.outputs[family].clone(),
                        parents: flow.parents[family].clone(),
                        phase: Phase::Ready,
                    },
                )
            })
            .collect::<BTreeMap<_, _>>();
        let join = (flow.returns.len() > 1).then(|| format!("cpu.join.{}", flow.result));
        let bootstrap = format!("t0000.{}", host.lifecycle.bootstrap_entry);
        let mut expected = clock.domains.len(); // Already checked the clock bridges.
        let happens = |source: &str, from: &str, to: &str| {
            clock
                .happens_before_edges()
                .any(|e| e.source == source && e.from == from && e.to == to)
        };
        for (i, family) in flow.order.iter().enumerate() {
            let step = &steps[family];
            let stamp = &step.timestamp;
            let node = format!("hetero.node.{i}");
            let commit = format!("{stamp}.data_commit");
            if !clock.data_segment_commit_edges().any(|e| {
                e.source == format!("hetero.data_segment.{i}")
                    && e.from == format!("{stamp}.complete")
                    && e.to == commit
            }) {
                return Err(format!("missing device commit for {family}"));
            }
            expected += 1;
            if step.parents.is_empty() {
                if !happens(&node, &bootstrap, stamp) {
                    return Err(format!(
                        "independent device {family} must wait on bootstrap"
                    ));
                }
                expected += 1;
            }
            for parent in &step.parents {
                let prior = &steps[parent].timestamp;
                if !happens(&node, prior, stamp)
                    || !happens(
                        "yir.data-pipe",
                        &format!("{prior}.data_commit"),
                        &format!("{stamp}.submit"),
                    )
                {
                    return Err("missing Data commit before consumer submit".into());
                }
                expected += 2;
            }
            if let Some(result) = &join {
                if flow.returns.contains(family) {
                    if !happens("yir.cpu-join", &commit, result) {
                        return Err(format!("missing Data commit before CPU join: {family}"));
                    }
                    expected += 1;
                }
            }
        }
        if steps.is_empty() || steps.len() != clock.domains.len() || clock.edges.len() != expected {
            return Err("unexpected device schedule edge".into());
        }
        Ok(Self {
            steps,
            join,
            joined: false,
            events: vec![],
            observer: None,
        })
    }

    fn submit(&mut self, family: &str) -> Result<(), String> {
        let step = self.steps.get(family).ok_or("unregistered device")?;
        if step.phase != Phase::Ready
            || step
                .parents
                .iter()
                .any(|p| self.steps[p].phase != Phase::Committed)
        {
            return Err(format!("out-of-order submit for {family}"));
        }
        self.events.push(format!("{}.submit", step.timestamp));
        self.steps.get_mut(family).unwrap().phase = Phase::Submitted;
        Ok(())
    }

    fn complete(&mut self, family: &str) -> Result<(), String> {
        let step = self.steps.get_mut(family).ok_or("unregistered device")?;
        if step.phase != Phase::Submitted {
            return Err(format!("unexpected completion for {family}"));
        }
        step.phase = Phase::Completed;
        self.events.push(format!("{}.complete", step.timestamp));
        Ok(())
    }

    fn commit(&mut self, family: &str) -> Result<(), String> {
        let step = self.steps.get_mut(family).ok_or("unregistered device")?;
        if step.phase != Phase::Completed {
            return Err("Data output before device completion".into());
        }
        step.phase = Phase::Committed;
        self.events.push(format!("{}.data_commit", step.timestamp));
        Ok(())
    }

    fn enter_join(&mut self) -> Result<(), String> {
        if self.joined || self.steps.values().any(|s| s.phase != Phase::Committed) {
            return Err("premature or duplicate CPU join".into());
        }
        self.joined = true;
        if let Some(join) = &self.join {
            self.events.push(join.clone());
        }
        Ok(())
    }

    pub(super) fn has_join(&self) -> bool {
        self.join.is_some()
    }

    pub(super) fn finish(&mut self) -> Result<Vec<String>, String> {
        if !self.joined {
            return Err("uncommitted device result".into());
        }
        for step in self.steps.values_mut() {
            step.phase = Phase::Ready;
        }
        self.joined = false;
        Ok(std::mem::take(&mut self.events))
    }
}

pub(super) struct Clocked(pub Box<dyn RegisteredMod>, pub Arc<Mutex<Tick>>, pub bool);

impl yir_core::ScalarWorker for Clocked {
    fn submit(&self) -> Result<(), String> {
        self.1
            .lock()
            .map_err(|_| "device clock unavailable")?
            .submit(self.module_name())
    }

    fn execute_scalar(
        &self,
        node: &Node,
        resource: &Resource,
        state: &mut ExecutionState,
    ) -> Result<i64, String> {
        let Value::Int(result) = self.0.execute(node, resource, state)? else {
            return Err("expected scalar device result".into());
        };
        let observer = self
            .1
            .lock()
            .map_err(|_| "device clock unavailable")?
            .observer
            .clone();
        if let Some(observe) = observer {
            observe(DeviceEvent::Computed(self.module_name()));
        }
        Ok(result)
    }

    fn complete(&self) -> Result<(), String> {
        self.1
            .lock()
            .map_err(|_| "device clock unavailable")?
            .complete(self.module_name())
    }
}

impl RegisteredMod for Clocked {
    fn scalar_worker(&self) -> Option<&dyn yir_core::ScalarWorker> {
        self.2.then_some(self)
    }

    fn module_name(&self) -> &'static str {
        self.0.module_name()
    }

    fn describe(&self, node: &Node, resource: &Resource) -> Result<InstructionSemantics, String> {
        self.0.describe(node, resource)
    }

    fn function_parameter(
        &self,
        node: &Node,
        resource: &Resource,
    ) -> Result<Option<FunctionParameterContract>, String> {
        self.0.function_parameter(node, resource)
    }

    fn validate_function_argument(
        &self,
        node: &Node,
        resource: &Resource,
        value: &Value,
    ) -> Result<(), String> {
        self.0.validate_function_argument(node, resource, value)
    }

    fn execute(
        &self,
        node: &Node,
        resource: &Resource,
        state: &mut ExecutionState,
    ) -> Result<Value, String> {
        let lock = || self.1.lock().map_err(|_| "device clock unavailable");
        let family = self.module_name();
        if family == "cpu" {
            if node.op.instruction == "add" {
                let observer = {
                    let mut tick = lock()?;
                    tick.enter_join()?;
                    tick.join.as_ref().and(tick.observer.clone())
                };
                if let Some(observe) = observer {
                    observe(DeviceEvent::CpuJoin);
                }
            }
            return self.0.execute(node, resource, state);
        }
        if family == "data" {
            let owner = {
                let tick = lock()?;
                let owner = tick.steps.iter().find(|(_, s)| s.output == node.name);
                if owner.is_some_and(|(_, s)| s.phase != Phase::Completed) {
                    return Err("Data output before device completion".into());
                }
                owner.map(|(name, _)| name.clone())
            };
            let result = self.0.execute(node, resource, state)?;
            if let Some(owner) = owner {
                let observer = {
                    let mut tick = lock()?;
                    tick.commit(&owner)?;
                    tick.observer.clone()
                };
                if let Some(observe) = observer {
                    observe(DeviceEvent::DataCommitted(&owner));
                }
            }
            return Ok(result);
        }
        if self.2 {
            return Err("asynchronous device requires worker dispatch".into());
        }
        lock()?.submit(family)?;
        let result = self.0.execute(node, resource, state)?;
        lock()?.complete(family)?;
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair(independent: bool) -> Tick {
        let mut steps = BTreeMap::new();
        for name in ["left", "right"] {
            steps.insert(
                name.to_string(),
                Step {
                    timestamp: name.into(),
                    output: format!("out.{name}"),
                    parents: if independent || name == "left" {
                        BTreeSet::new()
                    } else {
                        BTreeSet::from(["left".into()])
                    },
                    phase: Phase::Ready,
                },
            );
        }
        Tick {
            steps,
            join: independent.then(|| "cpu.join.result".into()),
            joined: false,
            events: vec![],
            observer: None,
        }
    }

    #[test]
    fn completion_without_publication_cannot_release_the_consumer() {
        let mut tick = pair(false);
        assert!(tick.submit("right").is_err());
        tick.submit("left").unwrap();
        assert!(tick.submit("left").is_err());
        tick.complete("left").unwrap();
        assert!(tick.submit("right").is_err());
        assert!(tick.finish().is_err());
        tick.commit("left").unwrap();
        tick.submit("right").unwrap();
        assert!(tick.finish().is_err());
    }

    #[test]
    fn both_branches_can_be_in_flight_but_neither_alone_unlocks_the_join() {
        let mut tick = pair(true);
        for (a, b) in [("right", "left"), ("left", "right")] {
            tick.submit("left").unwrap();
            tick.submit("right").unwrap();
            assert!(tick.commit(a).is_err());
            tick.complete(a).unwrap();
            tick.commit(a).unwrap();
            assert!(tick.enter_join().is_err());
            assert!(tick.commit(a).is_err());
            tick.complete(b).unwrap();
            assert!(tick.enter_join().is_err());
            tick.commit(b).unwrap();
            assert!(tick.finish().is_err());
            tick.enter_join().unwrap();
            assert!(tick.enter_join().is_err());
            let trace = tick.finish().unwrap();
            assert_eq!(trace.len(), 7);
            assert_eq!(trace[2], format!("{a}.complete"));
            assert_eq!(trace[5], format!("{b}.data_commit"));
            assert_eq!(trace[6], "cpu.join.result");
        }
    }
}
