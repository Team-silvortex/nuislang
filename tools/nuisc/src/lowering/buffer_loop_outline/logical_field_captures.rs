use super::*;

pub(super) struct Captures {
    pub(super) value: NirExpr,
    pub(super) params: Vec<NirParam>,
    pub(super) args: Vec<NirExpr>,
}

pub(super) fn collect(
    value: &NirExpr,
    scope: &Scope,
    layouts: &control_values::CarryLayouts,
) -> Option<Captures> {
    project(value, scope, Projection::Fields(layouts))
}

// Byte predicates may borrow slice handles, but cannot forward arbitrary
// records or calls through the scalar helper catalog.
pub(super) fn byte_reads(value: &NirExpr, scope: &Scope) -> Option<Captures> {
    project(value, scope, Projection::ByteReads)
}

fn project(value: &NirExpr, scope: &Scope, projection: Projection<'_>) -> Option<Captures> {
    let mut builder = Builder {
        scope,
        projection,
        reserved: scope.keys().cloned().collect(),
        paths: BTreeMap::new(),
        params: Vec::new(),
        args: Vec::new(),
        work: 4096,
    };
    let value = builder.value(value, 0)?;
    Some(Captures {
        value,
        params: builder.params,
        args: builder.args,
    })
}

struct Builder<'a> {
    scope: &'a Scope,
    projection: Projection<'a>,
    reserved: BTreeSet<String>,
    paths: BTreeMap<Vec<String>, String>,
    params: Vec<NirParam>,
    args: Vec<NirExpr>,
    work: usize,
}

