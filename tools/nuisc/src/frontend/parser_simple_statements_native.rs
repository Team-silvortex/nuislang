use super::{AstStmt, Parser, Token};
use std::sync::Once;

extern "C" {
    fn nuis_fn_simple_statement_step_v1(previous: i64, token: i64) -> i64;
}

const INVALID: &str = "invalid native simple statement transition";
const RETURN: i64 = -2;
const BREAK: i64 = -3;
const CONTINUE: i64 = -4;
const AWAIT: i64 = -5;
const SEMI: i64 = ';' as i64;

fn code(token: Option<&Token>) -> i64 {
    match token {
        Some(Token::Word(word)) => match word.as_str() {
            "return" => RETURN,
            "break" => BREAK,
            "continue" => CONTINUE,
            "await" => AWAIT,
            _ => -1,
        },
        Some(Token::Symbol(';')) => SEMI,
        _ => -1,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i64)]
enum Action {
    Other = 1,
    ReturnHead,
    Break,
    Continue,
    Await,
    EmptyReturn,
    ReturnValue,
    Finish,
    MissingSemicolon,
}

fn decode(previous: Option<Action>, token: i64, tag: i64) -> Result<Action, String> {
    use Action::*;
    match (previous, tag) {
        (None, 1) if !matches!(token, RETURN | BREAK | CONTINUE | AWAIT) => Ok(Other),
        (None, 2) if token == RETURN => Ok(ReturnHead),
        (None, 3) if token == BREAK => Ok(Break),
        (None, 4) if token == CONTINUE => Ok(Continue),
        (None, 5) if token == AWAIT => Ok(Await),
        (Some(ReturnHead), 6) if token == SEMI => Ok(EmptyReturn),
        (Some(ReturnHead), 7) if token != SEMI => Ok(ReturnValue),
        (Some(Break | Continue | Await | ReturnValue), 8) if token == SEMI => Ok(Finish),
        (Some(Break | Continue | Await | ReturnValue), 9) if token != SEMI => Ok(MissingSemicolon),
        _ => Err(INVALID.into()),
    }
}

impl Parser {
    fn simple_step(&self, previous: Option<Action>) -> Result<Action, String> {
        let token = code(self.tokens.get(self.cursor));
        let tag =
            unsafe { nuis_fn_simple_statement_step_v1(previous.map_or(0, |a| a as i64), token) };
        let action = decode(previous, token, tag)?;
        static FIRST: [Once; 9] = [const { Once::new() }; 9];
        let index = action as usize - 1;
        FIRST[index].call_once(|| {
            if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
                let label = [
                    "other",
                    "return",
                    "break",
                    "continue",
                    "await",
                    "empty-return",
                    "return-value",
                    "finish",
                    "missing-semicolon",
                ][index];
                eprintln!("statement-parse: selected nuis/simple_statement_step_v1 {label}");
            }
        });
        Ok(action)
    }

    pub(super) fn parse_simple_stmt(&mut self) -> Result<Option<AstStmt>, String> {
        #[cfg(test)]
        if self.reference_control {
            return self.parse_reference_simple_stmt();
        }

        use Action::*;
        let mut action = self.simple_step(None)?;
        if action == Other {
            return Ok(None);
        }
        self.cursor += 1; // The validated head owns exactly one keyword.
        if action == ReturnHead {
            action = self.simple_step(Some(ReturnHead))?;
        }
        let stmt = match action {
            EmptyReturn => {
                self.cursor += 1; // The semicolon was already recognized.
                return Ok(Some(AstStmt::Return(None)));
            }
            ReturnValue => AstStmt::Return(Some(self.parse_expr()?)),
            Break => AstStmt::Break,
            Continue => AstStmt::Continue,
            // After a block probe rewinds, await takes a whole expression,
            // not the unary operand of an expression-position await.
            Await => AstStmt::Await(self.parse_expr()?),
            _ => return Err(INVALID.into()),
        };
        match self.simple_step(Some(action))? {
            Finish => self.cursor += 1,
            // Preserve the seed's diagnostic and consumption of the offending token.
            MissingSemicolon => self.expect_symbol(';')?,
            _ => return Err(INVALID.into()),
        }
        Ok(Some(stmt))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replies_cannot_skip_operands_or_consume_an_unrelated_token() {
        use Action::*;
        let actions = [
            Other,
            ReturnHead,
            Break,
            Continue,
            Await,
            EmptyReturn,
            ReturnValue,
            Finish,
            MissingSemicolon,
        ];
        for previous in std::iter::once(None).chain(actions.map(Some)) {
            for token in [RETURN, BREAK, CONTINUE, AWAIT, SEMI, -1] {
                let tag = unsafe {
                    nuis_fn_simple_statement_step_v1(previous.map_or(0, |a| a as i64), token)
                };
                let valid = matches!(
                    previous,
                    None | Some(ReturnHead | Break | Continue | Await | ReturnValue)
                );
                if !valid {
                    assert_eq!(tag, -1);
                }
                for reply in (0..=10).chain([-1, i64::MIN, i64::MAX]) {
                    let result = decode(previous, token, reply);
                    if valid && reply == tag {
                        assert_eq!(result.unwrap() as i64, tag);
                    } else {
                        assert_eq!(result, Err(INVALID.into()));
                    }
                }
            }
        }
        for previous in [i64::MIN, -1, 10, i64::MAX] {
            assert_eq!(
                unsafe { nuis_fn_simple_statement_step_v1(previous, SEMI) },
                -1
            );
        }
    }
}
