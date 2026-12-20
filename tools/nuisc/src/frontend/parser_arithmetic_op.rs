use super::{AstBinaryOp, Parser, Token};

#[derive(Debug, Clone, Copy)]
pub(super) enum Level {
    Xor = 1,
    Additive = 2,
    Multiplicative = 3,
}

#[cfg(any(not(nuis_token_hex_native), test))]
fn reference(rest: &[Token], level: Level) -> Option<AstBinaryOp> {
    use Token::Symbol as S;
    match (level, rest.first()?) {
        (Level::Xor, S('^')) => Some(AstBinaryOp::Xor),
        (Level::Additive, S('+')) => Some(AstBinaryOp::Add),
        (Level::Additive, S('-')) => Some(AstBinaryOp::Sub),
        (Level::Multiplicative, S('*')) => Some(AstBinaryOp::Mul),
        (Level::Multiplicative, S('/')) => Some(AstBinaryOp::Div),
        (Level::Multiplicative, S('%')) => Some(AstBinaryOp::Rem),
        _ => None,
    }
}

#[cfg(any(nuis_token_hex_native, test))]
fn decode(tag: i64, rest: &[Token], level: Level) -> Result<Option<AstBinaryOp>, String> {
    use super::parser_infix::checked_pick;
    let (op, symbol) = match (level, tag) {
        (_, 0) => return Ok(None),
        (Level::Xor, 1) => (AstBinaryOp::Xor, '^'),
        (Level::Additive, 2) => (AstBinaryOp::Add, '+'),
        (Level::Additive, 3) => (AstBinaryOp::Sub, '-'),
        (Level::Multiplicative, 4) => (AstBinaryOp::Mul, '*'),
        (Level::Multiplicative, 5) => (AstBinaryOp::Div, '/'),
        (Level::Multiplicative, 6) => (AstBinaryOp::Rem, '%'),
        _ => return Err("invalid native arithmetic operator tag for precedence level".into()),
    };
    Ok(checked_pick(rest, op, &[symbol])?.map(|(op, _)| op))
}

#[cfg(nuis_token_hex_native)]
fn recognize(rest: &[Token], level: Level) -> Result<Option<AstBinaryOp>, String> {
    extern "C" {
        fn nuis_fn_arithmetic_op_v1(symbol: i64, level: i64) -> i64;
    }
    let Some(Token::Symbol(symbol)) = rest.first() else {
        return Ok(None);
    };
    // Only the current symbol and precedence level cross the scalar ABI.
    let tag = unsafe { nuis_fn_arithmetic_op_v1(i64::from(*symbol as u32), level as i64) };
    let op = decode(tag, rest, level)?;
    if op.is_some() {
        use std::sync::Once;
        static FIRST: [Once; 6] = [const { Once::new() }; 6];
        let index = (tag - 1) as usize; // decode accepted a tag in 1..=6.
        FIRST[index].call_once(|| {
            if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
                let name = ["xor", "add", "sub", "mul", "div", "rem"][index];
                eprintln!("expression-parse: selected nuis/arithmetic_op_v1 {name}");
            }
        });
    }
    Ok(op)
}

impl Parser {
    pub(super) fn consume_arithmetic(
        &mut self,
        level: Level,
    ) -> Result<Option<AstBinaryOp>, String> {
        let rest = &self.tokens[self.cursor..];
        #[cfg(not(nuis_token_hex_native))]
        let op = reference(rest, level);
        #[cfg(nuis_token_hex_native)]
        let op = recognize(rest, level)?;
        if op.is_some() {
            self.cursor += 1;
        }
        Ok(op)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::{lexer::tokenize, parser::AstExpr};

    #[test]
    fn only_a_matching_symbol_at_its_own_level_advances_the_cursor() {
        let mut tokens: Vec<_> = (0..=127u8).map(|c| Token::Symbol(char::from(c))).collect();
        tokens.extend([
            Token::Symbol('−'),
            Token::Symbol('＋'),
            Token::Arrow,
            Token::Word("*".into()),
            Token::Integer(94),
        ]);
        for level in [Level::Xor, Level::Additive, Level::Multiplicative] {
            let mut empty = Parser::new(vec![]);
            assert_eq!(empty.consume_arithmetic(level).unwrap(), None);
            assert_eq!(empty.cursor, 0);
            for token in &tokens {
                let mut p = Parser::new(vec![token.clone(), Token::Symbol('-')]);
                let expected = reference(&p.tokens, level);
                assert_eq!(
                    p.consume_arithmetic(level).unwrap(),
                    expected,
                    "{token:?} at {level:?}"
                );
                assert_eq!(p.cursor, usize::from(expected.is_some()));
            }
        }
    }

    #[test]
    fn invalid_tags_levels_and_spellings_fail_closed() {
        use Level::*;
        use Token::Symbol as S;
        for tag in [i64::MIN, -1, 7, i64::MAX] {
            assert!(decode(tag, &[S('+')], Additive).is_err());
        }
        assert!(decode(1, &[S('^')], Additive).is_err());
        assert!(decode(3, &[S('-')], Multiplicative).is_err());
        assert!(decode(4, &[S('*')], Xor).is_err());
        assert!(decode(2, &[S('-')], Additive).is_err());
        assert!(decode(5, &[Token::Arrow], Multiplicative).is_err());
        assert!(decode(6, &[], Multiplicative).is_err());
    }

    #[test]
    fn arithmetic_stays_left_associated_between_unary_and_comparison() {
        let expr = |src: &str| {
            let mut p = Parser::new(tokenize(src).unwrap());
            let ast = p.parse_expr().unwrap();
            assert!(p.peek_symbol(';'));
            ast
        };
        assert_eq!(
            expr("a ^ b ^ c + d - -e / /* gap */ f % g * *h < i;"),
            expr("((a ^ b) ^ ((c + d) - ((((-e) / f) % g) * (*h)))) < i;")
        );
        assert!(matches!(
            expr("a - -b;"),
            AstExpr::Binary {
                op: AstBinaryOp::Sub,
                ..
            }
        ));
        for symbol in ['+', '-', '*', '/', '%'] {
            let mut p = Parser::new(tokenize(&format!("a {symbol} /* gap */ = -b;")).unwrap());
            assert!(p.try_parse_assignment_stmt().unwrap().is_some());
            p.expect_eof().unwrap();
        }
    }
}
