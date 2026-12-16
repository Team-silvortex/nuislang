use super::*;
use branches::{collect_bindings, fresh_name};
use control_values::collect_inputs as collect_expr_inputs;

#[path = "scalar_control_hygiene.rs"]
mod hygiene;

#[cfg(test)]
#[path = "scalar_control_tests.rs"]
mod tests;

pub(super) fn outline(
    module: &mut NirModule,
    retained: &BTreeSet<String>,
    names: &mut BTreeSet<String>,
    helpers: &mut Vec<NirFunction>,
    guarded: &mut BTreeSet<String>,
    catalog: &ScalarHelpers,
    layouts: &impl control_values::ValueLayouts,
) {
    for function in &mut module.functions {
        // A registered leading guard is already a complete control boundary.
        // Re-extracting it would move its predicate before the required guard.
        if guarded.contains(&function.name)
            || !retained.contains(&function.name)
            || !catalog.contains_key(&function.name)
            || !function
                .body
                .iter()
                .any(|stmt| matches!(stmt, NirStmt::If { .. }))
        {
            continue;
        }
        outline_function(function, names, helpers, guarded, catalog, layouts);
    }
}

// A checked worker returning the same record can be outside the pure
// catalog (e.g. it matches a Result). Keep it opaque. The control builder
// needs only the ready record and the integer selector for this whole tree.
// Do not grant either function purity or introduce a speculative call.
pub(super) fn outline_record_dispatches(
    module: &mut NirModule,
    checked: &BTreeSet<String>,
    names: &mut BTreeSet<String>,
    helpers: &mut Vec<NirFunction>,
    guarded: &mut BTreeSet<String>,
    catalog: &ScalarHelpers,
    layouts: &impl control_values::ValueLayouts,
) {
    let mut workers = BTreeMap::new();
    for function in &module.functions {
        let [input] = function.params.as_slice() else {
            continue;
        };
        if !function.is_async
            && function.generic_params.is_empty()
            && function.where_bounds.is_empty()
            && checked.contains(&function.name)
            && function.return_type.as_ref() == Some(&input.ty)
            && control_values::supported_type(&input.ty, layouts)
            && layouts.fields(&input.ty.name).is_some()
        {
            workers.insert(function.name.clone(), input.ty.clone());
        }
    }
    if workers.is_empty() {
        return;
    }
    for function in &mut module.functions {
        if !guarded.contains(&function.name) && record_dispatch(function, &workers) {
            outline_function(function, names, helpers, guarded, catalog, layouts);
        }
    }
}

fn record_dispatch(function: &NirFunction, workers: &BTreeMap<String, NirTypeRef>) -> bool {
    let [input, kind] = function.params.as_slice() else {
        return false;
    };
    let Some((NirStmt::Return(Some(tail)), guards)) = function.body.split_last() else {
        return false;
    };
    // Use the conditional return tree's 32-statement budget. Count the
    // final return and both statements in each guard.
    const MAX_STATEMENTS: usize = 32;
    if guards.is_empty()
        || guards.len() > (MAX_STATEMENTS - 1) / 2
        || function.is_async
        || !function.generic_params.is_empty()
        || !function.where_bounds.is_empty()
        || kind.ty != scalar_type("i64")
        || function.return_type.as_ref() != Some(&input.ty)
    {
        return false;
    }
    let argument = |expr: &NirExpr| matches!(expr, NirExpr::Var(name) if name == &input.name);
    let call = |expr: &NirExpr| {
        let NirExpr::Call { callee, args } = expr else {
            return false;
        };
        workers.get(callee) == Some(&input.ty)
            && matches!(args.as_slice(), [value] if argument(value))
    };
    (argument(tail) || call(tail))
        && guards.iter().all(|stmt| {
            let NirStmt::If {
                condition:
                    NirExpr::Binary {
                        op: NirBinaryOp::Eq,
                        lhs,
                        rhs,
                    },
                then_body,
                else_body,
            } = stmt
            else {
                return false;
            };
            matches!(lhs.as_ref(), NirExpr::Var(name) if name == &kind.name)
                && matches!(rhs.as_ref(), NirExpr::Int(_))
                && matches!(then_body.as_slice(), [NirStmt::Return(Some(value))] if call(value))
                && else_body.is_empty()
        })
}

