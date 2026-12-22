use super::parser_local_heads::LocalHead;
use super::{Parser, Token};
use std::sync::Once;

extern "C" {
    fn nuis_fn_local_head_step_v1(previous: i64, token: i64, first: i64, next: i64) -> i64;
}

const INVALID: &str = "invalid native local declaration transition";
const LET: i64 = -2;
const CONST: i64 = -3;
const MUT: i64 = -4;
const WORD: i64 = -5;
const OPEN: i64 = '{' as i64;
const LT: i64 = '<' as i64;
const COLON: i64 = ':' as i64;
const EQ: i64 = '=' as i64;

fn code(token: Option<&Token>) -> i64 {
    match token {
        Some(Token::Word(word)) => match word.as_str() {
            "let" => LET,
            "const" => CONST,
            "mut" => MUT,
            _ => WORD,
        },
        Some(Token::Symbol(c)) => *c as i64,
        _ => -1,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i64)]
enum Action {
    Other = 1,
    Plain,
    Mutable,
    Constant,
    InferredPattern,
    TypedPattern,
    Annotation,
    Initializer,
    MissingEqual,
}

// Check the reply before moving the cursor. A type-looking word commits
// to the pattern reader even when it will reject that word as a type.
fn decode(
    previous: Option<Action>,
    token: i64,
    first: i64,
    next: i64,
    tag: i64,
) -> Result<Action, String> {
    use Action::*;
    let typed = matches!(first, LET | CONST | MUT | WORD) && matches!(next, OPEN | LT);
    match (previous, tag) {
        (None, 1) if !matches!(token, LET | CONST) => Ok(Other),
        (None, 2) if token == LET && !matches!(first, OPEN | MUT) && !typed => Ok(Plain),
        (None, 3) if token == LET && first == MUT && !typed => Ok(Mutable),
        (None, 4) if token == CONST => Ok(Constant),
        (None, 5) if token == LET && first == OPEN => Ok(InferredPattern),
        (None, 6) if token == LET && typed => Ok(TypedPattern),
        (Some(Plain | Mutable | Constant), 7) if token == COLON => Ok(Annotation),
        (Some(Plain | Mutable | Constant), _) if token == COLON => Err(INVALID.into()),
        (Some(Plain | Mutable | Constant | InferredPattern | TypedPattern | Annotation), 8)
            if token == EQ =>
        {
            Ok(Initializer)
        }
        (Some(Plain | Mutable | Constant | InferredPattern | TypedPattern | Annotation), 9)
            if token != EQ =>
        {
            Ok(MissingEqual)
        }
        _ => Err(INVALID.into()),
    }
}

fn step(previous: Option<Action>, token: i64, first: i64, next: i64) -> Result<Action, String> {
    let tag =
        unsafe { nuis_fn_local_head_step_v1(previous.map_or(0, |a| a as i64), token, first, next) };
    let action = decode(previous, token, first, next, tag)?;
    static FIRST: [Once; 9] = [const { Once::new() }; 9];
    let index = action as usize - 1;
    FIRST[index].call_once(|| {
        if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
            let label = [
                "other",
                "let",
                "mut",
                "const",
                "inferred-pattern",
                "typed-pattern",
                "annotation",
                "initializer",
                "missing-equal",
            ][index];
            eprintln!("statement-parse: selected nuis/local_head_step_v1 {label}");
        }
    });
    Ok(action)
}

impl Parser {
    fn local_head_step(&self, previous: Option<Action>) -> Result<Action, String> {
        let token = code(self.tokens.get(self.cursor));
        if previous.is_none() && token == LET {
            return step(
                previous,
                token,
                code(self.tokens.get(self.cursor + 1)),
                code(self.tokens.get(self.cursor + 2)),
            );
        }
        step(previous, token, -1, -1)
    }

    pub(super) fn parse_local_head(&mut self) -> Result<Option<LocalHead>, String> {
        #[cfg(test)]
        if self.reference_control {
            return self.parse_reference_local_head();
        }

        use Action::*;
        let start = self.local_head_step(None)?;
        let (head, end) = match start {
            Other => return Ok(None),
            Plain | Mutable | Constant => {
                self.expect_word(if start == Constant { "const" } else { "let" })?;
                if start == Mutable {
                    self.expect_word("mut")?;
                }
                let name = self.expect_ident()?;
                let mut end = self.local_head_step(Some(start))?;
                let ty = if end == Annotation {
                    self.expect_symbol(':')?;
                    let ty = self.parse_type_ref()?;
                    end = self.local_head_step(Some(Annotation))?;
                    Some(ty)
                } else {
                    None
                };
                let head = if start == Constant {
                    LocalHead::Const { name, ty }
                } else {
                    LocalHead::Let {
                        mutable: start == Mutable,
                        name,
                        ty,
                    }
                };
                (head, end)
            }
            InferredPattern | TypedPattern => {
                self.expect_word("let")?;
                let ty = (start == TypedPattern)
                    .then(|| self.parse_type_ref())
                    .transpose()?;
                let head = LocalHead::destructure(ty, self.parse_destructure_fields()?)?;
                (head, self.local_head_step(Some(start))?)
            }
            _ => return Err(INVALID.into()),
        };
        if !matches!(end, Initializer | MissingEqual) {
            return Err(INVALID.into());
        }
        self.expect_symbol('=')?;
        Ok(Some(head))
    }
}

#[cfg(test)]
mod tests {
    use super::{Action::*, *};

    #[test]
    fn local_head_replies_cannot_restart_or_repeat_an_annotation() {
        for previous in [
            None,
            Some(Other),
            Some(Plain),
            Some(Mutable),
            Some(Constant),
            Some(InferredPattern),
            Some(TypedPattern),
            Some(Annotation),
            Some(Initializer),
            Some(MissingEqual),
        ] {
            let closed = matches!(previous, Some(Other | Initializer | MissingEqual));
            for token in [LET, CONST, MUT, WORD, -1, COLON, EQ, OPEN, LT, 0xff1d] {
                for first in [LET, CONST, MUT, WORD, -1, OPEN, LT, 0xff5b] {
                    for next in [OPEN, LT, EQ, WORD, -1] {
                        let result = step(previous, token, first, next);
                        if closed {
                            assert_eq!(result, Err(INVALID.into()));
                            assert_eq!(
                                unsafe {
                                    nuis_fn_local_head_step_v1(
                                        previous.unwrap() as i64,
                                        token,
                                        first,
                                        next,
                                    )
                                },
                                -1
                            );
                        } else {
                            assert!(result.is_ok(), "{previous:?} {token} {first} {next}");
                        }
                        for tag in (0..=10).chain([-1, i64::MIN, i64::MAX]) {
                            assert_eq!(
                                decode(previous, token, first, next, tag).ok(),
                                result.as_ref().ok().copied().filter(|a| *a as i64 == tag),
                                "{previous:?} {token} {first} {next} {tag}"
                            );
                        }
                    }
                }
            }
        }
        for invalid in [i64::MIN, -1, 10, i64::MAX] {
            assert_eq!(
                unsafe { nuis_fn_local_head_step_v1(invalid, EQ, MUT, OPEN) },
                -1
            );
        }
    }
}
