use super::parser_destructure::{
    duplicate_binding, duplicate_field, invalid_binding, nested_binding,
};
use super::{Parser, Token};
use nuis_semantics::model::{AstDestructureBinding, AstDestructureField};
use std::collections::HashSet;
use std::sync::Once;

extern "C" {
    fn nuis_fn_destructure_field_step_v1(
        previous: i64,
        token: i64,
        next: i64,
        duplicate: i64,
    ) -> i64;
}

const INVALID: &str = "invalid native destructuring let transition";
const NAME: i64 = -2;
const WILD: i64 = -3;
const BOOL: i64 = -4;
const OPEN: i64 = '{' as i64;
const CLOSE: i64 = '}' as i64;
const LT: i64 = '<' as i64;
const COLON: i64 = ':' as i64;
const COMMA: i64 = ',' as i64;

fn code(token: Option<&Token>) -> i64 {
    match token {
        Some(Token::Word(word)) => match word.as_str() {
            "_" => WILD,
            "true" | "false" => BOOL,
            _ => NAME,
        },
        Some(Token::Symbol(c)) => *c as i64,
        _ => -1,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i64)]
enum Action {
    Field = 1,
    Shorthand,
    Colon,
    Rename,
    Ignore,
    Nested,
    Typed,
    Comma,
    Finish,
    BadBinding,
    DuplicateField,
    DuplicateBinding,
}

// The adapter checks the action before consuming tokens. A missing comma
// must reach expect_symbol('}'), not start another field as in match.
fn decode(
    previous: Option<Action>,
    token: i64,
    next: i64,
    duplicate: bool,
    tag: i64,
) -> Result<Action, String> {
    use Action::*;
    if duplicate {
        return match (previous, tag) {
            (Some(Field), 11) => Ok(DuplicateField),
            (Some(Shorthand | Rename | Nested | Typed), 12) => Ok(DuplicateBinding),
            _ => Err(INVALID.into()),
        };
    }
    match (previous, tag) {
        (None | Some(Comma), 1) if token != CLOSE => Ok(Field),
        (None | Some(Comma), 9) if token == CLOSE => Ok(Finish),
        (Some(Field), 2) if token != COLON => Ok(Shorthand),
        (Some(Field), 3) if token == COLON => Ok(Colon),
        (Some(Colon), 4) if token == NAME && !matches!(next, OPEN | LT) => Ok(Rename),
        (Some(Colon), 5) if token == WILD => Ok(Ignore),
        (Some(Colon), 6) if token == OPEN => Ok(Nested),
        (Some(Colon), 7) if matches!(token, NAME | BOOL) && matches!(next, OPEN | LT) => Ok(Typed),
        (Some(Colon), 10)
            if !matches!(token, NAME | WILD | OPEN)
                && !(token == BOOL && matches!(next, OPEN | LT)) =>
        {
            Ok(BadBinding)
        }
        (Some(Shorthand | Rename | Ignore | Nested | Typed), 8) if token == COMMA => Ok(Comma),
        (Some(Shorthand | Rename | Ignore | Nested | Typed), 9) if token != COMMA => Ok(Finish),
        _ => Err(INVALID.into()),
    }
}

fn step(
    previous: Option<Action>,
    token: i64,
    next: i64,
    duplicate: bool,
) -> Result<Action, String> {
    let tag = unsafe {
        nuis_fn_destructure_field_step_v1(
            previous.map_or(0, |a| a as i64),
            token,
            next,
            duplicate.into(),
        )
    };
    let action = decode(previous, token, next, duplicate, tag)?;
    static FIRST: [Once; 12] = [const { Once::new() }; 12];
    let index = action as usize - 1;
    FIRST[index].call_once(|| {
        if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
            let label = [
                "field",
                "shorthand",
                "colon",
                "rename",
                "ignore",
                "nested",
                "typed",
                "comma",
                "finish",
                "bad-binding",
                "duplicate-field",
                "duplicate-binding",
            ][index];
            eprintln!("statement-parse: selected nuis/destructure_field_step_v1 {label}");
        }
    });
    Ok(action)
}

// Source field names are local to a list. Bound names also cross nested
// lists, in source order, but only once the entire child pattern is valid.
fn record_names(binding: &AstDestructureBinding, seen: &mut HashSet<String>) -> Option<String> {
    match binding {
        AstDestructureBinding::Bind(name) => (!seen.insert(name.clone())).then(|| name.clone()),
        AstDestructureBinding::Ignore => None,
        AstDestructureBinding::Nested { fields, .. } => fields
            .iter()
            .find_map(|field| record_names(&field.binding, seen)),
    }
}