impl Builder<'_> {
    fn bytes(&self) -> bool {
        matches!(self.projection, Projection::ByteReads)
    }

    fn buffer_handle(&mut self, input: &NirExpr, depth: usize) -> Option<NirExpr> {
        let value = self.value(input, depth)?;
        // Inline bytes/subbytes may nest; follow their projected buffer back
        // to a typed borrow, never to an arbitrary word with the right name.
        let mut source = &value;
        while let NirExpr::FieldAccess { base, field } = source {
            let NirExpr::StructLiteral { fields, .. } = base.as_ref() else {
                return None;
            };
            if field != "buffer" {
                return None;
            }
            source = &fields.first()?.1;
        }
        let NirExpr::Var(name) = source else {
            return None;
        };
        if !self
            .params
            .iter()
            .any(|p| &p.name == name && p.ty == buffer_type())
        {
            return None;
        }
        Some(NirExpr::HostBufferHandle(Box::new(value)))
    }

    fn value(&mut self, value: &NirExpr, depth: usize) -> Option<NirExpr> {
        if depth > 64 {
            return None;
        }
        self.work = self.work.checked_sub(1)?;
        Some(match value {
            NirExpr::Bool(_) | NirExpr::Int(_) | NirExpr::F32(_) | NirExpr::F64(_) => value.clone(),
            NirExpr::FieldAccess { base, field }
                if self.bytes() && matches!(base.as_ref(), NirExpr::StructLiteral { .. }) =>
            {
                if !matches!(field.as_str(), "buffer" | "start" | "len") {
                    return None;
                }
                NirExpr::FieldAccess {
                    base: Box::new(self.value(base, depth + 1)?),
                    field: field.clone(),
                }
            }
            NirExpr::StructLiteral {
                type_name,
                type_args,
                fields,
            } if self.bytes()
                && type_name == "Slice"
                && type_args == &[scalar_type("i64")]
                && fields
                    .iter()
                    .map(|(name, _)| name.as_str())
                    .eq(["buffer", "start", "len"]) =>
            {
                NirExpr::StructLiteral {
                    type_name: type_name.clone(),
                    type_args: type_args.clone(),
                    fields: fields
                        .iter()
                        .map(|(name, field)| Some((name.clone(), self.value(field, depth + 1)?)))
                        .collect::<Option<_>>()?,
                }
            }
            NirExpr::Var(_) | NirExpr::FieldAccess { .. } => {
                let mut base = value;
                let mut path = Vec::new();
                let mut end = depth;
                while let NirExpr::FieldAccess {
                    base: parent,
                    field,
                } = base
                {
                    end = end.checked_add(1)?;
                    if end > 64 {
                        return None;
                    }
                    self.work = self.work.checked_sub(1)?;
                    path.push(field.clone());
                    base = parent;
                }
                let NirExpr::Var(root) = base else {
                    return None;
                };
                path.push(root.clone());
                path.reverse();
                let mut ty = self.scope.get(root)?.clone();
                for field in &path[1..] {
                    let layouts = match self.projection {
                        Projection::Fields(layouts) => layouts,
                        Projection::ByteReads => {
                            ty = byte_field_type(&ty, field)?;
                            continue;
                        }
                        Projection::Plain => return None,
                    };
                    if ty != scalar_type(&ty.name) {
                        return None;
                    }
                    let mut fields = layouts
                        .get(&ty.name)?
                        .iter()
                        .filter(|(name, _)| name == field);
                    ty = fields.next()?.1.clone();
                    if fields.next().is_some() {
                        return None;
                    }
                }
                let scalar = ty == scalar_type(&ty.name)
                    && matches!(ty.name.as_str(), "bool" | "i32" | "i64" | "f32" | "f64");
                if !scalar && !(self.bytes() && ty == buffer_type()) {
                    return None;
                }
                if let Some(name) = self.paths.get(&path) {
                    return Some(NirExpr::Var(name.clone()));
                }
                // The existing private predicate convention reserves one of 32 slots for its gate.
                if self.params.len() >= 31 {
                    return None;
                }
                let name = if path.len() == 1 {
                    root.clone()
                } else {
                    branches::fresh_name("__nuis_predicate_field", &mut self.reserved)
                };
                self.paths.insert(path, name.clone());
                self.params.push(NirParam {
                    name: name.clone(),
                    ty,
                });
                self.args.push(value.clone());
                NirExpr::Var(name)
            }
            NirExpr::Binary { op, lhs, rhs } => NirExpr::Binary {
                op: *op,
                lhs: Box::new(self.value(lhs, depth + 1)?),
                rhs: Box::new(self.value(rhs, depth + 1)?),
            },
            NirExpr::CpuExternCall {
                abi,
                interface: None,
                callee,
                args,
            } if self.bytes() && abi == "c" && callee == "host_compare_bytes" => {
                let [NirExpr::HostBufferHandle(a), start, len, NirExpr::HostBufferHandle(b), other_start, other_len] =
                    args.as_slice()
                else {
                    return None;
                };
                NirExpr::CpuExternCall {
                    abi: abi.clone(),
                    interface: None,
                    callee: callee.clone(),
                    args: vec![
                        self.buffer_handle(a, depth + 1)?,
                        self.value(start, depth + 1)?,
                        self.value(len, depth + 1)?,
                        self.buffer_handle(b, depth + 1)?,
                        self.value(other_start, depth + 1)?,
                        self.value(other_len, depth + 1)?,
                    ],
                }
            }
            NirExpr::Call { callee, args } if !self.bytes() => {
                if args.len() > self.work {
                    return None;
                }
                NirExpr::Call {
                    callee: callee.clone(),
                    args: args
                        .iter()
                        .map(|arg| self.value(arg, depth.checked_add(1)?))
                        .collect::<Option<_>>()?,
                }
            }
            NirExpr::PackF32Word(v) => {
                NirExpr::PackF32Word(Box::new(self.value(v, depth.checked_add(1)?)?))
            }
            NirExpr::UnpackF32Word(v) => {
                NirExpr::UnpackF32Word(Box::new(self.value(v, depth.checked_add(1)?)?))
            }
            NirExpr::PackF64Word(v) => {
                NirExpr::PackF64Word(Box::new(self.value(v, depth.checked_add(1)?)?))
            }
            NirExpr::UnpackF64Word(v) => {
                NirExpr::UnpackF64Word(Box::new(self.value(v, depth.checked_add(1)?)?))
            }
            NirExpr::CastI64ToI32(v) => {
                NirExpr::CastI64ToI32(Box::new(self.value(v, depth.checked_add(1)?)?))
            }
            NirExpr::CastI32ToI64(v) => {
                NirExpr::CastI32ToI64(Box::new(self.value(v, depth.checked_add(1)?)?))
            }
            _ => return None,
        })
    }
}

fn buffer_type() -> NirTypeRef {
    NirTypeRef {
        is_ref: true,
        ..scalar_type("Buffer")
    }
}

fn byte_field_type(ty: &NirTypeRef, field: &str) -> Option<NirTypeRef> {
    let slice = NirTypeRef {
        generic_args: vec![scalar_type("i64")],
        ..scalar_type("Slice")
    };
    if ty == &scalar_type("ByteSplit") && matches!(field, "before" | "after") {
        return Some(slice);
    }
    if ty != &slice {
        return None;
    }
    match field {
        "buffer" => Some(buffer_type()),
        "start" | "len" => Some(scalar_type("i64")),
        _ => None,
    }
}

#[cfg(test)]
#[path = "logical_field_captures_tests.rs"]
mod tests;
