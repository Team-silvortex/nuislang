#[cfg(any(nuis_token_hex_native, test))]
use super::parser_infix::checked_pick;
#[cfg(nuis_token_hex_native)]
use super::parser_infix::symbol_pair_reply;
use super::{AstBinaryOp, Token};

type Pick = Option<(AstBinaryOp, usize)>;

#[cfg(any(not(nuis_token_hex_native), test))]
fn reference_equality(rest: &[Token]) -> Pick {
    use Token::Symbol as S;
    match rest {
        [S('='), S('='), ..] => Some((AstBinaryOp::Eq, 2)),
        [S('!'), S('='), ..] => Some((AstBinaryOp::Ne, 2)),
        _ => None,
    }
}

#[cfg(not(nuis_token_hex_native))]
pub(super) fn recognize_equality(rest: &[Token]) -> Result<Pick, String> {
    Ok(reference_equality(rest))
}

#[cfg(nuis_token_hex_native)]
pub(super) fn recognize_equality(rest: &[Token]) -> Result<Pick, String> {
    extern "C" {
        fn nuis_fn_equality_op_v1(first: i64, second: i64) -> i64;
    }
    let reply = symbol_pair_reply(rest, nuis_fn_equality_op_v1);
    let pick = decode_equality(reply, rest)?;
    if let Some((op, _)) = &pick {
        static EQ: std::sync::Once = std::sync::Once::new();
        static NE: std::sync::Once = std::sync::Once::new();
        let (once, name) = if *op == AstBinaryOp::Eq {
            (&EQ, "eq")
        } else {
            (&NE, "ne")
        };
        once.call_once(|| {
            if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
                eprintln!("expression-parse: selected nuis/equality_op_v1 {name}");
            }
        });
    }
    Ok(pick)
}

#[cfg(any(nuis_token_hex_native, test))]
fn decode_equality(reply: i64, rest: &[Token]) -> Result<Pick, String> {
    match reply {
        0 => Ok(None),
        1 => checked_pick(rest, AstBinaryOp::Eq, &['=', '=']),
        2 => checked_pick(rest, AstBinaryOp::Ne, &['!', '=']),
        _ => Err("invalid native equality operator tag".into()),
    }
}

#[cfg(any(not(nuis_token_hex_native), test))]
fn reference(rest: &[Token]) -> Pick {
    use Token::Symbol as S;
    match rest {
        [S('<'), S('='), ..] => Some((AstBinaryOp::Le, 2)),
        [S('>'), S('='), ..] => Some((AstBinaryOp::Ge, 2)),
        [S('<'), ..] => Some((AstBinaryOp::Lt, 1)),
        [S('>'), ..] => Some((AstBinaryOp::Gt, 1)),
        _ => None,
    }
}

#[cfg(not(nuis_token_hex_native))]
pub(super) fn recognize(rest: &[Token]) -> Result<Pick, String> {
    Ok(reference(rest))
}

#[cfg(nuis_token_hex_native)]
pub(super) fn recognize(rest: &[Token]) -> Result<Pick, String> {
    extern "C" {
        fn nuis_fn_comparison_op_v1(first: i64, second: i64) -> i64;
    }
    let reply = symbol_pair_reply(rest, nuis_fn_comparison_op_v1);
    let pick = decode(reply, rest)?;
    if let Some((_, width)) = &pick {
        static SINGLE: std::sync::Once = std::sync::Once::new();
        static PAIR: std::sync::Once = std::sync::Once::new();
        let once = if *width == 1 { &SINGLE } else { &PAIR };
        once.call_once(|| {
            if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
                eprintln!("expression-parse: selected nuis/comparison_op_v1 width={width}");
            }
        });
    }
    Ok(pick)
}

