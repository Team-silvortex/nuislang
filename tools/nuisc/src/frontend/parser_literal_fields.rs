use super::{AstExpr, Parser};
use std::sync::Once;

extern "C" {
    fn nuis_fn_literal_field_step_v1(previous: i64, symbol: i64) -> i64;
}

// Nonterminal tags are fed back after the requested primitive succeeds.
// A field is appended only after its complete value has been parsed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i64)]
enum Action {
    Name = 1,
    Colon,
    Value,
    Comma,
    Empty,
    Finish,
    Trailing,
}

fn decode(previous: Option<Action>, symbol: Option<char>, tag: i64) -> Result<Action, String> {
    use Action::*;
    match (previous, tag) {
        (None | Some(Comma), 1) if symbol != Some('}') => Ok(Name),
        (Some(Name), 2) => Ok(Colon),
        (Some(Colon), 3) => Ok(Value),
        (Some(Value), 4) if symbol == Some(',') => Ok(Comma),
        (None, 5) if symbol == Some('}') => Ok(Empty),
        (Some(Value), 6) if symbol != Some(',') => Ok(Finish),
        (Some(Comma), 7) if symbol == Some('}') => Ok(Trailing),
        _ => Err("invalid native struct literal field transition".into()),
    }
}

fn step(previous: Option<Action>, symbol: Option<char>) -> Result<Action, String> {
    let tag = unsafe {
        nuis_fn_literal_field_step_v1(
            previous.map_or(0, |action| action as i64),
            symbol.map_or(-1, |c| c as i64),
        )
    };
    let action = decode(previous, symbol, tag)?;
    static FIRST: [Once; 7] = [const { Once::new() }; 7];
    let index = tag as usize - 1;
    FIRST[index].call_once(|| {
        if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
            let label = [
                "name", "colon", "value", "comma", "empty", "finish", "trailing",
            ][index];
            eprintln!("expression-parse: selected nuis/literal_field_step_v1 {label}");
        }
    });
    Ok(action)
}

impl Parser {
    pub(super) fn parse_struct_field_list(&mut self) -> Result<Vec<(String, AstExpr)>, String> {
        let mut fields = Vec::new();
        let mut name = None;
        let mut previous = None;
        loop {
            let action = step(previous, self.current_symbol())?;
            match action {
                Action::Name => name = Some(self.expect_ident()?),
                Action::Colon => self.expect_symbol(':')?,
                Action::Value => {
                    let key = name
                        .take()
                        .ok_or("missing native struct literal field name")?;
                    fields.push((key, self.parse_expr()?));
                }
                Action::Comma => self.expect_symbol(',')?,
                // Both primary and qualified literals own their closing brace.
                Action::Empty | Action::Finish | Action::Trailing => return Ok(fields),
            }
            previous = Some(action);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{decode, nuis_fn_literal_field_step_v1, step, Action::*};

    #[test]
    fn only_one_legal_field_action_can_follow_each_nonterminal() {
        for symbol in (0..=127u8).map(|n| Some(char::from(n))).chain([
            None,
            Some('\u{ff0c}'),
            Some('\u{ff5d}'),
        ]) {
            for previous in [None, Some(Name), Some(Colon), Some(Value), Some(Comma)] {
                let actual = step(previous, symbol).unwrap();
                for tag in [i64::MIN, -1, 0, 1, 2, 3, 4, 5, 6, 7, 8, i64::MAX] {
                    assert_eq!(
                        decode(previous, symbol, tag).ok(),
                        (tag == actual as i64).then_some(actual),
                        "{previous:?}, {symbol:?}, {tag}"
                    );
                }
            }
        }
        for terminal in [Empty, Finish, Trailing] {
            for tag in 1..=7 {
                assert!(decode(Some(terminal), Some('}'), tag).is_err());
            }
        }
        for previous in [i64::MIN, -1, 5, 6, 7, 8, i64::MAX] {
            assert_eq!(unsafe { nuis_fn_literal_field_step_v1(previous, 125) }, -1);
        }
    }
}
