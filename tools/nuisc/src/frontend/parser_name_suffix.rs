use super::parser_types::{TypeList, TypeParseError};
use super::{AstTypeRef, Parser};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum NameSite {
    Primary,
    Member,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum NameSuffix {
    Bare,
    Call(Vec<AstTypeRef>),
    Literal(Vec<AstTypeRef>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Name = 0,
    Parsed = 1,
    Failed = 2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Bare,
    Call,
    Literal,
    TypeArgs,
    Restore,
}

#[cfg(any(not(nuis_token_hex_native), test))]
fn reference(next: Option<char>, site: NameSite, literals: bool, phase: Phase) -> Step {
    match (phase, next) {
        (Phase::Failed, _) => Step::Restore,
        (Phase::Name, Some('<')) => Step::TypeArgs,
        (_, Some('(')) => Step::Call,
        (_, Some('{')) if site == NameSite::Primary && literals => Step::Literal,
        (Phase::Parsed, _) => Step::Restore,
        _ => Step::Bare,
    }
}

#[cfg(any(nuis_token_hex_native, test))]
fn decode(
    tag: i64,
    next: Option<char>,
    site: NameSite,
    literals: bool,
    phase: Phase,
) -> Result<Step, String> {
    let call = next == Some('(');
    let literal = next == Some('{') && literals && site == NameSite::Primary;
    match tag {
        0 if phase == Phase::Name && !call && !literal && next != Some('<') => Ok(Step::Bare),
        1 if phase != Phase::Failed && call => Ok(Step::Call),
        2 if phase != Phase::Failed && literal => Ok(Step::Literal),
        3 if phase == Phase::Name && next == Some('<') => Ok(Step::TypeArgs),
        4 if phase == Phase::Failed || (phase == Phase::Parsed && !call && !literal) => {
            Ok(Step::Restore)
        }
        _ => Err("invalid native name suffix transition".to_owned()),
    }
}

impl Parser {
    fn name_suffix_step(&self, site: NameSite, phase: Phase) -> Result<Step, String> {
        let next = self.current_symbol();
        #[cfg(not(nuis_token_hex_native))]
        return Ok(reference(next, site, self.allow_struct_literals, phase));

        #[cfg(nuis_token_hex_native)]
        {
            use std::sync::Once;
            extern "C" {
                fn nuis_fn_name_suffix_v1(
                    symbol: i64,
                    member: i64,
                    literals: i64,
                    phase: i64,
                ) -> i64;
            }
            // The component sees one scalar or -1 and parser context. It cannot
            // inspect type arguments, mutate the cursor or allocate AST nodes.
            let tag = unsafe {
                nuis_fn_name_suffix_v1(
                    next.map_or(-1, |c| i64::from(c as u32)),
                    i64::from(site == NameSite::Member),
                    i64::from(self.allow_struct_literals),
                    phase as i64,
                )
            };
            let step = decode(tag, next, site, self.allow_struct_literals, phase)?;
            static FIRST: [Once; 5] = [const { Once::new() }; 5];
            FIRST[tag as usize].call_once(|| {
                if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
                    let label = ["bare", "call", "literal", "type-args", "restore"][tag as usize];
                    eprintln!("expression-parse: selected nuis/name_suffix_v1 {label}");
                }
            });
            Ok(step)
        }
    }

    pub(super) fn parse_name_suffix(&mut self, site: NameSite) -> Result<NameSuffix, String> {
        let mut step = self.name_suffix_step(site, Phase::Name)?;
        let mut args = Vec::new();
        if step == Step::TypeArgs {
            let checkpoint = self.cursor;
            let phase = match self.parse_type_list(TypeList::Arguments) {
                Ok(types) => {
                    args = types;
                    Phase::Parsed
                }
                Err(TypeParseError::Syntax(_)) => Phase::Failed,
                #[cfg(nuis_token_hex_native)]
                Err(error) => {
                    self.cursor = checkpoint;
                    return Err(error.into());
                }
            };
            let reply = self.name_suffix_step(site, phase);
            if !matches!(reply, Ok(Step::Call | Step::Literal)) {
                self.cursor = checkpoint;
            }
            step = reply?;
        }
        match step {
            Step::Bare | Step::Restore => Ok(NameSuffix::Bare),
            Step::Call => Ok(NameSuffix::Call(args)),
            Step::Literal => Ok(NameSuffix::Literal(args)),
            Step::TypeArgs => Err("repeated type argument probe after name".to_owned()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::lexer::{tokenize, Token};
    use nuis_semantics::model::{AstBinaryOp, AstExpr};

    #[test]
    fn transitions_match_the_parser_context_and_reject_other_replies() {
        for symbol in (0..=127u8)
            .map(|n| Some(char::from(n)))
            .chain([None, Some('（'), Some('＜')])
        {
            for site in [NameSite::Primary, NameSite::Member] {
                for literals in [true, false] {
                    let mut parser = Parser::new(symbol.map(Token::Symbol).into_iter().collect());
                    parser.allow_struct_literals = literals;
                    for phase in [Phase::Name, Phase::Parsed, Phase::Failed] {
                        let expected = reference(symbol, site, literals, phase);
                        assert_eq!(parser.name_suffix_step(site, phase).unwrap(), expected);
                        let accepted: Vec<_> = [i64::MIN, -1, 0, 1, 2, 3, 4, 5, i64::MAX]
                            .into_iter()
                            .filter_map(|tag| decode(tag, symbol, site, literals, phase).ok())
                            .collect();
                        assert_eq!(accepted, [expected]);
                        assert_eq!(parser.cursor, 0);
                    }
                }
            }
        }
    }

    #[test]
    fn only_a_call_or_a_permitted_literal_keeps_type_arguments() {
        for site in [NameSite::Primary, NameSite::Member] {
            for literals in [false, true] {
                for tail in ["(", "{", ">", "word", "", "->", "2", "\"(\""] {
                    let source = format!("<Box<i64>, ref T?> /* gap */ {tail}");
                    let mut p = Parser::new(tokenize(&source).unwrap());
                    p.allow_struct_literals = literals;
                    let suffix = p.parse_name_suffix(site).unwrap();
                    let args = match tail {
                        "(" => match suffix {
                            NameSuffix::Call(args) => args,
                            _ => panic!("expected a call"),
                        },
                        "{" if site == NameSite::Primary && literals => match suffix {
                            NameSuffix::Literal(args) => args,
                            _ => panic!("expected a literal"),
                        },
                        _ => {
                            assert_eq!(suffix, NameSuffix::Bare);
                            assert_eq!(p.cursor, 0);
                            continue;
                        }
                    };
                    assert_eq!(args.len(), 2);
                    assert_eq!(args[0].generic_args[0].name, "i64");
                    assert!(args[1].is_ref && args[1].is_optional);
                    assert!(p.peek_symbol(tail.chars().next().unwrap()));
                }
            }
        }
    }

    #[test]
    fn partial_type_lists_restore_the_exact_start_of_the_probe() {
        for text in [
            "x <",
            "x < y",
            "x < y && z",
            "x < (T",
            "x < Foo<T,>(",
            "x < , (",
            "x < T, > {",
        ] {
            let mut parser = Parser::new(tokenize(text).unwrap());
            parser.expect_ident().unwrap();
            assert_eq!(
                parser.parse_name_suffix(NameSite::Primary).unwrap(),
                NameSuffix::Bare
            );
            assert_eq!(parser.cursor, 1, "{text}");
        }
        let mut parser = Parser::new(tokenize("x < y > z").unwrap());
        let expr = parser.parse_expr().unwrap();
        parser.expect_eof().unwrap();
        assert!(
            matches!(expr, AstExpr::Binary { op: AstBinaryOp::Gt, lhs, .. }
            if matches!(*lhs, AstExpr::Binary { op: AstBinaryOp::Lt, .. }))
        );
    }
}
