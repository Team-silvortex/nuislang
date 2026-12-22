use super::{AssignmentOp, AstExpr, AstStmt, Parser};
use std::sync::Once;

extern "C" {
    fn nuis_fn_assignment_statement_step_v1(site: i64, width: i64, shape: i64) -> i64;
}

const INVALID: &str = "invalid native assignment statement transition";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i64)]
enum Site {
    Failed,
    Postfix,
    Full,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i64)]
enum Shape {
    Value,
    Index,
    Call,
    Print,
}

fn shape(expr: &AstExpr) -> Shape {
    match expr {
        AstExpr::Call {
            callee,
            generic_args,
            args,
        } if callee == "load_at" && generic_args.is_empty() && args.len() == 2 => Shape::Index,
        AstExpr::Call { callee, .. } if callee == "print" => Shape::Print,
        AstExpr::Call { .. } | AstExpr::Invoke { .. } | AstExpr::MethodCall { .. } => Shape::Call,
        _ => Shape::Value,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i64)]
enum Action {
    RewindError = 1,
    RewindPrefix,
    Assign,
    Update,
    StoreIndex,
    UpdateIndex,
    LateAssign,
    Expression,
    Call,
    Print,
}

// In particular, a failed probe cannot commit, and a complete expression
// can only take a single '='. The width comes from the checked operator leaf.
fn decode(site: Site, width: usize, form: Shape, tag: i64) -> Result<Action, String> {
    use Action::*;
    match (site, width, form, tag) {
        (Site::Failed, 0, Shape::Value, 1) => Ok(RewindError),
        (Site::Postfix, 0, _, 2) => Ok(RewindPrefix),
        (Site::Postfix, 1, f, 3) if f != Shape::Index => Ok(Assign),
        (Site::Postfix, 2, f, 4) if f != Shape::Index => Ok(Update),
        (Site::Postfix, 1, Shape::Index, 5) => Ok(StoreIndex),
        (Site::Postfix, 2, Shape::Index, 6) => Ok(UpdateIndex),
        (Site::Full, 1, _, 7) => Ok(LateAssign),
        (Site::Full, 0 | 2, Shape::Value | Shape::Index, 8) => Ok(Expression),
        (Site::Full, 0 | 2, Shape::Call, 9) => Ok(Call),
        (Site::Full, 0 | 2, Shape::Print, 10) => Ok(Print),
        _ => Err(INVALID.into()),
    }
}

fn step(site: Site, width: usize, form: Shape) -> Result<Action, String> {
    let tag =
        unsafe { nuis_fn_assignment_statement_step_v1(site as i64, width as i64, form as i64) };
    let action = decode(site, width, form, tag)?;
    static FIRST: [Once; 10] = [const { Once::new() }; 10];
    let index = action as usize - 1;
    FIRST[index].call_once(|| {
        if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
            let label = [
                "rewind-error",
                "rewind-prefix",
                "assign",
                "update",
                "store-index",
                "update-index",
                "late-assign",
                "expression",
                "call",
                "print",
            ][index];
            eprintln!("statement-parse: selected nuis/assignment_statement_step_v1 {label}");
        }
    });
    Ok(action)
}

impl Parser {
    pub(super) fn try_assignment_with_prefix(
        &mut self,
        prefix: &mut Vec<AstStmt>,
    ) -> Result<Option<AstStmt>, String> {
        #[cfg(test)]
        if self.reference_control {
            return self.try_reference_assignment_stmt(prefix);
        }

        use Action::*;
        let checkpoint = self.cursor;
        let target = self.parse_postfix();
        let (action, pick) = match &target {
            Err(_) => (step(Site::Failed, 0, Shape::Value)?, None),
            Ok(expr) => {
                let pick = self.assignment_pick()?;
                (
                    step(Site::Postfix, pick.map_or(0, |p| p.1), shape(expr))?,
                    pick,
                )
            }
        };
        match (action, target, pick) {
            (RewindError, Err(_), None) | (RewindPrefix, Ok(_), None) => {
                self.cursor = checkpoint;
                Ok(None)
            }
            (Assign | StoreIndex, Ok(target), Some((AssignmentOp::Assign, 1))) => {
                self.cursor += 1;
                self.finish_assignment(target, AssignmentOp::Assign, prefix)
                    .map(Some)
            }
            (Update | UpdateIndex, Ok(target), Some((op, 2))) => {
                self.cursor += 2;
                self.finish_assignment(target, op, prefix).map(Some)
            }
            _ => Err(INVALID.into()),
        }
    }

    pub(super) fn parse_assignment_or_expr_stmt(
        &mut self,
        prefix: &mut Vec<AstStmt>,
    ) -> Result<AstStmt, String> {
        #[cfg(test)]
        if self.reference_control {
            return self.parse_reference_assignment_or_expr_stmt(prefix);
        }

        use Action::*;
        if let Some(stmt) = self.try_assignment_with_prefix(prefix)? {
            return Ok(stmt);
        }
        let expr = self.parse_expr()?;
        let pick = self.assignment_pick()?;
        let action = step(Site::Full, pick.map_or(0, |p| p.1), shape(&expr))?;
        match (action, expr) {
            (LateAssign, target) => {
                self.cursor += 1;
                self.finish_assignment(target, AssignmentOp::Assign, prefix)
            }
            (
                Print,
                AstExpr::Call {
                    generic_args, args, ..
                },
            ) => {
                self.expect_symbol(';')?;
                Self::print_stmt(generic_args, args)
            }
            (Expression | Call, expr) => {
                self.expect_symbol(';')?;
                Ok(AstStmt::Expr(expr))
            }
            _ => Err(INVALID.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replies_cannot_commit_failed_probes_or_change_the_write_kind() {
        for site in [Site::Failed, Site::Postfix, Site::Full] {
            for width in 0..=3 {
                for form in [Shape::Value, Shape::Index, Shape::Call, Shape::Print] {
                    let tag = unsafe {
                        nuis_fn_assignment_statement_step_v1(site as i64, width as i64, form as i64)
                    };
                    let valid = width <= 2
                        && (site != Site::Failed || (width == 0 && form == Shape::Value));
                    if valid {
                        assert_eq!(decode(site, width, form, tag).unwrap() as i64, tag);
                    } else {
                        assert_eq!(tag, -1);
                    }
                    for reply in (0..=11).chain([-1, i64::MIN, i64::MAX]) {
                        if !valid || reply != tag {
                            assert_eq!(decode(site, width, form, reply), Err(INVALID.into()));
                        }
                    }
                }
            }
        }
        for bad in [i64::MIN, -1, 4, i64::MAX] {
            for (site, width, form) in [(bad, 1, 0), (1, bad, 0), (2, 0, bad)] {
                assert_eq!(
                    unsafe { nuis_fn_assignment_statement_step_v1(site, width, form) },
                    -1
                );
            }
        }
    }
}
