//! A bounded, non-escaping Buffer/Bytes pair in a strict draw callback.
//! Keep both addresses private to this lowering; neither is a CPU scalar.
use super::function::FunctionAdmission;
use crate::{
    emit_utils::fresh_reg,
    types::{LlvmLoweringState, LlvmValueRef},
};
use std::collections::{BTreeMap, BTreeSet};
use yir_core::{
    native_scalar_session::MAX_PACKET_STORAGE_ELEMENTS as MAX_ELEMENTS, EdgeKind, Node, YirFunction,
};

type Nodes<'a> = BTreeMap<&'a str, &'a Node>;

pub(super) fn memory(n: &Node) -> bool {
    n.op.module == "cpu"
        && matches!(
            n.op.instruction.as_str(),
            "alloc_buffer"
                | "load_at"
                | "store_at"
                | "copy_buffer_owned"
                | "free"
                | "drop_owned_bytes"
        )
}
pub(super) fn snapshot_guard(n: &Node) -> bool {
    n.op.module == "cpu" && n.op.instruction == "guard_drop_owned_bytes_return"
}
fn literal(nodes: &Nodes<'_>, name: &str) -> Option<usize> {
    let n = nodes.get(name)?;
    let [word] = n.op.args.as_slice() else {
        return None;
    };
    (n.op.full_name() == "cpu.const_i64")
        .then(|| word.parse().ok())
        .flatten()
}

