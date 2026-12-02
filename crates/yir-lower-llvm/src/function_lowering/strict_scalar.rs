use super::*;

// Resource pure helpers reuse strict native typing without the scalar session's
// work counters or the compatibility backend's implicit bool/integer conversions.
pub(super) fn validate_resource_predicates(
    node: &Node,
    registers: &BTreeMap<String, LlvmValueRef>,
) -> Result<(), String> {
    let args = &node.op.args;
    let is_bool = |name: &String| matches!(registers.get(name), Some(LlvmValueRef::Bool { .. }));
    if let Some((op, ty)) = node.op.instruction.rsplit_once('_') {
        if matches!(
            op,
            "add" | "sub" | "mul" | "eq" | "ne" | "lt" | "le" | "gt" | "ge"
        ) {
            let kind = match ty {
                "i32" => Some(CpuCallScalarKind::I32),
                "i64" => Some(CpuCallScalarKind::I64),
                "f32" => Some(CpuCallScalarKind::F32),
                "f64" => Some(CpuCallScalarKind::F64),
                _ => None,
            };
            if let Some(kind) = kind {
                for name in args {
                    require_value(node, name, kind, registers)?;
                }
            }
        }
    }
    match node.op.instruction.as_str() {
        "guard_return" | "select" => {
            require_value(node, &args[0], CpuCallScalarKind::Bool, registers)?;
            if node.op.instruction == "select" && args[1..].iter().any(is_bool) {
                for name in &args[1..] {
                    require_value(node, name, CpuCallScalarKind::Bool, registers)?;
                }
            }
        }
        "not" | "and" | "or" | "xor" => {
            for name in args {
                require_value(node, name, CpuCallScalarKind::Bool, registers)?;
            }
        }
        "eq" | "ne" if args.iter().any(is_bool) => {
            for name in args {
                require_value(node, name, CpuCallScalarKind::Bool, registers)?;
            }
        }
        "lt" | "le" | "gt" | "ge" | "add" | "sub" | "mul" | "div" | "rem"
            if args.iter().any(is_bool) =>
        {
            return Err(
                "resource value helper cannot use bool as arithmetic or ordered input".into(),
            );
        }
        _ => {}
    }
    Ok(())
}

