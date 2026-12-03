use super::Token;

#[path = "decimal_i64.rs"]
mod integer;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Span {
    len: usize,
    fraction: bool,
}

pub(super) fn reference_literal(input: &str) -> Result<(Token, &str), String> {
    literal(input, reference(input)?, integer::reference)
}

pub(super) fn selected_literal(input: &str) -> Result<(Token, &str), String> {
    literal(input, selected(input)?, integer::selected)
}

fn literal(
    input: &str,
    span: Span,
    integer: impl FnOnce(&str) -> Result<i64, String>,
) -> Result<(Token, &str), String> {
    if span.len == 0 {
        return Err("empty decimal span at a source digit".into());
    }
    let (digits, tail) = input
        .split_at_checked(span.len)
        .ok_or_else(|| "decimal span does not end on a source boundary".to_owned())?;
    let token = if span.fraction {
        Token::Float(digits.to_owned())
    } else {
        Token::Integer(integer(digits)?)
    };
    Ok((token, tail))
}

fn reference(input: &str) -> Result<Span, String> {
    let bytes = input.as_bytes();
    let integer = bytes.iter().take_while(|b| b.is_ascii_digit()).count();
    let fraction = integer > 0
        && bytes.get(integer) == Some(&b'.')
        && bytes.get(integer + 1).is_some_and(u8::is_ascii_digit);
    let len = if fraction {
        integer
            + 1
            + bytes[integer + 1..]
                .iter()
                .take_while(|b| b.is_ascii_digit())
                .count()
    } else {
        integer
    };
    Ok(Span { len, fraction })
}

#[cfg(not(nuis_token_hex_native))]
use reference as selected;

#[cfg(nuis_token_hex_native)]
fn selected(input: &str) -> Result<Span, String> {
    extern "C" {
        fn nuis_fn_decimal_span_v1(window: i64, mode: i64) -> i64;
    }
    let bytes = input.as_bytes();
    let mut span = Span {
        len: 0,
        fraction: false,
    };
    while span.len < bytes.len() {
        let rest = &bytes[span.len..];
        let supplied = rest.len().min(5);
        let mut packed = [0; 8];
        packed[..supplied].copy_from_slice(&rest[..supplied]);
        let mode = if span.fraction {
            2
        } else {
            i64::from(span.len != 0)
        };
        // The fifth byte is borrowed lookahead; only the first four may be consumed.
        // Zero padding represents EOF and no pointer crosses the scalar ABI.
        let reply = unsafe { nuis_fn_decimal_span_v1(i64::from_le_bytes(packed), mode) };
        let count = (reply & 7) as usize;
        let fraction = reply & 8 != 0;
        if reply & !15 != 0
            || count > rest.len().min(4)
            || (span.fraction && !fraction)
            || (fraction != span.fraction && count == 0)
        {
            return Err("invalid native decimal scanner reply".into());
        }
        span.len += count;
        span.fraction = fraction;
        if count < 4 {
            break;
        }
    }
    if span.len != 0 {
        static INTEGER: std::sync::Once = std::sync::Once::new();
        static FRACTION: std::sync::Once = std::sync::Once::new();
        let (first, kind) = if span.fraction {
            (&FRACTION, "fraction")
        } else {
            (&INTEGER, "integer")
        };
        first.call_once(|| {
            if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
                eprintln!("token-scan: selected nuis/decimal_span_v1 {kind}");
            }
        });
    }
    Ok(span)
}

#[cfg(test)]
mod tests {
    use super::super::{tokenize, tokenize_reference, Token};
    use super::*;

    #[test]
    fn decimal_dots_look_across_every_window_lane_without_consuming_neighbors() {
        for n in 1..=12 {
            let digits = "9".repeat(n);
            for ch in (0..=127)
                .map(char::from)
                .chain(['\u{ff19}', '\u{ff0e}', '\u{753b}'])
            {
                let src = format!("{digits}.{ch}00x");
                let fraction = ch.is_ascii_digit();
                let want = Span {
                    len: if fraction { n + 4 } else { n },
                    fraction,
                };
                assert_eq!(selected(&src).unwrap(), want, "{src:?}");
                assert_eq!(reference(&src).unwrap(), want);
            }
            for m in 1..=12 {
                let src = format!("{digits}.{}.42", "0".repeat(m));
                let want = Span {
                    len: n + 1 + m,
                    fraction: true,
                };
                assert_eq!(selected(&src).unwrap(), want);
                assert_eq!(reference(&src).unwrap(), want);
            }
        }
    }

    #[test]
    fn decimal_token_kinds_spelling_and_i64_conversion_match_stage0() {
        use Token::*;
        let src = ".2 12. 12..34 000.010x 9e3 -10 0.1.2";
        let expected = vec![
            Symbol('.'),
            Integer(2),
            Integer(12),
            Symbol('.'),
            Integer(12),
            Symbol('.'),
            Symbol('.'),
            Integer(34),
            Float("000.010".into()),
            Word("x".into()),
            Integer(9),
            Word("e3".into()),
            Symbol('-'),
            Integer(10),
            Float("0.1".into()),
            Symbol('.'),
            Integer(2),
        ];
        assert_eq!(tokenize(src).unwrap(), expected);
        assert_eq!(tokenize_reference(src).unwrap(), expected);
        assert_eq!(
            tokenize("9223372036854775807").unwrap(),
            [Integer(i64::MAX)]
        );
        for src in ["9223372036854775808", "9223372036854775808."] {
            let error = "integer literal `9223372036854775808` is out of range";
            assert_eq!(tokenize(src).unwrap_err(), error);
            assert_eq!(tokenize_reference(src).unwrap_err(), error);
        }
        assert_eq!(
            tokenize("-0009223372036854775807").unwrap(),
            [Symbol('-'), Integer(i64::MAX)]
        );
        let error = "integer literal `9223372036854775808` is out of range";
        assert_eq!(tokenize("-9223372036854775808").unwrap_err(), error);
        assert_eq!(
            tokenize_reference("-9223372036854775808").unwrap_err(),
            error
        );
        // The integer part of a float must not be converted through i64 first.
        let long = format!("{}.{}", "9".repeat(4097), "0".repeat(4097));
        assert_eq!(tokenize(&long).unwrap(), [Float(long.clone())]);
        assert_eq!(tokenize_reference(&long).unwrap(), [Float(long)]);
    }
}
