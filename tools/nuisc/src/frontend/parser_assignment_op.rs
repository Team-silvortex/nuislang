use super::{AssignmentOp, Parser, Token};

type Pick = Option<(AssignmentOp, usize)>;

#[cfg(any(not(nuis_token_hex_native), test))]
fn reference(rest: &[Token]) -> Pick {
    use Token::Symbol as S;
    match rest {
        [S('='), S('='), ..] => None,
        [S('='), ..] => Some((AssignmentOp::Assign, 1)),
        [S('+'), S('='), ..] => Some((AssignmentOp::AddAssign, 2)),
        [S('-'), S('='), ..] => Some((AssignmentOp::SubAssign, 2)),
        [S('*'), S('='), ..] => Some((AssignmentOp::MulAssign, 2)),
        [S('/'), S('='), ..] => Some((AssignmentOp::DivAssign, 2)),
        [S('%'), S('='), ..] => Some((AssignmentOp::RemAssign, 2)),
        _ => None,
    }
}

#[cfg(any(nuis_token_hex_native, test))]
fn decode(tag: i64, rest: &[Token]) -> Result<Pick, String> {
    use super::parser_infix::checked_pick;
    let (op, spelling): (_, &[char]) = match tag {
        0 => return Ok(None),
        // Validating just the first symbol would let an erroneous reply split ==.
        1 if !matches!(rest.get(1), Some(Token::Symbol('='))) => (AssignmentOp::Assign, &['=']),
        2 => (AssignmentOp::AddAssign, &['+', '=']),
        3 => (AssignmentOp::SubAssign, &['-', '=']),
        4 => (AssignmentOp::MulAssign, &['*', '=']),
        5 => (AssignmentOp::DivAssign, &['/', '=']),
        6 => (AssignmentOp::RemAssign, &['%', '=']),
        _ => return Err("invalid native assignment operator tag".into()),
    };
    checked_pick(rest, op, spelling)
}

#[cfg(nuis_token_hex_native)]
fn recognize(rest: &[Token]) -> Result<Pick, String> {
    use super::parser_infix::symbol_pair_reply;
    use std::sync::Once;
    extern "C" {
        fn nuis_fn_assignment_op_v1(first: i64, second: i64) -> i64;
    }
    let tag = symbol_pair_reply(rest, nuis_fn_assignment_op_v1);
    let pick = decode(tag, rest)?;
    if pick.is_some() {
        static FIRST: [Once; 6] = [const { Once::new() }; 6];
        let index = (tag - 1) as usize; // decode accepted a tag in 1..=6.
        FIRST[index].call_once(|| {
            if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
                let name = ["assign", "add", "sub", "mul", "div", "rem"][index];
                eprintln!("statement-parse: selected nuis/assignment_op_v1 {name}");
            }
        });
    }
    Ok(pick)
}

impl Parser {
    // The candidate must choose whether to commit the probe before moving past the operator.
    pub(super) fn assignment_pick(&self) -> Result<Pick, String> {
        let rest = &self.tokens[self.cursor..];
        #[cfg(all(nuis_token_hex_native, test))]
        if self.reference_control {
            return Ok(reference(rest));
        }
        #[cfg(not(nuis_token_hex_native))]
        return Ok(reference(rest));
        #[cfg(nuis_token_hex_native)]
        recognize(rest)
    }

    #[cfg(any(not(nuis_token_hex_native), test))]
    pub(super) fn consume_assignment_op(&mut self) -> Result<Option<AssignmentOp>, String> {
        let Some((op, width)) = self.assignment_pick()? else {
            return Ok(None);
        };
        self.cursor += width;
        Ok(Some(op))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::{
        lexer::tokenize,
        parser::{AstBinaryOp, AstExpr, AstStmt},
    };

    #[test]
    fn assignment_lookahead_consumes_only_the_selected_spelling() {
        let mut tokens: Vec<_> = (0..=127u8).map(|c| Token::Symbol(char::from(c))).collect();
        tokens.extend([
            Token::Arrow,
            Token::Symbol('＝'),
            Token::Word("=".into()),
            Token::Integer(61),
        ]);
        let check = |rest: Vec<Token>| {
            let expected = reference(&rest);
            let mut p = Parser::new(rest);
            assert_eq!(
                p.consume_assignment_op().unwrap(),
                expected.map(|v| v.0),
                "{:?}",
                p.tokens
            );
            assert_eq!(p.cursor, expected.map_or(0, |v| v.1));
        };
        check(vec![]);
        for first in &tokens {
            check(vec![first.clone()]);
            for second in &tokens {
                check(vec![first.clone(), second.clone(), Token::Symbol('=')]);
            }
        }
    }

    #[test]
    fn assignment_tags_cannot_split_equality_or_consume_an_incomplete_pair() {
        use Token::Symbol as S;
        assert!(decode(1, &[S('='), S('=')]).is_err());
        assert!(decode(1, &[S('!'), S('=')]).is_err());
        assert!(decode(2, &[S('+')]).is_err());
        assert!(decode(4, &[S('/'), S('=')]).is_err());
        assert!(decode(6, &[S('%'), Token::Arrow]).is_err());
        assert!(decode(7, &[S('^'), S('=')]).is_err());
        assert!(decode(-1, &[]).is_err());
    }

    #[test]
    fn equality_rewinds_to_the_target_and_compound_assignment_keeps_its_rhs() {
        for source in ["x = /* gap */ = y;", "x != y;", "x <= y;", "x >= y;"] {
            let mut p = Parser::new(tokenize(source).unwrap());
            assert!(p.try_parse_assignment_stmt().unwrap().is_none());
            assert_eq!(p.cursor, 0);
            assert!(matches!(p.parse_expr().unwrap(), AstExpr::Binary { .. }));
            assert!(p.peek_symbol(';'));
        }
        let mut p = Parser::new(tokenize("x + /* gap */ = a == b;").unwrap());
        let Some(AstStmt::AssignLocal {
            value:
                AstExpr::Binary {
                    op: AstBinaryOp::Add,
                    rhs,
                    ..
                },
            ..
        }) = p.try_parse_assignment_stmt().unwrap()
        else {
            panic!("expected expanded assignment")
        };
        assert!(matches!(
            *rhs,
            AstExpr::Binary {
                op: AstBinaryOp::Eq,
                ..
            }
        ));
        p.expect_eof().unwrap();
    }
}
