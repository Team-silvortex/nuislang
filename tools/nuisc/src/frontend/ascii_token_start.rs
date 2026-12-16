#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Start {
    Word,
    Number,
    Symbol,
    Quote,
    Space,
    Line,
    Doc,
    Block,
}

pub(super) fn reference(first: char, tail: &str) -> Result<Start, String> {
    Ok(match first {
        c if c.is_whitespace() => Start::Space,
        c if c.is_ascii_control() => return Err(format!("unexpected character `{c}`")),
        '/' if tail.starts_with("//") => Start::Doc,
        '/' if tail.starts_with('/') => Start::Line,
        '/' if tail.starts_with('*') => Start::Block,
        '"' => Start::Quote,
        c if c.is_ascii_punctuation() && c != '_' => Start::Symbol,
        c if c.is_ascii_digit() => Start::Number,
        _ => Start::Word,
    })
}

#[cfg(not(nuis_token_hex_native))]
pub(super) use reference as selected;

#[cfg(any(nuis_token_hex_native, test))]
fn decode(tag: i64, first: char, tail: &str) -> Result<Start, String> {
    match tag {
        0 if first.is_ascii_control() && !first.is_whitespace() => {
            Err(format!("unexpected character `{first}`"))
        }
        1 if first == '_' || first.is_ascii_alphabetic() => Ok(Start::Word),
        2 if first.is_ascii_digit() => Ok(Start::Number),
        3 if first.is_ascii_punctuation()
            && !matches!(first, '_' | '"')
            && !(first == '/' && tail.starts_with(['/', '*'])) =>
        {
            Ok(Start::Symbol)
        }
        4 if first == '"' => Ok(Start::Quote),
        5 if matches!(first, '\t'..='\r' | ' ') => Ok(Start::Space),
        6 if first == '/' && tail.starts_with('/') && !tail.starts_with("//") => Ok(Start::Line),
        7 if first == '/' && tail.starts_with("//") => Ok(Start::Doc),
        8 if first == '/' && tail.starts_with('*') => Ok(Start::Block),
        _ => Err("invalid native token start for source spelling".to_owned()),
    }
}

#[cfg(nuis_token_hex_native)]
pub(super) fn selected(first: char, tail: &str) -> Result<Start, String> {
    use std::sync::Once;
    extern "C" {
        fn nuis_fn_ascii_token_start_v1(first: i64, second: i64, third: i64) -> i64;
    }
    if !first.is_ascii() {
        return reference(first, tail);
    }
    // Lookahead is used only for ASCII comment delimiters. A UTF-8
    // continuation byte cannot equal a slash or asterisk.
    let byte = |i: usize| tail.as_bytes().get(i).copied().map_or(-1, i64::from);
    let tag = unsafe { nuis_fn_ascii_token_start_v1(first as i64, byte(0), byte(1)) };
    let start = decode(tag, first, tail)?;
    static FIRST: [Once; 8] = [const { Once::new() }; 8];
    let i = (tag - 1) as usize;
    FIRST[i].call_once(|| {
        if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
            let label = [
                "word", "number", "symbol", "quote", "space", "line", "doc", "block",
            ][i];
            eprintln!("token-scan: selected nuis/ascii_token_start_v1 {label}");
        }
    });
    Ok(start)
}

#[cfg(test)]
mod tests {
    use super::super::{tokenize, tokenize_reference, Token};
    use super::*;

    #[test]
    fn ascii_starts_check_the_spelling_before_advancing() {
        for first in (0..=127u8).map(char::from) {
            for tail in [
                "", "*", "**", "/", "//", "/*", " /", "/é", "画", ">", "\n", "\0",
            ] {
                let expected = reference(first, tail);
                assert_eq!(selected(first, tail), expected, "{first:?} {tail:?}");
                let replies: Vec<_> = [i64::MIN, -1, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, i64::MAX]
                    .into_iter()
                    .filter_map(|tag| decode(tag, first, tail).ok())
                    .collect();
                assert_eq!(replies, expected.into_iter().collect::<Vec<_>>());
            }
        }
    }

    #[test]
    fn scan_trivia_without_losing_division_or_documentation_bytes() {
        let source = "///  α\n////x\n_a\u{b} / /*1/*2*/3*/ 5 // \"\n\"///\"\u{a0}///";
        let expected = vec![
            Token::DocComment(" α".into()),
            Token::DocComment("/x".into()),
            Token::Word("_a".into()),
            Token::Symbol('/'),
            Token::Integer(5),
            Token::String("///".into()),
            Token::DocComment(String::new()),
        ];
        assert_eq!(tokenize_reference(source).unwrap(), expected);
        assert_eq!(tokenize(source).unwrap(), expected);
        for text in [
            "/", "//", "///", "/**/", "//é", "/*/", "/* /* */", "*/", "_é", "é", "\u{85}x", "\0",
            "\u{7f}",
        ] {
            assert_eq!(tokenize(text), tokenize_reference(text), "{text:?}");
        }
    }
}