impl Parser {
    pub(super) fn parse_destructure_fields(&mut self) -> Result<Vec<AstDestructureField>, String> {
        use Action::*;
        self.expect_symbol('{')?;
        let mut fields = Vec::new();
        let mut keys = HashSet::new();
        let mut names = HashSet::new();
        let mut previous = None;
        let mut pending = None;
        let mut collision = None;
        loop {
            let action = step(
                previous,
                code(self.tokens.get(self.cursor)),
                code(self.tokens.get(self.cursor + 1)),
                collision.is_some(),
            )?;
            previous = Some(action);
            match action {
                Field => {
                    let key = self.expect_ident()?;
                    if !keys.insert(key.clone()) {
                        collision = Some(key.clone());
                    }
                    pending = Some(key);
                }
                Colon => self.expect_symbol(':')?,
                Shorthand | Rename | Ignore | Nested | Typed => {
                    let field = pending.take().ok_or(INVALID)?;
                    let binding = match action {
                        Shorthand => AstDestructureBinding::Bind(field.clone()),
                        Rename => AstDestructureBinding::Bind(self.expect_ident()?),
                        Ignore => {
                            self.expect_word("_")?;
                            AstDestructureBinding::Ignore
                        }
                        Nested | Typed => {
                            let ty = (action == Typed)
                                .then(|| self.parse_type_ref())
                                .transpose()?;
                            nested_binding(ty, self.parse_destructure_fields()?)?
                        }
                        _ => return Err(INVALID.into()),
                    };
                    collision = record_names(&binding, &mut names);
                    fields.push(AstDestructureField { field, binding });
                }
                Comma => self.expect_symbol(',')?,
                Finish => {
                    self.expect_symbol('}')?;
                    return Ok(fields);
                }
                BadBinding => return Err(invalid_binding(self.next())),
                DuplicateField => {
                    return Err(duplicate_field(collision.as_deref().ok_or(INVALID)?))
                }
                DuplicateBinding => {
                    return Err(duplicate_binding(collision.as_deref().ok_or(INVALID)?))
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Action::*, *};

    #[test]
    fn native_destructure_actions_cannot_skip_bindings_or_resume_closed_lists() {
        for previous in [
            None,
            Some(Field),
            Some(Shorthand),
            Some(Colon),
            Some(Rename),
            Some(Ignore),
            Some(Nested),
            Some(Typed),
            Some(Comma),
            Some(Finish),
            Some(BadBinding),
            Some(DuplicateField),
            Some(DuplicateBinding),
        ] {
            let phase = previous.map_or(0, |a| a as i64);
            for duplicate in [false, true] {
                let invalid = matches!(
                    previous,
                    Some(Finish | BadBinding | DuplicateField | DuplicateBinding)
                ) || (duplicate
                    && matches!(previous, None | Some(Colon | Comma | Ignore)));
                for token in [NAME, WILD, BOOL, -1, OPEN, CLOSE, COMMA, COLON, LT, 0xff0c] {
                    for next in [NAME, -1, OPEN, CLOSE, LT, 0xff5b] {
                        let result = step(previous, token, next, duplicate);
                        if invalid {
                            assert_eq!(result, Err(INVALID.into()));
                            assert_eq!(
                                unsafe {
                                    nuis_fn_destructure_field_step_v1(
                                        phase,
                                        token,
                                        next,
                                        duplicate.into(),
                                    )
                                },
                                -1
                            );
                        } else {
                            assert!(result.is_ok(), "{previous:?} {token} {next} {duplicate}");
                        }
                        for tag in (0..=13).chain([i64::MIN, -1, i64::MAX]) {
                            assert_eq!(
                                decode(previous, token, next, duplicate, tag).ok(),
                                result.as_ref().ok().copied().filter(|a| *a as i64 == tag),
                                "{previous:?} {token} {next} {duplicate} {tag}"
                            );
                        }
                    }
                }
            }
            for invalid in [i64::MIN, -1, 2, i64::MAX] {
                assert_eq!(
                    unsafe { nuis_fn_destructure_field_step_v1(phase, NAME, OPEN, invalid) },
                    -1
                );
            }
        }
        for invalid in [i64::MIN, -1, 13, i64::MAX] {
            assert_eq!(
                unsafe { nuis_fn_destructure_field_step_v1(invalid, NAME, OPEN, 0) },
                -1
            );
        }
    }
}
