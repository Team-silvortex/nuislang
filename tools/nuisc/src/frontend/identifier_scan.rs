pub(super) fn reference(input: &str) -> Result<usize, String> {
    let mut chars = input.char_indices();
    if !chars
        .next()
        .is_some_and(|(_, c)| c == '_' || c.is_ascii_alphabetic())
    {
        return Ok(0);
    }
    Ok(chars
        .find(|(_, c)| *c != '_' && !c.is_ascii_alphanumeric())
        .map_or(input.len(), |(offset, _)| offset))
}

#[cfg(not(nuis_token_hex_native))]
pub(super) use reference as selected;

#[cfg(nuis_token_hex_native)]
pub(super) fn selected(input: &str) -> Result<usize, String> {
    extern "C" {
        fn nuis_fn_ascii_identifier_span_v1(window: i64, first: i64) -> i64;
    }
    let mut end = 0;
    for window in input.as_bytes().chunks(4) {
        let mut packed = [0; 4];
        packed[..window.len()].copy_from_slice(window);
        // Only a zero-extended scalar and a start flag cross the ABI. Padding is NUL,
        // which is never an identifier byte. No pointer into the source is exported.
        let count = unsafe {
            nuis_fn_ascii_identifier_span_v1(
                i64::from(u32::from_le_bytes(packed)),
                i64::from(end == 0),
            )
        };
        let count = usize::try_from(count)
            .ok()
            .filter(|n| *n <= window.len())
            .ok_or_else(|| "invalid native identifier window length".to_owned())?;
        end += count;
        if count < window.len() {
            break;
        }
    }
    if end > 0 {
        static FIRST_SPAN: std::sync::Once = std::sync::Once::new();
        FIRST_SPAN.call_once(|| {
            if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
                eprintln!("token-scan: selected nuis/ascii_identifier_span_v1");
            }
        });
    }
    Ok(end)
}

#[cfg(test)]
mod tests {
    use super::super::{tokenize, tokenize_reference, Token};
    use super::*;

    #[test]
    fn exact_boundaries_at_start_inside_and_between_windows() {
        for prefix_len in 0..=12 {
            let prefix = "A".repeat(prefix_len);
            for ch in (0..=127)
                .map(char::from)
                .chain(['\u{e9}', '\u{753b}', '\u{1f3a8}'])
            {
                let source = format!("{prefix}{ch}_9!");
                let accepted = ch == '_'
                    || ch.is_ascii_alphabetic()
                    || (prefix_len != 0 && ch.is_ascii_digit());
                let expected = if accepted { prefix_len + 3 } else { prefix_len };
                assert_eq!(selected(&source).unwrap(), expected, "{source:?}");
                assert_eq!(reference(&source).unwrap(), expected);
            }
        }
        for len in [0, 1, 3, 4, 5, 8, 4097] {
            assert_eq!(selected(&"_".repeat(len)).unwrap(), len);
        }
    }

    #[test]
    fn whole_lexer_preserves_neighbors_shader_blocks_and_diagnostics() {
        let src = "123a_b 3.14tail _9\u{2003}wgsl0{} wgsl { abc_1 }";
        let expected = vec![
            Token::Integer(123),
            Token::Word("a_b".into()),
            Token::Float("3.14".into()),
            Token::Word("tail".into()),
            Token::Word("_9".into()),
            Token::Word("wgsl0".into()),
            Token::Symbol('{'),
            Token::Symbol('}'),
            Token::String("abc_1".into()),
        ];
        assert_eq!(tokenize(src).unwrap(), expected);
        assert_eq!(tokenize_reference(src).unwrap(), expected);
        for (src, error) in [
            ("a_12\u{753b}", "unexpected character `\u{753b}`"),
            ("\u{e9}x", "unexpected character `\u{e9}`"),
            ("abc\0x", "unexpected character `\0`"),
            ("wgsl { missing", "unterminated wgsl block"),
        ] {
            assert_eq!(tokenize(src).unwrap_err(), error);
            assert_eq!(tokenize_reference(src).unwrap_err(), error);
        }
    }
}
