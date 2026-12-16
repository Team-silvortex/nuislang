use super::*;

pub(in crate::lowering) fn unsupported_loop_control_stmt_message(keyword: &str) -> String {
    format!(
        "`{keyword}` is currently lowered only as terminal loop control inside recognized `while` flow shapes (for example guard, flow, or post-flow loop bodies); bare `{keyword}` here has no structured loop lowering target yet"
    )
}

pub(in crate::lowering) fn unsupported_async_while_message() -> String {
    "async/task-driven `while` lowering currently recognizes only structured async loop shapes such as `await` step + chained carries, flow control, or post-flow control; general async backedge execution with task primitives inside arbitrary loop conditions/bodies is not lowered yet"
        .to_owned()
}

pub(in crate::lowering) fn unsupported_sync_while_message() -> String {
    "structured `while` lowering currently recognizes guard, counted, chained-carry, flow, and post-flow loop shapes; general iterative backedge execution with arbitrary synchronous loop bodies is not lowered yet"
        .to_owned()
}

struct GuardReturnAttemptCheckpoint {
    resources_len: usize,
    functions_len: usize,
    nodes_len: usize,
    edges_len: usize,
    value_counter: usize,
    print_counter: usize,
    await_counter: usize,
    call_stack: Vec<String>,
    effect_anchor: Option<String>,
}

impl GuardReturnAttemptCheckpoint {
    fn capture(state: &LoweringState<'_>) -> Self {
        Self {
            resources_len: state.yir.resources.len(),
            functions_len: state.yir.functions.len(),
            nodes_len: state.yir.nodes.len(),
            edges_len: state.yir.edges.len(),
            value_counter: state.value_counter,
            print_counter: state.print_counter,
            await_counter: state.await_counter,
            call_stack: state.call_stack.clone(),
            effect_anchor: state.last_effect_anchor.clone(),
        }
    }

    fn rollback(self, state: &mut LoweringState<'_>) {
        for node in &state.yir.nodes[self.nodes_len..] {
            state.yir.node_lanes.remove(&node.name);
        }
        state.yir.resources.truncate(self.resources_len);
        state.yir.functions.truncate(self.functions_len);
        state.yir.nodes.truncate(self.nodes_len);
        state.yir.edges.truncate(self.edges_len);
        crate::lowering::edge_helpers::invalidate_graph_indexes(state);
        state.value_counter = self.value_counter;
        state.print_counter = self.print_counter;
        state.await_counter = self.await_counter;
        state.call_stack = self.call_stack;
        state.last_effect_anchor = self.effect_anchor;
    }
}

fn type_contains_task_survivor(ty: &NirTypeRef) -> bool {
    ty.name == "Task" || ty.generic_args.iter().any(type_contains_task_survivor)
}

fn function_guard_prefix_contains_task_survivor(function: &NirFunction) -> bool {
    if function
        .return_type
        .as_ref()
        .is_some_and(type_contains_task_survivor)
    {
        return true;
    }
    function
        .body
        .iter()
        .take_while(|stmt| !matches!(stmt, NirStmt::If { .. }))
        .any(|stmt| match stmt {
            NirStmt::Let { ty, .. } => ty.as_ref().is_some_and(type_contains_task_survivor),
            NirStmt::Const { ty, .. } => type_contains_task_survivor(ty),
            _ => false,
        })
}

pub(in crate::lowering) fn lower_function_body(
    function: &NirFunction,
    state: &mut LoweringState<'_>,
    bindings: &mut BTreeMap<String, String>,
    allow_implicit_return: bool,
) -> Result<Option<String>, String> {
    let saved_effect_anchor = state.last_effect_anchor.clone();
    if function
        .body
        .iter()
        .any(|stmt| matches!(stmt, NirStmt::If { else_body, .. } if else_body.is_empty()))
        && !function_guard_prefix_contains_task_survivor(function)
        && !speculation::block_has_checked_arithmetic(
            &function.body,
            &state.checked_arithmetic_helpers,
        )
        // A whole-function select would prepare later calls before the exit.
        && !function.body.iter().any(|stmt| matches!(stmt,
            NirStmt::If { condition, then_body, else_body }
                if disjunctive_return(condition, then_body, else_body, state).is_some()))
    {
        let checkpoint = GuardReturnAttemptCheckpoint::capture(state);
        match super::if_lowering::lower_function_guard_return_chain(&function.body, state, bindings)
        {
            Ok(Some(returned)) => {
                return Ok(Some(returned));
            }
            Ok(None) => checkpoint.rollback(state),
            Err(error) => {
                checkpoint.rollback(state);
                state.last_effect_anchor = saved_effect_anchor;
                return Err(error);
            }
        }
    }
    let mut const_bindings = BTreeMap::new();
    if let Some(returned) =
        lower_inline_stmts(&function.body, state, bindings, &mut const_bindings)?
    {
        return Ok(Some(returned));
    }

    if allow_implicit_return {
        Ok(None)
    } else {
        state.last_effect_anchor = saved_effect_anchor;
        Err(format!(
            "function `{}` ended without `return` in expression-call lowering",
            function.name
        ))
    }
}

