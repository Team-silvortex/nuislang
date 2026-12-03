use super::*;

pub(in crate::lowering) fn substitute_branch_binding(
    expr: &NirExpr,
    binding_name: &str,
    binding_value: &NirExpr,
) -> NirExpr {
    match expr {
        NirExpr::Var(name) if name == binding_name => binding_value.clone(),
        NirExpr::Await(inner) => NirExpr::Await(Box::new(substitute_branch_binding(
            inner,
            binding_name,
            binding_value,
        ))),
        NirExpr::Borrow(inner) => NirExpr::Borrow(Box::new(substitute_branch_binding(
            inner,
            binding_name,
            binding_value,
        ))),
        NirExpr::BorrowEnd(inner) => NirExpr::BorrowEnd(Box::new(substitute_branch_binding(
            inner,
            binding_name,
            binding_value,
        ))),
        NirExpr::HostBufferHandle(inner) => NirExpr::HostBufferHandle(Box::new(
            substitute_branch_binding(inner, binding_name, binding_value),
        )),
        NirExpr::Move(inner) => NirExpr::Move(Box::new(substitute_branch_binding(
            inner,
            binding_name,
            binding_value,
        ))),
        NirExpr::CastI64ToI32(inner) => NirExpr::CastI64ToI32(Box::new(substitute_branch_binding(
            inner,
            binding_name,
            binding_value,
        ))),
        NirExpr::CastI32ToI64(inner) => NirExpr::CastI32ToI64(Box::new(substitute_branch_binding(
            inner,
            binding_name,
            binding_value,
        ))),
        NirExpr::CastI64ToBool(inner) => NirExpr::CastI64ToBool(Box::new(
            substitute_branch_binding(inner, binding_name, binding_value),
        )),
        NirExpr::CastBoolToI64(inner) => NirExpr::CastBoolToI64(Box::new(
            substitute_branch_binding(inner, binding_name, binding_value),
        )),
        NirExpr::CastI64ToF32(inner) => NirExpr::CastI64ToF32(Box::new(substitute_branch_binding(
            inner,
            binding_name,
            binding_value,
        ))),
        NirExpr::PackF32Word(inner) => NirExpr::PackF32Word(Box::new(substitute_branch_binding(
            inner,
            binding_name,
            binding_value,
        ))),
        NirExpr::UnpackF32Word(inner) => NirExpr::UnpackF32Word(Box::new(
            substitute_branch_binding(inner, binding_name, binding_value),
        )),
        NirExpr::PackF64Word(inner) => NirExpr::PackF64Word(Box::new(substitute_branch_binding(
            inner,
            binding_name,
            binding_value,
        ))),
        NirExpr::UnpackF64Word(inner) => NirExpr::UnpackF64Word(Box::new(
            substitute_branch_binding(inner, binding_name, binding_value),
        )),
        NirExpr::CastF32ToI64(inner) => NirExpr::CastF32ToI64(Box::new(substitute_branch_binding(
            inner,
            binding_name,
            binding_value,
        ))),
        NirExpr::CastI64ToF64(inner) => NirExpr::CastI64ToF64(Box::new(substitute_branch_binding(
            inner,
            binding_name,
            binding_value,
        ))),
        NirExpr::CastF64ToI64(inner) => NirExpr::CastF64ToI64(Box::new(substitute_branch_binding(
            inner,
            binding_name,
            binding_value,
        ))),
        NirExpr::Call { callee, args } => NirExpr::Call {
            callee: callee.clone(),
            args: args
                .iter()
                .map(|arg| substitute_branch_binding(arg, binding_name, binding_value))
                .collect(),
        },
        NirExpr::CpuExternCall {
            abi,
            callee,
            interface,
            args,
        } => NirExpr::CpuExternCall {
            abi: abi.clone(),
            callee: callee.clone(),
            interface: interface.clone(),
            args: args
                .iter()
                .map(|arg| substitute_branch_binding(arg, binding_name, binding_value))
                .collect(),
        },
        NirExpr::MethodCall {
            receiver,
            method,
            args,
        } => NirExpr::MethodCall {
            receiver: Box::new(substitute_branch_binding(
                receiver,
                binding_name,
                binding_value,
            )),
            method: method.clone(),
            args: args
                .iter()
                .map(|arg| substitute_branch_binding(arg, binding_name, binding_value))
                .collect(),
        },
        NirExpr::StructLiteral {
            type_name,
            type_args,
            fields,
        } => NirExpr::StructLiteral {
            type_name: type_name.clone(),
            type_args: type_args.clone(),
            fields: fields
                .iter()
                .map(|(field, value)| {
                    (
                        field.clone(),
                        substitute_branch_binding(value, binding_name, binding_value),
                    )
                })
                .collect(),
        },
        NirExpr::FieldAccess { base, field } => NirExpr::FieldAccess {
            base: Box::new(substitute_branch_binding(base, binding_name, binding_value)),
            field: field.clone(),
        },
        NirExpr::VariantIs { base, variant } => NirExpr::VariantIs {
            base: Box::new(substitute_branch_binding(base, binding_name, binding_value)),
            variant: variant.clone(),
        },
        NirExpr::VariantFieldAccess {
            base,
            variant,
            field,
        } => NirExpr::VariantFieldAccess {
            base: Box::new(substitute_branch_binding(base, binding_name, binding_value)),
            variant: variant.clone(),
            field: field.clone(),
        },
        NirExpr::Binary { op, lhs, rhs } => NirExpr::Binary {
            op: *op,
            lhs: Box::new(substitute_branch_binding(lhs, binding_name, binding_value)),
            rhs: Box::new(substitute_branch_binding(rhs, binding_name, binding_value)),
        },
        NirExpr::LoadValue(inner) => NirExpr::LoadValue(Box::new(substitute_branch_binding(
            inner,
            binding_name,
            binding_value,
        ))),
        NirExpr::LoadNext(inner) => NirExpr::LoadNext(Box::new(substitute_branch_binding(
            inner,
            binding_name,
            binding_value,
        ))),
        NirExpr::BufferLen(inner) => NirExpr::BufferLen(Box::new(substitute_branch_binding(
            inner,
            binding_name,
            binding_value,
        ))),
        NirExpr::SessionInputByte(inner) => NirExpr::SessionInputByte(Box::new(
            substitute_branch_binding(inner, binding_name, binding_value),
        )),
        NirExpr::CopyBufferOwned(inner) => NirExpr::CopyBufferOwned(Box::new(
            substitute_branch_binding(inner, binding_name, binding_value),
        )),
        NirExpr::BytesLen(inner) => NirExpr::BytesLen(Box::new(substitute_branch_binding(
            inner,
            binding_name,
            binding_value,
        ))),
        NirExpr::DropBytes(inner) => NirExpr::DropBytes(Box::new(substitute_branch_binding(
            inner,
            binding_name,
            binding_value,
        ))),
        NirExpr::LoadAt { buffer, index } => NirExpr::LoadAt {
            buffer: Box::new(substitute_branch_binding(
                buffer,
                binding_name,
                binding_value,
            )),
            index: Box::new(substitute_branch_binding(
                index,
                binding_name,
                binding_value,
            )),
        },
        NirExpr::DataReadWindow { window, index } => NirExpr::DataReadWindow {
            window: Box::new(substitute_branch_binding(
                window,
                binding_name,
                binding_value,
            )),
            index: Box::new(substitute_branch_binding(
                index,
                binding_name,
                binding_value,
            )),
        },
        NirExpr::StoreValue { target, value } => NirExpr::StoreValue {
            target: Box::new(substitute_branch_binding(
                target,
                binding_name,
                binding_value,
            )),
            value: Box::new(substitute_branch_binding(
                value,
                binding_name,
                binding_value,
            )),
        },
        NirExpr::StoreNext { target, next } => NirExpr::StoreNext {
            target: Box::new(substitute_branch_binding(
                target,
                binding_name,
                binding_value,
            )),
            next: Box::new(substitute_branch_binding(next, binding_name, binding_value)),
        },
        NirExpr::StoreAt {
            buffer,
            index,
            value,
        } => NirExpr::StoreAt {
            buffer: Box::new(substitute_branch_binding(
                buffer,
                binding_name,
                binding_value,
            )),
            index: Box::new(substitute_branch_binding(
                index,
                binding_name,
                binding_value,
            )),
            value: Box::new(substitute_branch_binding(
                value,
                binding_name,
                binding_value,
            )),
        },
        NirExpr::DataWriteWindow {
            window,
            index,
            value,
        } => NirExpr::DataWriteWindow {
            window: Box::new(substitute_branch_binding(
                window,
                binding_name,
                binding_value,
            )),
            index: Box::new(substitute_branch_binding(
                index,
                binding_name,
                binding_value,
            )),
            value: Box::new(substitute_branch_binding(
                value,
                binding_name,
                binding_value,
            )),
        },
        NirExpr::AllocNode { value, next } => NirExpr::AllocNode {
            value: Box::new(substitute_branch_binding(
                value,
                binding_name,
                binding_value,
            )),
            next: Box::new(substitute_branch_binding(next, binding_name, binding_value)),
        },
        NirExpr::AllocBuffer { len, fill } => NirExpr::AllocBuffer {
            len: Box::new(substitute_branch_binding(len, binding_name, binding_value)),
            fill: Box::new(substitute_branch_binding(fill, binding_name, binding_value)),
        },
        NirExpr::NetworkResult {
            value,
            state,
            completion_clock,
        } => NirExpr::NetworkResult {
            value: Box::new(substitute_branch_binding(
                value,
                binding_name,
                binding_value,
            )),
            state: *state,
            completion_clock: completion_clock.as_deref().map(|clock| {
                Box::new(substitute_branch_binding(
                    clock,
                    binding_name,
                    binding_value,
                ))
            }),
        },
        NirExpr::NetworkConfigReady(inner) => NirExpr::NetworkConfigReady(Box::new(
            substitute_branch_binding(inner, binding_name, binding_value),
        )),
        NirExpr::NetworkSendReady(inner) => NirExpr::NetworkSendReady(Box::new(
            substitute_branch_binding(inner, binding_name, binding_value),
        )),
        NirExpr::NetworkRecvReady(inner) => NirExpr::NetworkRecvReady(Box::new(
            substitute_branch_binding(inner, binding_name, binding_value),
        )),
        NirExpr::NetworkAcceptReady(inner) => NirExpr::NetworkAcceptReady(Box::new(
            substitute_branch_binding(inner, binding_name, binding_value),
        )),
        NirExpr::NetworkValue(inner) => NirExpr::NetworkValue(Box::new(substitute_branch_binding(
            inner,
            binding_name,
            binding_value,
        ))),
        NirExpr::DataResult {
            value,
            state,
            completion_clock,
        } => NirExpr::DataResult {
            value: Box::new(substitute_branch_binding(
                value,
                binding_name,
                binding_value,
            )),
            state: *state,
            completion_clock: completion_clock.as_deref().map(|clock| {
                Box::new(substitute_branch_binding(
                    clock,
                    binding_name,
                    binding_value,
                ))
            }),
        },
        NirExpr::DataReady(inner) => NirExpr::DataReady(Box::new(substitute_branch_binding(
            inner,
            binding_name,
            binding_value,
        ))),
        NirExpr::DataMoved(inner) => NirExpr::DataMoved(Box::new(substitute_branch_binding(
            inner,
            binding_name,
            binding_value,
        ))),
        NirExpr::DataWindowed(inner) => NirExpr::DataWindowed(Box::new(substitute_branch_binding(
            inner,
            binding_name,
            binding_value,
        ))),
        NirExpr::DataValue(inner) => NirExpr::DataValue(Box::new(substitute_branch_binding(
            inner,
            binding_name,
            binding_value,
        ))),
        NirExpr::KernelResult {
            value,
            state,
            completion_clock,
        } => NirExpr::KernelResult {
            value: Box::new(substitute_branch_binding(
                value,
                binding_name,
                binding_value,
            )),
            state: *state,
            completion_clock: completion_clock.as_deref().map(|clock| {
                Box::new(substitute_branch_binding(
                    clock,
                    binding_name,
                    binding_value,
                ))
            }),
        },
        NirExpr::KernelConfigReady(inner) => NirExpr::KernelConfigReady(Box::new(
            substitute_branch_binding(inner, binding_name, binding_value),
        )),
        NirExpr::KernelValue(inner) => NirExpr::KernelValue(Box::new(substitute_branch_binding(
            inner,
            binding_name,
            binding_value,
        ))),
        NirExpr::ShaderResult {
            value,
            state,
            completion_clock,
        } => NirExpr::ShaderResult {
            value: Box::new(substitute_branch_binding(
                value,
                binding_name,
                binding_value,
            )),
            state: *state,
            completion_clock: completion_clock.as_deref().map(|clock| {
                Box::new(substitute_branch_binding(
                    clock,
                    binding_name,
                    binding_value,
                ))
            }),
        },
        NirExpr::ShaderPassReady(inner) => NirExpr::ShaderPassReady(Box::new(
            substitute_branch_binding(inner, binding_name, binding_value),
        )),
        NirExpr::ShaderFrameReady(inner) => NirExpr::ShaderFrameReady(Box::new(
            substitute_branch_binding(inner, binding_name, binding_value),
        )),
        NirExpr::ShaderValue(inner) => NirExpr::ShaderValue(Box::new(substitute_branch_binding(
            inner,
            binding_name,
            binding_value,
        ))),
        NirExpr::ResultCompletionReceipt {
            family,
            field,
            result,
        } => NirExpr::ResultCompletionReceipt {
            family: *family,
            field: *field,
            result: Box::new(substitute_branch_binding(
                result,
                binding_name,
                binding_value,
            )),
        },
        _ => expr.clone(),
    }
}

