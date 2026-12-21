use super::{AstMatchPattern, Position, Token};
use std::sync::Once;

extern "C" {
    fn nuis_fn_match_pattern_step_v1(site: i64, token: i64, next: i64, after: i64) -> i64;
    fn nuis_fn_match_alternative_v1(
        field: i64,
        previous: i64,
        member: i64,
        token: i64,
        next: i64,
    ) -> i64;
}

pub(super) const INVALID: &str = "invalid native match pattern transition";

const NAME: i64 = -2;
const WILD: i64 = -3;
const BOOL: i64 = -4;
const INT: i64 = -5;
const LPAREN: i64 = '(' as i64;
const RPAREN: i64 = ')' as i64;
const OPEN: i64 = '{' as i64;
const CLOSE: i64 = '}' as i64;
const LT: i64 = '<' as i64;
const DOT: i64 = '.' as i64;
const COMMA: i64 = ',' as i64;
const PIPE: i64 = '|' as i64;

fn code(token: Option<&Token>) -> i64 {
    match token {
        Some(Token::Word(word)) => match word.as_str() {
            "_" => WILD,
            "true" | "false" => BOOL,
            _ => NAME,
        },
        Some(Token::Integer(_)) => INT,
        Some(Token::Symbol(c)) => *c as i64,
        _ => -1,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i64)]
pub(super) enum Site {
    Atom,
    Typed,
    Qualified,
    Fields,
    AfterField,
    First,
    Tuple,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i64)]
pub(super) enum Action {
    Wildcard = 1,
    Boolean,
    Binding,
    Type,
    Integer,
    Range,
    Paren,
    OpenFields,
    Payload,
    Unit,
    Field,
    Comma,
    EndFields,
    Group,
    Element,
    Trailing,
    EndTuple,
    BadPattern,
    BadType,
}

// Check the phase and the shape of the tokens consumed by each reply before
// the host moves its cursor. A malformed reply never selects the seed parser.
fn decode(site: Site, token: i64, next: i64, after: i64, tag: i64) -> Result<Action, String> {
    use Action::*;
    use Site::*;
    match (site, tag, token) {
        (Atom, 1, WILD) => Ok(Wildcard),
        (Atom, 2, BOOL) => Ok(Boolean),
        (Atom, 3, NAME) if !matches!(next, OPEN | LPAREN | LT | DOT) => Ok(Binding),
        (Atom, 4, NAME) if matches!(next, OPEN | LPAREN | LT | DOT) => Ok(Type),
        (Atom, 5, INT) if (next, after) != (DOT, DOT) => Ok(Integer),
        (Atom, 6, INT) if (next, after) == (DOT, DOT) => Ok(Range),
        (Atom, 7, LPAREN) => Ok(Paren),
        (Atom | Typed | Qualified, 8, OPEN) => Ok(OpenFields),
        (Typed | Qualified, 9, LPAREN) => Ok(Payload),
        (Qualified, 10, _) if !matches!(token, OPEN | LPAREN) => Ok(Unit),
        (Fields, 11, _) if token != CLOSE => Ok(Field),
        (AfterField, 11, _) if !matches!(token, COMMA | CLOSE) => Ok(Field),
        (AfterField, 12, COMMA) => Ok(Comma),
        (Fields | AfterField, 13, CLOSE) => Ok(EndFields),
        (First, 14, _) if token != COMMA => Ok(Group),
        (First | Tuple, 15, COMMA) if next != RPAREN => Ok(Element),
        (First | Tuple, 16, COMMA) if next == RPAREN => Ok(Trailing),
        (Tuple, 17, _) if token != COMMA => Ok(EndTuple),
        (Atom, 18, _) if !matches!(token, WILD | BOOL | NAME | INT | LPAREN | OPEN) => {
            Ok(BadPattern)
        }
        (Typed, 19, _) if !matches!(token, OPEN | LPAREN) => Ok(BadType),
        _ => Err(INVALID.into()),
    }
}

pub(super) fn step(site: Site, tokens: &[Token]) -> Result<Action, String> {
    let token = code(tokens.first());
    let next = code(tokens.get(1));
    let after = code(tokens.get(2));
    let tag = unsafe { nuis_fn_match_pattern_step_v1(site as i64, token, next, after) };
    let action = decode(site, token, next, after, tag)?;
    static FIRST: [Once; 19] = [const { Once::new() }; 19];
    let index = action as usize - 1;
    FIRST[index].call_once(|| {
        if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
            let label = [
                "wildcard",
                "boolean",
                "binding",
                "type",
                "integer",
                "range",
                "paren",
                "fields",
                "payload",
                "unit",
                "field",
                "comma",
                "end-fields",
                "group",
                "element",
                "trailing",
                "end-tuple",
                "bad-pattern",
                "bad-type",
            ][index];
            eprintln!("statement-parse: selected nuis/match_pattern_step_v1 {label}");
        }
    });
    Ok(action)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i64)]
