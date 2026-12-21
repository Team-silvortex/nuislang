use super::{parser_attributes::DUPLICATE_PUB, AstStructField, AstVisibility, Parser, Token};
use std::sync::Once;

extern "C" {
    fn nuis_fn_declaration_field_step_v1(previous: i64, token: i64, is_public: i64) -> i64;
}

const DOC: i64 = -2;
const PUB: i64 = -3;
const AT: i64 = '@' as i64;
const COMMA: i64 = ',' as i64;
const CLOSE: i64 = '}' as i64;

fn lookahead(token: Option<&Token>) -> i64 {
    match token {
        Some(Token::DocComment(_)) => DOC,
        Some(Token::Word(word)) if word == "pub" => PUB,
        Some(Token::Symbol(symbol)) => *symbol as i64,
        _ => -1,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i64)]
enum Action {
    Doc = 1,
    Attribute,
    Public,
    Name,
    Colon,
    Type,
    Comma,
    Empty,
    Finish,
    Trailing,
    DuplicatePublic,
}

// Check the requested primitive before touching the cursor. In particular,
// a closer after a prefix must reach expect_ident, not end the list.
fn decode(previous: Option<Action>, token: i64, public: bool, tag: i64) -> Result<Action, String> {
    use Action::*;
    let invalid = "invalid native declaration field transition";
    match (previous, tag) {
        (Some(Name), 5) => Ok(Colon),
        (Some(Colon), 6) => Ok(Type),
        (Some(Type), 7) if token == COMMA => Ok(Comma),
        (Some(Type), 9) if token != COMMA => Ok(Finish),
        (None, 8) if token == CLOSE => Ok(Empty),
        (Some(Comma), 10) if token == CLOSE => Ok(Trailing),
        (None | Some(Comma), _) if token == CLOSE => Err(invalid.into()),
        (None | Some(Doc | Attribute | Public | Comma), _) => match (token, tag) {
            (DOC, 1) => Ok(Doc),
            (AT, 2) => Ok(Attribute),
            (PUB, 3) if !public => Ok(Public),
            (PUB, 11) if public => Ok(DuplicatePublic),
            (DOC | AT | PUB, _) => Err(invalid.into()),
            (_, 4) => Ok(Name),
            _ => Err(invalid.into()),
        },
        _ => Err(invalid.into()),
    }
}

fn step(previous: Option<Action>, token: i64, public: bool) -> Result<Action, String> {
    let tag = unsafe {
        nuis_fn_declaration_field_step_v1(
            previous.map_or(0, |action| action as i64),
            token,
            i64::from(public),
        )
    };
    let action = decode(previous, token, public, tag)?;
    static FIRST: [Once; 11] = [const { Once::new() }; 11];
    let index = action as usize - 1;
    FIRST[index].call_once(|| {
        if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
            let label = [
                "doc",
                "attribute",
                "pub",
                "name",
                "colon",
                "type",
                "comma",
                "empty",
                "finish",
                "trailing",
                "duplicate-pub",
            ][index];
            eprintln!("declaration-parse: selected nuis/declaration_field_step_v1 {label}");
        }
    });
    Ok(action)
}

impl Parser {
    pub(super) fn parse_declaration_fields(&mut self) -> Result<Vec<AstStructField>, String> {
        let mut fields = Vec::new();
        let mut attributes = Vec::new();
        let mut visibility = AstVisibility::Private;
        let mut name = None;
        let mut previous = None;
        loop {
            let action = step(
                previous,
                lookahead(self.tokens.get(self.cursor)),
                visibility == AstVisibility::Public,
            )?;
            match action {
                Action::Doc => attributes.push(self.parse_doc_comment_attribute()?),
                Action::Attribute => attributes.push(self.parse_attribute()?),
                Action::Public => {
                    self.expect_word("pub")?;
                    visibility = AstVisibility::Public;
                }
                Action::DuplicatePublic => return Err(DUPLICATE_PUB.to_owned()),
                Action::Name => name = Some(self.expect_ident()?),
                Action::Colon => self.expect_symbol(':')?,
                Action::Type => {
                    // Only parse_type_ref owns commas inside type arguments and tuples.
                    let ty = self.parse_type_ref()?;
                    fields.push(AstStructField {
                        visibility,
                        attributes: std::mem::take(&mut attributes),
                        name: name.take().ok_or("missing native declaration field name")?,
                        ty,
                    });
                    visibility = AstVisibility::Private;
                }
                Action::Comma => self.expect_symbol(',')?,
                Action::Empty | Action::Finish | Action::Trailing => return Ok(fields),
            }
            previous = Some(action);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{decode, nuis_fn_declaration_field_step_v1, step, Action::*, DOC, PUB};

    #[test]
    fn only_valid_declaration_replies_can_consume_a_prefix_or_close() {
        let tokens = (-1..=127).chain([DOC, PUB, 0xff0c, 0xff5d]);
        for token in tokens {
            for previous in [
                None,
                Some(Doc),
                Some(Attribute),
                Some(Public),
                Some(Name),
                Some(Colon),
                Some(Type),
                Some(Comma),
            ] {
                for public in [false, true] {
                    let actual = step(previous, token, public).unwrap();
                    for tag in (0..=12).chain([i64::MIN, -1, i64::MAX]) {
                        assert_eq!(
                            decode(previous, token, public, tag).ok(),
                            (tag == actual as i64).then_some(actual),
                            "{previous:?}, token={token}, public={public}, tag={tag}"
                        );
                    }
                }
            }
        }
        for previous in [Empty, Finish, Trailing, DuplicatePublic] {
            assert_eq!(
                unsafe { nuis_fn_declaration_field_step_v1(previous as i64, DOC, 0) },
                -1
            );
            for tag in 1..=11 {
                assert!(decode(Some(previous), DOC, false, tag).is_err());
            }
        }
    }
}
