use super::{parser_types::TypeList, AstEnumVariant, AstEnumVariantKind, Parser, Token};
use std::sync::Once;

extern "C" {
    fn nuis_fn_enum_variant_step_v1(previous: i64, token: i64) -> i64;
}

const DOC: i64 = -2;
const AT: i64 = '@' as i64;
const PAREN: i64 = '(' as i64;
const BRACE: i64 = '{' as i64;
const COMMA: i64 = ',' as i64;
const CLOSE: i64 = '}' as i64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i64)]
enum Action {
    Doc = 1,
    Attribute,
    Name,
    Unit,
    Tuple,
    Named,
    Comma,
    Empty,
    Finish,
    Trailing,
}

// A prefix commits to a name. In particular, a malformed reply must never
// discard pending documentation or erase the distinction between A and A().
fn decode(previous: Option<Action>, token: i64, tag: i64) -> Result<Action, String> {
    use Action::*;
    let invalid = "invalid native enum variant transition";
    match (previous, token, tag) {
        (None, CLOSE, 8) => Ok(Empty),
        (Some(Comma), CLOSE, 10) => Ok(Trailing),
        (None | Some(Comma), CLOSE, _) => Err(invalid.into()),
        (None | Some(Doc | Attribute | Comma), DOC, 1) => Ok(Doc),
        (None | Some(Doc | Attribute | Comma), AT, 2) => Ok(Attribute),
        (None | Some(Doc | Attribute | Comma), _, 3) if !matches!(token, DOC | AT) => Ok(Name),
        (Some(Name), _, 4) if !matches!(token, PAREN | BRACE) => Ok(Unit),
        (Some(Name), PAREN, 5) => Ok(Tuple),
        (Some(Name), BRACE, 6) => Ok(Named),
        (Some(Unit | Tuple | Named), COMMA, 7) => Ok(Comma),
        (Some(Unit | Tuple | Named), _, 9) if token != COMMA => Ok(Finish),
        _ => Err(invalid.into()),
    }
}

fn step(previous: Option<Action>, token: i64) -> Result<Action, String> {
    let tag =
        unsafe { nuis_fn_enum_variant_step_v1(previous.map_or(0, |action| action as i64), token) };
    let action = decode(previous, token, tag)?;
    static FIRST: [Once; 10] = [const { Once::new() }; 10];
    let index = action as usize - 1;
    FIRST[index].call_once(|| {
        if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
            let label = [
                "doc",
                "attribute",
                "name",
                "unit",
                "tuple",
                "named",
                "comma",
                "empty",
                "finish",
                "trailing",
            ][index];
            eprintln!("declaration-parse: selected nuis/enum_variant_step_v1 {label}");
        }
    });
    Ok(action)
}

impl Parser {
    pub(super) fn parse_enum_variants(&mut self) -> Result<Vec<AstEnumVariant>, String> {
        use Action::*;
        let mut variants = Vec::new();
        let mut attributes = Vec::new();
        let mut name = None;
        let mut previous = None;
        loop {
            let token = match self.tokens.get(self.cursor) {
                Some(Token::DocComment(_)) => DOC,
                Some(Token::Symbol(c)) => *c as i64,
                _ => -1,
            };
            let action = step(previous, token)?;
            previous = Some(action);
            let kind = match action {
                Doc => {
                    attributes.push(self.parse_doc_comment_attribute()?);
                    continue;
                }
                Attribute => {
                    attributes.push(self.parse_attribute()?);
                    continue;
                }
                Name => {
                    name = Some(self.expect_ident()?);
                    self.ensure_doc_only_attributes("enum variant", &attributes)?;
                    continue;
                }
                Unit => AstEnumVariantKind::Unit,
                Tuple => AstEnumVariantKind::Tuple(self.parse_type_list(TypeList::Tuple)?),
                Named => AstEnumVariantKind::Struct(self.parse_braced_declaration_fields()?),
                Comma => {
                    self.expect_symbol(',')?;
                    continue;
                }
                Empty | Finish | Trailing => return Ok(variants),
            };
            variants.push(AstEnumVariant {
                attributes: std::mem::take(&mut attributes),
                name: name.take().ok_or("missing native enum variant name")?,
                kind,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{decode, nuis_fn_enum_variant_step_v1, step, Action::*};

    #[test]
    fn only_one_enum_reply_is_valid_and_terminal_actions_cannot_resume() {
        for previous in [
            None,
            Some(Doc),
            Some(Attribute),
            Some(Name),
            Some(Unit),
            Some(Tuple),
            Some(Named),
            Some(Comma),
            Some(Empty),
            Some(Finish),
            Some(Trailing),
        ] {
            for token in (-2..=127).chain([0xff08, 0xff0c, 0xff20, 0xff5b, 0xff5d]) {
                let result = step(previous, token);
                if let Some(terminal @ (Empty | Finish | Trailing)) = previous {
                    assert_eq!(
                        result,
                        Err("invalid native enum variant transition".to_owned())
                    );
                    assert_eq!(
                        unsafe { nuis_fn_enum_variant_step_v1(terminal as i64, token) },
                        -1
                    );
                } else {
                    assert!(result.is_ok(), "{previous:?}, token={token}");
                }
                let actual = result.ok();
                for tag in (0..=11).chain([i64::MIN, -1, i64::MAX]) {
                    assert_eq!(
                        decode(previous, token, tag).ok(),
                        actual.filter(|a| *a as i64 == tag),
                        "{previous:?}, token={token}, tag={tag}"
                    );
                }
            }
        }
        for bad in [i64::MIN, -1, 11, i64::MAX] {
            for token in [-2, -1, 40, 44, 64, 123, 125] {
                assert_eq!(unsafe { nuis_fn_enum_variant_step_v1(bad, token) }, -1);
            }
        }
    }
}