pub(super) fn region(
    a: &FunctionAdmission<'_>,
    f: &YirFunction,
    body: &BTreeSet<&str>,
) -> Result<bool, String> {
    let members = || f.body_nodes.iter().map(|id| a.nodes[id.as_str()]);
    if !members().any(|n| n.op.module == "shader" && n.op.instruction == "storage_binding") {
        return Ok(false);
    }
    let error = "strict storage requires one bounded local snapshot held through one draw";
    // This activation owns both stack slots. It must not also carry another
    // resource across its call boundary; checked synchronous reborrows stay local.
    if f.parameters
        .iter()
        .any(|p| p.ownership != yir_core::YirValueOwnership::Value)
    {
        return Err("strict storage requires value-only function parameters".into());
    }
    let one = |op: &str| {
        let mut it = members().filter(|n| n.op.full_name() == op);
        it.next().filter(|_| it.next().is_none()).ok_or(error)
    };
    let (alloc, copy, free, drop, binding, set, draw) = (
        one("cpu.alloc_buffer")?,
        one("cpu.copy_buffer_owned")?,
        one("cpu.free")?,
        one("cpu.drop_owned_bytes")?,
        one("shader.storage_binding")?,
        one("shader.bind_set")?,
        one("shader.draw_instanced")?,
    );
    let [length, _] = alloc.op.args.as_slice() else {
        return Err(error.into());
    };
    let len = literal(&a.nodes, length)
        .ok_or("strict storage requires a fixed nonnegative allocation length")?;
    if !(1..=MAX_ELEMENTS).contains(&len) {
        return Err(format!(
            "strict storage requires 1..={MAX_ELEMENTS} elements for the local Buffer and snapshot; requested {len}"
        ));
    }
    let only = |n: &Node, src: &str| n.op.args.len() == 1 && n.op.args[0] == src;
    if !only(copy, &alloc.name)
        || !only(free, &alloc.name)
        || !only(drop, &copy.name)
        || binding.op.args.len() != 2
        || binding.op.args[1] != copy.name
        || !set.op.args.iter().skip(1).any(|x| x == &binding.name)
        || draw.op.args.get(4) != Some(&set.name)
    {
        return Err(error.into());
    }
    for n in members().filter(|n| memory(n) || snapshot_guard(n)) {
        if n.resource != alloc.resource
            || !a.resources[n.resource.as_str()].kind.is_family("cpu")
            || n.op.args.iter().any(|a| !body.contains(a.as_str()))
            || a.incoming
                .get(n.name.as_str())
                .into_iter()
                .flatten()
                .any(|p| !body.contains(p))
        {
            return Err(error.into());
        }
    }
    for e in &a.module.edges {
        let src = e.from.as_str();
        if body.contains(src)
            && (memory(a.nodes[src]) || snapshot_guard(a.nodes[src]))
            && !body.contains(e.to.as_str())
        {
            return Err(
                "strict storage cannot order or export memory effects outside its callback".into(),
            );
        }
        if src != alloc.name && src != copy.name && src != binding.name {
            continue;
        }
        if !body.contains(e.to.as_str()) {
            return Err(error.into());
        }
        if !matches!(e.kind, EdgeKind::Dep | EdgeKind::CrossDomainExchange) {
            continue;
        }
        let dst = a.nodes[e.to.as_str()];
        let allowed = if src == alloc.name {
            dst == copy
                || dst == free
                || super::buffer_borrows::passes(a, dst, &alloc.name)
                || (dst.op.module == "cpu"
                    && matches!(dst.op.instruction.as_str(), "load_at" | "store_at")
                    && dst.op.args.first() == Some(&alloc.name))
        } else if src == copy.name {
            dst == drop
                || (snapshot_guard(dst) && dst.op.args.get(1) == Some(&copy.name))
                || (dst == binding && e.kind == EdgeKind::CrossDomainExchange)
        } else {
            dst == set && e.kind == EdgeKind::Dep
        };
        if !allowed {
            return Err(error.into());
        }
    }
    let before = |n: &Node| {
        let mut seen = BTreeSet::new();
        let mut pending: Vec<&str> = a.incoming.get(n.name.as_str()).cloned().unwrap_or_default();
        while let Some(id) = pending.pop() {
            if body.contains(id) && seen.insert(id) {
                pending.extend(a.incoming.get(id).into_iter().flatten().copied());
            }
        }
        seen
    };
    let (at_copy, at_free, at_drop) = (before(copy), before(free), before(drop));
    if !at_copy.contains(alloc.name.as_str())
        || !at_free.contains(copy.name.as_str())
        || !at_drop.contains(draw.name.as_str())
        || !before(draw).contains(free.name.as_str())
        || !before(one("cpu.return_owned_struct")?).contains(drop.name.as_str())
    {
        return Err(error.into());
    }
    let at_alloc = before(alloc);
    let at_binding = before(binding);
    let mut accesses = Vec::new();
    for n in members() {
        if snapshot_guard(n) {
            if n.op.args.len() != 3
                || n.op.args[1] != copy.name
                || !before(n).contains(free.name.as_str())
                || !at_binding.contains(n.name.as_str())
            {
                return Err(
                    "strict snapshot exit requires a freed Buffer and an unsubmitted snapshot"
                        .into(),
                );
            }
        } else if super::buffer_borrows::passes(a, n, &alloc.name) {
            if !at_copy.contains(n.name.as_str()) || accesses.len() >= 32 {
                return Err(
                    "strict Buffer helper must finish before the immutable snapshot".into(),
                );
            }
            accesses.push(n);
        } else if n.op.module == "cpu"
            && matches!(n.op.instruction.as_str(), "load_at" | "store_at")
        {
            let read = n.op.instruction == "load_at";
            if n.op.args.len() != (if read { 2 } else { 3 })
                || n.op.args[0] != alloc.name
                || !literal(&a.nodes, &n.op.args[1]).is_some_and(|i| i < len)
                || (read && !at_copy.contains(n.name.as_str()))
                || !at_free.contains(n.name.as_str())
                || accesses.len() >= 32
            {
                return Err(error.into());
            }
            accesses.push(n);
        }
    }
    let later_guards: Vec<_> = members()
        .filter(|n| n.op.instruction == "guard_return" && !at_alloc.contains(n.name.as_str()))
        .collect();
    if !later_guards.is_empty() {
        let mut successors = BTreeMap::<_, Vec<_>>::new();
        for e in &a.module.edges {
            if body.contains(e.from.as_str()) && body.contains(e.to.as_str()) {
                successors
                    .entry(e.from.as_str())
                    .or_default()
                    .push(e.to.as_str());
            }
        }
        let mut after_drop = BTreeSet::new();
        let mut queue = vec![drop.name.as_str()];
        while let Some(id) = queue.pop() {
            if after_drop.insert(id) {
                queue.extend(successors.get(id).into_iter().flatten().copied());
            }
        }
        if later_guards
            .iter()
            .any(|n| !after_drop.contains(n.name.as_str()))
        {
            return Err(
                "a strict storage early return must precede allocation or follow snapshot release"
                    .into(),
            );
        }
    }
    // Conflicting mutations cannot be ordered by an incidental topological tie.
    let frontiers: Vec<_> = accesses.iter().map(|n| before(n)).collect();
    for (i, n) in accesses.iter().enumerate() {
        if !at_copy.contains(n.name.as_str()) && !frontiers[i].contains(copy.name.as_str()) {
            return Err(error.into());
        }
        for j in 0..i {
            if n.op.instruction == "load_at" && accesses[j].op.instruction == "load_at" {
                continue;
            }
            if !frontiers[i].contains(accesses[j].name.as_str())
                && !frontiers[j].contains(n.name.as_str())
            {
                return Err(error.into());
            }
        }
    }
    Ok(true)
}

