//! Strict packet draw. Immutable pass facts are folded; the
//! received SSA binding and draw counts are consumed at the executed site.
use super::{function::FunctionAdmission, packet_receipt, packet_uniform::DESCRIPTOR};
use crate::{
    emit_utils::{fresh_block, fresh_global, fresh_reg, llvm_c_string_bytes},
    types::{LlvmLoweringState, LlvmValueRef},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
};
use yir_core::{Edge, EdgeKind, Node, YirModule};

type Nodes<'a> = BTreeMap<&'a str, &'a Node>;
pub(super) fn is_site(n: &Node) -> bool {
    n.op.module == "shader"
        && (packet_receipt::projection(&n.op.instruction)
            || matches!(
                n.op.instruction.as_str(),
                "begin_pass"
                    | "bind_set"
                    | "draw_instanced"
                    | "observe"
                    | "storage_binding"
                    | "value"
            ))
}

type Bindings<'a> = (&'a Node, Option<(&'a Node, u32)>);

fn invalid_binding(n: &Node) -> String {
    format!(
        "native packet draw requires a single uniform bound to the same received window: {}",
        n.name
    )
}

fn set_bindings<'a>(set: &Node, nodes: &Nodes<'a>) -> Result<Bindings<'a>, String> {
    let invalid = || invalid_binding(set);
    let (_, args) = set.op.args.split_first().ok_or_else(invalid)?;
    let mut uniform = None;
    let mut storage = None;
    for id in args {
        let b = *nodes.get(id.as_str()).ok_or_else(invalid)?;
        if b.resource != set.resource {
            return Err(invalid());
        }
        match b.op.full_name().as_str() {
            "shader.uniform_binding" if uniform.is_none() => uniform = Some(b),
            "shader.storage_binding" if storage.is_none() => storage = Some(b),
            _ => return Err(invalid()),
        }
    }
    let u = uniform.ok_or_else(invalid)?;
    let (u_slot, _) = super::packet_uniform::operands(u)?;
    let storage = if let Some(b) = storage {
        let [slot, _] = b.op.args.as_slice() else {
            return Err(invalid());
        };
        let slot = super::packet_uniform::binding_slot("storage", slot)?;
        if slot == u_slot {
            return Err(format!(
                "native packet uniform and storage bindings overlap at slot {slot}. Choose distinct slots in 0..=30"
            ));
        }
        Some((b, slot))
    } else {
        None
    };
    Ok((u, storage))
}

pub(super) fn matching_bindings<'a>(
    draw: &Node,
    nodes: &Nodes<'a>,
) -> Result<Bindings<'a>, String> {
    let invalid = || invalid_binding(draw);
    let [pass, window, _, _, set] = draw.op.args.as_slice() else {
        return Err(invalid());
    };
    let pass = nodes.get(pass.as_str()).ok_or_else(invalid)?;
    let set = nodes.get(set.as_str()).ok_or_else(invalid)?;
    let pipe = set.op.args.first().ok_or_else(invalid)?;
    let (binding, storage) = set_bindings(set, nodes)?;
    (pass.op.full_name() == "shader.begin_pass"
        && pass.op.args.get(1) == Some(pipe)
        && set.op.full_name() == "shader.bind_set"
        && super::packet_uniform::is_binding(binding)
        && binding.op.args.get(1) == Some(window)
        && [*pass, *set, binding]
            .iter()
            .all(|p| p.resource == draw.resource))
    .then_some((binding, storage))
    .ok_or_else(invalid)
}

fn extent(pass: &Node, nodes: &Nodes<'_>) -> Result<(u32, u32), String> {
    let [target, pipeline, view, shader] = pass.op.args.as_slice() else {
        return Err("native packet draw requires an explicit inline pass".into());
    };
    let args = |id: &str, op: &str| {
        nodes
            .get(id)
            .filter(|n| n.op.full_name() == op && n.resource == pass.resource)
            .map(|n| n.op.args.as_slice())
            .ok_or_else(|| format!("native packet pass requires {op}"))
    };
    let ([format, w, h], [vw, vh], [model, topology], [entry, _]) = (
        args(target, "shader.target")?,
        args(view, "shader.viewport")?,
        args(pipeline, "shader.pipeline")?,
        args(shader, "shader.inline_wgsl")?,
    ) else {
        return Err("invalid native packet pass literals".into());
    };
    if format != "rgba8_unorm" || topology != "triangle_strip" || model != entry {
        return Err("unsupported native packet pass format, topology or entry".into());
    }
    let dim = |s: &str| {
        s.parse::<u32>()
            .ok()
            .filter(|n| *n > 0)
            .ok_or("native packet pass requires positive fixed dimensions")
    };
    Ok((dim(w)?.min(dim(vw)?), dim(h)?.min(dim(vh)?)))
}

