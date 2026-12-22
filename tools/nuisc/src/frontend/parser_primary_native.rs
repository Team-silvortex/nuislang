use super::parser_tokens::packed_ascii;
use super::{AstExpr, Parser, Token};
use std::sync::Once;

extern "C" {
    fn nuis_fn_primary_step_v1(token: i64, lo: i64, hi: i64) -> i64;
    fn nuis_fn_primary_paren_v1(previous: i64, symbol: i64) -> i64;
}

const INVALID: &str = "invalid native primary transition";

fn trace<const N: usize>(seen: &[Once; N], leaf: &str, labels: &[&str; N], tag: i64) {
    let index = tag as usize - 1; // Only validated one-based tags reach this point.
    seen[index].call_once(|| {
        if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
            eprintln!(
                "expression-parse: selected nuis/primary_{leaf}_v1 {}",
                labels[index]
            );
        }
    });
}

#[derive(Debug, PartialEq)]
enum Head {
    Literal(AstExpr),
    Name(String),
    Lambda,
    Paren,
    If,
    Match,
    Instantiate,
    Reject,
}

// Check a reply against the original token, not its packed representation.
// Only copy payloads needed by an AST node, never the entire token stream.
fn decode_head(tag: i64, token: Option<&Token>) -> Result<Head, String> {
    use Head::*;
    match (tag, token) {
        (1, Some(Token::Integer(n))) => Ok(Literal(AstExpr::Int(*n))),
        (2, Some(Token::Float(n))) => Ok(Literal(AstExpr::Float(n.clone()))),
        (3, Some(Token::String(s))) => Ok(Literal(AstExpr::Text(s.clone()))),
        (4, Some(Token::Word(w))) if w == "true" => Ok(Literal(AstExpr::Bool(true))),
        (5, Some(Token::Word(w))) if w == "false" => Ok(Literal(AstExpr::Bool(false))),
        (6, Some(Token::Word(w)))
            if !matches!(
                w.as_str(),
                "true" | "false" | "if" | "match" | "instantiate"
            ) =>
        {
            Ok(Name(w.clone()))
        }
        (7, Some(Token::Symbol('|'))) => Ok(Lambda),
        (8, Some(Token::Symbol('('))) => Ok(Paren),
        (9, Some(Token::Word(w))) if w == "if" => Ok(If),
        (10, Some(Token::Word(w))) if w == "match" => Ok(Match),
        (11, Some(Token::Word(w))) if w == "instantiate" => Ok(Instantiate),
        (12, Some(Token::Symbol(c))) if !matches!(c, '(' | '|') => Ok(Reject),
        (12, Some(Token::Arrow | Token::DocComment(_))) | (13, None) => Ok(Reject),
        _ => Err(INVALID.into()),
    }
}

fn select(token: Option<&Token>) -> Result<Head, String> {
    let (kind, [lo, hi]) = match token {
        Some(Token::Word(word)) => (-5, packed_ascii(word)),
        Some(Token::String(_)) => (-4, [0; 2]),
        Some(Token::Float(_)) => (-3, [0; 2]),
        Some(Token::Integer(_)) => (-2, [0; 2]),
        Some(Token::Symbol(c)) => (*c as i64, [0; 2]),
        Some(Token::Arrow | Token::DocComment(_)) => (-1, [0; 2]),
        None => (-6, [0; 2]),
    };
    let tag = unsafe { nuis_fn_primary_step_v1(kind, lo, hi) };
    let head = decode_head(tag, token)?;
    static FIRST: [Once; 13] = [const { Once::new() }; 13];
    trace(
        &FIRST,
        "step",
        &[
            "integer",
            "float",
            "text",
            "true",
            "false",
            "name",
            "lambda",
            "paren",
            "if",
            "match",
            "instantiate",
            "unexpected",
            "missing",
        ],
        tag,
    );
    Ok(head)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i64)]
enum Paren {
    First = 0,
    Group,
    Comma,
    Next,
    Trailing,
    Finish,
    MissingClose,
}

fn decode_paren(previous: Paren, symbol: Option<char>, tag: i64) -> Result<Paren, String> {
    use Paren::*;
    match (previous, tag, symbol) {
        (First, 1, Some(')')) => Ok(Group),
        (First | Next, 2, Some(',')) => Ok(Comma),
        (Comma, 3, c) if c != Some(')') => Ok(Next),
        (Comma, 4, Some(')')) => Ok(Trailing),
        (Next, 5, Some(')')) => Ok(Finish),
        (First | Next, 6, c) if !matches!(c, Some(',' | ')')) => Ok(MissingClose),
        _ => Err(INVALID.into()),
    }
}

fn paren_step(previous: Paren, symbol: Option<char>) -> Result<Paren, String> {
    let tag = unsafe { nuis_fn_primary_paren_v1(previous as i64, symbol.map_or(-1, |c| c as i64)) };
    let action = decode_paren(previous, symbol, tag)?;
    static FIRST: [Once; 6] = [const { Once::new() }; 6];
    trace(
        &FIRST,
        "paren",
        &[
            "group",
            "comma",
            "next",
            "trailing",
            "finish",
            "missing-close",
        ],
        tag,
    );
    Ok(action)
}

