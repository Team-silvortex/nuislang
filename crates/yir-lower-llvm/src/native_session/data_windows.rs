//! Function-local, one-element Data windows over inline value packets.
//! Verification of the original graph precedes this check. In particular the
//! verifier requires the correct dep/xfer edge for every semantic operand.
use super::{function::FunctionAdmission, packet_draw, packet_uniform};
use crate::types::{LlvmLoweringState, LlvmValueRef, StructLlvmValueRef};
use std::collections::{BTreeMap, BTreeSet};
use yir_core::native_scalar_session::FramePresentation;
use yir_core::{Edge, EdgeKind, Node, YirModule};

pub(crate) fn is_site(node: &Node) -> bool {
    packet_uniform::is_binding(node)
        || packet_draw::is_site(node)
        || node.op.module == "data"
            && matches!(
                node.op.instruction.as_str(),
                "immutable_window" | "read_window" | "output_pipe" | "input_pipe"
            )
}

pub(super) struct Edges<'a> {
    incoming: BTreeMap<&'a str, Vec<&'a Edge>>,
    outgoing: BTreeMap<&'a str, Vec<&'a Edge>>,
    owned: BTreeSet<&'a str>,
}

impl<'a> Edges<'a> {
    pub fn new(module: &'a YirModule, nodes: &BTreeMap<&str, &Node>) -> Self {
        let mut this = Self {
            incoming: BTreeMap::new(),
            outgoing: BTreeMap::new(),
            owned: BTreeSet::new(),
        };
        if !module.nodes.iter().any(is_site) {
            return this;
        }
        for f in &module.functions {
            this.owned.extend(f.body_nodes.iter().map(String::as_str));
        }
        for e in &module.edges {
            if is_site(nodes[e.to.as_str()]) {
                this.incoming.entry(&e.to).or_default().push(e);
            }
            if is_site(nodes[e.from.as_str()]) {
                this.outgoing.entry(&e.from).or_default().push(e);
            }
        }
        this
    }

