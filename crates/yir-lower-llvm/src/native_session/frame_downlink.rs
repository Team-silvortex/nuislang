use super::function::FunctionAdmission;
use crate::{
    emit_utils::{fresh_block, fresh_global, fresh_reg, llvm_c_string_bytes},
    types::{LlvmLoweringState, LlvmValueRef},
};
use std::collections::{BTreeMap, BTreeSet};
use yir_core::{
    native_scalar_session::{FrameDownlink, FramePresentation, MAX_PIPE_SITE_BYTES},
    EdgeKind, Node,
};

pub(super) fn validate(
    a: &FunctionAdmission<'_>,
    body: &BTreeSet<&str>,
    owns_frame: bool,
) -> Result<(), String> {
    let sites = || body.iter().map(|id| a.nodes[id]);
    if !sites().any(|n| payload(n) || present(n)) {
        return Ok(());
    }
    let error = "strict frame payload requires one function-local draw-to-presentation downlink";
    let mut sinks = sites().filter(|n| present(n));
    let route = sinks
        .next()
        .and_then(|p| FrameDownlink::from_present(p, &a.nodes))
        .ok_or(error)?;
    if !owns_frame
        || sinks.next().is_some()
        || sites().filter(|n| payload(n)).count() != 1
        || ![
            route.draw,
            route.observe,
            route.value,
            route.window,
            route.output,
            route.input,
            route.present,
        ]
        .iter()
        .all(|n| body.contains(n.name.as_str()))
    {
        return Err(error.into());
    }
    let successors: BTreeMap<_, _> = [
        (route.value, route.window),
        (route.window, route.output),
        (route.output, route.input),
        (route.input, route.present),
    ]
    .map(|(n, s)| (n.name.as_str(), s.name.as_str()))
    .into();
    let mut after = BTreeMap::<_, Vec<_>>::new();
    let mut effects = BTreeMap::<_, Vec<_>>::new();
    let guard = FramePresentation::parse(route.present).and_then(|p| p.guard);
    let mut local_guard = guard.is_none();
    for e in &a.module.edges {
        local_guard |= guard.is_some_and(|(cond, _)| {
            e.from == cond
                && e.to == route.present.name
                && e.kind == EdgeKind::Dep
                && body.contains(cond)
        });
        if body.contains(e.from.as_str()) && body.contains(e.to.as_str()) {
            after
                .entry(e.from.as_str())
                .or_default()
                .push(e.to.as_str());
            if e.kind == EdgeKind::Effect {
                effects
                    .entry(e.from.as_str())
                    .or_default()
                    .push(e.to.as_str());
            }
        }
        if let Some(dst) = successors.get(e.from.as_str()) {
            if !body.contains(e.to.as_str())
                || (matches!(e.kind, EdgeKind::Dep | EdgeKind::CrossDomainExchange)
                    && dst != &e.to.as_str())
            {
                return Err("strict frame payload cannot escape or fan out".into());
            }
        }
        if (e.to == route.present.name && !body.contains(e.from.as_str()))
            || (e.from == route.present.name
                && (!body.contains(e.to.as_str())
                    || matches!(e.kind, EdgeKind::Dep | EdgeKind::CrossDomainExchange)))
        {
            return Err(error.into());
        }
    }
    // Committing a transaction may sit between receive and presentation. A
    // value dependency alone is not evidence of that effect order.
    if !reachable(&effects, body, &route.input.name).contains(route.present.name.as_str()) {
        return Err("native frame presentation needs an ordered input_pipe".into());
    }
    if !local_guard {
        return Err("native frame presentation needs a local boolean dependency".into());
    }
    // Two bounded walks, regardless of the number of early-return guards.
    fn reachable<'a>(
        graph: &BTreeMap<&str, Vec<&'a str>>,
        body: &BTreeSet<&str>,
        root: &str,
    ) -> BTreeSet<&'a str> {
        let mut seen = BTreeSet::new();
        let mut queue = graph.get(root).cloned().unwrap_or_default();
        while let Some(p) = queue.pop() {
            if body.contains(p) && seen.insert(p) {
                queue.extend(graph.get(p).into_iter().flatten().copied())
            }
        }
        seen
    }
    let settled = reachable(&after, body, &route.present.name);
    let before = reachable(&a.incoming, body, &route.draw.name);
    for node in sites() {
        if node.op.instruction == "return_owned_struct" && !settled.contains(node.name.as_str()) {
            return Err("strict callback return must follow frame presentation".into());
        }
        if node.op.instruction == "guard_return"
            && !before.contains(node.name.as_str())
            && !settled.contains(node.name.as_str())
        {
            return Err("strict frame downlink cannot straddle an early return".into());
        }
    }
    Ok(())
}
pub fn payload(n: &Node) -> bool {
    n.op.module == "shader" && n.op.instruction == "value"
}
pub fn present(n: &Node) -> bool {
    FramePresentation::parse(n).is_some()
}

/// The ABI carries a completion token and, for a conditional sink, one decision.
/// CPU state never contains a pixel pointer.
pub(super) fn emit(n: &Node, token: &str, s: &mut LlvmLoweringState) -> Result<(), String> {
    if n.name.len() > MAX_PIPE_SITE_BYTES {
        return Err("strict frame site exceeds name bound".into());
    }
    let site = fresh_global(&mut s.next_global);
    let (bytes, len) = llvm_c_string_bytes(&n.name);
    s.globals.push(format!(
        "{site} = private unnamed_addr constant [{len} x i8] c\"{bytes}\""
    ));
    let done = fresh_block(&mut s.next_block, "frame.done");
    let fail = fresh_block(&mut s.next_block, "frame.fail");
    let args = format!("ptr {site}, i64 {}, i64 {token}", n.name.len());
    let call = if let Some((cond, when)) = FramePresentation::parse(n).and_then(|p| p.guard) {
        let Some(LlvmValueRef::Bool { i1, .. }) = s.registers.get(cond) else {
            return Err("native frame presentation predicate must be bool".into());
        };
        let decision = fresh_reg(&mut s.next_reg);
        let (yes, no) = if when { (1, 0) } else { (0, 1) };
        s.body.push(format!(
            "  {decision} = select i1 {i1}, i32 {yes}, i32 {no}"
        ));
        format!("@nuis_native_frame_choose_v1({args}, i32 {decision})")
    } else {
        format!("@nuis_native_frame_step_v1({args})")
    };
    let status = fresh_reg(&mut s.next_reg);
    let ok = fresh_reg(&mut s.next_reg);
    s.body.extend([
        format!("  {status} = call i32 {call}"),
        format!("  {ok} = icmp eq i32 {status}, 0"),
        format!("  br i1 {ok}, label %{done}, label %{fail}"),
        format!("{fail}:"),
        "  call void @llvm.trap()".into(),
        "  unreachable".into(),
        format!("{done}:"),
    ]);
    Ok(())
}