/// Strict native functions may not use the generic backend's scalar coercions.
pub(super) fn validate(
    node: &Node,
    registers: &BTreeMap<String, LlvmValueRef>,
    signatures: &BTreeMap<String, CpuHelperSignature>,
    return_kind: CpuCallScalarKind,
    aggregate_return: bool,
) -> Result<(), String> {
    if matches!(node.op.instruction.as_str(), "print" | "guard_print") {
        let value = node
            .op
            .args
            .last()
            .ok_or("native literal print lacks its value")?;
        require_value(node, value, CpuCallScalarKind::I64, registers)?;
        if node.op.instruction == "guard_print" {
            require_value(node, &node.op.args[0], CpuCallScalarKind::Bool, registers)?;
        }
    }
    // Integer division/remainder retain their exact width; floats support division only.
    if matches!(node.op.instruction.as_str(), "div" | "rem") {
        let [left, right] = node.op.args.as_slice() else {
            return Err(format!(
                "native integer division/remainder `{}` requires two operands",
                node.name
            ));
        };
        let kind = match (
            node.op.instruction.as_str(),
            registers.get(left),
            registers.get(right),
        ) {
            ("div" | "rem", Some(LlvmValueRef::I32(_)), Some(LlvmValueRef::I32(_))) => {
                CpuCallScalarKind::I32
            }
            ("div", Some(LlvmValueRef::F32(_)), Some(LlvmValueRef::F32(_))) => {
                CpuCallScalarKind::F32
            }
            ("div", Some(LlvmValueRef::F64(_)), Some(LlvmValueRef::F64(_))) => {
                CpuCallScalarKind::F64
            }
            _ => CpuCallScalarKind::I64,
        };
        for operand in [left, right] {
            require_value(node, operand, kind, registers)?;
        }
    }
    if matches!(
        node.op.instruction.as_str(),
        "loop_while_i64"
            | "loop_while_i64_chain"
            | "loop_while_scalar_chain"
            | "loop_while_i64_cond_chain"
            | "loop_while_scalar_cond_chain"
            | "loop_while_i64_effect"
    ) {
        let inputs =
            node.op.args.get(..3).ok_or_else(|| {
                format!("native scalar loop `{}` lacks induction inputs", node.name)
            })?;
        for name in inputs {
            require_value(node, name, CpuCallScalarKind::I64, registers)?;
        }
        if native_session::loops::conditional::is_conditional(node) {
            for carry in native_session::loops::conditional::parse(node)? {
                require_value(node, &carry.initial, CpuCallScalarKind::I64, registers)?;
                for rhs in crate::loop_carry_condition::rhs_names(&carry.condition) {
                    require_value(node, rhs, CpuCallScalarKind::I64, registers)?;
                }
            }
        } else if node.op.instruction.ends_with("_chain") {
            for pair in node.op.args[5..].chunks_exact(2) {
                require_value(node, &pair[0], CpuCallScalarKind::I64, registers)?;
            }
        }
    }
    if let Some(call) = native_session::loops::scoped::parse(node)? {
        let signature = signatures
            .get(call.callee)
            .ok_or_else(|| format!("native scoped call `{}` has no emitted helper", node.name))?;
        if signature.params.len() != call.operands.len() {
            return Err(format!(
                "native scoped call `{}` argument count drift",
                node.name
            ));
        }
        if let Some(initial) = call.initial {
            require_value(node, initial, CpuCallScalarKind::I64, registers)?;
        }
        if let Some(carries) = &call.carries {
            for initial in &carries.seeds {
                require_value(node, initial, CpuCallScalarKind::I64, registers)?;
            }
        }
        for (operand, kind) in call
            .operands
            .iter()
            .zip(&signature.params)
            .map(|(operand, kind)| crate::scoped_record_args::leaves(operand, kind))
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .flatten()
        {
            if matches!(operand, "$current" | "$carry")
                || yir_core::parse_loop_owned_struct_carry(operand)?.is_some()
            {
                if kind != CpuCallScalarKind::I64 {
                    return Err(format!(
                        "native scoped call `{}` requires exact i64 loop-state parameters",
                        node.name
                    ));
                }
            } else {
                require_value(node, operand, kind, registers)?;
            }
        }
    }
    if node.op.instruction == "guard_return" {
        if !matches!(
            registers.get(&node.op.args[0]),
            Some(LlvmValueRef::Bool { .. } | LlvmValueRef::I64(_))
        ) {
            return Err(format!(
                "native scalar guard `{}` requires a bool or i64 condition",
                node.name
            ));
        }
        if !aggregate_return && node.op.args.len() != 2 {
            return Err("native scalar helper guard cannot carry an aggregate layout".to_owned());
        }
    }
    if node.op.instruction.starts_with("call_") {
        let aggregate = native_session::aggregates::parse(node)?;
        let signature = signatures
            .get(&node.op.args[0])
            .ok_or_else(|| format!("native scalar call `{}` has no emitted helper", node.name))?;
        if let Some(call) = &aggregate {
            if !signature.owned_struct_return
                || signature.owned_struct_layout.as_ref() != Some(&call.layout)
            {
                return Err(format!(
                    "native aggregate call `{}` emitted layout drift",
                    node.name
                ));
            }
        }
        let operands = aggregate
            .as_ref()
            .map_or(&node.op.args[1..], |call| call.operands);
        if operands.len() != signature.params.len() {
            return Err(format!(
                "native scalar call `{}` argument count drift",
                node.name
            ));
        }
        for (name, kind) in operands.iter().zip(&signature.params) {
            match kind.scalar() {
                Some(kind) => require_value(node, name, kind, registers)?,
                None => kind.validate(
                    registers
                        .get(name)
                        .ok_or_else(|| format!("missing native record input `{name}`"))?,
                )?,
            }
        }
    }
    if !aggregate_return {
        if node.op.instruction.starts_with("return_") {
            require_value(node, &node.op.args[0], return_kind, registers)?;
        } else if node.op.instruction == "guard_return" {
            require_value(node, &node.op.args[1], return_kind, registers)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checked_i32_division_requires_matching_native_widths() {
        for instruction in ["div", "rem"] {
            let node = Node {
                name: "checked".into(),
                resource: "cpu0".into(),
                op: yir_core::Operation::parse(
                    &format!("cpu.{instruction}"),
                    vec!["left".into(), "right".into()],
                )
                .unwrap(),
            };
            for left in [
                LlvmValueRef::I32("%left".into()),
                LlvmValueRef::I64("%left".into()),
                LlvmValueRef::F32("%left".into()),
                LlvmValueRef::F64("%left".into()),
            ] {
                for right in [
                    LlvmValueRef::I32("%right".into()),
                    LlvmValueRef::I64("%right".into()),
                    LlvmValueRef::F32("%right".into()),
                    LlvmValueRef::F64("%right".into()),
                ] {
                    let expected = matches!(
                        (&left, &right),
                        (LlvmValueRef::I32(_), LlvmValueRef::I32(_))
                            | (LlvmValueRef::I64(_), LlvmValueRef::I64(_))
                    ) || (instruction == "div"
                        && matches!(
                            (&left, &right),
                            (LlvmValueRef::F32(_), LlvmValueRef::F32(_))
                                | (LlvmValueRef::F64(_), LlvmValueRef::F64(_))
                        ));
                    let registers =
                        BTreeMap::from([("left".into(), left.clone()), ("right".into(), right)]);
                    assert_eq!(
                        validate(
                            &node,
                            &registers,
                            &BTreeMap::new(),
                            CpuCallScalarKind::I32,
                            false
                        )
                        .is_ok(),
                        expected,
                        "{instruction} exact-kind expectation: {expected}"
                    );
                }
            }
        }
    }
}

fn require_value(
    node: &Node,
    name: &str,
    kind: CpuCallScalarKind,
    registers: &BTreeMap<String, LlvmValueRef>,
) -> Result<(), String> {
    if kind == CpuCallScalarKind::BorrowedBuffer
        && matches!(
            registers.get(name),
            Some(LlvmValueRef::BorrowedBuffer { .. })
        )
    {
        return Ok(());
    }
    if registers
        .get(name)
        .and_then(|value| crate::call_lowering::lower_scalar_value_arg(value, &kind))
        .is_none()
    {
        return Err(format!(
            "native scalar `{}` input `{name}` does not exactly match its declared scalar kind",
            node.name
        ));
    }
    Ok(())
}