pub(super) fn check<'a>(
    n: &Node,
    a: &FunctionAdmission<'_>,
    body: &BTreeSet<&str>,
    owned: &BTreeSet<&str>,
    incoming: impl Iterator<Item = &'a Edge> + Clone,
    outgoing: impl Iterator<Item = &'a Edge>,
    retained: &mut BTreeSet<String>,
) -> Result<(), String> {
    let op = n.op.instruction.as_str();
    match op {
        "begin_pass" => {
            extent(n, &a.nodes)?;
        }
        "bind_set" if n.op.args.iter().skip(1).all(|b| body.contains(b.as_str())) => {
            set_bindings(n, &a.nodes)?;
        }
        "storage_binding"
            if n.op.args.len() == 2
                && body.contains(n.op.args[1].as_str())
                && incoming
                    .clone()
                    .any(|e| e.kind == EdgeKind::CrossDomainExchange && e.from == n.op.args[1]) => {
        }
        "draw_instanced" => {
            matching_bindings(n, &a.nodes)?;
        }
        op if op == "observe" || op == "value" || packet_receipt::projection(op) => {
            if !packet_receipt::admits(n, &a.nodes, body)
                || !incoming
                    .clone()
                    .any(|e| e.kind == EdgeKind::Dep && n.op.args.first() == Some(&e.from))
            {
                return Err(format!("native shader.{op} requires a local frame receipt and its producer dependency: {}", n.name));
            }
        }
        _ => return Err(invalid_binding(n)),
    }
    for e in incoming {
        if body.contains(e.from.as_str()) {
            continue;
        }
        let p = a.nodes[e.from.as_str()];
        let lane = a.module.node_lanes.get(&p.name).map(String::as_str);
        let profile_operand = e.kind == EdgeKind::Dep
            && lane == Some("profile_setup")
            && p.resource == n.resource
            && match op {
                "begin_pass" => n.op.args.contains(&p.name),
                "bind_set" => {
                    n.op.args.first() == Some(&p.name) && p.op.full_name() == "shader.pipeline"
                }
                _ => false,
            };
        let pass_annotation = e.kind == EdgeKind::CrossDomainExchange
            && p.op.args.len() == 1
            && ((lane == Some("profile")
                && p.op.full_name() == "cpu.const_i64"
                && p.name.starts_with("project_profile_shader_")
                && ((op == "begin_pass" && p.name.ends_with("_pass_kind"))
                    || (op == "draw_instanced" && p.name.ends_with("_packet_field_count")))
                && p.op.args[0].parse::<i64>().is_ok())
                || (op == "begin_pass"
                    && lane == Some("contract")
                    && p.op.full_name() == "cpu.text"
                    && p.name.starts_with("doc_contract_")
                    && p.name.contains("pass_kind")));
        if !(profile_operand || pass_annotation)
            || owned.contains(p.name.as_str())
            || a.incoming.contains_key(p.name.as_str())
        {
            return Err(format!(
                "native packet {} rejects external {} from `{}`",
                op,
                e.kind.as_str(),
                p.name
            ));
        }
        retained.insert(p.name.clone());
    }
    for e in outgoing {
        let dst = a.nodes[e.to.as_str()];
        let reads = matches!(e.kind, EdgeKind::Dep | EdgeKind::CrossDomainExchange);
        let consumer = match op {
            "storage_binding" => {
                dst.op.full_name() == "shader.bind_set"
                    && e.kind == EdgeKind::Dep
                    && dst.op.args.iter().skip(1).any(|id| id == &n.name)
            }
            "begin_pass" | "bind_set" => {
                dst.op.full_name() == "shader.draw_instanced"
                    && dst.op.args.get(if op == "begin_pass" { 0 } else { 4 }) == Some(&n.name)
            }
            "draw_instanced" => {
                dst.op.full_name() == "shader.observe" && dst.op.args.first() == Some(&n.name)
            }
            "observe" => {
                dst.op.module == "shader"
                    && (packet_receipt::projection(&dst.op.instruction)
                        || super::frame_downlink::payload(dst))
                    && dst.op.args.first() == Some(&n.name)
            }
            "value" => {
                dst.op.full_name() == "data.immutable_window"
                    && dst.op.args.first() == Some(&n.name)
                    && e.kind == EdgeKind::CrossDomainExchange
            }
            _ => dst.op.module == "cpu" && e.kind == EdgeKind::CrossDomainExchange,
        };
        if !body.contains(e.to.as_str()) || (reads && !consumer) {
            return Err(format!(
                "native packet {op} cannot export a value to {}",
                dst.op.full_name()
            ));
        }
    }
    Ok(())
}