pub(super) enum Alternative {
    More = 1,
    PendingError,
    Single,
    Alternatives,
    Reject,
}

fn decode_alternative(
    position: Position,
    previous: Option<Alternative>,
    member: i64,
    token: i64,
    next: i64,
    tag: i64,
) -> Result<Alternative, String> {
    use Alternative::*;
    if !matches!(previous, None | Some(More | PendingError)) || !(0..=2).contains(&member) {
        return Err(INVALID.into());
    }
    let pipe = token == PIPE && next != PIPE;
    let invalid = previous == Some(PendingError)
        || member == 1
        || (position == Position::Field && member == 2);
    match tag {
        1 if pipe && !invalid => Ok(More),
        2 if pipe && invalid => Ok(PendingError),
        3 if !pipe && previous.is_none() => Ok(Single),
        4 if !pipe && previous.is_some() && !invalid => Ok(Alternatives),
        5 if !pipe && previous.is_some() && invalid => Ok(Reject),
        _ => Err(INVALID.into()),
    }
}

pub(super) fn alternative(
    position: Position,
    previous: Option<Alternative>,
    pattern: &AstMatchPattern,
    tokens: &[Token],
) -> Result<Alternative, String> {
    let member = match pattern {
        AstMatchPattern::Wildcard => 1,
        AstMatchPattern::Bind(_) => 2,
        _ => 0,
    };
    let token = code(tokens.first());
    let next = code(tokens.get(1));
    let tag = unsafe {
        nuis_fn_match_alternative_v1(
            position as i64,
            previous.map_or(0, |a| a as i64),
            member,
            token,
            next,
        )
    };
    let action = decode_alternative(position, previous, member, token, next, tag)?;
    static FIRST: [[Once; 5]; 2] = [const { [const { Once::new() }; 5] }; 2];
    let index = action as usize - 1;
    FIRST[position as usize][index].call_once(|| {
        if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
            let scope = ["arm", "field"][position as usize];
            let label = ["more", "pending-error", "single", "alternatives", "reject"][index];
            eprintln!("statement-parse: selected nuis/match_alternative_v1 {scope}-{label}");
        }
    });
    Ok(action)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_pattern_window_has_one_admissible_native_reply() {
        use Site::*;
        for site in [Atom, Typed, Qualified, Fields, AfterField, First, Tuple] {
            for token in [
                -1, WILD, BOOL, NAME, INT, OPEN, CLOSE, LPAREN, RPAREN, COMMA, DOT, PIPE,
            ] {
                for next in [-1, OPEN, LT, DOT, LPAREN, RPAREN, PIPE] {
                    for after in [-1, DOT] {
                        let result = unsafe {
                            nuis_fn_match_pattern_step_v1(site as i64, token, next, after)
                        };
                        assert!((1..=19).contains(&result));
                        for tag in -1..=20 {
                            assert_eq!(
                                decode(site, token, next, after, tag)
                                    .ok()
                                    .map(|action| action as i64),
                                (tag == result).then_some(tag),
                                "{site:?} {token} {next} {after} -> {tag}"
                            );
                        }
                    }
                }
            }
        }
        for site in [-1, 7, i64::MAX] {
            assert_eq!(
                unsafe { nuis_fn_match_pattern_step_v1(site, WILD, PIPE, PIPE) },
                -1
            );
        }
    }

    #[test]
    fn only_a_single_pipe_can_continue_a_live_alternative_list() {
        use Alternative::*;
        for pos in [Position::Arm, Position::Field] {
            for previous in [
                None,
                Some(More),
                Some(PendingError),
                Some(Single),
                Some(Alternatives),
                Some(Reject),
            ] {
                for member in -1..=3 {
                    for (token, next) in [
                        (PIPE, NAME),
                        (PIPE, PIPE),
                        (PIPE, -1),
                        (-1, -1),
                        (CLOSE, PIPE),
                    ] {
                        let result = unsafe {
                            nuis_fn_match_alternative_v1(
                                pos as i64,
                                previous.map_or(0, |p| p as i64),
                                member,
                                token,
                                next,
                            )
                        };
                        let valid = matches!(previous, None | Some(More | PendingError))
                            && (0..=2).contains(&member);
                        if valid {
                            assert!((1..=5).contains(&result));
                        } else {
                            assert_eq!(result, -1);
                        }
                        for tag in -1..=6 {
                            assert_eq!(
                                decode_alternative(pos, previous, member, token, next, tag)
                                    .ok()
                                    .map(|action| action as i64),
                                (valid && tag == result).then_some(tag),
                                "{pos:?} {previous:?} {member} {token} {next} -> {tag}"
                            );
                        }
                    }
                }
            }
        }
        for pos in [-1, 2] {
            assert_eq!(
                unsafe { nuis_fn_match_alternative_v1(pos, 0, 0, PIPE, NAME) },
                -1
            );
        }
    }
}
