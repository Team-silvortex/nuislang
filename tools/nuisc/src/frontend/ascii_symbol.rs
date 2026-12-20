use super::Token;

pub(super) fn reference(first: char, second: Option<char>) -> Result<Token, String> {
    match first {
        '-' if second == Some('>') => Ok(Token::Arrow),
        '{' | '}' | '(' | ')' | '[' | ']' | ';' | ',' | '=' | '!' | '+' | '*' | '/' | '%' | ':'
        | '.' | '<' | '>' | '?' | '@' | '|' | '&' | '^' | '-' => Ok(Token::Symbol(first)),
        other => Err(format!("unexpected character `{other}`")),
    }
}

#[cfg(not(nuis_token_hex_native))]
pub(super) use reference as selected;

#[cfg(any(nuis_token_hex_native, test))]
fn decode(tag: i64, first: char, second: Option<char>) -> Result<Token, String> {
    // Validate just the selected spelling. A minus must not split an arrow.
    const SYMBOLS: &[u8; 24] = b"!%&()*+,-./:;<=>?@[]^{|}";
    let arrow = first == '-' && second == Some('>');
    match tag {
        0 => Err(format!("unexpected character `{first}`")),
        25 if arrow => Ok(Token::Arrow),
        1..=24 if !arrow && char::from(SYMBOLS[tag as usize - 1]) == first => {
            Ok(Token::Symbol(first))
        }
        _ => Err("invalid native symbol tag for source spelling".to_owned()),
    }
}

#[cfg(nuis_token_hex_native)]
pub(super) fn selected(first: char, second: Option<char>) -> Result<Token, String> {
    use std::sync::Once;
    extern "C" {
        fn nuis_fn_ascii_symbol_v1(first: i64, second: i64) -> i64;
    }
    // Source scalars only. The caller advances past '>' after validation.
    let tag = unsafe { nuis_fn_ascii_symbol_v1(first as i64, second.map_or(-1, |ch| ch as i64)) };
    let token = decode(tag, first, second)?;
    static SYMBOL: Once = Once::new();
    static ARROW: Once = Once::new();
    let (once, name) = if token == Token::Arrow {
        (&ARROW, "arrow")
    } else {
        (&SYMBOL, "symbol")
    };
    once.call_once(|| {
        if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
            eprintln!("token-scan: selected nuis/ascii_symbol_v1 {name}");
        }
    });
    Ok(token)
}

#[cfg(test)]
mod tests {
    use super::super::{tokenize, tokenize_reference};
    use super::*;

    #[test]
    fn symbol_and_arrow_lookahead_agree_with_the_reference() {
        let scalars = (0..=127u8).map(char::from).chain(['é', '画', '→']);
        for first in scalars.clone() {
            for second in scalars.clone().map(Some).chain([None]) {
                assert_eq!(selected(first, second), reference(first, second));
            }
        }
    }

    #[test]
    fn rejects_wrong_spellings_and_invalid_tags() {
        assert_eq!(decode(25, '-', Some('>')), Ok(Token::Arrow));
        assert_eq!(decode(9, '-', None), Ok(Token::Symbol('-')));
        for tag in [i64::MIN, -1, 0, 1, 9, 24, 26, i64::MAX] {
            assert!(decode(tag, '-', Some('>')).is_err());
        }
        for first in ['>', '→', '#', '\0'] {
            assert!(decode(9, first, None).is_err());
            assert!(decode(25, first, Some('>')).is_err());
        }
        assert!(decode(25, '-', None).is_err());
        assert!(decode(25, '-', Some(' ')).is_err());
    }

    #[test]
    fn punctuation_keeps_comments_strings_and_identifiers_separate() {
        use Token::{Arrow, String as Text, Symbol as S, Word};
        let source = "_9 -> -->> -/* gap */> \"->\" // ->\n / /* nested /* -> */ */ +";
        let expected = vec![
            Word("_9".into()),
            Arrow,
            S('-'),
            Arrow,
            S('>'),
            S('-'),
            S('>'),
            Text("->".into()),
            S('/'),
            S('+'),
        ];
        assert_eq!(tokenize(source).unwrap(), expected);
        assert_eq!(tokenize_reference(source).unwrap(), expected);
        for input in ["#", "$", "a\\b", "x ->→", "/* open", "'"] {
            assert_eq!(
                tokenize(input).unwrap_err(),
                tokenize_reference(input).unwrap_err()
            );
        }
    }
}