#[cfg(any(nuis_token_hex_native, test))]
fn decode(reply: i64, rest: &[Token]) -> Result<Pick, String> {
    let (op, spelling): (_, &[char]) = match reply {
        0 => return Ok(None),
        1 => (AstBinaryOp::Lt, &['<']),
        2 => (AstBinaryOp::Le, &['<', '=']),
        3 => (AstBinaryOp::Gt, &['>']),
        4 => (AstBinaryOp::Ge, &['>', '=']),
        _ => return Err("invalid native comparison operator tag".into()),
    };
    checked_pick(rest, op, spelling)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::{
        lexer::tokenize,
        parser::{AstExpr, Parser},
    };

    #[test]
    fn two_token_lookahead_matches_stage0_without_consuming_neighbors() {
        use Token::Symbol as S;
        let mut tokens: Vec<_> = (0u8..=127).map(|b| S(char::from(b))).collect();
        tokens.extend([
            S('\u{ff1c}'),
            Token::Integer(60),
            Token::Arrow,
            Token::Word("=".into()),
        ]);
        assert_eq!(recognize(&[]).unwrap(), None);
        assert_eq!(recognize_equality(&[]).unwrap(), None);
        for first in &tokens {
            let last = std::slice::from_ref(first);
            assert_eq!(recognize(last).unwrap(), reference(last));
            assert_eq!(recognize_equality(last).unwrap(), None);
            for second in &tokens {
                let rest = [first.clone(), second.clone(), S('=')];
                assert_eq!(recognize(&rest).unwrap(), reference(&rest), "{rest:?}");
                assert_eq!(
                    recognize_equality(&rest).unwrap(),
                    reference_equality(&rest),
                    "{rest:?}"
                );
            }
        }
        for (tag, rest) in [
            (9, vec![]),
            (2, vec![S('<')]),
            (4, vec![S('>'), Token::Arrow]),
            (1, vec![S('>')]),
        ] {
            assert!(decode(tag, &rest).is_err());
            assert!(decode_equality(tag, &rest).is_err());
        }
    }

    #[test]
    fn equality_is_left_associative_between_relation_and_logical_and() {
        use AstBinaryOp::*;
        let mut parser =
            Parser::new(tokenize("1 < 2 = /* gap */ = 4 >= 3 ! = !flag && flag;").unwrap());
        let AstExpr::Binary { op: And, lhs, .. } = parser.parse_expr().unwrap() else {
            panic!("expected &&");
        };
        let AstExpr::Binary { op: Ne, lhs, rhs } = *lhs else {
            panic!("expected !=");
        };
        assert!(matches!(
            *rhs,
            AstExpr::Unary {
                op: nuis_semantics::model::AstUnaryOp::Not,
                ..
            }
        ));
        let AstExpr::Binary { op: Eq, lhs, rhs } = *lhs else {
            panic!("expected ==");
        };
        assert!(matches!(*lhs, AstExpr::Binary { op: Lt, .. }));
        assert!(matches!(*rhs, AstExpr::Binary { op: Ge, .. }));
        assert!(parser.peek_symbol(';'));
    }

    #[test]
    fn lone_symbols_and_assignment_lookahead_do_not_steal_tokens() {
        for symbol in ['=', '!'] {
            let mut parser = Parser::new(tokenize(&format!("flag {symbol} other")).unwrap());
            assert!(matches!(parser.parse_expr().unwrap(), AstExpr::Var(_)));
            assert!(parser.peek_symbol(symbol));
        }
        let mut parser = Parser::new(tokenize("flag = /* gap */ = !other;").unwrap());
        assert!(parser.try_parse_assignment_stmt().unwrap().is_none());
        assert_eq!(parser.cursor, 0);
        assert!(matches!(
            parser.parse_expr().unwrap(),
            AstExpr::Binary {
                op: AstBinaryOp::Eq,
                ..
            }
        ));
        let mut parser = Parser::new(tokenize("flag = !other;").unwrap());
        assert!(matches!(
            parser.try_parse_assignment_stmt().unwrap(),
            Some(crate::frontend::parser::AstStmt::AssignLocal { .. })
        ));
        parser.expect_eof().unwrap();
    }

    #[test]
    fn comparisons_stay_left_associative_and_leave_delimiters_for_the_caller() {
        use AstBinaryOp::*;
        let mut parser = Parser::new(tokenize("1 ^ 2 < 4 > /* gap */ = 3 + 1;").unwrap());
        let expr = parser.parse_expr().unwrap();
        assert!(matches!(expr, AstExpr::Binary { op: Ge, lhs, rhs }
            if matches!(*lhs, AstExpr::Binary { op: Lt, lhs: ref left, .. }
                if matches!(**left, AstExpr::Binary { op: Xor, .. }))
            && matches!(*rhs, AstExpr::Binary { op: Add, .. })));
        assert!(parser.peek_symbol(';'));
        let mut parser = Parser::new(tokenize("pick<i64>(x) < = 5,").unwrap());
        assert!(
            matches!(parser.parse_expr().unwrap(), AstExpr::Binary { op: Le, lhs, .. }
            if matches!(*lhs, AstExpr::Call { generic_args: ref args, .. } if args.len() == 1))
        );
        assert!(parser.peek_symbol(','));
    }
}