// Direct record helpers can contain matches or checked arithmetic outside
// the scalar outliner's catalog. Only admit calls with ready value arguments.
fn record_call_comparison(expr: &NirExpr, state: &LoweringState<'_>) -> bool {
    let NirExpr::Binary {
        op: NirBinaryOp::Eq | NirBinaryOp::Ne,
        lhs,
        rhs,
    } = expr
    else {
        return false;
    };
    let NirExpr::Call { callee, args } = lhs.as_ref() else {
        return false;
    };
    let Some(function) = state.function_map.get(callee.as_str()) else {
        return false;
    };
    let Some(result) = &function.return_type else {
        return false;
    };
    !function.is_async
        && state.direct_call_functions.contains(callee)
        && !result.is_optional
        && matches!(
            (result.scalar_kind(), rhs.as_ref()),
            (Some(NirScalarKind::I64), NirExpr::Int(_))
                | (Some(NirScalarKind::Bool), NirExpr::Bool(_))
        )
        && args.len() == function.params.len()
        && args.iter().all(core_exprs::eager_logical_rhs)
        && function
            .params
            .iter()
            .any(|p| state.struct_defs.contains_key(p.ty.name.as_str()))
        && function.params.iter().all(|p| {
            scalar_record_shape::Shape::from_definitions(&p.ty, &state.struct_defs).is_some()
        })
}

// A || B || C with one literal exit can be emitted as three consecutive
// guards. Validate each term before emitting any call. Ready comparisons
// can occur between calls, but leave call-free RHSs on the usual path.
fn disjunctive_return<'a>(
    mut condition: &'a NirExpr,
    then_body: &'a [NirStmt],
    else_body: &[NirStmt],
    state: &LoweringState<'_>,
) -> Option<(&'a NirExpr, Vec<&'a NirExpr>)> {
    let [NirStmt::Return(Some(exit @ (NirExpr::Int(_) | NirExpr::Bool(_))))] = then_body else {
        return None;
    };
    if !else_body.is_empty() || state.call_stack.len() != 1 {
        return None;
    }
    let mut terms = Vec::new();
    let mut guarded_call = false;
    while let NirExpr::Binary {
        op: NirBinaryOp::Or,
        lhs,
        rhs,
    } = condition
    {
        if record_call_comparison(rhs, state) {
            guarded_call = true;
        } else if !core_exprs::eager_logical_rhs(rhs) {
            return None;
        }
        terms.push(rhs.as_ref());
        condition = lhs;
    }
    if !guarded_call
        || !(core_exprs::eager_logical_rhs(condition) || record_call_comparison(condition, state))
    {
        return None;
    }
    terms.push(condition);
    Some((exit, terms))
}

