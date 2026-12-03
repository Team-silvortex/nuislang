use super::{AstBinaryOp, Parser, Token};

#[cfg(any(not(nuis_token_hex_native), test))]
fn reference(rest: &[Token]) -> Option<AstBinaryOp> {
    use Token::Symbol as S;
    match rest {
        [S('&'), S('&'), ..] => Some(AstBinaryOp::And),
        [S('|'), S('|'), ..] => Some(AstBinaryOp::Or),
        _ => None,
    }
}

#[cfg(not(nuis_token_hex_native))]
fn recognize(rest: &[Token]) -> Result<Option<AstBinaryOp>, String> {
    Ok(reference(rest))
}

#[cfg(nuis_token_hex_native)]
fn recognize(rest: &[Token]) -> Result<Option<AstBinaryOp>, String> {
    use super::parser_infix::{checked_pick, symbol_pair_reply};
    extern "C" {
        fn nuis_fn_logical_op_v1(first: i64, second: i64) -> i64;
    }
    let (op, spelling): (_, &[char]) = match symbol_pair_reply(rest, nuis_fn_logical_op_v1) {
        0 => return Ok(None),
        1 => (AstBinaryOp::And, &['&', '&']),
        2 => (AstBinaryOp::Or, &['|', '|']),
        _ => return Err("invalid native logical operator tag".into()),
    };
    Ok(checked_pick(rest, op, spelling)?.map(|(op, _)| op))
}

impl Parser {
    pub(super) fn consume_logical(&mut self, expected: AstBinaryOp) -> Result<bool, String> {
        if recognize(&self.tokens[self.cursor..])? != Some(expected) {
            return Ok(false);
        }
        self.cursor += 2;
        #[cfg(nuis_token_hex_native)]
        {
            static AND: std::sync::Once = std::sync::Once::new();
            static OR: std::sync::Once = std::sync::Once::new();
            let (once, name) = if expected == AstBinaryOp::And {
                (&AND, "and")
            } else {
                (&OR, "or")
            };
            once.call_once(|| {
                if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
                    eprintln!("expression-parse: selected nuis/logical_op_v1 {name}");
                }
            });
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::lexer::tokenize;
    use crate::frontend::parser::{AstExpr, AstMatchPattern};

    #[test]
    fn logical_lookahead_and_wrong_precedence_do_not_move_the_cursor() {
        let mut symbols = (0..=127u8)
            .map(|b| Token::Symbol(char::from(b)))
            .collect::<Vec<_>>();
        symbols.extend([
            Token::Arrow,
            Token::Word("|".into()),
            Token::Symbol('\u{ff06}'),
        ]);
        for first in &symbols {
            assert_eq!(recognize(std::slice::from_ref(first)).unwrap(), None);
            for second in &symbols {
                let pair = [first.clone(), second.clone()];
                assert_eq!(recognize(&pair).unwrap(), reference(&pair), "{pair:?}");
            }
        }
        for (source, wrong, right) in [
            ("| /* gap */ | x", AstBinaryOp::And, AstBinaryOp::Or),
            ("& /* gap */ & x", AstBinaryOp::Or, AstBinaryOp::And),
        ] {
            let mut p = Parser::new(tokenize(source).unwrap());
            assert!(!p.consume_logical(wrong).unwrap());
            assert_eq!(p.cursor, 0);
            assert!(p.consume_logical(right).unwrap());
            assert!(p.peek_word("x"));
        }
        assert_eq!(recognize(&[]).unwrap(), None);
    }

    #[test]
    fn logical_precedence_association_and_pattern_pipe_stay_distinct() {
        use AstBinaryOp::*;
        let mut p = Parser::new(tokenize("a || b || c && d && e == f;").unwrap());
        let AstExpr::Binary { op: Or, lhs, rhs } = p.parse_expr().unwrap() else {
            panic!("expected outer ||")
        };
        assert!(matches!(*lhs, AstExpr::Binary { op: Or, .. }));
        let AstExpr::Binary { op: And, lhs, rhs } = *rhs else {
            panic!("expected inner &&")
        };
        assert!(matches!(*lhs, AstExpr::Binary { op: And, .. }));
        assert!(matches!(*rhs, AstExpr::Binary { op: Eq, .. }));
        assert!(p.peek_symbol(';'));
        for lone in ['&', '|'] {
            let mut p = Parser::new(tokenize(&format!("a {lone} b")).unwrap());
            assert!(matches!(p.parse_expr().unwrap(), AstExpr::Var(_)));
            assert!(p.peek_symbol(lone));
        }
        let mut p = Parser::new(tokenize("1 | 2 =>").unwrap());
        assert!(matches!(p.parse_match_pattern().unwrap(), AstMatchPattern::Or(v) if v.len() == 2));
        assert!(p.peek_symbol('='));
    }
}
