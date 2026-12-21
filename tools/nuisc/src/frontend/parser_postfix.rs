use super::name_suffix::{NameSite, NameSuffix};
use super::{AstExpr, Parser};
use std::sync::Once;

extern "C" {
    fn nuis_fn_postfix_step_v1(symbol: i64, head: i64, bare: i64, literals: i64) -> i64;
    fn nuis_fn_postfix_member_v1(head: i64, bare: i64, arity: i64) -> i64;
    fn nuis_fn_postfix_argument_v1(symbol: i64, end: i64, first: i64) -> i64;
}

#[derive(Debug, PartialEq, Eq)]
enum Step {
    Stop,
    Call,
    Invoke,
    Member,
    Index,
    Try,
    Literal,
}

#[derive(Debug, PartialEq, Eq)]
enum Member {
    Field,
    Qualified,
    Method,
}

#[derive(Debug, PartialEq, Eq)]
enum Argument {
    Empty,
    First,
    Next,
    Finish,
}

fn trace<const N: usize>(first: &[Once; N], leaf: &str, labels: &[&str; N], tag: i64) {
    let index = tag as usize; // All tags pass a decoder before tracing.
    first[index].call_once(|| {
        if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
            eprintln!(
                "expression-parse: selected nuis/postfix_{leaf}_v1 {}",
                labels[index]
            );
        }
    });
}

// Only a grouped primary can start with an already dotted path. Do not
// stringify the path (or clone a growing receiver) for each subsequent dot.
fn path_head(mut expr: &AstExpr) -> Option<char> {
    while let AstExpr::FieldAccess { base, .. } = expr {
        expr = base;
    }
    match expr {
        AstExpr::Var(name) => name.chars().next(),
        _ => None,
    }
}

fn scalar(c: Option<char>) -> i64 {
    c.map_or(-1, |c| c as i64)
}

fn decode_step(
    tag: i64,
    symbol: Option<char>,
    head: Option<char>,
    bare: bool,
    literals: bool,
) -> Result<Step, String> {
    // Check the token and the operands needed to realize a reply. Name
    // capitalization and the empty-argument exception belong to Nuis.
    match (tag, symbol) {
        (1, Some('(')) if head.is_some() => Ok(Step::Call),
        (2, Some('(')) if !bare => Ok(Step::Invoke),
        (3, Some('.')) => Ok(Step::Member),
        (4, Some('[')) => Ok(Step::Index),
        (5, Some('?')) => Ok(Step::Try),
        (6, Some('{')) if literals && head.is_some() => Ok(Step::Literal),
        (0, Some('(' | '.' | '[' | '?')) => Err("missing native postfix continuation".into()),
        (0, _) => Ok(Step::Stop),
        _ => Err("invalid native postfix continuation".into()),
    }
}

fn step(
    symbol: Option<char>,
    head: Option<char>,
    bare: bool,
    literals: bool,
) -> Result<Step, String> {
    // The leaf sees no cursor, token storage, argument list or AST pointers.
    let tag = unsafe {
        nuis_fn_postfix_step_v1(
            scalar(symbol),
            scalar(head),
            i64::from(bare),
            i64::from(literals),
        )
    };
    let step = decode_step(tag, symbol, head, bare, literals)?;
    static FIRST: [Once; 7] = [const { Once::new() }; 7];
    trace(
        &FIRST,
        "step",
        &[
            "stop", "call", "invoke", "member", "index", "try", "literal",
        ],
        tag,
    );
    Ok(step)
}

fn decode_member(tag: i64, head: Option<char>, arity: Option<usize>) -> Result<Member, String> {
    match (tag, arity) {
        (0, None) => Ok(Member::Field),
        (1, Some(_)) if head.is_some() => Ok(Member::Qualified),
        (2, Some(_)) => Ok(Member::Method),
        _ => Err("invalid native postfix member reduction".into()),
    }
}

fn member(head: Option<char>, bare: bool, arity: Option<usize>) -> Result<Member, String> {
    let count = arity.map_or(-1, |n| n as i64);
    let tag = unsafe { nuis_fn_postfix_member_v1(scalar(head), i64::from(bare), count) };
    let reduction = decode_member(tag, head, arity)?;
    static FIRST: [Once; 3] = [const { Once::new() }; 3];
    trace(&FIRST, "member", &["field", "qualified", "method"], tag);
    Ok(reduction)
}

fn decode_argument(tag: i64, first: bool) -> Result<Argument, String> {
    match (tag, first) {
        (0, true) => Ok(Argument::Empty),
        (1, true) => Ok(Argument::First),
        (2, false) => Ok(Argument::Next),
        (3, false) => Ok(Argument::Finish),
        _ => Err("invalid native postfix argument decision".into()),
    }
}

fn argument(symbol: Option<char>, end: char, first: bool) -> Result<Argument, String> {
    let tag = unsafe { nuis_fn_postfix_argument_v1(scalar(symbol), end as i64, i64::from(first)) };
    let decision = decode_argument(tag, first)?;
    static FIRST: [Once; 4] = [const { Once::new() }; 4];
    trace(
        &FIRST,
        "argument",
        &["empty", "first", "next", "finish"],
        tag,
    );
    Ok(decision)
}

impl Parser {
    pub(super) fn parse_argument_list_contents(
        &mut self,
        end: char,
    ) -> Result<Vec<AstExpr>, String> {
        let mut args = Vec::new();
        loop {
            match argument(self.current_symbol(), end, args.is_empty())? {
                Argument::Empty | Argument::Finish => return Ok(args),
                Argument::First => {}
                Argument::Next => self.expect_symbol(',')?,
            }
            args.push(self.parse_expr()?);
        }
    }