pub(in crate::lowering) fn substitute_prepared_terminal_branch(
    branch: PreparedTerminalBranch,
    binding_name: &str,
    binding_value: &NirExpr,
) -> PreparedTerminalBranch {
    match branch {
        PreparedTerminalBranch::Return(returned) => PreparedTerminalBranch::Return(
            substitute_branch_binding(&returned, binding_name, binding_value),
        ),
        PreparedTerminalBranch::DropOwnedBytesReturn { bytes, returned } => {
            PreparedTerminalBranch::DropOwnedBytesReturn {
                bytes: substitute_branch_binding(&bytes, binding_name, binding_value),
                returned: substitute_branch_binding(&returned, binding_name, binding_value),
            }
        }
        PreparedTerminalBranch::PrintReturn { print, returned } => {
            PreparedTerminalBranch::PrintReturn {
                print: substitute_branch_binding(&print, binding_name, binding_value),
                returned: substitute_branch_binding(&returned, binding_name, binding_value),
            }
        }
        PreparedTerminalBranch::HostCallReturn { calls, returned } => {
            PreparedTerminalBranch::HostCallReturn {
                calls: calls
                    .into_iter()
                    .map(|call| PreparedHostCall {
                        result_name: call.result_name,
                        abi: call.abi,
                        callee: call.callee,
                        args: call
                            .args
                            .iter()
                            .map(|arg| substitute_branch_binding(arg, binding_name, binding_value))
                            .collect(),
                    })
                    .collect(),
                returned: substitute_prepared_host_call_return(
                    returned,
                    binding_name,
                    binding_value,
                ),
            }
        }
    }
}

