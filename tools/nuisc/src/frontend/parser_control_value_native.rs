use super::parser_control_native::{code, ELSE, IF, LET};
use super::parser_statements::IfBranch;
use super::{AstExpr, AstStmt, Parser};
use std::sync::Once;

extern "C" {
    fn nuis_fn_if_expression_step_v1(previous: i64, token: i64, next: i64) -> i64;
}

const INVALID: &str = "invalid native if expression transition";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i64)]
enum Action {
    Condition = 1,
    Binding,
    ElseBlock,
    ElseIf,
    MissingElse,
    MissingLetElse,
}

fn decode(previous: Option<Action>, token: i64, next: i64, tag: i64) -> Result<Action, String> {
    use Action::*;
    match (previous, tag) {
        (None | Some(ElseIf), 1) if token != LET => Ok(Condition),
        (None | Some(ElseIf), 2) if token == LET => Ok(Binding),
        (Some(Condition | Binding), 3) if token == ELSE && next != IF => Ok(ElseBlock),
        (Some(Condition | Binding), 4) if token == ELSE && next == IF => Ok(ElseIf),
        (Some(Condition), 5) if token != ELSE => Ok(MissingElse),
        (Some(Binding), 6) if token != ELSE => Ok(MissingLetElse),
        _ => Err(INVALID.into()),
    }
}

impl Parser {
    fn if_value_step(&self, previous: Option<Action>) -> Result<Action, String> {
        let token = code(self.tokens.get(self.cursor));
        let next = if token == ELSE {
            code(self.tokens.get(self.cursor + 1))
        } else {
            -1
        };
        let tag =
            unsafe { nuis_fn_if_expression_step_v1(previous.map_or(0, |a| a as i64), token, next) };
        let action = decode(previous, token, next, tag)?;
        static FIRST: [Once; 6] = [const { Once::new() }; 6];
        let index = action as usize - 1;
        FIRST[index].call_once(|| {
            if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
                let label = [
                    "condition",
                    "binding",
                    "else-block",
                    "else-if",
                    "missing-else",
                    "missing-let-else",
                ][index];
                eprintln!("expression-parse: selected nuis/if_expression_step_v1 {label}");
            }
        });
        Ok(action)
    }

    // parse_primary has already consumed the first 'if'. A failed value
    // probe belongs to the block reader; never retry it as a statement here.
    pub(super) fn parse_native_if_value(&mut self) -> Result<AstExpr, String> {
        #[cfg(test)]
        if self.reference_control {
            return self.parse_if_expr_after_keyword();
        }

        use Action::*;
        let mut parents = Vec::new();
        let mut head = self.if_value_step(None)?;
        let mut expr = loop {
            let (pattern, value) = match head {
                Condition => (None, self.parse_condition_expr()?),
                Binding => {
                    let (pattern, value) = self.parse_if_value_binding()?;
                    (Some(pattern), value)
                }
                _ => return Err(INVALID.into()),
            };
            let branch = IfBranch {
                value,
                pattern,
                body: self.parse_control_expr_block()?,
            };
            match self.if_value_step(Some(head))? {
                ElseBlock => {
                    self.expect_word("else")?;
                    break branch.with_value_else(self.parse_control_expr_block()?);
                }
                ElseIf => {
                    self.expect_word("else")?;
                    self.expect_word("if")?;
                    parents.push(branch);
                    head = self.if_value_step(Some(ElseIf))?;
                }
                MissingElse => return Err("`if` expression currently requires `else`".into()),
                MissingLetElse => {
                    return Err("`if let` expression currently requires `else`".into())
                }
                _ => return Err(INVALID.into()),
            }
        };
        while let Some(parent) = parents.pop() {
            expr = parent.with_value_else(vec![AstStmt::Expr(expr)]);
        }
        Ok(expr)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn value_replies_cannot_finish_without_else_or_change_the_missing_head() {
        use Action::*;
        let actions = [
            Condition,
            Binding,
            ElseBlock,
            ElseIf,
            MissingElse,
            MissingLetElse,
        ];
        for previous in std::iter::once(None).chain(actions.map(Some)) {
            for token in ELSE..=-1 {
                for next in ELSE..=-1 {
                    let tag = unsafe {
                        nuis_fn_if_expression_step_v1(previous.map_or(0, |a| a as i64), token, next)
                    };
                    let valid = matches!(previous, None | Some(Condition | Binding | ElseIf));
                    if !valid {
                        assert_eq!(tag, -1);
                    }
                    for reply in (0..=7).chain([-1, i64::MIN, i64::MAX]) {
                        let result = decode(previous, token, next, reply);
                        if valid && reply == tag {
                            assert_eq!(result.unwrap() as i64, tag);
                        } else {
                            assert_eq!(result, Err(INVALID.into()));
                        }
                    }
                }
            }
        }
        for previous in [i64::MIN, -1, 7, i64::MAX] {
            assert_eq!(
                unsafe { nuis_fn_if_expression_step_v1(previous, ELSE, IF) },
                -1
            );
        }
    }
}