impl Parser {
    pub(super) fn parse_primary(&mut self) -> Result<AstExpr, String> {
        #[cfg(test)]
        if self.reference_control {
            return self.parse_reference_primary();
        }

        let token = self.tokens.get(self.cursor);
        let head = select(token)?;
        // The match reader consumes its own keyword. A rejected token is
        // consumed just as in stage0, but EOF never advances the cursor.
        if token.is_some() && !matches!(head, Head::Match) {
            self.cursor += 1;
        }
        match head {
            Head::Literal(value) => Ok(value),
            Head::Name(name) => self.parse_primary_name(name),
            Head::Lambda => self.parse_lambda_after_pipe(),
            Head::Paren => self.parse_parenthesized(),
            Head::If => self.parse_native_if_value(),
            Head::Instantiate => self.parse_instance_value(),
            Head::Match => self.parse_match_value(),
            Head::Reject => Err(Self::expected_primary(token)),
        }
    }

    fn parse_parenthesized(&mut self) -> Result<AstExpr, String> {
        use Paren::*;
        // Parse the first operand once. Allocate tuple storage only when
        // the component has committed to the comma, never for a group.
        let first = self.parse_expr()?;
        let mut action = paren_step(First, self.current_symbol())?;
        if action != Comma {
            self.expect_symbol(')')?;
            return Ok(first);
        }

        let mut fields = vec![("0".into(), first)];
        loop {
            match action {
                Comma => self.expect_symbol(',')?,
                Next => {
                    let value = self.parse_expr()?;
                    fields.push((fields.len().to_string(), value));
                }
                Trailing | Finish | MissingClose => {
                    self.expect_symbol(')')?;
                    return Ok(AstExpr::StructLiteral {
                        type_name: "Tuple".into(),
                        type_args: Vec::new(),
                        fields,
                    });
                }
                First | Group => return Err(INVALID.into()),
            }
            action = paren_step(action, self.current_symbol())?;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn head_replies_cannot_change_a_token_or_truncate_a_name() {
        let check = |token: Option<Token>, valid: i64| {
            let input = token.as_ref();
            assert_eq!(select(input), decode_head(valid, input), "{token:?}");
            for tag in (-1..=14).chain([i64::MIN, i64::MAX]) {
                assert_eq!(
                    decode_head(tag, input).is_ok(),
                    tag == valid,
                    "{token:?} -> {tag}"
                );
            }
        };

        for (token, valid) in [
            (Token::Integer(26217), 1),
            (Token::Float("1.250".into()), 2),
            (Token::String("if".into()), 3),
            (Token::Symbol('|'), 7),
            (Token::Symbol('('), 8),
            (Token::Symbol(')'), 12),
            (Token::Arrow, 12),
            (Token::DocComment("match".into()), 12),
        ] {
            check(Some(token), valid);
        }
        check(None, 13);
        for (word, valid) in [
            ("true", 4),
            ("false", 5),
            ("if", 9),
            ("match", 10),
            ("instantiate", 11),
        ] {
            check(Some(Token::Word(word.into())), valid);
            for name in [
                format!("{word}_"),
                word.to_uppercase(),
                format!("{word}\0"),
                format!("{word}________________"),
            ] {
                check(Some(Token::Word(name)), 6);
            }
        }
        for name in [
            "instanti",
            "instantiat",
            "instantiatE",
            "await",
            "i",
            "false0",
        ] {
            check(Some(Token::Word(name.into())), 6);
        }
        assert_eq!(
            packed_ascii::<2>("instantiate"),
            [7598819836125474409, 6648929]
        );
        assert_eq!(packed_ascii::<2>("instantiate_extra"), [0; 2]);
        assert_eq!(packed_ascii::<2>("if\0"), [0; 2]);
        assert_eq!(packed_ascii::<2>("\u{fe}"), [0; 2]);
    }

    #[test]
    fn paren_replies_cannot_drop_an_element_or_reopen_a_finished_group() {
        use Paren::*;
        for state in [First, Comma, Next, Group, Finish, Trailing, MissingClose] {
            for token in [None, Some('('), Some(')'), Some(','), Some(']'), Some('|')] {
                let expected = match (state, token) {
                    (First, Some(')')) => Some(Group),
                    (Next, Some(')')) => Some(Finish),
                    (First | Next, Some(',')) => Some(Comma),
                    (First | Next, _) => Some(MissingClose),
                    (Comma, Some(')')) => Some(Trailing),
                    (Comma, _) => Some(Next),
                    _ => None,
                };
                assert_eq!(paren_step(state, token).ok(), expected);
                for tag in (-1..=7).chain([i64::MIN, i64::MAX]) {
                    let actual = decode_paren(state, token, tag);
                    assert_eq!(actual.is_ok(), expected.map(|e| e as i64) == Some(tag));
                }
            }
        }
    }
}