    pub fn check(
        &self,
        a: &FunctionAdmission<'_>,
        n: &Node,
        body: &BTreeSet<&str>,
        retained: &mut BTreeSet<String>,
    ) -> Result<(), String> {
        let binding = packet_uniform::is_binding(n);
        let prefix = if n.op.module == "shader" {
            "scheduler_contract_shader_"
        } else {
            "scheduler_contract_data_"
        };
        let incoming = self
            .incoming
            .get(n.name.as_str())
            .into_iter()
            .flatten()
            .copied();
        let is_contract = |e: &&Edge| {
            let p = a.nodes[e.from.as_str()];
            e.kind == EdgeKind::Dep
                && p.op.full_name() == "cpu.text"
                && p.op.args.len() == 1
                && p.name.starts_with(prefix)
                && p.name.ends_with("_type")
                && a.module
                    .node_lanes
                    .get(&p.name)
                    .is_some_and(|l| l == "contract")
                && !self.owned.contains(p.name.as_str())
                && !a.incoming.contains_key(p.name.as_str())
        };
        retained.extend(incoming.clone().filter(is_contract).map(|e| e.from.clone()));
        let incoming = incoming.filter(|e| !is_contract(e));
        if packet_draw::is_site(n) {
            return packet_draw::check(
                n,
                a,
                body,
                &self.owned,
                incoming,
                self.outgoing
                    .get(n.name.as_str())
                    .into_iter()
                    .flatten()
                    .copied(),
                retained,
            );
        }
        if binding {
            return packet_uniform::check(
                n,
                a,
                body,
                incoming,
                self.outgoing
                    .get(n.name.as_str())
                    .into_iter()
                    .flatten()
                    .copied(),
            );
        }
        let op = n.op.instruction.as_str();
        let capture = op == "immutable_window";
        let (base, bounds): (&str, &[usize]) = match n.op.args.as_slice() {
            [b, _, _] if capture => (b, &[0, 1]),
            [b, _] if !capture => (b, &[0]),
            [b] if matches!(op, "output_pipe" | "input_pipe") => (b, &[]),
            _ => return Err("invalid native inline Data window operands".into()),
        };
        let producer = a.nodes[base];
        let local_source = match op {
            "immutable_window" => {
                producer.op.full_name() == "cpu.struct" || super::frame_downlink::payload(producer)
            }
            "output_pipe" => producer.op.full_name() == "data.immutable_window",
            "input_pipe" => producer.op.full_name() == "data.output_pipe",
            "read_window" => {
                matches!(
                    producer.op.instruction.as_str(),
                    "immutable_window" | "input_pipe"
                ) && producer.op.module == "data"
            }
            _ => false,
        };
        if !body.contains(base) || !local_source || (!capture && producer.resource != n.resource) {
            return Err(format!(
                "native Data {op} `{}` has incompatible local producer `{base}`",
                n.name
            ));
        }
        for (i, (arg, &expected)) in n.op.args[1..].iter().zip(bounds).enumerate() {
            let value = arg.parse::<usize>().ok().or_else(|| {
                let p = *a.nodes.get(arg.as_str())?;
                if p.op.full_name() != "cpu.const_i64" || p.op.args.len() != 1 {
                    return None;
                }
                if !body.contains(arg.as_str())
                    && !(arg.starts_with("project_profile_data_")
                        && a.module.node_lanes.get(arg).is_some_and(|l| l == "profile")
                        && !self.owned.contains(arg.as_str())
                        && !a.incoming.contains_key(arg.as_str()))
                {
                    return None;
                }
                p.op.args[0].parse::<i64>().ok()?.try_into().ok()
            });
            if value != Some(expected) {
                let label = if !capture {
                    "index"
                } else if i == 0 {
                    "offset"
                } else {
                    "length"
                };
                return Err(format!("native inline Data window `{}` requires constant {label} {expected}, got `{arg}`", n.name));
            }
        }
        for e in incoming {
            if body.contains(e.from.as_str()) {
                continue;
            }
            let p = a.nodes[e.from.as_str()];
            let bound = e.kind == EdgeKind::CrossDomainExchange
                && p.name.parse::<usize>().is_err()
                && n.op.args[1..].contains(&p.name);
            if !bound {
                return Err(format!(
                    "native inline Data window `{}` rejects external {} from `{}`",
                    n.name,
                    e.kind.as_str(),
                    p.name
                ));
            }
            retained.insert(p.name.clone());
        }
        let outgoing = self
            .outgoing
            .get(n.name.as_str())
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let mut receiver = None;
        for e in outgoing {
            let dst = a.nodes[e.to.as_str()];
            let reads = matches!(e.kind, EdgeKind::Dep | EdgeKind::CrossDomainExchange);
            let consumes = dst.resource == n.resource
                && dst.op.module == "data"
                && dst.op.args.first() == Some(&n.name);
            let valid = match op {
                "immutable_window" => {
                    consumes && matches!(dst.op.instruction.as_str(), "read_window" | "output_pipe")
                }
                "output_pipe" => consumes && dst.op.instruction == "input_pipe",
                "input_pipe"
                    if e.kind == EdgeKind::CrossDomainExchange
                        && dst.op.full_name() == "shader.draw_instanced"
                        && dst.op.args.get(1) == Some(&n.name) =>
                {
                    // This may be the first visit to the draw. Preserve its binding diagnostic.
                    packet_draw::matching_bindings(dst, &a.nodes)?;
                    true
                }
                "input_pipe" => {
                    (consumes && dst.op.instruction == "read_window")
                        || (e.kind == EdgeKind::CrossDomainExchange
                            && FramePresentation::parse(dst).is_some_and(|p| p.input == n.name))
                        || (e.kind == EdgeKind::CrossDomainExchange
                            && packet_uniform::is_binding(dst)
                            && dst.op.args.get(1) == Some(&n.name))
                }
                _ => true, // read_window has produced an ordinary packet.
            };
            if !body.contains(e.to.as_str()) || (reads && !valid) {
                return Err(format!(
                    "native Data {op} `{}` cannot hand off to {} `{}`",
                    n.name,
                    dst.op.full_name(),
                    dst.name
                ));
            }
            if op == "output_pipe" && reads && receiver.replace(&e.to).is_some() {
                return Err("native Data output_pipe requires a single receiver".into());
            }
        }
        if op == "output_pipe"
            && !receiver.is_some_and(|r| {
                outgoing
                    .iter()
                    .any(|e| e.kind == EdgeKind::Effect && &e.to == r)
            })
        {
            return Err(
                "native Data pipe pair requires one receiver and its explicit effect edge".into(),
            );
        }
        Ok(())
    }
}

/// Keep the opaque window out of the CPU register map. Its backing consists
/// solely of immutable SSA words, not addresses or independently owned values.
#[derive(Default)]
pub(crate) struct LocalHandles {
    windows: BTreeMap<String, StructLlvmValueRef>,
    pipes: BTreeMap<String, StructLlvmValueRef>,
    uniforms: BTreeMap<String, String>,
    receipts: super::packet_receipt::Receipts,
    storage: super::packet_storage::Locals,
    frames: BTreeMap<String, String>,
}