pub(in crate::lowering) fn substitute_prepared_loop_body(
    body: PreparedLoopBody,
    binding_name: &str,
    binding_value: &NirExpr,
) -> PreparedLoopBody {
    match body {
        PreparedLoopBody::Break => PreparedLoopBody::Break,
        PreparedLoopBody::Continue => PreparedLoopBody::Continue,
        PreparedLoopBody::PrintBreak { print } => PreparedLoopBody::PrintBreak {
            print: substitute_branch_binding(&print, binding_name, binding_value),
        },
        PreparedLoopBody::PrintContinue { print } => PreparedLoopBody::PrintContinue {
            print: substitute_branch_binding(&print, binding_name, binding_value),
        },
        PreparedLoopBody::Return { returned } => PreparedLoopBody::Return {
            returned: substitute_branch_binding(&returned, binding_name, binding_value),
        },
        PreparedLoopBody::PrintReturn { print, returned } => PreparedLoopBody::PrintReturn {
            print: substitute_branch_binding(&print, binding_name, binding_value),
            returned: substitute_branch_binding(&returned, binding_name, binding_value),
        },
        PreparedLoopBody::Branch {
            condition,
            then_body,
            else_body,
        } => PreparedLoopBody::Branch {
            condition: substitute_branch_binding(&condition, binding_name, binding_value),
            then_body: Box::new(substitute_prepared_loop_body(
                *then_body,
                binding_name,
                binding_value,
            )),
            else_body: Box::new(substitute_prepared_loop_body(
                *else_body,
                binding_name,
                binding_value,
            )),
        },
    }
}

