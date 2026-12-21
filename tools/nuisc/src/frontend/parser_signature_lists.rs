use super::{AstParam, AstTypeRef, AstWherePredicate, Parser, Token};
use std::sync::Once;

extern "C" {
    fn nuis_fn_signature_step_v1(end: i64, previous: i64, token: i64) -> i64;
}

const WHERE: i64 = -2;
const PLUS: i64 = '+' as i64;
const COMMA: i64 = ',' as i64;
const BODY: i64 = '{' as i64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Site {
    Predicates,
    Function,
    Lambda,
}

impl Site {
    fn end(self) -> i64 {
        match self {
            Self::Predicates => 0,
            Self::Function => ')' as i64,
            Self::Lambda => '|' as i64,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i64)]
enum Action {
    Where = 1,
    Name,
    Colon,
    Type,
    Plus,
    Comma,
    Finish,
    Empty,
    Trailing,
    Absent,
}

// Check the reply before touching the cursor. In particular, neither an absent
// clause nor an empty parameter list can erase a partially read entry.
fn decode(site: Site, previous: Option<Action>, token: i64, tag: i64) -> Result<Action, String> {
    use Action::*;
    let predicates = site == Site::Predicates;
    match (previous, tag) {
        (None, 1) if predicates && token == WHERE => Ok(Where),
        (None, 10) if predicates && token != WHERE => Ok(Absent),
        (None, 8) if !predicates && token == site.end() => Ok(Empty),
        (None, 2) if !predicates && token != site.end() => Ok(Name),
        (Some(Where), 2) if predicates => Ok(Name),
        (Some(Name), 3) => Ok(Colon),
        (Some(Colon), 4) => Ok(Type),
        (Some(Plus), 4) if predicates => Ok(Type),
        (Some(Type), 5) if predicates && token == PLUS => Ok(Plus),
        (Some(Type), 6) if token == COMMA => Ok(Comma),
        (Some(Type), 7) if token != COMMA && !(predicates && token == PLUS) => Ok(Finish),
        (Some(Comma), 9) if predicates && token == BODY => Ok(Trailing),
        (Some(Comma), 2) if !predicates || token != BODY => Ok(Name),
        _ => Err("invalid native signature list transition".into()),
    }
}

fn step(site: Site, previous: Option<Action>, token: i64) -> Result<Action, String> {
    let tag = unsafe {
        nuis_fn_signature_step_v1(
            site.end(),
            previous.map_or(0, |action| action as i64),
            token,
        )
    };
    let action = decode(site, previous, token, tag)?;
    static FIRST: [[Once; 10]; 3] = [const { [const { Once::new() }; 10] }; 3];
    let index = action as usize - 1;
    FIRST[site as usize][index].call_once(|| {
        if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
            let kind = ["where", "function", "lambda"][site as usize];
            let label = [
                "keyword", "name", "colon", "type", "plus", "comma", "finish", "empty", "trailing",
                "absent",
            ][index];
            eprintln!("declaration-parse: selected nuis/signature_step_v1 {kind} {label}");
        }
    });
    Ok(action)
}

impl Parser {
    pub(super) fn parse_where_predicate_list(&mut self) -> Result<Vec<AstWherePredicate>, String> {
        let mut predicates = Vec::new();
        self.parse_signature_entries(Site::Predicates, |name, ty| {
            if let Some(param_name) = name {
                predicates.push(AstWherePredicate {
                    param_name,
                    bounds: vec![ty],
                });
            } else {
                predicates
                    .last_mut()
                    .ok_or("missing native where predicate")?
                    .bounds
                    .push(ty);
            }
            Ok(())
        })?;
        Ok(predicates)
    }

    pub(super) fn parse_param_list(&mut self, close: char) -> Result<Vec<AstParam>, String> {
        let site = match close {
            ')' => Site::Function,
            '|' => Site::Lambda,
            _ => return Err("invalid parameter list delimiter".into()),
        };
        let mut params = Vec::new();
        self.parse_signature_entries(site, |name, ty| {
            params.push(AstParam {
                name: name.ok_or("missing native parameter name")?,
                ty,
            });
            Ok(())
        })?;
        Ok(params)
    }

    // Emit each complete type straight into its AST owner. Only a bound after
    // '+' has no new name; nested type separators never reach this machine.
    fn parse_signature_entries(
        &mut self,
        site: Site,
        mut emit: impl FnMut(Option<String>, AstTypeRef) -> Result<(), String>,
    ) -> Result<(), String> {
        use Action::*;
        let mut previous = None;
        let mut name = None;
        loop {
            let token = match self.tokens.get(self.cursor) {
                Some(Token::Word(word)) if word == "where" => WHERE,
                Some(Token::Symbol(c)) => *c as i64,
                _ => -1,
            };
            let action = step(site, previous, token)?;
            match action {
                Where => self.expect_word("where")?,
                Name => name = Some(self.expect_ident()?),
                Colon => self.expect_symbol(':')?,
                Type => emit(name.take(), self.parse_type_ref()?)?,
                Plus => self.expect_symbol('+')?,
                Comma => self.expect_symbol(',')?,
                Finish | Empty | Trailing | Absent => return Ok(()),
            }
            previous = Some(action);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{decode, nuis_fn_signature_step_v1, step, Action::*, Site};

    #[test]
    fn signature_actions_are_unique_and_reject_foreign_or_terminal_states() {
        for site in [Site::Predicates, Site::Function, Site::Lambda] {
            for token in (-2..=127).chain([0xff0c, 0xff09, 0xff5c]) {
                for previous in [
                    None,
                    Some(Where),
                    Some(Name),
                    Some(Colon),
                    Some(Type),
                    Some(Plus),
                    Some(Comma),
                    Some(Finish),
                    Some(Empty),
                    Some(Trailing),
                    Some(Absent),
                ] {
                    let invalid = matches!(previous, Some(Finish | Empty | Trailing | Absent))
                        || (site != Site::Predicates && matches!(previous, Some(Where | Plus)));
                    let actual = step(site, previous, token);
                    assert_eq!(actual.is_err(), invalid, "{site:?} {previous:?} {token}");
                    let action = actual.ok();
                    for tag in (0..=11).chain([i64::MIN, -1, i64::MAX]) {
                        assert_eq!(
                            decode(site, previous, token, tag).ok(),
                            action.filter(|a| *a as i64 == tag),
                            "{site:?} {previous:?} {token} {tag}"
                        );
                    }
                }
            }
        }
        for bad in [i64::MIN, -1, 11, 40, 125, i64::MAX] {
            assert_eq!(unsafe { nuis_fn_signature_step_v1(bad, 0, 41) }, -1);
            assert_eq!(unsafe { nuis_fn_signature_step_v1(0, bad, -2) }, -1);
        }
    }
}