fn site_symbol(name: &str) -> String {
    format!(
        "@nuis_strict_draw_id_{}",
        name.bytes().map(|b| format!("{b:02x}")).collect::<String>()
    )
}
pub(super) fn append_sites(module: &YirModule, ir: &mut String) -> Result<bool, String> {
    if module
        .nodes
        .iter()
        .any(|n| n.op.full_name() == "shader.begin_pass")
    {
        ir.push_str("\ndeclare i32 @nuis_native_packet_pass_v1(ptr, i64)\n");
    }
    let draws = module
        .nodes
        .iter()
        .filter(|n| n.op.full_name() == "shader.draw_instanced");
    if draws.clone().next().is_none() {
        return Ok(false);
    }
    let (sites, projector) = yir_domain_shader::packet_projection::strict_projector(module)
        .ok_or("missing strict packet projector")?;
    for n in draws {
        let site = sites
            .get(&n.name)
            .ok_or("strict draw has no verified packet projection")?;
        writeln!(
            ir,
            "{} = private constant i32 {}",
            site_symbol(&n.name),
            site.ordinal
        )
        .unwrap();
    }
    ir.push_str(&projector);
    if module.nodes.iter().any(super::frame_downlink::payload) {
        ir.push_str("\ndeclare i32 @nuis_native_frame_step_v1(ptr, i64, i64)\n");
        if module.nodes.iter().any(|n| {
            yir_core::native_scalar_session::FramePresentation::parse(n)
                .is_some_and(|p| p.guard.is_some())
        }) {
            ir.push_str("declare i32 @nuis_native_frame_choose_v1(ptr, i64, i64, i32)\n");
        }
    }
    if module
        .nodes
        .iter()
        .any(|n| n.op.full_name() == "shader.storage_binding")
    {
        ir.push_str(super::packet_storage::HELPERS);
    }
    ir.push_str(
        "\ndeclare i32 @nuis_native_packet_draw_v2(ptr, i64, i32, ptr, i64, i64, i64, i64, ptr)\ndeclare void @nuis_native_draw_terminate_v1(i32) noreturn\n",
    );
    Ok(true)
}

