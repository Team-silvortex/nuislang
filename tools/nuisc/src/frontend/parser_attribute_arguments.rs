use super::{AstAttributeArg, Parser, Token};
use std::sync::Once;

extern "C" {
    fn nuis_fn_attribute_argument_step_v1(previous: i64, token: i64, following: i64) -> i64;
}

const WORD: i64 = -2;
const CLOSE: i64 = ')' as i64;
const COMMA: i64 = ',' as i64;
const EQUAL: i64 = '=' as i64;
const INVALID: &str = "invalid native attribute argument transition";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i64)]
enum Action {
    Label = 1,
    Positional,
    Named,
    Comma,
    Empty,
    Finish,
}

fn token_kind(token: Option<&Token>) -> i64 {
    match token {
        Some(Token::Word(_)) => WORD,
        Some(Token::Symbol(c)) => *c as i64,
        _ => -1,
    }
}

// Check the authority to consume input before changing the cursor. Even
// malformed source has a valid action: the existing value/closer reader
// must diagnose it, rather than the adapter consuming the offending token.
fn decode(
    previous: Option<Action>,
    token: i64,
    following: i64,
    tag: i64,
) -> Result<Action, String> {
    use Action::*;
    let label = token == WORD && following == EQUAL;
    match (previous, tag) {
        (None, 5) if token == CLOSE => Ok(Empty),
        (None | Some(Comma), 1) if label => Ok(Label),
        (None | Some(Comma), 2) if !label && !(previous.is_none() && token == CLOSE) => {
            Ok(Positional)
        }
        (Some(Label), 3) => Ok(Named),
        (Some(Positional | Named), 4) if token == COMMA => Ok(Comma),
        (Some(Positional | Named), 6) if token != COMMA => Ok(Finish),
        _ => Err(INVALID.to_owned()),
    }
}

fn step(previous: Option<Action>, token: i64, following: i64) -> Result<Action, String> {
    let tag = unsafe {
        nuis_fn_attribute_argument_step_v1(previous.map_or(0, |a| a as i64), token, following)
    };
    let action = decode(previous, token, following, tag)?;
    static FIRST: [Once; 6] = [const { Once::new() }; 6];
    let index = action as usize - 1;
    FIRST[index].call_once(|| {
        if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
            let label = ["label", "positional", "named", "comma", "empty", "finish"][index];
            eprintln!("declaration-parse: selected nuis/attribute_argument_step_v1 {label}");
        }
    });
    Ok(action)
}

impl Parser {
    pub(super) fn parse_attribute_arg_list(&mut self) -> Result<Vec<AstAttributeArg>, String> {
        use Action::*;
        self.expect_symbol('(')?;
        let mut args = Vec::new();
        let mut previous = None;
        let mut name = None;
        loop {
            let action = step(
                previous,
                token_kind(self.tokens.get(self.cursor)),
                token_kind(self.tokens.get(self.cursor + 1)),
            )?;
            previous = Some(action);
            match action {
                Label => {
                    // Unlike expect_ident, labels also admit true and false.
                    let Some(Token::Word(label)) = self.next() else {
                        return Err(INVALID.to_owned());
                    };
                    self.expect_symbol('=')?;
                    name = Some(label);
                }
                Positional | Named => args.push(AstAttributeArg {
                    name: name.take(),
                    value: self.parse_attribute_value()?,
                }),
                Comma => self.expect_symbol(',')?,
                Empty | Finish => {
                    self.expect_symbol(')')?;
                    return Ok(args);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{decode, nuis_fn_attribute_argument_step_v1, step, Action::*, INVALID, WORD};

    #[test]
    fn only_one_attribute_argument_reply_is_valid_and_closers_are_terminal() {
        let tokens = (-2..=127).chain([0xff09, 0xff0c, 0xff1d]);
        for previous in [
            None,
            Some(Label),
            Some(Positional),
            Some(Named),
            Some(Comma),
            Some(Empty),
            Some(Finish),
        ] {
            for token in tokens.clone() {
                for following in [WORD, -1, 41, 44, 61, 0xff1d] {
                    let actual = step(previous, token, following);
                    if let Some(end @ (Empty | Finish)) = previous {
                        assert_eq!(actual, Err(INVALID.to_owned()));
                        assert_eq!(
                            unsafe {
                                nuis_fn_attribute_argument_step_v1(end as i64, token, following)
                            },
                            -1
                        );
                    } else {
                        assert!(actual.is_ok(), "{previous:?} {token} {following}");
                    }
                    let accepted = actual.ok();
                    for tag in (0..=7).chain([i64::MIN, -1, i64::MAX]) {
                        assert_eq!(
                            decode(previous, token, following, tag).ok(),
                            accepted.filter(|action| *action as i64 == tag),
                            "{previous:?} {token} {following} {tag}"
                        );
                    }
                }
            }
        }
        for invalid in [i64::MIN, -1, 7, i64::MAX] {
            for token in [WORD, -1, 41, 44, 61] {
                assert_eq!(
                    unsafe { nuis_fn_attribute_argument_step_v1(invalid, token, 61) },
                    -1
                );
            }
        }
    }
}