// A nested match may call a checked helper on the selected payload. The
// opposite arm must leave this function before that payload is even read.
fn nested_match_exit<'a>(
    condition: &NirExpr,
    then_body: &[NirStmt],
    else_body: &'a [NirStmt],
    state: &LoweringState<'_>,
    bindings: &BTreeMap<String, String>,
) -> Option<&'a NirExpr> {
    let NirExpr::VariantIs { base, variant } = condition else {
        return None;
    };
    let NirExpr::Var(source) = base.as_ref() else {
        return None;
    };
    let [NirStmt::Return(Some(exit @ NirExpr::Int(_)))] = else_body else {
        return None;
    };
    let [NirStmt::Let {
        name: payload,
        ty: Some(ty),
        value:
            NirExpr::VariantFieldAccess {
                base: owner,
                variant: tag,
                field,
            },
    }, NirStmt::Let {
        name: result,
        value: NirExpr::Call { callee, args },
        ..
    }, NirStmt::If {
        condition: NirExpr::VariantIs { base: inner, .. },
        then_body: yes,
        else_body: no,
    }] = then_body
    else {
        return None;
    };
    // Never emit a function exit for an inlined callee. Keep the call
    // boundary and its single by-value argument intact.
    if state.call_stack.len() != 1
        || owner != base
        || tag != variant
        || field != "value"
        || !matches!(args.as_slice(), [NirExpr::Var(arg)] if arg == payload)
        || !matches!(inner.as_ref(), NirExpr::Var(name) if name == result)
        || !matches!(yes.as_slice(), [NirStmt::Return(Some(NirExpr::Int(_)))])
        || !matches!(no.as_slice(), [NirStmt::Let { .. }, NirStmt::If { .. }])
        || !state.direct_call_functions.contains(callee)
    {
        return None;
    }
    let function = state.function_map.get(callee.as_str())?;
    if !matches!(function.params.as_slice(), [param] if &param.ty == ty)
        || !owned_layout_is_variant_union(&function_owned_struct_layout(function, state)?)
    {
        return None;
    }
    scalar_record_shape::Shape::from_definitions(ty, &state.struct_defs)?;
    let value = bindings.get(source)?;
    let producer = state.yir.nodes.iter().rev().find(|n| &n.name == value)?;
    (producer.op.instruction == "call_owned_struct"
        && owned_layout_is_variant_union(producer.op.args.get(1)?))
    .then_some(exit)
}

pub(in crate::lowering) fn lower_if_stmt(
    condition: &NirExpr,
    then_body: &[NirStmt],
    else_body: &[NirStmt],
    state: &mut LoweringState<'_>,
    bindings: &mut BTreeMap<String, String>,
    const_bindings: &mut BTreeMap<String, NirExpr>,
) -> Result<Option<String>, String> {
    let branch_has_conditional_effect =
        super::if_lowering::stmts_contain_conditional_effect_primitive(then_body)
            || super::if_lowering::stmts_contain_conditional_effect_primitive(else_body);
    let is_hoisted_match_wrapper = matches!(condition, NirExpr::Bool(true))
        && else_body.is_empty()
        && matches!(
            then_body.first(),
            Some(NirStmt::Let { name, .. } | NirStmt::Const { name, .. })
                if name == "__nuis_match_scrutinee"
        );
    if branch_has_conditional_effect || is_hoisted_match_wrapper {
        if let Some(value) = eval_const_bool_with_env(condition, const_bindings) {
            let active_body = if value { then_body } else { else_body };
            let mut branch_const_bindings = const_bindings.clone();
            return lower_inline_stmts(active_body, state, bindings, &mut branch_const_bindings);
        }
    }
    if let Some((exit, terms)) = disjunctive_return(condition, then_body, else_body, state) {
        let returned = lower_expr(exit, state, bindings)?;
        for term in terms.into_iter().rev() {
            let previous = state.last_effect_anchor.clone();
            let node_start = state.yir.nodes.len();
            let edge_start = state.yir.edges.len();
            let matched = lower_expr(term, state, bindings)?;
            if let Some(previous) = previous {
                edge_helpers::order_emitted_roots_after(state, node_start, edge_start, &previous);
            }
            lower_guard_return(matched, returned.clone(), state);
        }
        return Ok(None);
    }
    let condition_name = lower_expr(condition, state, bindings)?;
    if let Some(exit) = nested_match_exit(condition, then_body, else_body, state, bindings) {
        let no = lower_expr(&NirExpr::Bool(false), state, bindings)?;
        let yes = lower_expr(&NirExpr::Bool(true), state, bindings)?;
        let skip = lower_select(condition_name, no, yes, state)?;
        let returned = lower_expr(exit, state, bindings)?;
        lower_guard_return(skip, returned, state);
        let guard = state
            .last_effect_anchor
            .clone()
            .expect("guard_return is an effect");
        let start = state.yir.nodes.len();
        let edges = state.yir.edges.len();
        // Reuse the ordinary inner match checks with arm-local bindings.
        let result = lower_inline_stmts(
            then_body,
            state,
            &mut bindings.clone(),
            &mut const_bindings.clone(),
        )?;
        edge_helpers::order_emitted_roots_after(state, start, edges, &guard);
        return Ok(result);
    }
    let lowered = lower_if_pair(
        condition_name,
        condition,
        then_body,
        else_body,
        state,
        bindings,
    )
    .map_err(|error| {
        let function_name = state
            .call_stack
            .last()
            .cloned()
            .unwrap_or_else(|| "<top-level>".to_owned());
        format!("in function `{function_name}` while lowering `if`: {error}")
    })?;
    match lowered {
        LoweredIfOutcome::Continued => Ok(None),
        LoweredIfOutcome::Bind { name, value } => {
            bindings.insert(name, value);
            Ok(None)
        }
        LoweredIfOutcome::Printed => Ok(None),
        LoweredIfOutcome::Returned(value) => Ok(Some(value)),
    }
}

