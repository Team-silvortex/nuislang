use super::{AstStmt, Parser, Token};
use std::sync::Once;

extern "C" {
    fn nuis_fn_control_statement_step_v1(previous: i64, token: i64, next: i64) -> i64;
}

const INVALID: &str = "invalid native control statement transition";
pub(super) const IF: i64 = -2;
const WHILE: i64 = -3;
const LOOP: i64 = -4;
pub(super) const LET: i64 = -5;
pub(super) const ELSE: i64 = -6;

pub(super) fn code(token: Option<&Token>) -> i64 {
    match token {
        Some(Token::Word(word)) => match word.as_str() {
            "if" => IF,
            "while" => WHILE,
            "loop" => LOOP,
            "let" => LET,
            "else" => ELSE,
            _ => -1,
        },
        _ => -1,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i64)]
enum Action {
    Other = 1,
    If,
    IfLet,
    While,
    WhileLet,
    Loop,
    Finish,
    ElseBlock,
    ElseIf,
}

// Validate before committing any keyword. Only an if body can own an
// alternative, and a chained head cannot switch to a loop or fall through.
fn decode(previous: Option<Action>, token: i64, next: i64, tag: i64) -> Result<Action, String> {
    use Action::*;
    match (previous, tag) {
        (None, 1) if !matches!(token, IF | WHILE | LOOP) => Ok(Other),
        (None | Some(ElseIf), 2) if token == IF && next != LET => Ok(If),
        (None | Some(ElseIf), 3) if token == IF && next == LET => Ok(IfLet),
        (None, 4) if token == WHILE && next != LET => Ok(While),
        (None, 5) if token == WHILE && next == LET => Ok(WhileLet),
        (None, 6) if token == LOOP => Ok(Loop),
        (Some(If | IfLet), 7) if token != ELSE => Ok(Finish),
        (Some(If | IfLet), 8) if token == ELSE && next != IF => Ok(ElseBlock),
        (Some(If | IfLet), 9) if token == ELSE && next == IF => Ok(ElseIf),
        _ => Err(INVALID.into()),
    }
}

impl Parser {
    fn control_step(&self, previous: Option<Action>) -> Result<Action, String> {
        let token = code(self.tokens.get(self.cursor));
        let next = if matches!(token, IF | WHILE | ELSE) {
            code(self.tokens.get(self.cursor + 1))
        } else {
            -1
        };
        let tag = unsafe {
            nuis_fn_control_statement_step_v1(previous.map_or(0, |a| a as i64), token, next)
        };
        let action = decode(previous, token, next, tag)?;
        static FIRST: [Once; 9] = [const { Once::new() }; 9];
        let index = action as usize - 1;
        FIRST[index].call_once(|| {
            if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
                let label = [
                    "other",
                    "if",
                    "if-let",
                    "while",
                    "while-let",
                    "loop",
                    "finish",
                    "else-block",
                    "else-if",
                ][index];
                eprintln!("statement-parse: selected nuis/control_statement_step_v1 {label}");
            }
        });
        Ok(action)
    }

    pub(super) fn parse_control_stmt(&mut self) -> Result<Option<AstStmt>, String> {
        #[cfg(test)]
        if self.reference_control {
            return self.parse_reference_control_stmt();
        }

        use Action::*;
        let head = self.control_step(None)?;
        let stmt = match head {
            Other => return Ok(None),
            If | IfLet => self.parse_if_chain(head)?,
            While | WhileLet => {
                self.expect_word("while")?;
                if head == WhileLet {
                    self.parse_while_let_stmt_after_keyword()?
                } else {
                    self.parse_while_condition_after_keyword()?
                }
            }
            Loop => self.parse_loop_stmt()?,
            _ => return Err(INVALID.into()),
        };
        Ok(Some(stmt))
    }

    fn parse_if_chain(&mut self, mut head: Action) -> Result<AstStmt, String> {
        use Action::*;
        let mut parents = Vec::new();
        let mut stmt = loop {
            self.expect_word("if")?;
            let branch = match head {
                If => self.parse_if_condition_after_keyword()?,
                IfLet => self.parse_if_let_stmt_after_keyword()?,
                _ => return Err(INVALID.into()),
            };
            match self.control_step(Some(head))? {
                Finish => break branch.with_else(Vec::new()),
                ElseBlock => {
                    self.expect_word("else")?;
                    break branch.with_else(self.parse_stmt_block()?);
                }
                ElseIf => {
                    self.expect_word("else")?;
                    parents.push(branch);
                    head = self.control_step(Some(ElseIf))?;
                }
                _ => return Err(INVALID.into()),
            }
        };
        // Read left to right for diagnostics, then nest from the last branch.
        while let Some(parent) = parents.pop() {
            stmt = parent.with_else(vec![stmt]);
        }
        Ok(stmt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_replies_cannot_skip_a_binding_or_attach_else_to_a_loop() {
        use Action::*;
        let actions = [
            Other, If, IfLet, While, WhileLet, Loop, Finish, ElseBlock, ElseIf,
        ];
        for previous in std::iter::once(None).chain(actions.map(Some)) {
            for token in ELSE..=-1 {
                for next in ELSE..=-1 {
                    let tag = unsafe {
                        nuis_fn_control_statement_step_v1(
                            previous.map_or(0, |a| a as i64),
                            token,
                            next,
                        )
                    };
                    let valid = matches!(previous, None | Some(If | IfLet))
                        || (previous == Some(ElseIf) && token == IF);
                    if !valid {
                        assert_eq!(tag, -1);
                    }
                    for reply in (0..=10).chain([-1, i64::MIN, i64::MAX]) {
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
        for previous in [i64::MIN, -1, 10, i64::MAX] {
            assert_eq!(
                unsafe { nuis_fn_control_statement_step_v1(previous, IF, LET) },
                -1
            );
        }
    }
}