    pub(super) fn parse_postfix(&mut self) -> Result<AstExpr, String> {
        let mut expr = self.parse_primary()?;
        let mut head = path_head(&expr);
        loop {
            let symbol = self.current_symbol();
            let bare = matches!(expr, AstExpr::Var(_));
            expr = match step(symbol, head, bare, self.allow_struct_literals)? {
                Step::Stop => return Ok(expr),
                Step::Call => AstExpr::Call {
                    callee: self.postfix_path(&expr)?,
                    generic_args: Vec::new(),
                    args: self.parse_call_arguments()?,
                },
                Step::Invoke => AstExpr::Invoke {
                    callee: Box::new(expr),
                    args: self.parse_call_arguments()?,
                },
                Step::Member => {
                    self.expect_symbol('.')?;
                    let name = self.expect_ident()?;
                    let (generic_args, args, arity) =
                        match self.parse_name_suffix(NameSite::Member)? {
                            NameSuffix::Call(types) => {
                                let args = self.parse_call_arguments()?;
                                let arity = args.len();
                                (types, args, Some(arity))
                            }
                            NameSuffix::Bare => (Vec::new(), Vec::new(), None),
                            NameSuffix::Literal(_) => {
                                return Err("unexpected literal after member".into())
                            }
                        };
                    match member(head, bare, arity)? {
                        Member::Field => AstExpr::FieldAccess {
                            base: Box::new(expr),
                            field: name,
                        },
                        Member::Qualified => AstExpr::Call {
                            callee: format!("{}.{name}", self.postfix_path(&expr)?),
                            generic_args,
                            args,
                        },
                        Member::Method => AstExpr::MethodCall {
                            receiver: Box::new(expr),
                            method: name,
                            generic_args,
                            args,
                        },
                    }
                }
                Step::Index => {
                    self.expect_symbol('[')?;
                    let index = self.parse_expr()?;
                    self.expect_symbol(']')?;
                    AstExpr::Call {
                        callee: "load_at".into(),
                        generic_args: Vec::new(),
                        args: vec![expr, index],
                    }
                }
                Step::Try => {
                    self.expect_symbol('?')?;
                    AstExpr::Try(Box::new(expr))
                }
                Step::Literal => {
                    let type_name = self.postfix_path(&expr)?;
                    self.expect_symbol('{')?;
                    let fields = self.parse_struct_field_list()?;
                    self.expect_symbol('}')?;
                    AstExpr::StructLiteral {
                        type_name,
                        type_args: Vec::new(),
                        fields,
                    }
                }
            };
            if !matches!(expr, AstExpr::FieldAccess { .. }) {
                head = None;
            }
        }
    }

    fn postfix_path(&self, expr: &AstExpr) -> Result<String, String> {
        self.qualified_expr_path(expr)
            .ok_or_else(|| "native postfix expected a qualified path".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_native_continuation_respects_the_seed_grammar() {
        for (head, bare) in [
            (None, false),
            (Some('x'), true),
            (Some('x'), false),
            (Some('A'), true),
            (Some('Z'), false),
            (Some('_'), true),
        ] {
            let qualified = head.is_some_and(|ch| ch.is_ascii_uppercase());
            for symbol in (0..=127u8).map(|c| Some(c as char)).chain([None]) {
                for literals in [true, false] {
                    let expected = match symbol {
                        Some('(') if bare || qualified => Step::Call,
                        Some('(') => Step::Invoke,
                        Some('.') => Step::Member,
                        Some('[') => Step::Index,
                        Some('?') => Step::Try,
                        Some('{') if literals && qualified => Step::Literal,
                        _ => Step::Stop,
                    };
                    assert_eq!(step(symbol, head, bare, literals).unwrap(), expected);
                }
            }
            for arity in [None, Some(0), Some(1), Some(3)] {
                let expected = match arity {
                    None => Member::Field,
                    Some(n) if qualified && (bare || n > 0) => Member::Qualified,
                    _ => Member::Method,
                };
                assert_eq!(member(head, bare, arity).unwrap(), expected);
            }
        }
    }

    #[test]
    fn invalid_replies_cannot_eat_a_delimiter_or_discard_arguments() {
        for tag in [i64::MIN, -1, 1, 2, 3, 4, 5, 6, 7, i64::MAX] {
            assert!(decode_step(tag, Some(']'), Some('T'), true, true).is_err());
        }
        for symbol in ['(', '.', '[', '?'] {
            assert!(decode_step(0, Some(symbol), None, false, false).is_err());
        }
        assert!(decode_step(6, Some('{'), Some('T'), true, false).is_err());
        assert!(decode_step(1, Some('('), None, false, true).is_err());
        assert!(decode_member(0, Some('T'), Some(0)).is_err());
        assert!(decode_member(1, None, Some(1)).is_err());
        assert!(decode_member(2, Some('x'), None).is_err());
        assert!(decode_member(i64::MAX, None, None).is_err());
        for tag in [i64::MIN, -1, 2, 3, 4, i64::MAX] {
            assert!(decode_argument(tag, true).is_err());
        }
        for tag in [i64::MIN, -1, 0, 1, 4, i64::MAX] {
            assert!(decode_argument(tag, false).is_err());
        }
    }
}