pub(in crate::lowering) fn lower_while_stmt(
    condition: &NirExpr,
    body: &[NirStmt],
    state: &mut LoweringState<'_>,
    bindings: &mut BTreeMap<String, String>,
    const_bindings: &mut BTreeMap<String, NirExpr>,
) -> Result<Option<String>, String> {
    if super::scoped_loop_lowering::lower_scoped_call_while(
        condition,
        body,
        state,
        bindings,
        const_bindings,
    )? {
        return Ok(None);
    }

    if super::owned_loop_lowering::lower_owned_bytes_while(condition, body, state, bindings)? {
        return Ok(None);
    }

    if let Some(prepared) = prepare_post_flow_while(
        condition,
        body,
        &state.pure_helpers,
        &state.inlineable_pure_helpers,
        &state.pure_helper_blocks,
    ) {
        lower_post_flow_while(prepared, state, bindings)?;
        return Ok(None);
    }

    if let Some(prepared) = prepare_async_post_flow_while(
        condition,
        body,
        &state.pure_helpers,
        &state.inlineable_pure_helpers,
        &state.pure_helper_blocks,
    ) {
        lower_async_post_flow_while(prepared, state, bindings)?;
        return Ok(None);
    }

    if let Some(prepared) = prepare_flow_while(
        condition,
        body,
        &state.pure_helpers,
        &state.inlineable_pure_helpers,
        &state.pure_helper_blocks,
    ) {
        lower_flow_while(prepared, state, bindings)?;
        return Ok(None);
    }

    if let Some(prepared) = prepare_async_flow_while(
        condition,
        body,
        &state.pure_helpers,
        &state.inlineable_pure_helpers,
        &state.pure_helper_blocks,
    ) {
        lower_async_flow_while(prepared, state, bindings)?;
        return Ok(None);
    }

    if let Some(prepared) = prepare_chained_while(
        condition,
        body,
        &state.pure_helpers,
        &state.inlineable_pure_helpers,
        &state.pure_helper_blocks,
    ) {
        lower_chained_while(prepared, state, bindings)?;
        return Ok(None);
    }

    if let Some(prepared) = prepare_async_chained_while(
        condition,
        body,
        &state.pure_helpers,
        &state.inlineable_pure_helpers,
        &state.pure_helper_blocks,
    ) {
        lower_async_chained_while(prepared, state, bindings)?;
        return Ok(None);
    }

    if let Some(prepared) = prepare_counted_while(
        condition,
        body,
        &state.pure_helpers,
        &state.inlineable_pure_helpers,
        &state.pure_helper_blocks,
    ) {
        // Prefix temporaries are not permission to discard a carried outer binding.
        if body.iter().any(|stmt| {
            matches!(stmt, NirStmt::Let { name, .. }
            if name != &prepared.binding_name && bindings.contains_key(name))
        }) {
            return Err("counted loop cannot discard an unsupported outer-state update".to_owned());
        }
        lower_counted_while(prepared, state, bindings)?;
        return Ok(None);
    }

    let condition_name = lower_expr(condition, state, bindings)?;
    if let Some(prepared) = prepare_guarded_loop_body(body, &state.pure_helpers) {
        return lower_prepared_loop_body(condition_name, &prepared, state, bindings);
    }

    if let Some(diagnostic) = diagnose_unsupported_prepared_while_carry(
        condition,
        body,
        &state.pure_helpers,
        &state.inlineable_pure_helpers,
        &state.pure_helper_blocks,
    ) {
        return Err(diagnostic);
    }

    if let Some(diagnostic) =
        super::loop_preparation::diagnose_unsupported_pattern_while_shape(condition, body)
    {
        return Err(diagnostic);
    }

    if let Some(diagnostic) = super::loop_preparation::diagnose_unstructured_while_shape(
        condition,
        body,
        &state.pure_helpers,
        &state.inlineable_pure_helpers,
    ) {
        return Err(diagnostic);
    }

    if expr_contains_async_loop_primitive(condition) || stmts_contain_async_loop_primitive(body) {
        return Err(unsupported_async_while_message());
    }

    Err(unsupported_sync_while_message())
}