fn outline_function(
    function: &mut NirFunction,
    names: &mut BTreeSet<String>,
    helpers: &mut Vec<NirFunction>,
    guarded: &mut BTreeSet<String>,
    catalog: &ScalarHelpers,
    layouts: &impl control_values::ValueLayouts,
) {
    let scope = function
        .params
        .iter()
        .map(|p| (p.name.clone(), p.ty.clone()))
        .collect::<Scope>();
    let mut bindings = scope.keys().cloned().collect();
    collect_bindings(&function.body, &mut bindings);
    let mut builder = Builder {
        names,
        helpers,
        guarded,
        catalog,
        layouts,
        bindings,
        result: function
            .return_type
            .clone()
            .expect("admitted control result"),
    };
    function.body = builder.block(std::mem::take(&mut function.body), scope, None);
}

struct Builder<'a, L> {
    names: &'a mut BTreeSet<String>,
    helpers: &'a mut Vec<NirFunction>,
    guarded: &'a mut BTreeSet<String>,
    catalog: &'a ScalarHelpers,
    layouts: &'a L,
    bindings: BTreeSet<String>,
    result: NirTypeRef,
}

impl<L: control_values::ValueLayouts> Builder<'_, L> {
    fn block(
        &mut self,
        body: Vec<NirStmt>,
        mut scope: Scope,
        continuation: Option<NirExpr>,
    ) -> Vec<NirStmt> {
        let mut output = Vec::new();
        let mut stmts = body.into_iter();
        while let Some(mut stmt) = stmts.next() {
            if let Some(join) = scalar_joins::iteration::declaration(
                &stmt,
                &scope,
                stmts.as_slice(),
                self.catalog,
                self.layouts,
            ) {
                let value = self.joined_value(&join, &scope);
                scope.insert(join.name.to_owned(), join.ty.clone());
                output.push(NirStmt::Let {
                    name: join.name.to_owned(),
                    ty: Some(join.ty.clone()),
                    value,
                });
                continue;
            }
            if let Some(join) = scalar_joins::iteration::prefixed_declaration(
                &stmt,
                &scope,
                stmts.as_slice(),
                self.catalog,
                self.layouts,
            ) {
                let value = self.prefixed_joined_value(&join, &scope);
                scope.insert(join.name.to_owned(), join.ty.clone());
                output.push(NirStmt::Let {
                    name: join.name.to_owned(),
                    ty: Some(join.ty.clone()),
                    value,
                });
                continue;
            }
            match stmt {
                NirStmt::Let {
                    ref name,
                    ref mut value,
                    ..
                }
                | NirStmt::Const {
                    ref name,
                    ref mut value,
                    ..
                } => {
                    let ty = control_values::value_type(value, &scope, self.catalog, self.layouts)
                        .expect("admitted scalar binding");
                    self.logical_value(value, &scope);
                    scope.insert(name.clone(), ty);
                    output.push(stmt);
                }
                NirStmt::Return(ref mut value) => {
                    if let Some(value) = value {
                        self.logical_value(value, &scope);
                    }
                    output.push(stmt);
                    return output;
                }
                // Preserve the loop as a control boundary. Its admitted update
                // changes existing value bindings, not the lexical type scope.
                NirStmt::While { .. } => output.push(stmt),
                // Only the separate iteration-effect profile admits these.
                NirStmt::Print(_) => output.push(stmt),
                NirStmt::If {
                    condition,
                    mut then_body,
                    mut else_body,
                } => {
                    let tail = stmts.collect::<Vec<_>>();
                    let single_use = has_single_continuation_use(&then_body, &else_body);
                    // Move a suffix only into its sole generated use after making
                    // arm-local bindings hygienic. Multi-use work stays shared.
                    let next = match tail.as_slice() {
                        [] => continuation,
                        [NirStmt::Return(Some(value))] if is_atom(value) => Some(value.clone()),
                        [NirStmt::Return(Some(value))] if single_use => Some(value.clone()),
                        _ if single_use => {
                            hygiene::prepare_arms(
                                &mut then_body,
                                &mut else_body,
                                &tail,
                                &scope,
                                &mut self.bindings,
                            );
                            append_single_use_tail(&mut then_body, &mut else_body, tail);
                            continuation
                        }
                        _ => {
                            let body = self.block(tail, scope.clone(), continuation);
                            Some(self.function("__nuis_scalar_continue", body, &scope, false))
                        }
                    };
                    let predicate = fresh_name("__nuis_scalar_condition", &mut self.bindings);
                    // Admission proves types and calls, not eagerness. Preserve
                    // logical RHS guards when materializing this condition.
                    let condition = logical_conditions::predicate(
                        condition,
                        &scope,
                        self.names,
                        self.helpers,
                        self.guarded,
                    );
                    output.push(NirStmt::Let {
                        name: predicate.clone(),
                        ty: Some(scalar_type("bool")),
                        value: condition,
                    });
                    scope.insert(predicate.clone(), scalar_type("bool"));
                    let mut values = Vec::new();
                    for (selected, arm) in [(true, then_body), (false, else_body)] {
                        // Existing values need no speculative work or allocation. Keep
                        // calls, projections and constructors behind their original guard.
                        let atom = match arm.as_slice() {
                            [NirStmt::Return(Some(value))] if is_atom(value) => Some(value),
                            [] => next.as_ref().filter(|value| is_atom(value)),
                            _ => None,
                        };
                        if let Some(value) = atom {
                            values.push(value.clone());
                            continue;
                        }
                        let default = control_values::zero_value(&self.result, self.layouts);
                        let mut body = vec![NirStmt::If {
                            condition: NirExpr::Binary {
                                op: NirBinaryOp::Ne,
                                lhs: Box::new(NirExpr::Var(predicate.clone())),
                                rhs: Box::new(NirExpr::Bool(selected)),
                            },
                            then_body: vec![NirStmt::Return(Some(default))],
                            else_body: vec![],
                        }];
                        body.extend(self.block(arm, scope.clone(), next.clone()));
                        let call = self.function("__nuis_scalar_branch", body, &scope, true);
                        let name = fresh_name("__nuis_scalar_result", &mut self.bindings);
                        output.push(NirStmt::Let {
                            name: name.clone(),
                            ty: Some(self.result.clone()),
                            value: call,
                        });
                        values.push(NirExpr::Var(name));
                    }
                    // Remaining calls receive only captured values and return before
                    // unselected work. The select chooses ready atoms or guarded results.
                    output.push(NirStmt::If {
                        condition: NirExpr::Var(predicate),
                        then_body: vec![NirStmt::Return(Some(values.remove(0)))],
                        else_body: vec![NirStmt::Return(Some(values.remove(0)))],
                    });
                    return output;
                }
                _ => unreachable!("only admitted scalar control flow is outlined"),
            }
        }
        output.push(NirStmt::Return(Some(
            continuation.expect("validated fallthrough continuation"),
        )));
        output
    }

    fn logical_value(&mut self, value: &mut NirExpr, scope: &Scope) {
        if matches!(
            value,
            NirExpr::Binary {
                op: NirBinaryOp::And
                    | NirBinaryOp::Or
                    | NirBinaryOp::Eq
                    | NirBinaryOp::Ne
                    | NirBinaryOp::Xor,
                ..
            }
        ) || control_values::has_logical_record_fields(value)
        {
            // Lower before introducing the binding, at its original statement/field.
            *value = logical_conditions::predicate(
                value.clone(),
                scope,
                self.names,
                self.helpers,
                self.guarded,
            );
        }
    }

    fn joined_value(&mut self, join: &scalar_joins::Declaration<'_>, scope: &Scope) -> NirExpr {
        self.joined_body(
            join.ty,
            join.condition,
            vec![NirStmt::Return(Some(join.yes.clone()))],
            vec![NirStmt::Return(Some(join.no.clone()))],
            scope,
        )
    }

    fn prefixed_joined_value(
        &mut self,
        join: &scalar_joins::prefixed::Declaration<'_>,
        scope: &Scope,
    ) -> NirExpr {
        let returning = |source: &[NirStmt]| {
            let mut body = source.to_vec();
            let NirStmt::Let { value, .. } = body.pop().expect("admitted join destination") else {
                unreachable!("admitted typed join destination");
            };
            body.push(NirStmt::Return(Some(value)));
            body
        };
        self.joined_body(
            join.ty,
            join.condition,
            returning(join.yes),
            returning(join.no),
            scope,
        )
    }

    fn joined_body(
        &mut self,
        ty: &NirTypeRef,
        condition: &NirExpr,
        then_body: Vec<NirStmt>,
        else_body: Vec<NirStmt>,
        scope: &Scope,
    ) -> NirExpr {
        // Build a value-returning boundary before resuming the owner's suffix.
        // The ordinary scalar control builder guards calls, rather than eagerly
        // evaluating both operands and selecting after their effects occurred.
        let owner_result = std::mem::replace(&mut self.result, ty.clone());
        let body = self.block(
            vec![NirStmt::If {
                condition: condition.clone(),
                then_body,
                else_body,
            }],
            scope.clone(),
            None,
        );
        let value = self.function("__nuis_scalar_value_join", body, scope, false);
        self.result = owner_result;
        value
    }

    fn function(
        &mut self,
        prefix: &str,
        body: Vec<NirStmt>,
        scope: &Scope,
        guarded: bool,
    ) -> NirExpr {
        let mut inputs = BTreeSet::new();
        collect_inputs(&body, &mut inputs);
        let params = captured_params(inputs, scope);
        let args = params
            .iter()
            .map(|param| NirExpr::Var(param.name.clone()))
            .collect();
        let name = fresh_name(prefix, self.names);
        let mut function = helper(name.clone(), params, body);
        function.return_type = Some(self.result.clone());
        if guarded {
            self.guarded.insert(name.clone());
        }
        self.helpers.push(function);
        NirExpr::Call { callee: name, args }
    }
}