#[derive(Default)]
pub(super) struct Locals(BTreeMap<String, (String, usize)>);
impl Locals {
    pub fn snapshot(&self, binding: &Node) -> Result<(&str, usize), String> {
        self.0
            .get(&binding.op.args[1])
            .map(|(p, n)| (p.as_str(), *n))
            .ok_or("storage snapshot is not live".into())
    }
    pub fn lower(
        &mut self,
        n: &Node,
        nodes: &Nodes<'_>,
        s: &mut LlvmLoweringState,
    ) -> Result<(), String> {
        let args = &n.op.args;
        let word = |id: &str| match s.registers.get(id) {
            Some(LlvmValueRef::I64(v)) => Ok(v.clone()),
            _ => Err("strict storage requires i64 words"),
        };
        if n.op.instruction == "alloc_buffer" {
            let len = literal(nodes, &args[0]).ok_or("storage extent is not fixed")?;
            let fill = word(&args[1])?;
            let ptr = fresh_reg(&mut s.next_reg);
            s.body
                .push(format!("  {ptr} = alloca [{len} x i64], align 8"));
            s.body.push(format!(
                "  call void @nuis_packet_storage_fill(ptr {ptr}, i64 {len}, i64 {fill})"
            ));
            s.registers.insert(
                n.name.clone(),
                LlvmValueRef::BorrowedBuffer {
                    ptr: ptr.clone(),
                    len: len.to_string(),
                },
            );
            self.0.insert(n.name.clone(), (ptr, len));
            return Ok(());
        }
        let (ptr, len) = self
            .0
            .get(&args[0])
            .ok_or("strict storage operand is not live")?
            .clone();
        match n.op.instruction.as_str() {
            "load_at" | "store_at" => {
                let i = literal(nodes, &args[1])
                    .filter(|i| *i < len)
                    .ok_or("invalid strict storage index")?;
                let slot = fresh_reg(&mut s.next_reg);
                s.body.push(format!(
                    "  {slot} = getelementptr inbounds i64, ptr {ptr}, i64 {i}"
                ));
                if n.op.instruction == "load_at" {
                    let value = fresh_reg(&mut s.next_reg);
                    s.body
                        .push(format!("  {value} = load i64, ptr {slot}, align 8"));
                    s.registers.insert(n.name.clone(), LlvmValueRef::I64(value));
                } else {
                    let value = word(&args[2])?;
                    s.body
                        .push(format!("  store i64 {value}, ptr {slot}, align 8"));
                }
            }
            "copy_buffer_owned" => {
                let dst = fresh_reg(&mut s.next_reg);
                s.body
                    .push(format!("  {dst} = alloca [{len} x i64], align 8"));
                s.body.push(format!("  call void @llvm.memcpy.p0.p0.i64(ptr align 8 {dst}, ptr align 8 {ptr}, i64 {}, i1 false)",len*8));
                self.0.insert(n.name.clone(), (dst, len));
            }
            "free" | "drop_owned_bytes" => {
                self.0.remove(&args[0]);
                s.registers.remove(&args[0]);
            }
            _ => return Err("unexpected strict storage instruction".into()),
        }
        Ok(())
    }
}

pub(super) const HELPERS: &str = r#"
declare void @llvm.memcpy.p0.p0.i64(ptr, ptr, i64, i1 immarg)
define internal void @nuis_packet_storage_fill(ptr %dst, i64 %len, i64 %word) {
entry:
  br label %fill
fill:
  %i = phi i64 [ 0, %entry ], [ %next, %fill ]
  %slot = getelementptr inbounds i64, ptr %dst, i64 %i
  store i64 %word, ptr %slot, align 8
  %next = add i64 %i, 1
  %done = icmp eq i64 %next, %len
  br i1 %done, label %exit, label %fill
exit:
  ret void
}
declare i32 @nuis_native_packet_draw_v3(ptr, i64, i32, ptr, i64, i64, i64, i64, ptr, i32, ptr, i64)
"#;