pub(super) fn lower(
    n: &Node,
    nodes: &Nodes<'_>,
    bindings: &BTreeMap<String, String>,
    storage: &super::packet_storage::Locals,
    receipts: &mut packet_receipt::Receipts,
    s: &mut LlvmLoweringState,
) -> Result<(), String> {
    if n.op.instruction == "observe" || packet_receipt::projection(&n.op.instruction) {
        return receipts.lower(n, s);
    }
    if n.op.instruction == "bind_set" || n.op.instruction == "storage_binding" {
        return Ok(());
    }
    if n.name.len() > yir_core::native_scalar_session::MAX_PIPE_SITE_BYTES {
        return Err("native draw site name exceeds its bound".into());
    }
    let site = fresh_global(&mut s.next_global);
    let (bytes, len) = llvm_c_string_bytes(&n.name);
    s.globals.push(format!(
        "{site} = private unnamed_addr constant [{len} x i8] c\"{bytes}\""
    ));
    if n.op.instruction == "begin_pass" {
        let status = fresh_reg(&mut s.next_reg);
        let ok = fresh_reg(&mut s.next_reg);
        let fail = fresh_block(&mut s.next_block, "pass.fail");
        let done = fresh_block(&mut s.next_block, "pass.done");
        s.body.extend([
            format!(
                "  {status} = call i32 @nuis_native_packet_pass_v1(ptr {site}, i64 {})",
                n.name.len()
            ),
            format!("  {ok} = icmp eq i32 {status}, 0"),
            format!("  br i1 {ok}, label %{done}, label %{fail}"),
            format!("{fail}:"),
            "  call void @llvm.trap()".into(),
            "  unreachable".into(),
            format!("{done}:"),
        ]);
        return Ok(());
    }
    let (binding, storage_binding) = matching_bindings(n, nodes)?;
    let descriptor = bindings
        .get(&binding.name)
        .ok_or("native draw binding was not materialized")?;
    let (w, h) = extent(nodes[n.op.args[0].as_str()], nodes)?;
    let count = |id: &str| match s.registers.get(id) {
        Some(LlvmValueRef::I64(v)) => Ok(v.clone()),
        _ => id
            .parse::<i64>()
            .map(|v| v.to_string())
            .map_err(|_| "native draw requires i64 counts"),
    };
    let (v, i) = (count(&n.op.args[2])?, count(&n.op.args[3])?);
    let mut reg = || fresh_reg(&mut s.next_reg);
    let (slot, width, words, buf, out, id, status, ok) =
        (reg(), reg(), reg(), reg(), reg(), reg(), reg(), reg());
    let dispatch = fresh_block(&mut s.next_block, "draw.submit");
    let terminal = fresh_block(&mut s.next_block, "draw.terminal");
    let fail = fresh_block(&mut s.next_block, "draw.fail");
    let done = fresh_block(&mut s.next_block, "draw.done");
    let (slots, sent, success, receipt) = (reg(), reg(), reg(), reg());
    let base=format!("ptr {site}, i64 {}, i32 {slot}, ptr {out}, i64 {w}, i64 {h}, i64 {v}, i64 {i}, ptr {slots}",n.name.len());
    let call = if let Some((b, slot)) = storage_binding {
        let (snapshot, count) = storage.snapshot(b)?;
        format!("@nuis_native_packet_draw_v3({base}, i32 {slot}, ptr {snapshot}, i64 {count})")
    } else {
        format!("@nuis_native_packet_draw_v2({base})")
    };
    s.body.extend([
        format!("  {slot} = extractvalue {DESCRIPTOR} {descriptor}, 0"),
        format!("  {width} = extractvalue {DESCRIPTOR} {descriptor}, 1"),
        format!("  {words} = extractvalue {DESCRIPTOR} {descriptor}, 2"),
        format!("  {buf} = alloca [4 x i64], align 8"),
        format!("  store [4 x i64] {words}, ptr {buf}, align 8"),
        format!("  {out} = alloca [4 x float], align 4"),
        format!("  {id} = load i32, ptr {}",site_symbol(&n.name)),
        format!("  {status} = call i32 @nuis_packet_projection_v1(i32 {id}, i32 {slot}, i32 {width}, ptr {buf}, ptr {out})"),
        format!("  {ok} = icmp eq i32 {status}, 0"),
        format!("  br i1 {ok}, label %{dispatch}, label %{fail}"),format!("{dispatch}:"),
        format!("  {slots} = alloca [3 x i64], align 8"),
        format!("  {sent} = call i32 {call}"),
        format!("  {success} = icmp eq i32 {sent}, 0"), format!("  br i1 {success}, label %{done}, label %{terminal}"),
        format!("{terminal}:"),format!("  call void @nuis_native_draw_terminate_v1(i32 {sent})"), "  unreachable".into(),
        format!("{fail}:"),"  call void @llvm.trap()".into(),"  unreachable".into(),format!("{done}:"),
        format!("  {receipt} = load [3 x i64], ptr {slots}, align 8")
    ]);
    receipts.bind(n, receipt);
    Ok(())
}
