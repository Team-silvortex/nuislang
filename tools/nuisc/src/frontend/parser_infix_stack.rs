use super::{arithmetic_op::Level, comparison_op, AstBinaryOp, AstExpr, Parser, Token};

#[derive(Debug, PartialEq, Eq)]
enum Step {
    Shift,
    ReduceTie,
    ReduceTighter,
}

fn decode(reply: i64) -> Result<Step, String> {
    match reply {
        1 => Ok(Step::Shift),
        2 => Ok(Step::ReduceTie),
        3 => Ok(Step::ReduceTighter),
        _ => Err("invalid native infix stack decision".into()),
    }
}

#[cfg(nuis_token_hex_native)]
fn step(pending: char, incoming: char) -> Result<Step, String> {
    use std::sync::Once;
    extern "C" {
        fn nuis_fn_infix_step_v1(pending: i64, incoming: i64) -> i64;
    }
    // Both spellings have already been checked by their operator recognizers.
    let reply = unsafe { nuis_fn_infix_step_v1(pending as i64, incoming as i64) };
    let decision = decode(reply)?;
    static FIRST: [Once; 3] = [const { Once::new() }; 3];
    let index = (reply - 1) as usize;
    FIRST[index].call_once(|| {
        if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
            let action = ["shift", "reduce-tie", "reduce-tighter"][index];
            eprintln!("expression-parse: selected nuis/infix_step_v1 {action}");
        }
    });
    Ok(decision)
}

struct Pending {
    lhs: AstExpr,
    op: AstBinaryOp,
    symbol: char,
}

impl Pending {
    fn reduce(self, rhs: AstExpr) -> AstExpr {
        AstExpr::Binary {
            lhs: Box::new(self.lhs),
            op: self.op,
            rhs: Box::new(rhs),
        }
    }
}

impl Parser {
    #[cfg(nuis_token_hex_native)]
    pub(super) fn parse_infix_stack(&mut self) -> Result<AstExpr, String> {
        self.parse_infix_with(step)
    }

    fn parse_infix_with(
        &mut self,
        decide: impl Fn(char, char) -> Result<Step, String>,
    ) -> Result<AstExpr, String> {
        let mut value = self.parse_unary()?;
        let mut stack: Vec<Pending> = Vec::new();
        while let Some((symbol, op)) = self.take_infix()? {
            // One incoming operator may finish several left subtrees.
            while let Some(top) = stack.last() {
                if decide(top.symbol, symbol)? == Step::Shift {
                    break;
                }
                value = stack.pop().unwrap().reduce(value);
            }
            // A legal stack has strictly increasing binding powers.
            if stack.len() == 7 {
                return Err("native infix stack exceeds seven precedence levels".into());
            }
            stack.push(Pending {
                lhs: value,
                op,
                symbol,
            });
            value = self.parse_unary()?;
        }
        while let Some(top) = stack.pop() {
            value = top.reduce(value);
        }
        Ok(value)
    }

    fn take_infix(&mut self) -> Result<Option<(char, AstBinaryOp)>, String> {
        let rest = &self.tokens[self.cursor..];
        let Some(&Token::Symbol(symbol)) = rest.first() else {
            return Ok(None);
        };
        if let Some((op, width)) = comparison_op::recognize(rest)? {
            self.cursor += width;
            return Ok(Some((symbol, op)));
        }
        if let Some((op, width)) = comparison_op::recognize_equality(rest)? {
            self.cursor += width;
            return Ok(Some((symbol, op)));
        }
        for op in [AstBinaryOp::And, AstBinaryOp::Or] {
            if self.consume_logical(op)? {
                return Ok(Some((symbol, op)));
            }
        }
        for level in [Level::Xor, Level::Additive, Level::Multiplicative] {
            if let Some(op) = self.consume_arithmetic(level)? {
                return Ok(Some((symbol, op)));
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::lexer::tokenize;

    fn expression(source: &str) -> AstExpr {
        let mut p = Parser::new(tokenize(source).unwrap());
        let parsed = p.parse_expr().unwrap();
        assert!(p.peek_symbol(';'), "{source}");
        parsed
    }

    #[test]
    fn every_infix_pair_matches_explicit_grouping() {
        let levels: &[&[&str]] = &[
            &["||"],
            &["&&"],
            &["==", "!="],
            &["<", "<=", ">", ">="],
            &["^"],
            &["+", "-"],
            &["*", "/", "%"],
        ];
        let operators = levels
            .iter()
            .enumerate()
            .flat_map(|(level, group)| group.iter().map(move |op| (level, op)));
        for (left, a) in operators.clone() {
            for (right, b) in operators.clone() {
                let source = format!("x {a} y {b} z;");
                let grouped = if left < right {
                    format!("x {a} (y {b} z);")
                } else {
                    format!("(x {a} y) {b} z;")
                };
                assert_eq!(expression(&source), expression(&grouped), "{source}");
            }
        }
    }

    #[test]
    fn multi_reduction_preserves_calls_lookahead_unary_and_delimiters() {
        assert_eq!(
            expression("a || b && f<i64>(x) == c < d ^ e - -f * *g || h;"),
            expression("(a || (b && (f<i64>(x) == (c < (d ^ (e - ((-f) * (*g)))))))) || h;"),
        );
        let mut p = Parser::new(tokenize("a < b > c && d ! /*gap*/ = e, f").unwrap());
        assert_eq!(
            p.parse_expr().unwrap(),
            expression("((a < b) > c) && (d != e);")
        );
        assert!(p.peek_symbol(','));
    }

    #[test]
    fn stack_rejects_invalid_decisions_and_cannot_grow_with_source_length() {
        for reply in [i64::MIN, -1, 0, 4, i64::MAX] {
            let mut p = Parser::new(tokenize("x + y * z").unwrap());
            let err = p.parse_infix_with(|_, _| decode(reply)).unwrap_err();
            assert!(err.contains("invalid native infix stack decision"));
        }
        let mut p = Parser::new(tokenize("a + b + c + d + e + f + g + h + i").unwrap());
        let err = p.parse_infix_with(|_, _| decode(1)).unwrap_err();
        assert!(err.contains("exceeds seven precedence levels"));
        assert_eq!(decode(2).unwrap(), Step::ReduceTie);
        assert_eq!(decode(3).unwrap(), Step::ReduceTighter);
    }
}