fn is_atom(value: &NirExpr) -> bool {
    matches!(value, NirExpr::Int(_) | NirExpr::Bool(_) | NirExpr::Var(_))
}

fn has_single_continuation_use(then_body: &[NirStmt], else_body: &[NirStmt]) -> bool {
    // Count generated uses in block(), not runtime paths. A nonempty suffix
    // is moved once or shared once; terminal fallthroughs can duplicate a value.
    let mut pending = vec![then_body, else_body];
    let mut uses = 0;
    while let Some(body) = pending.pop() {
        let boundary = body
            .iter()
            .enumerate()
            .find(|(_, stmt)| matches!(stmt, NirStmt::If { .. } | NirStmt::Return(_)));
        match boundary {
            Some((
                index,
                NirStmt::If {
                    then_body,
                    else_body,
                    ..
                },
            )) => {
                let tail = &body[index + 1..];
                if tail.is_empty() {
                    pending.extend([then_body.as_slice(), else_body.as_slice()]);
                } else {
                    pending.push(tail);
                }
            }
            Some((_, NirStmt::Return(_))) => {}
            None => {
                uses += 1;
                if uses > 1 {
                    return false;
                }
            }
            _ => unreachable!("only branch/return boundaries are selected"),
        }
    }
    uses == 1
}

