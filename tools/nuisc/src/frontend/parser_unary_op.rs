use super::{Parser, Token};
use nuis_semantics::model::AstUnaryOp;

#[cfg(any(not(nuis_token_hex_native), test))]
fn reference(symbol: char) -> Option<AstUnaryOp> {
    match symbol {
        '!' => Some(AstUnaryOp::Not),
        '-' => Some(AstUnaryOp::Neg),
        '*' => Some(AstUnaryOp::Deref),
        _ => None,
    }
}

#[cfg(any(nuis_token_hex_native, test))]
fn decode(tag: i64, symbol: char) -> Result<Option<AstUnaryOp>, String> {
    match (tag, symbol) {
        (0, _) => Ok(None),
        (1, '!') => Ok(Some(AstUnaryOp::Not)),
        (2, '-') => Ok(Some(AstUnaryOp::Neg)),
        (3, '*') => Ok(Some(AstUnaryOp::Deref)),
        _ => Err("invalid native unary operator tag for source symbol".into()),
    }
}

#[cfg(nuis_token_hex_native)]
fn recognize(symbol: char) -> Result<Option<AstUnaryOp>, String> {
    use std::sync::Once;
    extern "C" {
        fn nuis_fn_unary_op_v1(symbol: i64) -> i64;
    }
    // Only the current scalar crosses the ABI. The parser owns the operand.
    let tag = unsafe { nuis_fn_unary_op_v1(i64::from(symbol as u32)) };
    let op = decode(tag, symbol)?;
    if op.is_some() {
        static FIRST: [Once; 3] = [const { Once::new() }; 3];
        let index = (tag - 1) as usize;
        FIRST[index].call_once(|| {
            if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
                let name = ["not", "neg", "deref"][index];
                eprintln!("expression-parse: selected nuis/unary_op_v1 {name}");
            }
        });
    }
    Ok(op)
}

impl Parser {
    pub(super) fn consume_unary_op(&mut self) -> Result<Option<AstUnaryOp>, String> {
        let Some(Token::Symbol(symbol)) = self.tokens.get(self.cursor) else {
            return Ok(None);
        };
        #[cfg(not(nuis_token_hex_native))]
        let op = reference(*symbol);
        #[cfg(nuis_token_hex_native)]
        let op = recognize(*symbol)?;
        if op.is_some() {
            self.cursor += 1;
        }
        Ok(op)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::lexer::tokenize;

    #[test]
    fn only_a_prefix_symbol_advances_the_cursor() {
        let mut empty = Parser::new(Vec::new());
        assert_eq!(empty.consume_unary_op().unwrap(), None);
        assert_eq!(empty.cursor, 0);
        let others = [
            Token::Symbol('−'),
            Token::Symbol('！'),
            Token::Arrow,
            Token::Integer(42),
            Token::Word("await".into()),
            Token::String("*".into()),
        ];
        for token in (0..=127u8)
            .map(|c| Token::Symbol(char::from(c)))
            .chain(others)
        {
            let expected = match token {
                Token::Symbol(ch) => reference(ch),
                _ => None,
            };
            let mut p = Parser::new(vec![token.clone(), Token::Symbol('!')]);
            assert_eq!(p.consume_unary_op().unwrap(), expected, "{token:?}");
            assert_eq!(p.cursor, usize::from(expected.is_some()));
        }
    }

    #[test]
    fn wrong_prefix_tags_and_spellings_fail_closed() {
        for (tag, spelling) in [(1, '!'), (2, '-'), (3, '*')] {
            assert_eq!(decode(tag, spelling).unwrap(), reference(spelling));
            for other in ['!', '-', '*', '/', '+', '='] {
                if spelling != other {
                    assert!(decode(tag, other).is_err());
                }
            }
        }
        for tag in [i64::MIN, -1, 4, i64::MAX] {
            assert!(decode(tag, '!').is_err());
        }
    }

    #[test]
    fn prefix_nesting_preserves_await_postfix_and_infix_precedence() {
        let expr = |text: &str| {
            let mut p = Parser::new(tokenize(text).unwrap());
            let value = p.parse_expr().unwrap();
            p.expect_eof().unwrap();
            value
        };
        assert_eq!(expr("!-*a()"), expr("!(-(*(a())))"));
        assert_eq!(expr("await !x"), expr("await (!x)"));
        assert_eq!(expr("-await x"), expr("-(await x)"));
        assert_eq!(expr("a * *p - -b"), expr("(a * (*p)) - (-b)"));
        assert_eq!(expr("!a != !b"), expr("(!a) != (!b)"));
    }
}