pub(crate) fn lower(
    n: &Node,
    nodes: &BTreeMap<&str, &Node>,
    handles: &mut LocalHandles,
    state: &mut LlvmLoweringState,
) -> Result<bool, String> {
    if n.op.module == "cpu"
        && matches!(
            n.op.instruction.as_str(),
            "buffer_len" | "load_at" | "store_at"
        )
        && n.op
            .args
            .first()
            .and_then(|p| nodes.get(p.as_str()))
            .is_some_and(|p| p.op.full_name() == "cpu.param_buffer_ref")
    {
        if !n.op.args[1..]
            .iter()
            .all(|id| matches!(state.registers.get(id), Some(LlvmValueRef::I64(_))))
        {
            return Err("strict borrowed Buffer indexing requires i64 words".into());
        }
        return Ok(false); // Reuse the checked (pointer, length) CPU memory lowering.
    }
    if super::packet_storage::memory(n) {
        handles.storage.lower(n, nodes, state)?;
        return Ok(true);
    }
    if !handles.pipes.is_empty()
        && n.op.module == "cpu"
        && (n.op.instruction == "guard_return" || n.op.instruction.starts_with("return_"))
    {
        return Err("native Data pipe handoff cannot straddle a callback or helper return".into());
    }
    if super::frame_downlink::payload(n) {
        let token = handles.receipts.frame_token(n, state)?;
        handles.frames.insert(n.name.clone(), token);
        return Ok(true);
    }
    let presentation = FramePresentation::parse(n);
    if presentation.is_some()
        || (n.op.module == "data"
            && matches!(
                n.op.instruction.as_str(),
                "immutable_window" | "output_pipe" | "input_pipe"
            ))
    {
        let input = presentation
            .as_ref()
            .map(|p| p.input)
            .or_else(|| n.op.args.first().map(String::as_str));
        if let Some(token) = input.and_then(|p| handles.frames.remove(p)) {
            if n.op.instruction != "immutable_window" {
                super::frame_downlink::emit(n, &token, state)?
            }
            if presentation.is_none() {
                handles.frames.insert(n.name.clone(), token);
            }
            return Ok(true);
        } else if presentation.is_some() {
            return Err("native presentation has no received frame".into());
        }
    }
    if !is_site(n) {
        return Ok(false);
    }
    let base = &n.op.args[0];
    if packet_draw::is_site(n) {
        if n.op.instruction == "draw_instanced" {
            let packet = handles
                .windows
                .get(&n.op.args[1])
                .ok_or("native draw has no received packet")?;
            for field in ["color", "speed"] {
                if !packet
                    .fields
                    .iter()
                    .any(|(name, _)| name == field || name == &format!("slider_{field}"))
                {
                    return Err(format!("native draw packet requires field `{field}`"));
                }
            }
        }
        packet_draw::lower(
            n,
            nodes,
            &handles.uniforms,
            &handles.storage,
            &mut handles.receipts,
            state,
        )?;
    } else if packet_uniform::is_binding(n) {
        let (slot, source) = packet_uniform::operands(n)?;
        let packet = handles
            .windows
            .get(source)
            .ok_or("native packet binding has no received window")?;
        let value =
            packet_uniform::materialize(slot, packet, &mut state.body, &mut state.next_reg)?;
        handles.uniforms.insert(n.name.clone(), value);
    } else if n.op.instruction == "immutable_window" {
        let Some(LlvmValueRef::Struct(packet)) = state.registers.get(base) else {
            return Err(format!(
                "native Data window packet `{base}` did not materialize"
            ));
        };
        let mut names = BTreeSet::new();
        if !(1..=super::MAX_SCALAR_SLOTS).contains(&packet.fields.len())
            || !packet.fields.iter().all(|(name, value)| {
                !name.is_empty() && names.insert(name) && matches!(value, LlvmValueRef::I64(_))
            })
        {
            return Err(
                "native Data window requires a bounded flat packet of distinct i64 fields".into(),
            );
        }
        handles.windows.insert(n.name.clone(), packet.clone());
    } else if n.op.instruction == "output_pipe" {
        let packet = handles
            .windows
            .get(base)
            .ok_or("native Data output has no bound window")?;
        super::pipe_events::emit(n, packet, state)?;
        handles.pipes.insert(n.name.clone(), packet.clone());
    } else if n.op.instruction == "input_pipe" {
        let packet = handles
            .pipes
            .remove(base)
            .ok_or("native Data input has no unconsumed output")?;
        super::pipe_events::emit(n, &packet, state)?;
        handles.windows.insert(n.name.clone(), packet);
    } else {
        let snapshot = handles.windows.get(base).ok_or_else(|| {
            format!("native Data window `{base}` was not bound in this invocation")
        })?;
        state
            .registers
            .insert(n.name.clone(), LlvmValueRef::Struct(snapshot.clone()));
    }
    Ok(true)
}
