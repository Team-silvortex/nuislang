use super::parser_statements::{link_binding, EXPECTED_LINK_DIRECTION};
use super::{AstStmt, Parser, Token};
use std::sync::Once;

extern "C" {
    fn nuis_fn_link_statement_step_v1(previous: i64, token: i64) -> i64;
}

const INVALID: &str = "invalid native link statement transition";
const LINK: i64 = -2;
const OUTPUT: i64 = -3;
const INPUT: i64 = -4;
const MARKER: i64 = -5;
const COLON: i64 = ':' as i64;
const EQUAL: i64 = '=' as i64;
const SEMI: i64 = ';' as i64;

fn code(token: Option<&Token>) -> i64 {
    match token {
        Some(Token::Word(word)) => match word.as_str() {
            "link" => LINK,
            "output" => OUTPUT,
            "input" => INPUT,
            "marker" => MARKER,
            _ => -1,
        },
        Some(Token::Symbol(c)) => *c as i64,
        _ => -1,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i64)]
enum Action {
    Other = 1,
    Name,
    Annotation,
    Assign,
    Output,
    Input,
    Marker,
    Finish,
    MissingEqual,
    MissingDirection,
    MissingSemicolon,
}

// Reject stale or malformed replies before consuming the proposed token.
fn decode(previous: Option<Action>, token: i64, tag: i64) -> Result<Action, String> {
    use Action::*;
    match (previous, token, tag) {
        (None, LINK, 2) => Ok(Name),
        (None, t, 1) if t != LINK => Ok(Other),
        (Some(Name), COLON, 3) => Ok(Annotation),
        (Some(Name | Annotation), EQUAL, 4) => Ok(Assign),
        (Some(Name), t, 9) if !matches!(t, EQUAL | COLON) => Ok(MissingEqual),
        (Some(Annotation), t, 9) if t != EQUAL => Ok(MissingEqual),
        (Some(Assign), OUTPUT, 5) => Ok(Output),
        (Some(Assign), INPUT, 6) => Ok(Input),
        (Some(Assign), MARKER, 7) => Ok(Marker),
        (Some(Assign), t, 10) if !matches!(t, OUTPUT | INPUT | MARKER) => Ok(MissingDirection),
        (Some(Output | Input | Marker), SEMI, 8) => Ok(Finish),
        (Some(Output | Input | Marker), t, 11) if t != SEMI => Ok(MissingSemicolon),
        _ => Err(INVALID.into()),
    }
}

impl Parser {
    fn link_step(&self, previous: Option<Action>) -> Result<Action, String> {
        let token = code(self.tokens.get(self.cursor));
        let tag =
            unsafe { nuis_fn_link_statement_step_v1(previous.map_or(0, |a| a as i64), token) };
        let action = decode(previous, token, tag)?;
        static FIRST: [Once; 11] = [const { Once::new() }; 11];
        let index = action as usize - 1;
        FIRST[index].call_once(|| {
            if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
                let label = [
                    "other",
                    "name",
                    "annotation",
                    "assign",
                    "output",
                    "input",
                    "marker",
                    "finish",
                    "missing-equal",
                    "missing-direction",
                    "missing-semicolon",
                ][index];
                eprintln!("statement-parse: selected nuis/link_statement_step_v1 {label}");
            }
        });
        Ok(action)
    }

    pub(super) fn parse_link_stmt(&mut self) -> Result<Option<AstStmt>, String> {
        #[cfg(test)]
        if self.reference_control {
            return self.parse_reference_link_stmt();
        }

        use Action::*;
        match self.link_step(None)? {
            Other => return Ok(None),
            Name => self.cursor += 1,
            _ => return Err(INVALID.into()),
        }
        let name = self.expect_ident()?;
        let mut boundary = self.link_step(Some(Name))?;
        let ty = if boundary == Annotation {
            self.cursor += 1;
            let ty = self.parse_type_ref()?;
            boundary = self.link_step(Some(Annotation))?;
            Some(ty)
        } else {
            None
        };
        match boundary {
            Assign => self.cursor += 1,
            MissingEqual => self.expect_symbol('=')?,
            _ => return Err(INVALID.into()),
        }
        let direction = self.link_step(Some(Assign))?;
        let callee = match direction {
            Output => "data_output_pipe",
            Input => "data_input_pipe",
            Marker => "data_marker",
            // Unlike expect_symbol, the seed's direction probe consumes nothing on error.
            MissingDirection => return Err(EXPECTED_LINK_DIRECTION.to_owned()),
            _ => return Err(INVALID.into()),
        };
        self.cursor += 1;
        let payload = self.parse_expr()?;
        match self.link_step(Some(direction))? {
            Finish => self.cursor += 1,
            MissingSemicolon => self.expect_symbol(';')?,
            _ => return Err(INVALID.into()),
        }
        Ok(Some(link_binding(name, ty, callee, payload)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replies_cannot_change_direction_or_skip_a_boundary() {
        use Action::*;
        let actions = [
            Other,
            Name,
            Annotation,
            Assign,
            Output,
            Input,
            Marker,
            Finish,
            MissingEqual,
            MissingDirection,
            MissingSemicolon,
        ];
        for previous in std::iter::once(None).chain(actions.map(Some)) {
            for token in [
                LINK,
                OUTPUT,
                INPUT,
                MARKER,
                COLON,
                EQUAL,
                SEMI,
                -1,
                0,
                i64::MAX,
            ] {
                let tag = unsafe {
                    nuis_fn_link_statement_step_v1(previous.map_or(0, |a| a as i64), token)
                };
                let valid = matches!(
                    previous,
                    None | Some(Name | Annotation | Assign | Output | Input | Marker)
                );
                if valid {
                    assert_eq!(decode(previous, token, tag).unwrap() as i64, tag);
                } else {
                    assert_eq!(tag, -1);
                }
                for reply in (0..=12).chain([-1, i64::MIN, i64::MAX]) {
                    if reply != tag || !valid {
                        assert_eq!(decode(previous, token, reply), Err(INVALID.into()));
                    }
                }
            }
        }
        for previous in [i64::MIN, -1, 12, i64::MAX] {
            assert_eq!(
                unsafe { nuis_fn_link_statement_step_v1(previous, EQUAL) },
                -1
            );
        }
    }
}
