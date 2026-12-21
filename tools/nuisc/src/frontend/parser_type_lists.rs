use super::parser_types::{TypeList, TypeParseError};
use super::{AstGenericParam, AstTypeRef, Parser};
use std::sync::Once;

extern "C" {
    fn nuis_fn_generic_parameter_step_v1(previous: i64, symbol: i64) -> i64;
    fn nuis_fn_type_list_step_v1(tuple: i64, previous: i64, symbol: i64) -> i64;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i64)]
enum ParameterAction {
    Name = 1,
    Colon,
    Bound,
    Plus,
    Comma,
    Finish,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i64)]
enum ListAction {
    Type = 1,
    Comma,
    Finish,
    Empty,
    Trailing,
}

fn decode_parameter(
    previous: Option<ParameterAction>,
    symbol: Option<char>,
    tag: i64,
) -> Result<ParameterAction, String> {
    use ParameterAction::*;
    match (previous, symbol, tag) {
        (None | Some(Comma), _, 1) => Ok(Name),
        (Some(Name), Some(':'), 2) => Ok(Colon),
        (Some(Colon | Plus), _, 3) => Ok(Bound),
        (Some(Bound), Some('+'), 4) => Ok(Plus),
        (Some(Name | Bound), Some(','), 5) => Ok(Comma),
        (Some(Name), _, 6) if !matches!(symbol, Some(':' | ',')) => Ok(Finish),
        (Some(Bound), _, 6) if !matches!(symbol, Some('+' | ',')) => Ok(Finish),
        _ => Err("invalid native generic parameter transition".into()),
    }
}

fn decode_list(
    kind: TypeList,
    previous: Option<ListAction>,
    symbol: Option<char>,
    tag: i64,
) -> Result<ListAction, TypeParseError> {
    use ListAction::*;
    let tuple_end = kind == TypeList::Tuple && symbol == Some(')');
    match (previous, tag) {
        (None | Some(Comma), 1) if !tuple_end => Ok(Type),
        (Some(Type), 2) if symbol == Some(',') => Ok(Comma),
        (Some(Type), 3) if symbol != Some(',') => Ok(Finish),
        (None, 4) if tuple_end => Ok(Empty),
        (Some(Comma), 5) if tuple_end => Ok(Trailing),
        _ => Err(TypeParseError::InvalidListAction),
    }
}

fn parameter_step(
    previous: Option<ParameterAction>,
    symbol: Option<char>,
) -> Result<ParameterAction, String> {
    let tag = unsafe {
        nuis_fn_generic_parameter_step_v1(
            previous.map_or(0, |step| step as i64),
            symbol.map_or(-1, |c| c as i64),
        )
    };
    let action = decode_parameter(previous, symbol, tag)?;
    static FIRST: [Once; 6] = [const { Once::new() }; 6];
    let index = action as usize - 1;
    FIRST[index].call_once(|| {
        if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
            let label = ["name", "colon", "bound", "plus", "comma", "finish"][index];
            eprintln!("type-parse: selected nuis/generic_parameter_step_v1 {label}");
        }
    });
    Ok(action)
}

fn list_step(
    kind: TypeList,
    previous: Option<ListAction>,
    symbol: Option<char>,
) -> Result<ListAction, TypeParseError> {
    let tuple = kind == TypeList::Tuple;
    let tag = unsafe {
        nuis_fn_type_list_step_v1(
            i64::from(tuple),
            previous.map_or(0, |step| step as i64),
            symbol.map_or(-1, |c| c as i64),
        )
    };
    let action = decode_list(kind, previous, symbol, tag)?;
    static FIRST: [[Once; 5]; 2] = [const { [const { Once::new() }; 5] }; 2];
    let index = action as usize - 1;
    FIRST[tuple as usize][index].call_once(|| {
        if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
            let site = if tuple { "tuple" } else { "arguments" };
            let label = ["type", "comma", "finish", "empty", "trailing"][index];
            eprintln!("type-parse: selected nuis/type_list_step_v1 {site} {label}");
        }
    });
    Ok(action)
}

impl Parser {
    pub(super) fn parse_generic_param_decl_list(&mut self) -> Result<Vec<AstGenericParam>, String> {
        use ParameterAction::*;
        self.expect_symbol('<')?;
        let mut params = Vec::new();
        let mut previous = None;
        loop {
            let action = parameter_step(previous, self.current_symbol())?;
            match action {
                Name => params.push(AstGenericParam {
                    name: self.expect_ident()?,
                    bounds: Vec::new(),
                }),
                Colon => self.expect_symbol(':')?,
                Bound => params
                    .last_mut()
                    .ok_or("missing native parameter name")?
                    .bounds
                    .push(self.parse_type_ref()?),
                Plus => self.expect_symbol('+')?,
                Comma => self.expect_symbol(',')?,
                Finish => {
                    self.expect_symbol('>')?;
                    return Ok(params);
                }
            }
            previous = Some(action);
        }
    }

    pub(super) fn parse_type_list(
        &mut self,
        kind: TypeList,
    ) -> Result<Vec<AstTypeRef>, TypeParseError> {
        use ListAction::*;
        let (open, close) = kind.delimiters();
        self.expect_symbol(open)?;
        let mut args = Vec::new();
        let mut previous = None;
        loop {
            let action = list_step(kind, previous, self.current_symbol())?;
            match action {
                Type => args.push(self.parse_native_type_ref()?),
                Comma => self.expect_symbol(',')?,
                Empty | Finish | Trailing => {
                    self.expect_symbol(close)?;
                    return Ok(args);
                }
            }
            previous = Some(action);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_parameter_and_type_actions_are_unique_and_fail_closed() {
        use ListAction as L;
        use ParameterAction as P;
        for symbol in (0..=127u8).map(|n| Some(char::from(n))).chain([
            None,
            Some('\u{ff0c}'),
            Some('\u{ff09}'),
            Some('\u{ff1e}'),
        ]) {
            let tags = (0..=7).chain([i64::MIN, -1, i64::MAX]);
            for previous in [
                None,
                Some(P::Name),
                Some(P::Colon),
                Some(P::Bound),
                Some(P::Plus),
                Some(P::Comma),
            ] {
                let action = parameter_step(previous, symbol).unwrap();
                for tag in tags.clone() {
                    assert_eq!(
                        decode_parameter(previous, symbol, tag).ok(),
                        (tag == action as i64).then_some(action),
                        "{previous:?} {symbol:?} {tag}"
                    );
                }
            }
            for kind in [TypeList::Arguments, TypeList::Tuple] {
                for previous in [None, Some(L::Type), Some(L::Comma)] {
                    let action = list_step(kind, previous, symbol).unwrap();
                    for tag in tags.clone() {
                        assert_eq!(
                            decode_list(kind, previous, symbol, tag).ok(),
                            (tag == action as i64).then_some(action),
                            "{kind:?} {previous:?} {symbol:?} {tag}"
                        );
                    }
                }
            }
        }
        for bad in [i64::MIN, -1, 6, 7, i64::MAX] {
            assert_eq!(unsafe { nuis_fn_generic_parameter_step_v1(bad, 44) }, -1);
            assert_eq!(unsafe { nuis_fn_type_list_step_v1(bad, 0, 41) }, -1);
        }
        assert!(parameter_step(Some(P::Finish), Some(',')).is_err());
        for terminal in [L::Finish, L::Empty, L::Trailing] {
            for kind in [TypeList::Tuple, TypeList::Arguments] {
                assert_eq!(
                    list_step(kind, Some(terminal), Some(',')),
                    Err(TypeParseError::InvalidListAction)
                );
            }
        }
    }
}
