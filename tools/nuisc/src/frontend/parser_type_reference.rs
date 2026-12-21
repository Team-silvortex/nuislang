use super::parser_types::{TypeList, TypeParseError};
use super::{AstTypeRef, Parser, Token};
use std::sync::Once;

extern "C" {
    fn nuis_fn_type_reference_step_v1(previous: i64, token: i64) -> i64;
}

const REF: i64 = -2;
const OPEN: i64 = '(' as i64;
const DOT: i64 = '.' as i64;
const ANGLE: i64 = '<' as i64;
const QUESTION: i64 = '?' as i64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i64)]
enum Action {
    Prefix = 1,
    Name,
    Dot,
    Segment,
    Arguments,
    Tuple,
    Optional,
    Finish,
}

// Validate before advancing: a bad finish must not turn a partial type into
// a successful expression-name probe, nor can it be rewound as a syntax error.
fn decode(previous: Option<Action>, token: i64, tag: i64) -> Result<Action, TypeParseError> {
    use Action::*;
    match (previous, token, tag) {
        (None, REF, 1) => Ok(Prefix),
        (None, _, 2) if !matches!(token, REF | OPEN) => Ok(Name),
        (Some(Prefix), _, 2) if token != OPEN => Ok(Name),
        (Some(Name | Segment), DOT, 3) => Ok(Dot),
        (Some(Dot), _, 4) => Ok(Segment),
        (Some(Name | Segment), ANGLE, 5) => Ok(Arguments),
        (None | Some(Prefix), OPEN, 6) => Ok(Tuple),
        (Some(Name | Segment | Arguments | Tuple), QUESTION, 7) => Ok(Optional),
        (Some(Name | Segment), _, 8) if !matches!(token, DOT | ANGLE | QUESTION) => Ok(Finish),
        (Some(Arguments | Tuple), _, 8) if token != QUESTION => Ok(Finish),
        _ => Err(TypeParseError::InvalidReferenceAction),
    }
}

fn step(previous: Option<Action>, token: i64) -> Result<Action, TypeParseError> {
    let tag = unsafe {
        nuis_fn_type_reference_step_v1(previous.map_or(0, |action| action as i64), token)
    };
    let action = decode(previous, token, tag)?;
    static FIRST: [Once; 8] = [const { Once::new() }; 8];
    let index = action as usize - 1;
    FIRST[index].call_once(|| {
        if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
            let label = [
                "ref",
                "name",
                "dot",
                "segment",
                "arguments",
                "tuple",
                "optional",
                "finish",
            ][index];
            eprintln!("type-parse: selected nuis/type_reference_step_v1 {label}");
        }
    });
    Ok(action)
}

impl Parser {
    pub(super) fn parse_native_type_ref(&mut self) -> Result<AstTypeRef, TypeParseError> {
        use Action::*;
        let mut ty = AstTypeRef {
            name: String::new(),
            generic_args: Vec::new(),
            is_ref: false,
            is_optional: false,
        };
        let mut previous = None;
        loop {
            let token = match self.tokens.get(self.cursor) {
                Some(Token::Word(word)) if word == "ref" => REF,
                Some(Token::Symbol(c)) => *c as i64,
                _ => -1,
            };
            let action = step(previous, token)?;
            match action {
                Prefix => {
                    self.expect_word("ref")?;
                    ty.is_ref = true;
                }
                Name => ty.name = self.expect_ident()?,
                Dot => self.expect_symbol('.')?,
                Segment => {
                    let name = self.expect_ident()?;
                    ty.name.push('.');
                    ty.name.push_str(&name);
                }
                Arguments => ty.generic_args = self.parse_type_list(TypeList::Arguments)?,
                Tuple => {
                    ty.name = "Tuple".into();
                    ty.generic_args = self.parse_type_list(TypeList::Tuple)?;
                }
                Optional => {
                    self.expect_symbol('?')?;
                    ty.is_optional = true;
                    return Ok(ty);
                }
                Finish => return Ok(ty),
            }
            previous = Some(action);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{decode, nuis_fn_type_reference_step_v1, step, Action::*, TypeParseError};

    #[test]
    fn type_reference_replies_are_unique_and_terminal_actions_cannot_resume() {
        for previous in [
            None,
            Some(Prefix),
            Some(Name),
            Some(Dot),
            Some(Segment),
            Some(Arguments),
            Some(Tuple),
            Some(Optional),
            Some(Finish),
        ] {
            for token in (-2..=127).chain([0xff0e, 0xff1c, 0xff1f, 0xff08]) {
                let result = step(previous, token);
                if matches!(previous, Some(Optional | Finish)) {
                    assert_eq!(result, Err(TypeParseError::InvalidReferenceAction));
                } else {
                    assert!(result.is_ok(), "{previous:?} {token}");
                }
                let expected = result.ok();
                for tag in (0..=9).chain([i64::MIN, -1, i64::MAX]) {
                    assert_eq!(
                        decode(previous, token, tag).ok(),
                        expected.filter(|a| *a as i64 == tag),
                        "{previous:?} {token} {tag}"
                    );
                }
            }
        }
        for bad in [i64::MIN, -1, 7, 8, 9, i64::MAX] {
            for token in [-2, -1, 40, 46, 60, 63] {
                assert_eq!(unsafe { nuis_fn_type_reference_step_v1(bad, token) }, -1);
            }
        }
    }
}
