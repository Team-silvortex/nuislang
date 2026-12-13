//! Recover the device partial order independently from typed YIR operands.
//! Both Nsld and image admission use this contract; timestamps are labels.
use std::collections::{BTreeMap, BTreeSet};
use yir_core::{EdgeKind, Node, YirModule};

pub struct DeviceFlow {
    pub order: Vec<String>,
    pub parents: BTreeMap<String, BTreeSet<String>>,
    pub outputs: BTreeMap<String, String>,
    pub returns: BTreeSet<String>,
    pub result: String,
    /// Consumers of the CPU parameter, proven through Data edges.
    pub input_readers: BTreeSet<String>,
}

impl DeviceFlow {
    pub fn derive<'a>(
        graph: &YirModule,
        families: impl IntoIterator<Item = &'a str>,
    ) -> Result<Self, String> {
        let [entry] = graph.functions.as_slice() else {
            return Err("expected one device entry".into());
        };
        let [param] = entry.parameters.as_slice() else {
            return Err("expected one device parameter".into());
        };
        let nodes = graph
            .nodes
            .iter()
            .map(|n| (n.name.as_str(), n))
            .collect::<BTreeMap<_, _>>();
        let lookup = |key: &str| {
            nodes
                .get(key)
                .copied()
                .ok_or_else(|| format!("missing node {key}"))
        };
        let result = &entry.result.as_ref().ok_or("missing CPU result")?.node;
        let add = lookup(result)?;
        if nodes.len() != graph.nodes.len()
            || add.op.full_name() != "cpu.add"
            || add.op.args.len() != 2
            || graph
                .nodes
                .iter()
                .filter(|n| n.op.full_name() == "cpu.add")
                .count()
                != 1
        {
            return Err("expected a single CPU result addition".into());
        }
        let linked = |from: &str, to: &str, kind: EdgeKind| {
            graph
                .edges
                .iter()
                .any(|e| e.from == from && e.to == to && e.kind == kind)
        };
        // A pipe is not evidence of a handoff without all three edges.
        let producer = |input: &Node, consumer: &Node| -> Result<&Node, String> {
            let [out] = input.op.args.as_slice() else {
                return Err("invalid input pipe".into());
            };
            let out = lookup(out)?;
            let [source] = out.op.args.as_slice() else {
                return Err("invalid output pipe".into());
            };
            if input.op.full_name() != "data.input_pipe"
                || out.op.full_name() != "data.output_pipe"
                || !linked(source, &out.name, EdgeKind::CrossDomainExchange)
                || !linked(&out.name, &input.name, EdgeKind::Dep)
                || !linked(&input.name, &consumer.name, EdgeKind::CrossDomainExchange)
            {
                return Err(
                    "device handoff requires explicit output and input transfer edges".into(),
                );
            }
            lookup(source)
        };
        let mut parents = BTreeMap::new();
        let mut outputs = BTreeMap::new();
        let mut operations = BTreeMap::new();
        for family in families {
            let mut ops = graph
                .nodes
                .iter()
                .filter(|n| n.op.module == family && n.name != param.node);
            let op = ops.next().ok_or("missing device operation")?;
            if ops.next().is_some() || operations.insert(family, op).is_some() {
                return Err("expected one dispatched operation per device".into());
            }
            let mut pipes = graph.nodes.iter().filter(|n| {
                n.op.full_name() == "data.output_pipe" && n.op.args.first() == Some(&op.name)
            });
            let pipe = pipes.next().ok_or("missing device export")?;
            if pipes.next().is_some() {
                return Err("expected one output per device".into());
            }
            outputs.insert(family.to_owned(), pipe.name.clone());
        }

        let mut input_readers = BTreeSet::new();
        for (&family, op) in &operations {
            let mut waits = BTreeSet::new();
            for arg in &op.op.args {
                // Immediate operands are not node references.
                let Some(&input) = nodes.get(arg.as_str()) else {
                    continue;
                };
                if input.name == param.node && input.op.module == family {
                    continue;
                }
                let from = producer(input, op)?;
                if from.name == param.node && from.op.full_name() == "cpu.param_i64" {
                    input_readers.insert(family.to_owned());
                }
                if from.op.module == "cpu"
                    && matches!(from.op.instruction.as_str(), "const_i64" | "param_i64")
                {
                    continue;
                }
                if operations
                    .get(from.op.module.as_str())
                    .is_none_or(|op| op.name != from.name)
                {
                    return Err("unexpected device input producer".into());
                }
                waits.insert(from.op.module.clone());
            }
            parents.insert(family.to_owned(), waits);
        }

        // Stable layout order, not a dependency on the previous slot.
        let mut order = Vec::new();
        let mut pending = parents.keys().cloned().collect::<BTreeSet<_>>();
        while !pending.is_empty() {
            let next = pending
                .iter()
                .find(|name| parents[*name].is_disjoint(&pending))
                .ok_or("cyclic device transfers")?
                .clone();
            pending.remove(&next);
            order.push(next);
        }
        let mut returns = BTreeSet::new();
        for (index, arg) in add.op.args.iter().enumerate() {
            let input = lookup(arg)?;
            if index == 1 && input.op.full_name() == "cpu.const_i64" {
                continue;
            }
            let from = producer(input, add)?;
            if operations
                .get(from.op.module.as_str())
                .is_none_or(|op| op.name != from.name)
                || !returns.insert(from.op.module.clone())
            {
                return Err("CPU join requires distinct device exports".into());
            }
        }
        let mut sinks = parents.keys().cloned().collect::<BTreeSet<_>>();
        for parent in parents.values().flatten() {
            sinks.remove(parent);
        }
        if returns != sinks {
            return Err("CPU result must receive every terminal device export".into());
        }
        for edge in &graph.edges {
            if lookup(&edge.from)?.op.full_name() != "cpu.text"
                && !lookup(&edge.to)?.op.args.contains(&edge.from)
            {
                return Err("unexpected dependency outside device operands".into());
            }
        }
        Ok(Self {
            order,
            parents,
            outputs,
            returns,
            result: result.clone(),
            input_readers,
        })
    }
}