pub(in crate::lowering) fn substitute_stmt_bindings(
    stmt: &NirStmt,
    bindings: &[(String, NirExpr)],
) -> NirStmt {
    fn substitute_stmt_sequence(
        stmts: &[NirStmt],
        binding_name: &str,
        binding_value: &NirExpr,
    ) -> Vec<NirStmt> {
        let mut shadowed = false;
        stmts
            .iter()
            .map(|stmt| {
                let substituted = if shadowed {
                    stmt.clone()
                } else {
                    substitute_stmt_binding(stmt, binding_name, binding_value)
                };
                if matches!(
                    stmt,
                    NirStmt::Let { name, .. } | NirStmt::Const { name, .. }
                        if name == binding_name
                ) {
                    shadowed = true;
                }
                substituted
            })
            .collect()
    }

    fn substitute_stmt_binding(
        stmt: &NirStmt,
        binding_name: &str,
        binding_value: &NirExpr,
    ) -> NirStmt {
        match stmt {
            NirStmt::Let { name, ty, value } => NirStmt::Let {
                name: name.clone(),
                ty: ty.clone(),
                value: substitute_branch_binding(value, binding_name, binding_value),
            },
            NirStmt::Const { name, ty, value } => NirStmt::Const {
                name: name.clone(),
                ty: ty.clone(),
                value: substitute_branch_binding(value, binding_name, binding_value),
            },
            NirStmt::Expr(expr) => {
                NirStmt::Expr(substitute_branch_binding(expr, binding_name, binding_value))
            }
            NirStmt::Return(Some(expr)) => NirStmt::Return(Some(substitute_branch_binding(
                expr,
                binding_name,
                binding_value,
            ))),
            NirStmt::If {
                condition,
                then_body,
                else_body,
            } => NirStmt::If {
                condition: substitute_branch_binding(condition, binding_name, binding_value),
                then_body: substitute_stmt_sequence(then_body, binding_name, binding_value),
                else_body: substitute_stmt_sequence(else_body, binding_name, binding_value),
            },
            NirStmt::While { condition, body } => NirStmt::While {
                condition: substitute_branch_binding(condition, binding_name, binding_value),
                body: substitute_stmt_sequence(body, binding_name, binding_value),
            },
            _ => stmt.clone(),
        }
    }

    bindings
        .iter()
        .fold(stmt.clone(), |current, (binding_name, binding_value)| {
            substitute_stmt_binding(&current, binding_name, binding_value)
        })
}

