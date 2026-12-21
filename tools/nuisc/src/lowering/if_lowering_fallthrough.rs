use super::*;
use crate::lowering::body_lowering::{local_select_inputs, scalar_return_type};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Exits {
    Never,
    Sometimes,
    Always,
}

fn exits(body: &[NirStmt]) -> Exits {
    use Exits::*;
    let mut result = Never;
    for stmt in body {
        match stmt {
            NirStmt::Return(_) => return Always,
            NirStmt::If {
                then_body,
                else_body,
                ..
            } => match (exits(then_body), exits(else_body)) {
                (Always, Always) => return Always,
                (Never, Never) => {}
                _ => result = Sometimes,
            },
            _ => {}
        }
    }
    result
}

// Neither arm has a complete return value on its own. That does not mean
// that both arms are binding-only: a nested guard may already have exited.
pub(super) fn needs_join(stmts: &[NirStmt]) -> bool {
    use Exits::*;
    let [NirStmt::If {
        then_body,
        else_body,
        ..
    }, _, ..] = stmts
    else {
        return false;
    };
    matches!(
        (exits(then_body), exits(else_body)),
        (Sometimes, Never | Sometimes) | (Never, Sometimes)
    )
}

fn selectable(stmts: &[NirStmt], bindings: &BTreeMap<String, String>) -> bool {
    stmts.iter().all(|stmt| match stmt {
        NirStmt::Return(Some(value)) => local_select_inputs([value], bindings),
        NirStmt::If {
            condition,
            then_body,
            else_body,
        } => {
            local_select_inputs([condition], bindings)
                && selectable(then_body, bindings)
                && selectable(else_body, bindings)
        }
        _ => false,
    })
}

pub(super) fn lower(
    stmts: &[NirStmt],
    state: &mut LoweringState<'_>,
    bindings: &BTreeMap<String, String>,
) -> Result<Option<String>, String> {
    if !scalar_return_type(state) || exits(stmts) != Exits::Always || !selectable(stmts, bindings) {
        return Ok(None);
    }
    emit(stmts, None, state, bindings)
}

// A fallthrough leaf references the same already-lowered continuation as
// its sibling. Only the local, non-trapping scalar subset may be speculated.
fn emit(
    stmts: &[NirStmt],
    mut continuation: Option<String>,
    state: &mut LoweringState<'_>,
    bindings: &BTreeMap<String, String>,
) -> Result<Option<String>, String> {
    for stmt in stmts.iter().rev() {
        continuation = Some(match stmt {
            NirStmt::Return(Some(value)) => lower_expr(value, state, bindings)?,
            NirStmt::If {
                condition,
                then_body,
                else_body,
            } => {
                let test = lower_expr(condition, state, bindings)?;
                let Some(left) = emit(then_body, continuation.clone(), state, bindings)? else {
                    return Ok(None);
                };
                let Some(right) = emit(else_body, continuation, state, bindings)? else {
                    return Ok(None);
                };
                lower_select(test, left, right, state)?
            }
            _ => return Ok(None),
        });
    }
    Ok(continuation)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_guard_return_checks_both_arms_and_the_continuation_before_emitting() {
        let bindings = BTreeMap::from([("ok".to_owned(), "arg_ok".to_owned())]);
        let ok = NirExpr::Var("ok".into());
        let branch = |condition, value| NirStmt::If {
            condition,
            then_body: vec![NirStmt::Return(Some(value))],
            else_body: vec![],
        };
        let tree = |condition, value, tail| {
            [
                NirStmt::If {
                    condition: ok.clone(),
                    then_body: vec![branch(condition, NirExpr::Int(1))],
                    else_body: vec![branch(ok.clone(), value)],
                },
                NirStmt::Return(Some(tail)),
            ]
        };
        let n = NirExpr::Int(42);
        let safe = tree(ok.clone(), n.clone(), n.clone());
        assert!(needs_join(&safe));
        assert!(selectable(&safe, &bindings));
        assert!(!needs_join(&safe[..1]));

        let read = NirExpr::SessionInputByte(Box::new(NirExpr::Int(0)));
        let call = NirExpr::Call {
            callee: "get".into(),
            args: vec![],
        };
        let checked = NirExpr::Binary {
            op: NirBinaryOp::Div,
            lhs: Box::new(n.clone()),
            rhs: Box::new(NirExpr::Int(0)),
        };
        for expr in [read, call, checked, NirExpr::Var("unknown".into())] {
            assert!(!selectable(
                &tree(expr.clone(), n.clone(), n.clone()),
                &bindings
            ));
            assert!(!selectable(
                &tree(ok.clone(), expr.clone(), n.clone()),
                &bindings
            ));
            assert!(!selectable(&tree(ok.clone(), n.clone(), expr), &bindings));
        }
    }
}