fn append_single_use_tail(
    then_body: &mut Vec<NirStmt>,
    else_body: &mut Vec<NirStmt>,
    tail: Vec<NirStmt>,
) {
    // Follow the same sharing boundaries as has_single_continuation_use. Moving
    // the owned tail avoids cloning it into returning or mutually exclusive arms.
    let mut pending = vec![(then_body, 0), (else_body, 0)];
    while let Some((body, start)) = pending.pop() {
        let boundary = (start..body.len())
            .find(|&index| matches!(body[index], NirStmt::If { .. } | NirStmt::Return(_)));
        match boundary {
            None => {
                body.extend(tail);
                return;
            }
            Some(index) if matches!(body[index], NirStmt::Return(_)) => {}
            Some(index) if index + 1 < body.len() => pending.push((body, index + 1)),
            Some(index) => {
                let NirStmt::If {
                    then_body,
                    else_body,
                    ..
                } = &mut body[index]
                else {
                    unreachable!("only branch/return boundaries are selected")
                };
                pending.extend([(then_body, 0), (else_body, 0)]);
            }
        }
    }
    unreachable!("validated single continuation use")
}

fn collect_inputs(body: &[NirStmt], inputs: &mut BTreeSet<String>) {
    for stmt in body {
        match stmt {
            NirStmt::Let { value, .. }
            | NirStmt::Const { value, .. }
            | NirStmt::Print(value)
            | NirStmt::Expr(value)
            | NirStmt::Return(Some(value)) => collect_expr_inputs(value, inputs),
            NirStmt::If {
                condition,
                then_body,
                else_body,
            } => {
                collect_expr_inputs(condition, inputs);
                collect_inputs(then_body, inputs);
                collect_inputs(else_body, inputs);
            }
            NirStmt::While { condition, body } => {
                collect_expr_inputs(condition, inputs);
                collect_inputs(body, inputs);
            }
            // Loop outlining keeps exits inside the driver boundary. They
            // carry no expression inputs, but may occur in a scalar branch.
            NirStmt::Break | NirStmt::Continue => {}
            _ => unreachable!("normalized scalar body"),
        }
    }
}