pub(in crate::lowering) fn prepare_terminal_branch(
    stmts: &[NirStmt],
    pure_helpers: &BTreeSet<String>,
) -> Option<PreparedTerminalBranch> {
    if let [NirStmt::If {
        condition,
        then_body,
        else_body,
    }, tail @ ..] = stmts
    {
        if else_body.is_empty() {
            if let (
                [NirStmt::Return(Some(matched)) | NirStmt::Expr(matched)],
                [NirStmt::Return(Some(unmatched)) | NirStmt::Expr(unmatched)],
            ) = (then_body.as_slice(), tail)
            {
                if let Some((call, returned)) =
                    prepare_host_call_compare_return(condition, matched, unmatched, pure_helpers)
                {
                    return Some(PreparedTerminalBranch::HostCallReturn {
                        calls: vec![call],
                        returned,
                    });
                }
            }
        }
    }
    if let [binding @ (NirStmt::Let { .. } | NirStmt::Const { .. }), tail @ ..] = stmts {
        if let Some((name, value)) = extract_pure_branch_binding(binding, pure_helpers) {
            let prepared = prepare_terminal_branch(tail, pure_helpers)?;
            return Some(substitute_prepared_terminal_branch(prepared, &name, &value));
        }
    }

    match stmts {
        [NirStmt::Return(Some(value))] | [NirStmt::Expr(value)] => {
            if !is_terminal_branch_pure_expr(value, pure_helpers) {
                return None;
            }
            Some(PreparedTerminalBranch::Return(value.clone()))
        }
        [NirStmt::Expr(NirExpr::DropBytes(bytes)), NirStmt::Return(Some(returned))] => {
            if !is_terminal_branch_pure_expr(returned, pure_helpers) {
                return None;
            }
            Some(PreparedTerminalBranch::DropOwnedBytesReturn {
                bytes: bytes.as_ref().clone(),
                returned: returned.clone(),
            })
        }
        [NirStmt::Print(print), NirStmt::Return(Some(returned))]
        | [NirStmt::Print(print), NirStmt::Expr(returned)] => {
            if !is_terminal_branch_pure_expr(print, pure_helpers)
                || !is_terminal_branch_pure_expr(returned, pure_helpers)
            {
                return None;
            }
            Some(PreparedTerminalBranch::PrintReturn {
                print: print.clone(),
                returned: returned.clone(),
            })
        }
        [calls @ .., NirStmt::Return(Some(returned)) | NirStmt::Expr(returned)]
            if !calls.is_empty() && calls.len() <= 8 =>
        {
            if !is_terminal_branch_pure_expr(returned, pure_helpers) {
                return None;
            }
            let prepared_calls = calls
                .iter()
                .map(prepare_guard_host_call_stmt)
                .collect::<Option<Vec<_>>>()?;
            let effect_bindings = prepared_calls
                .iter()
                .filter_map(|(name, _)| name.as_deref())
                .collect::<BTreeSet<_>>();
            let returned = if expr_references_names(returned, &effect_bindings) {
                prepare_host_call_computed_return(returned, &effect_bindings)?
            } else {
                PreparedHostCallReturn::Expr(returned.clone())
            };
            if matches!(returned, PreparedHostCallReturn::Expr(_))
                && expr_references_names(
                    match &returned {
                        PreparedHostCallReturn::Expr(expr) => expr,
                        PreparedHostCallReturn::CompareCallResult { .. }
                        | PreparedHostCallReturn::WriteFlushExitCode { .. } => unreachable!(),
                    },
                    &effect_bindings,
                )
            {
                return None;
            }
            Some(PreparedTerminalBranch::HostCallReturn {
                calls: prepared_calls.into_iter().map(|(_, call)| call).collect(),
                returned,
            })
        }
        _ => None,
    }
}

fn substitute_prepared_host_call_return(
    returned: PreparedHostCallReturn,
    binding_name: &str,
    binding_value: &NirExpr,
) -> PreparedHostCallReturn {
    match returned {
        PreparedHostCallReturn::Expr(expr) => PreparedHostCallReturn::Expr(
            substitute_branch_binding(&expr, binding_name, binding_value),
        ),
        PreparedHostCallReturn::CompareCallResult {
            result_name,
            op,
            expected,
            matched,
            unmatched,
        } => PreparedHostCallReturn::CompareCallResult {
            result_name,
            op,
            expected: Box::new(substitute_branch_binding(
                &expected,
                binding_name,
                binding_value,
            )),
            matched: Box::new(substitute_branch_binding(
                &matched,
                binding_name,
                binding_value,
            )),
            unmatched: Box::new(substitute_branch_binding(
                &unmatched,
                binding_name,
                binding_value,
            )),
        },
        PreparedHostCallReturn::WriteFlushExitCode {
            write_name,
            flush_name,
            offset,
        } => PreparedHostCallReturn::WriteFlushExitCode {
            write_name,
            flush_name,
            offset,
        },
    }
}
