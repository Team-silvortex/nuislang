use super::parser_blocks::BlockKind;
use super::{AstStmt, Parser, Token};
use std::sync::Once;

extern "C" {
    fn nuis_fn_block_step_v1(kind: i64, probe: i64, token: i64) -> i64;
}

const CLOSE: i64 = '}' as i64;
const INVALID: &str = "invalid native block transition";

fn code(token: Option<&Token>) -> i64 {
    match token {
        Some(Token::Symbol(c)) => *c as i64,
        Some(Token::Word(word)) => match word.as_str() {
            "let" => -2,
            "const" => -3,
            "link" => -4,
            "while" => -5,
            "loop" => -6,
            "break" => -7,
            "continue" => -8,
            "return" => -9,
            "mod" => -10,
            _ => -1,
        },
        _ => -1,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i64)]
enum Probe {
    None = 0,
    Parsed,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i64)]
enum Action {
    Finish = 1,
    Statement,
    Keyword,
    TryTail,
    RewindPrefix,
    RewindError,
    ImplicitReturn,
    ControlValue,
}

// Validate against this block and this probe, before rewinding or publishing an AST node.
fn decode(kind: BlockKind, probe: Probe, token: i64, tag: i64) -> Result<Action, String> {
    use Action::*;
    use BlockKind::*;
    match (kind, probe, tag) {
        (_, Probe::None, 1) if token == CLOSE => Ok(Finish),
        (Statements, Probe::None, 2) if token != CLOSE => Ok(Statement),
        (Function | Control, Probe::None, 3) if matches!(token, -10..=-2) => Ok(Keyword),
        (Function | Control, Probe::None, 4) if !matches!(token, -10..=-2 | CLOSE) => Ok(TryTail),
        (Function | Control, Probe::Parsed, 5) if token != CLOSE => Ok(RewindPrefix),
        (Function | Control, Probe::Failed, 6) => Ok(RewindError),
        (Function, Probe::Parsed, 7) if token == CLOSE => Ok(ImplicitReturn),
        (Control, Probe::Parsed, 8) if token == CLOSE => Ok(ControlValue),
        _ => Err(INVALID.into()),
    }
}

fn step(kind: BlockKind, probe: Probe, token: i64) -> Result<Action, String> {
    let tag = unsafe { nuis_fn_block_step_v1(kind as i64, probe as i64, token) };
    let action = decode(kind, probe, token, tag)?;
    static FIRST: [Once; 8] = [const { Once::new() }; 8];
    let index = action as usize - 1;
    FIRST[index].call_once(|| {
        if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
            let label = [
                "finish",
                "statement",
                "keyword",
                "try-tail",
                "rewind-prefix",
                "rewind-error",
                "implicit-return",
                "control-value",
            ][index];
            eprintln!("statement-parse: selected nuis/block_step_v1 {label}");
        }
    });
    Ok(action)
}

impl Parser {
    pub(super) fn parse_native_block_body(
        &mut self,
        kind: BlockKind,
    ) -> Result<Vec<AstStmt>, String> {
        // Keep nested blocks on the reference side of a differential test.
        #[cfg(test)]
        if self.reference_blocks {
            return self.parse_reference_block_body(kind);
        }

        use Action::*;
        let mut body = Vec::new();
        loop {
            match step(kind, Probe::None, code(self.tokens.get(self.cursor)))? {
                Finish => break,
                Statement | Keyword => {}
                TryTail => {
                    let checkpoint = self.cursor;
                    let parsed = self.parse_expr();
                    let probe = if parsed.is_ok() {
                        Probe::Parsed
                    } else {
                        Probe::Failed
                    };
                    let action = step(kind, probe, code(self.tokens.get(self.cursor)))?;
                    match (action, parsed) {
                        (ImplicitReturn, Ok(expr)) => {
                            body.push(AstStmt::Return(Some(expr)));
                            break;
                        }
                        (ControlValue, Ok(expr)) => {
                            body.push(AstStmt::Expr(expr));
                            break;
                        }
                        (RewindPrefix, Ok(_)) | (RewindError, Err(_)) => {
                            self.cursor = checkpoint;
                        }
                        _ => return Err(INVALID.into()),
                    }
                }
                _ => return Err(INVALID.into()),
            }
            self.parse_stmt_into(&mut body)?;
        }
        Ok(body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_actions_cannot_promote_a_failed_probe_or_change_the_tail_kind() {
        for kind in [
            BlockKind::Statements,
            BlockKind::Function,
            BlockKind::Control,
        ] {
            for probe in [Probe::None, Probe::Parsed, Probe::Failed] {
                for token in (-10..=127).chain([0xff5d, 0x10ffff]) {
                    let action = step(kind, probe, token);
                    if kind == BlockKind::Statements && probe != Probe::None {
                        assert_eq!(action, Err(INVALID.into()));
                        assert_eq!(
                            unsafe { nuis_fn_block_step_v1(kind as i64, probe as i64, token) },
                            -1
                        );
                    } else {
                        assert!(action.is_ok(), "{kind:?} {probe:?} {token}");
                    }
                    for tag in (0..=9).chain([-1, i64::MIN, i64::MAX]) {
                        assert_eq!(
                            decode(kind, probe, token, tag).ok(),
                            action.as_ref().ok().copied().filter(|a| *a as i64 == tag),
                            "{kind:?} {probe:?} {token} {tag}"
                        );
                    }
                }
            }
        }
        for invalid in [i64::MIN, -1, 3, i64::MAX] {
            assert_eq!(unsafe { nuis_fn_block_step_v1(invalid, 0, CLOSE) }, -1);
            assert_eq!(unsafe { nuis_fn_block_step_v1(1, invalid, CLOSE) }, -1);
        }
    }
}
