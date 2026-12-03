use super::*;

#[macro_use]
mod loop_async_cond_chain;
#[macro_use]
mod loop_cond_chain;
#[macro_use]
mod loop_chain;
#[macro_use]
mod loop_async_chain;
#[macro_use]
mod loop_flow_chain;
#[macro_use]
mod loop_async_flow_chain;
#[macro_use]
mod loop_async_flow_cond_chain;
#[macro_use]
mod loop_post_flow_chain;
#[macro_use]
mod loop_async_post_flow_chain;
#[macro_use]
mod loop_async_post_flow_cond_chain;
#[macro_use]
mod loop_post_flow_cond_chain;
#[macro_use]
mod loop_flow_cond_chain;
mod invariant_pattern_gate;
mod strict_scalar;

use invariant_pattern_gate::lower_false_invariant_post_flow_loop;

pub(super) fn emit_cpu_function(
    nodes: &BTreeMap<&str, &Node>,
    resources: &BTreeMap<String, &Resource>,
    ordered_node_names: &[String],
    param_bindings: &BTreeMap<String, LlvmValueRef>,
    value_bindings: &BTreeMap<String, (usize, native_session::value_transport::NativeValueLayout)>,
    param_buffer_lengths: &BTreeMap<String, String>,
    helper_signatures: &BTreeMap<String, CpuHelperSignature>,
    provider_completion_sources: &BTreeMap<String, (YirResultFamily, String)>,
    branch_effect_emitters: &BranchEffectLlvmEmitterRegistry,
    function_return_kind: CpuCallScalarKind,
    function_return_layout: Option<&yir_core::OwnedStructLayout>,
    native_value_return: Option<&native_session::aggregate_values::NativeValueReturn>,
    declared_result: Option<&str>,
    require_scalar_values: bool,
    pure_value_helper: bool,
    global_counter: &mut usize,
) -> Result<EmittedCpuFunction, String> {
    let ordered_names = ordered_node_names
        .iter()
        .map(String::as_str)
        .collect::<BTreeSet<_>>();
    let deferred_task_calls = ordered_node_names
        .iter()
        .filter_map(|node_name| nodes.get(node_name.as_str()).copied())
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "spawn_task")
        .filter_map(|node| node.op.args.get(1))
        .filter(|call_name| ordered_names.contains(call_name.as_str()))
        .filter(|call_name| {
            nodes.get(call_name.as_str()).is_some_and(|candidate| {
                candidate.op.module == "cpu"
                    && matches!(
                        candidate.op.instruction.as_str(),
                        "call_bool"
                            | "call_i32"
                            | "call_i64"
                            | "call_f32"
                            | "call_f64"
                            | "call_owned_struct"
                    )
            })
        })
        .cloned()
        .collect::<BTreeSet<_>>();
    let mut state = LlvmLoweringState {
        body: Vec::new(),
        globals: Vec::new(),
        registers: BTreeMap::new(),
        provider_completion_sources: provider_completion_sources.clone(),
        delayed_registers: BTreeMap::new(),
        facts: KnownFacts::new(),
        buffer_lengths: BTreeMap::new(),
        next_reg: 0,
        next_global: *global_counter,
        next_block: 0,
        last_cpu_value: None,
        ends_with_terminal_return: false,
    };
    if require_scalar_values {
        native_session::helper_entries::enter(
            &mut state.body,
            &mut state.next_reg,
            &mut state.next_block,
        );
    }
    state.buffer_lengths.extend(param_buffer_lengths.clone());
    let mut required_values = Vec::new();
    let mut inline_windows = Default::default();

    for (node_name, value) in param_bindings {
        state.registers.insert(node_name.clone(), value.clone());
        match value {
            LlvmValueRef::Bool { i1, i64 } => {
                state.body.push(format!("  {i64} = zext i1 {i1} to i64"));
                state.last_cpu_value = Some(i64.clone());
            }
            LlvmValueRef::I32(reg) => {
                let widened = fresh_reg(&mut state.next_reg);
                state
                    .body
                    .push(format!("  {widened} = sext i32 {reg} to i64"));
                state.last_cpu_value = Some(widened);
            }
            LlvmValueRef::I64(reg) => state.last_cpu_value = Some(reg.clone()),
            _ => {}
        }
    }

    for (name, (index, layout)) in value_bindings {
        let value = layout.unpack(
            &format!("%arg{index}"),
            &mut state.body,
            &mut state.next_reg,
        );
        state
            .registers
            .insert(name.clone(), LlvmValueRef::Struct(value));
    }

    for node_name in ordered_node_names {
        let node = nodes
            .get(node_name.as_str())
            .copied()
            .ok_or_else(|| format!("lowering references unknown node `{node_name}`"))?;
        let resource = resources
            .get(&node.resource)
            .copied()
            .ok_or_else(|| format!("unknown resource `{}`", node.resource))?;
        if state.ends_with_terminal_return {
            continue;
        }
        if require_scalar_values
            && crate::native_session::data_windows::lower(
                node,
                nodes,
                &mut inline_windows,
                &mut state,
            )?
        {
            continue;
        }
        if (require_scalar_values || pure_value_helper)
            && !matches!(
                node.op.instruction.as_str(),
                "guard_return"
                    | "print"
                    | "guard_print"
                    | "return_owned_struct"
                    | "return_bool"
                    | "return_i32"
                    | "return_i64"
                    | "return_f32"
                    | "return_f64"
            )
        {
            required_values.push(node.name.as_str());
        }

        if lower_domain_result_observer_node(node, &mut state) {
            continue;
        }

        if lower_data_provider_request_ingress(node, &mut state) {
            continue;
        }

        if !resource.kind.is_family("cpu") {
            state.body.push(format!(
                "  ; deferred lowering for {} on {} ({})",
                node.op.full_name(),
                node.resource,
                resource.kind.raw
            ));
            continue;
        }

        if lower_cpu_async_resource_node(node, &mut state) {
            continue;
        }
        if node.op.module == "cpu" && node.op.instruction == "session_input_byte" {
            let Some(LlvmValueRef::I64(offset)) = state.registers.get(&node.op.args[0]) else {
                return Err("session_input_byte requires an i64 offset".into());
            };
            let value = if require_scalar_values {
                let out = fresh_reg(&mut state.next_reg);
                state.body.push(format!(
                    "  {out} = call i64 @nuis_session_input_byte_v1(i64 {offset})"
                ));
                out
            } else {
                // An ordinary AOT entry has no session attachment.
                "-1".to_owned()
            };
            state
                .registers
                .insert(node.name.clone(), LlvmValueRef::I64(value.clone()));
            state.last_cpu_value = Some(value);
            continue;
        }

        if lower_false_invariant_post_flow_loop(
            node,
            &mut state.body,
            &mut state.registers,
            &state.facts,
            &mut state.next_reg,
            &mut state.last_cpu_value,
        )? {
            continue;
        }

        if node.op.module != "cpu"
            || !matches!(
                node.op.instruction.as_str(),
                "select"
                    | "select_owned_bytes"
                    | "select_owned_bytes_drop_unselected"
                    | "select_owned_bytes_tree"
            )
        {
            if let Some((input, reason)) =
                first_delayed_input(&node.op.args, &state.delayed_registers)
            {
                state.delayed_registers.insert(
                    node.name.clone(),
                    format!("depends on delayed `{input}`: {reason}"),
                );
                continue;
            }
        }

        match node.op.cpu_llvm_lowering_class() {
            CpuLlvmLoweringClass::Literal if lower_cpu_literal_node(node, &mut state) => continue,
            CpuLlvmLoweringClass::Aggregate if lower_cpu_aggregate_node(node, &mut state) => {
                continue;
            }
            CpuLlvmLoweringClass::Pointer if lower_cpu_pointer_node(node, &mut state) => continue,
            _ => {}
        }

        let body = &mut state.body;
        let _globals = &mut state.globals;
        let registers = &mut state.registers;
        let buffer_lengths = &mut state.buffer_lengths;
        let mut next_reg = &mut state.next_reg;
        let mut next_block = &mut state.next_block;
        let _next_global = &mut state.next_global;
        let last_cpu_value = &mut state.last_cpu_value;

        if lower_cpu_branch_effect_node(
            node,
            body,
            registers,
            buffer_lengths,
            &mut next_reg,
            &mut next_block,
            branch_effect_emitters,
        )? {
            continue;
        }

        if lower_cpu_extern_call_node(
            node,
            body,
            registers,
            buffer_lengths,
            &mut next_reg,
            &mut next_block,
            last_cpu_value,
        )? {
            continue;
        }

        if lower_cpu_memory_node(
            node,
            body,
            registers,
            buffer_lengths,
            &mut state.facts,
            &mut next_reg,
            &mut next_block,
            last_cpu_value,
        )? {
            continue;
        }

        if lower_cpu_cast_node(
            node,
            body,
            registers,
            &mut state.facts,
            &mut next_reg,
            last_cpu_value,
        )? {
            continue;
        }

        if lower_cpu_static_node(
            node,
            body,
            registers,
            &mut state.facts,
            &mut next_reg,
            last_cpu_value,
        )? {
            continue;
        }

        if require_scalar_values || pure_value_helper {
            if pure_value_helper {
                strict_scalar::validate_resource_predicates(node, registers)?;
            }
            strict_scalar::validate(
                node,
                registers,
                helper_signatures,
                function_return_kind,
                function_return_layout.is_some(),
            )?;
        }
        if require_scalar_values {
            native_session::loops::emit_guard(
                node,
                nodes,
                registers,
                body,
                &mut next_reg,
                &mut next_block,
            )?;
        }

        if lower_cpu_branch_owned_call_node(
            node,
            body,
            registers,
            helper_signatures,
            buffer_lengths,
            &mut next_reg,
            &mut next_block,
        )? {
            continue;
        }

        if lower_cpu_call_node(
            node,
            body,
            registers,
            helper_signatures,
            buffer_lengths,
            &deferred_task_calls,
            &mut next_reg,
            last_cpu_value,
        )? {
            continue;
        }

        if let Some(layout) = function_return_layout {
            if node.op.instruction.starts_with("return_")
                && (node.op.instruction != "return_owned_struct"
                    || node
                        .op
                        .args
                        .get(1)
                        .map(|layout| yir_core::parse_owned_struct_layout(layout))
                        .transpose()?
                        .as_ref()
                        != Some(layout))
            {
                return Err(format!(
                    "{} `{}` changes its function return layout",
                    node.op.full_name(),
                    node.name
                ));
            }
        }
        if let Some(returns) = native_value_return {
            if let Some(terminal) =
                returns.lower(node, registers, body, &mut next_reg, &mut next_block)?
            {
                if terminal {
                    state.ends_with_terminal_return = true;
                    break;
                }
                continue;
            }
        }
        match lower_cpu_return_node(node, body, registers, &mut next_reg, last_cpu_value)? {
            ReturnLoweringOutcome::NotReturn => {}
            ReturnLoweringOutcome::Deferred => continue,
            ReturnLoweringOutcome::Returned => {
                state.ends_with_terminal_return = true;
                break;
            }
        }

        if lower_cpu_print_node(node, body, registers, &mut next_reg, last_cpu_value)? {
            continue;
        }

        if lower_cpu_bitwise_node(
            node,
            body,
            registers,
            &mut state.facts,
            &mut next_reg,
            last_cpu_value,
        )? {
            continue;
        }

        if lower_cpu_param_node(node, body, registers, &mut next_reg, last_cpu_value)? {
            continue;
        }

        if lower_cpu_select_node(
            node,
            body,
            registers,
            &state.buffer_lengths,
            helper_signatures,
            &mut state.delayed_registers,
            &mut state.facts,
            &mut next_reg,
            &mut next_block,
            last_cpu_value,
        )? {
            continue;
        }

        if lower_cpu_scalar_equality_node(
            node,
            body,
            registers,
            &mut state.facts,
            &mut next_reg,
            last_cpu_value,
        )? {
            continue;
        }

        if lower_cpu_scalar_order_node(
            node,
            body,
            registers,
            &mut state.facts,
            &mut next_reg,
            last_cpu_value,
        )? {
            continue;
        }

        if lower_cpu_scalar_node(
            node,
            body,
            registers,
            &mut state.facts,
            &mut next_reg,
            &mut next_block,
            last_cpu_value,
        )? {
            continue;
        }

        if crate::guarded_owned_call::lower(
            node,
            body,
            registers,
            &state.buffer_lengths,
            helper_signatures,
            function_return_kind,
            function_return_layout,
            &mut next_reg,
            &mut next_block,
        )? {
            if node.op.instruction == "tail_call_owned_struct_return" {
                state.ends_with_terminal_return = true;
                break;
            }
            continue;
        }

        match lower_cpu_guard_return_node(
            node,
            body,
            registers,
            &mut next_reg,
            &mut next_block,
            function_return_kind,
            function_return_layout,
        )? {
            GuardReturnLoweringOutcome::NotGuard => {}
            GuardReturnLoweringOutcome::Continue => continue,
            GuardReturnLoweringOutcome::TerminalReturn => {
                state.ends_with_terminal_return = true;
                continue;
            }
        }

        if lower_cpu_effect_flow_loop_node(
            node,
            body,
            registers,
            &state.buffer_lengths,
            helper_signatures,
            &mut next_reg,
            &mut next_block,
            last_cpu_value,
        )? {
            continue;
        }

        if lower_cpu_simple_loop_node(
            node,
            body,
            registers,
            &state.buffer_lengths,
            helper_signatures,
            &mut next_reg,
            &mut next_block,
            last_cpu_value,
        )? {
            continue;
        }

        match (node.op.module.as_str(), node.op.instruction.as_str()) {
            ("cpu", "text")
            | ("cpu", "const_bool")
            | ("cpu", "const_i32")
            | ("cpu", "const")
            | ("cpu", "const_i64")
            | ("cpu", "const_f32")
            | ("cpu", "const_f64")
            | ("cpu", "struct")
            | ("cpu", "field")
            | ("cpu", "variant_is")
            | ("cpu", "variant_field")
            | ("cpu", "null")
            | ("cpu", "borrow")
            | ("cpu", "borrow_end")
            | ("cpu", "move_ptr") => unreachable!(
                "preclassified CPU LLVM lowering op `{}` should have been handled earlier",
                node.op.full_name()
            ),
            ("cpu", "loop_while_i64_chain" | "loop_while_scalar_chain") => {
                lower_loop_chain!(node, body, registers, next_reg, next_block, last_cpu_value);
            }
            ("cpu", "loop_while_i64_async_chain" | "loop_while_scalar_async_chain") => {
                lower_loop_async_chain!(
                    node,
                    body,
                    registers,
                    next_reg,
                    next_block,
                    last_cpu_value,
                    helper_signatures
                );
            }
            ("cpu", "loop_while_i64_async_cond_chain" | "loop_while_scalar_async_cond_chain") => {
                lower_loop_async_cond_chain!(
                    node,
                    body,
                    registers,
                    next_reg,
                    next_block,
                    last_cpu_value,
                    helper_signatures
                );
            }
            ("cpu", "loop_while_i64_cond_chain" | "loop_while_scalar_cond_chain") => {
                lower_loop_cond_chain!(node, body, registers, next_reg, next_block, last_cpu_value);
            }
            ("cpu", "loop_while_i64_flow_chain" | "loop_while_scalar_flow_chain") => {
                lower_loop_flow_chain!(node, body, registers, next_reg, next_block, last_cpu_value);
            }
            ("cpu", "loop_while_i64_async_flow_chain" | "loop_while_scalar_async_flow_chain") => {
                lower_loop_async_flow_chain!(
                    node,
                    body,
                    registers,
                    next_reg,
                    next_block,
                    last_cpu_value,
                    helper_signatures
                );
            }
            (
                "cpu",
                "loop_while_i64_async_flow_cond_chain" | "loop_while_scalar_async_flow_cond_chain",
            ) => {
                lower_loop_async_flow_cond_chain!(
                    node,
                    body,
                    registers,
                    next_reg,
                    next_block,
                    last_cpu_value,
                    helper_signatures
                );
            }
            ("cpu", "loop_while_i64_post_flow_chain" | "loop_while_scalar_post_flow_chain") => {
                lower_loop_post_flow_chain!(
                    node,
                    body,
                    registers,
                    next_reg,
                    next_block,
                    last_cpu_value
                );
            }
            (
                "cpu",
                "loop_while_i64_async_post_flow_chain" | "loop_while_scalar_async_post_flow_chain",
            ) => {
                lower_loop_async_post_flow_chain!(
                    node,
                    body,
                    registers,
                    next_reg,
                    next_block,
                    last_cpu_value,
                    helper_signatures
                );
            }
            (
                "cpu",
                "loop_while_i64_async_post_flow_cond_chain"
                | "loop_while_scalar_async_post_flow_cond_chain",
            ) => {
                lower_loop_async_post_flow_cond_chain!(
                    node,
                    body,
                    registers,
                    next_reg,
                    next_block,
                    last_cpu_value,
                    helper_signatures
                );
            }
            (
                "cpu",
                "loop_while_i64_post_flow_cond_chain" | "loop_while_scalar_post_flow_cond_chain",
            ) => {
                lower_loop_post_flow_cond_chain!(
                    node,
                    body,
                    registers,
                    next_reg,
                    next_block,
                    last_cpu_value
                );
            }
            ("cpu", "loop_while_i64_flow_cond_chain" | "loop_while_scalar_flow_cond_chain") => {
                lower_loop_flow_cond_chain!(
                    node,
                    body,
                    registers,
                    next_reg,
                    next_block,
                    last_cpu_value
                );
            }
            _ => {
                body.push(format!(
                    "  ; deferred lowering for {} on {} ({})",
                    node.op.full_name(),
                    node.resource,
                    resource.kind.raw
                ));
            }
        }
    }

    if require_scalar_values || pure_value_helper {
        for name in required_values {
            if !state.registers.contains_key(name) {
                return Err(format!(
                    "native scalar callback did not materialize value `{name}`"
                ));
            }
        }
        if !state.ends_with_terminal_return {
            return Err("native scalar callback did not emit a terminal return".to_owned());
        }
    }
    *global_counter = state.next_global;
    let ret = if let (false, Some(name)) = (state.ends_with_terminal_return, declared_result) {
        let value = state
            .registers
            .get(name)
            .and_then(|value| coerce_to_i64(value, &mut state.body, &mut state.next_reg));
        if let Some(value) = value {
            value
        } else {
            // Partial LLVM remains inspectable, but cannot fabricate a successful result.
            state.body.push(format!("  ; deferred lowering for declared CPU function result `{name}` outside the native return ABI"));
            state.body.push("  call void @llvm.trap()".to_owned());
            state.body.push("  unreachable".to_owned());
            state.ends_with_terminal_return = true;
            "0".to_owned()
        }
    } else {
        state.last_cpu_value.unwrap_or_else(|| "0".to_owned())
    };
    let body = if state.ends_with_terminal_return {
        state.body.join("\n")
    } else {
        let mut body = state.body;
        emit_typed_return_from_last_value(
            &mut body,
            &mut state.next_reg,
            function_return_kind,
            &ret,
        );
        body.join("\n")
    };

    Ok(EmittedCpuFunction {
        globals: state.globals,
        body,
    })
}

fn first_delayed_input<'a>(
    args: &'a [String],
    delayed: &'a BTreeMap<String, String>,
) -> Option<(&'a str, &'a str)> {
    args.iter().find_map(|arg| {
        let value_name = arg.split_once('=').map_or(arg.as_str(), |(_, value)| value);
        delayed
            .get(value_name.trim())
            .map(|reason| (value_name.trim(), reason.as_str()))
    })
}
