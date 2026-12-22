use super::{AstMatchArm, Parser, Token};
use std::sync::Once;

extern "C" {
    fn nuis_fn_match_arm_step_v1(expression: i64, previous: i64, token: i64) -> i64;
}

const IF: i64 = -2;
const COMMA: i64 = ',' as i64;
const CLOSE: i64 = '}' as i64;
const INVALID: &str = "invalid native match arm transition";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i64)]
enum Action {
    Pattern = 1,
    Guard,
    Arrow,
    Statement,
    Expression,
    Comma,
    Finish,
}

// A reply may neither skip an unfinished arm nor change the block grammar.
// Unexpected tokens still belong to the pattern, arrow or block reader.
fn decode(
    expression: bool,
    previous: Option<Action>,
    token: i64,
    tag: i64,
) -> Result<Action, String> {
    use Action::*;
    match (previous, tag) {
        (Some(Pattern), 2) if token == IF => Ok(Guard),
        (Some(Pattern), 3) if token != IF => Ok(Arrow),
        (Some(Guard), 3) => Ok(Arrow),
        (Some(Arrow), 4) if !expression => Ok(Statement),
        (Some(Arrow), 5) if expression => Ok(Expression),
        (Some(Statement), _) if expression => Err(INVALID.into()),
        (Some(Expression), _) if !expression => Err(INVALID.into()),
        (Some(Statement | Expression), 6) if token == COMMA => Ok(Comma),
        (Some(Statement | Expression), 1) if token != COMMA && token != CLOSE => Ok(Pattern),
        (None | Some(Comma), 1) if token != CLOSE => Ok(Pattern),
        (None | Some(Statement | Expression | Comma), 7) if token == CLOSE => Ok(Finish),
        _ => Err(INVALID.into()),
    }
}

fn step(expression: bool, previous: Option<Action>, token: i64) -> Result<Action, String> {
    let tag = unsafe {
        nuis_fn_match_arm_step_v1(expression.into(), previous.map_or(0, |a| a as i64), token)
    };
    let action = decode(expression, previous, token, tag)?;
    static FIRST: [Once; 7] = [const { Once::new() }; 7];
    let index = action as usize - 1;
    FIRST[index].call_once(|| {
        if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
            let label = [
                "pattern",
                "guard",
                "arrow",
                "statement",
                "expression",
                "comma",
                "finish",
            ][index];
            eprintln!("statement-parse: selected nuis/match_arm_step_v1 {label}");
        }
    });
    Ok(action)
}

impl Parser {
    pub(super) fn parse_match_arms(
        &mut self,
        expression: bool,
    ) -> Result<Vec<AstMatchArm>, String> {
        #[cfg(test)]
        if self.reference_control {
            return self.parse_reference_match_arms(expression);
        }

        use Action::*;
        let mut arms = Vec::new();
        let mut previous = None;
        let mut pattern = None;
        let mut guard = None;
        loop {
            let token = match self.tokens.get(self.cursor) {
                Some(Token::Word(word)) if word == "if" => IF,
                Some(Token::Symbol(c)) => *c as i64,
                _ => -1,
            };
            let action = step(expression, previous, token)?;
            previous = Some(action);
            match action {
                Pattern => pattern = Some(self.parse_match_pattern()?),
                Guard => {
                    self.expect_word("if")?;
                    guard = Some(self.parse_condition_expr()?);
                }
                Arrow => {
                    self.expect_symbol('=')?;
                    self.expect_symbol('>')?;
                }
                Statement | Expression => {
                    let body = if action == Statement {
                        self.parse_stmt_block()?
                    } else {
                        self.parse_control_expr_block()?
                    };
                    arms.push(AstMatchArm {
                        pattern: pattern.take().ok_or(INVALID)?,
                        guard: guard.take(),
                        body,
                    });
                }
                Comma => self.expect_symbol(',')?,
                Finish => return Ok(arms),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{decode, nuis_fn_match_arm_step_v1, step, Action::*, INVALID};

    #[test]
    fn native_arm_actions_cannot_resume_or_switch_block_grammar() {
        for expression in [false, true] {
            for previous in [
                None,
                Some(Pattern),
                Some(Guard),
                Some(Arrow),
                Some(Statement),
                Some(Expression),
                Some(Comma),
                Some(Finish),
            ] {
                let invalid = matches!(
                    (expression, previous),
                    (_, Some(Finish)) | (true, Some(Statement)) | (false, Some(Expression))
                );
                for token in (-2..=127).chain([0xff0c, 0xff5d]) {
                    let result = step(expression, previous, token);
                    if invalid {
                        assert_eq!(result, Err(INVALID.into()));
                        assert_eq!(
                            unsafe {
                                nuis_fn_match_arm_step_v1(
                                    expression.into(),
                                    previous.unwrap() as i64,
                                    token,
                                )
                            },
                            -1
                        );
                    } else {
                        assert!(result.is_ok(), "{expression} {previous:?} {token}");
                    }
                    for tag in (0..=8).chain([i64::MIN, -1, i64::MAX]) {
                        assert_eq!(
                            decode(expression, previous, token, tag).ok(),
                            result.as_ref().ok().copied().filter(|a| *a as i64 == tag),
                            "{expression} {previous:?} {token} {tag}"
                        );
                    }
                }
            }
        }
        for invalid in [i64::MIN, -1, 8, i64::MAX] {
            for token in [-2, -1, 44, 125] {
                assert_eq!(unsafe { nuis_fn_match_arm_step_v1(0, invalid, token) }, -1);
                assert_eq!(unsafe { nuis_fn_match_arm_step_v1(invalid, 0, token) }, -1);
            }
        }
    }
}