pub(in crate::lowering) fn stmts_contain_async_loop_primitive(stmts: &[NirStmt]) -> bool {
    stmts.iter().any(stmt_contains_async_loop_primitive)
}

pub(in crate::lowering) fn stmt_contains_async_loop_primitive(stmt: &NirStmt) -> bool {
    match stmt {
        NirStmt::Let { value, .. }
        | NirStmt::Const { value, .. }
        | NirStmt::Print(value)
        | NirStmt::Expr(value)
        | NirStmt::Await(value) => expr_contains_async_loop_primitive(value),
        NirStmt::Return(Some(value)) => expr_contains_async_loop_primitive(value),
        NirStmt::If {
            condition,
            then_body,
            else_body,
        } => {
            expr_contains_async_loop_primitive(condition)
                || stmts_contain_async_loop_primitive(then_body)
                || stmts_contain_async_loop_primitive(else_body)
        }
        NirStmt::While { condition, body } => {
            expr_contains_async_loop_primitive(condition)
                || stmts_contain_async_loop_primitive(body)
        }
        NirStmt::Return(None) | NirStmt::Break | NirStmt::Continue => false,
    }
}

pub(in crate::lowering) fn expr_contains_async_loop_primitive(expr: &NirExpr) -> bool {
    match expr {
        NirExpr::Await(_)
        | NirExpr::CpuSpawn { .. }
        | NirExpr::CpuThreadSpawn { .. }
        | NirExpr::CpuJoin(_)
        | NirExpr::CpuThreadJoin(_)
        | NirExpr::CpuCancel(_)
        | NirExpr::CpuJoinResult(_)
        | NirExpr::CpuThreadJoinResult(_)
        | NirExpr::CpuTaskCompleted(_)
        | NirExpr::CpuTaskTimedOut(_)
        | NirExpr::CpuTaskCancelled(_)
        | NirExpr::CpuTaskFailed(_)
        | NirExpr::CpuTaskValue(_)
        | NirExpr::CpuMutexNew(_)
        | NirExpr::CpuMutexLock(_)
        | NirExpr::CpuMutexUnlock(_)
        | NirExpr::CpuMutexValue(_)
        | NirExpr::CpuMutexCapability { .. }
        | NirExpr::CpuTimeout { .. }
        | NirExpr::CpuReadyAfter { .. } => true,
        NirExpr::Borrow(inner)
        | NirExpr::BorrowEnd(inner)
        | NirExpr::Move(inner)
        | NirExpr::LoadValue(inner)
        | NirExpr::LoadNext(inner)
        | NirExpr::SessionInputByte(inner)
        | NirExpr::BufferLen(inner)
        | NirExpr::CopyBufferOwned(inner)
        | NirExpr::BytesLen(inner)
        | NirExpr::DropBytes(inner)
        | NirExpr::DataReady(inner)
        | NirExpr::DataMoved(inner)
        | NirExpr::DataWindowed(inner)
        | NirExpr::DataValue(inner)
        | NirExpr::DataFreezeWindow(inner)
        | NirExpr::ShaderPassReady(inner)
        | NirExpr::ShaderFrameReady(inner)
        | NirExpr::ShaderValue(inner)
        | NirExpr::NetworkConfigReady(inner)
        | NirExpr::NetworkSendReady(inner)
        | NirExpr::NetworkRecvReady(inner)
        | NirExpr::NetworkAcceptReady(inner)
        | NirExpr::NetworkValue(inner)
        | NirExpr::KernelConfigReady(inner)
        | NirExpr::KernelValue(inner)
        | NirExpr::DataOutputPipe(inner)
        | NirExpr::DataInputPipe(inner)
        | NirExpr::CpuPresentFrame(inner)
        | NirExpr::Free(inner)
        | NirExpr::IsNull(inner)
        | NirExpr::CastI64ToI32(inner)
        | NirExpr::CastI32ToI64(inner)
        | NirExpr::CastI64ToBool(inner)
        | NirExpr::CastBoolToI64(inner)
        | NirExpr::CastI64ToF32(inner)
        | NirExpr::PackF64Word(inner)
        | NirExpr::UnpackF64Word(inner)
        | NirExpr::PackF32Word(inner)
        | NirExpr::UnpackF32Word(inner)
        | NirExpr::CastF32ToI64(inner)
        | NirExpr::CastI64ToF64(inner)
        | NirExpr::CastF64ToI64(inner) => expr_contains_async_loop_primitive(inner),
        NirExpr::DataResult {
            value,
            completion_clock,
            ..
        }
        | NirExpr::ShaderResult {
            value,
            completion_clock,
            ..
        }
        | NirExpr::NetworkResult {
            value,
            completion_clock,
            ..
        }
        | NirExpr::KernelResult {
            value,
            completion_clock,
            ..
        } => {
            expr_contains_async_loop_primitive(value)
                || completion_clock
                    .as_deref()
                    .is_some_and(expr_contains_async_loop_primitive)
        }
        NirExpr::ResultCompletionReceipt { result, .. } => {
            expr_contains_async_loop_primitive(result)
        }
        NirExpr::AllocNode { value, next } => {
            expr_contains_async_loop_primitive(value) || expr_contains_async_loop_primitive(next)
        }
        NirExpr::AllocBuffer { len, fill } => {
            expr_contains_async_loop_primitive(len) || expr_contains_async_loop_primitive(fill)
        }
        NirExpr::LoadAt { buffer, index }
        | NirExpr::DataReadWindow {
            window: buffer,
            index,
        } => {
            expr_contains_async_loop_primitive(buffer) || expr_contains_async_loop_primitive(index)
        }
        NirExpr::DataWriteWindow {
            window,
            index,
            value,
        }
        | NirExpr::StoreAt {
            buffer: window,
            index,
            value,
        } => {
            expr_contains_async_loop_primitive(window)
                || expr_contains_async_loop_primitive(index)
                || expr_contains_async_loop_primitive(value)
        }
        NirExpr::StoreValue { target, value }
        | NirExpr::StoreNext {
            target,
            next: value,
        } => {
            expr_contains_async_loop_primitive(target) || expr_contains_async_loop_primitive(value)
        }
        NirExpr::DataCopyWindow { input, offset, len }
        | NirExpr::DataImmutableWindow { input, offset, len } => {
            expr_contains_async_loop_primitive(input)
                || expr_contains_async_loop_primitive(offset)
                || expr_contains_async_loop_primitive(len)
        }
        NirExpr::DataProfileSendUplink { input, .. }
        | NirExpr::DataProfileSendDownlink { input, .. }
        | NirExpr::FieldAccess { base: input, .. }
        | NirExpr::ShaderProfileRender { packet: input, .. } => {
            expr_contains_async_loop_primitive(input)
        }
        NirExpr::ShaderProfileColorSeed { base, delta, .. }
        | NirExpr::ShaderProfileRadiusSeed { base, delta, .. } => {
            expr_contains_async_loop_primitive(base) || expr_contains_async_loop_primitive(delta)
        }
        NirExpr::ShaderProfileSpeedSeed {
            delta, scale, base, ..
        } => {
            expr_contains_async_loop_primitive(delta)
                || expr_contains_async_loop_primitive(scale)
                || expr_contains_async_loop_primitive(base)
        }
        NirExpr::ShaderProfilePacket {
            color,
            speed,
            radius,
            ..
        } => {
            expr_contains_async_loop_primitive(color)
                || expr_contains_async_loop_primitive(speed)
                || expr_contains_async_loop_primitive(radius)
        }
        NirExpr::Call { args, .. } => args.iter().any(expr_contains_async_loop_primitive),
        NirExpr::MethodCall { receiver, args, .. } => {
            expr_contains_async_loop_primitive(receiver)
                || args.iter().any(expr_contains_async_loop_primitive)
        }
        NirExpr::CpuExternCall { args, .. } => args.iter().any(expr_contains_async_loop_primitive),
        NirExpr::StructLiteral { fields, .. } => fields
            .iter()
            .any(|(_, value)| expr_contains_async_loop_primitive(value)),
        NirExpr::Binary { lhs, rhs, .. } => {
            expr_contains_async_loop_primitive(lhs) || expr_contains_async_loop_primitive(rhs)
        }
        NirExpr::Instantiate { .. }
        | NirExpr::Null
        | NirExpr::Bool(_)
        | NirExpr::Text(_)
        | NirExpr::Int(_)
        | NirExpr::Var(_) => false,
        _ => false,
    }
}
