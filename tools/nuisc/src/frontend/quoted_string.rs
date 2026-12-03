use std::str::Chars;

fn unterminated() -> String {
    "unterminated string literal".into()
}

fn read_escape(chars: &mut Chars<'_>) -> Result<char, String> {
    Ok(match chars.next().ok_or_else(unterminated)? {
        'n' => '\n',
        'r' => '\r',
        't' => '\t',
        other => other,
    })
}

// Stage0 and the independent handoff verifier still scan and decode in one pass.
pub(super) fn reference(chars: &mut Chars<'_>) -> Result<String, String> {
    let mut value = String::new();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => return Ok(value),
            '\\' => value.push(read_escape(chars)?),
            other => value.push(other),
        }
    }
    Err(unterminated())
}

#[cfg(not(nuis_token_hex_native))]
pub(super) use reference as selected;

#[cfg(nuis_token_hex_native)]
fn native_close_offset(body_and_tail: &str) -> Result<usize, String> {
    extern "C" {
        fn nuis_fn_quoted_string_span_v1(window: i64, escaped: i64) -> i64;
    }
    let mut escaped = 0;
    for (index, window) in body_and_tail.as_bytes().chunks(4).enumerate() {
        let mut packed = [0; 4];
        packed[..window.len()].copy_from_slice(window);
        // Zero padding cannot close a string. State from a partial window is
        // never reused: that window ends at EOF, whether or not an escape is pending.
        let reply = unsafe {
            nuis_fn_quoted_string_span_v1(i64::from(u32::from_le_bytes(packed)), escaped)
        };
        match reply {
            0..=3 if window.get(reply as usize) == Some(&b'"') => {
                return Ok(4 * index + reply as usize);
            }
            4 | 5 => escaped = reply - 4,
            _ => return Err("invalid native quoted-string scanner reply".into()),
        }
    }
    Err(unterminated())
}

#[cfg(nuis_token_hex_native)]
fn native_decode_body(body: &str) -> Result<String, String> {
    extern "C" {
        fn nuis_fn_string_unescape_v1(window: i64, escaped: i64) -> i64;
    }
    let Some(first) = body.find('\\') else {
        return Ok(body.to_owned());
    };
    let bytes = body.as_bytes();
    let mut output = Vec::with_capacity(bytes.len());
    output.extend_from_slice(&bytes[..first]);
    let mut pending = false;
    for window in bytes[first..].chunks(4) {
        let mut packed = [0; 4];
        packed[..window.len()].copy_from_slice(window);
        // Only scalars cross the ABI. Read one nine-bit result for each real
        // input byte; neither output nor carry may come from a padding lane.
        let mut reply = unsafe {
            nuis_fn_string_unescape_v1(i64::from(u32::from_le_bytes(packed)), i64::from(pending))
        };
        if reply >> 36 != 0 {
            return Err("invalid native string unescape reply".into());
        }
        for _ in window {
            let lane = reply & 511;
            pending = lane == 256;
            match lane {
                0..=255 => output.push(lane as u8),
                256 => {}
                _ => return Err("invalid native string unescape lane".into()),
            }
            reply >>= 9;
        }
    }
    if pending {
        return Err(unterminated());
    }
    let value = String::from_utf8(output)
        .map_err(|_| "invalid UTF-8 from native string unescape".to_owned())?;
    static FIRST_DECODE: std::sync::Once = std::sync::Once::new();
    FIRST_DECODE.call_once(|| {
        if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
            eprintln!("token-decode: selected nuis/string_unescape_v1");
        }
    });
    Ok(value)
}

#[cfg(nuis_token_hex_native)]
pub(super) fn selected(chars: &mut Chars<'_>) -> Result<String, String> {
    let source = chars.as_str();
    let closing = native_close_offset(source)?;
    // The validated ASCII delimiter is necessarily a UTF-8 boundary.
    let value = native_decode_body(&source[..closing])?;
    *chars = source[closing + 1..].chars();
    static FIRST: std::sync::Once = std::sync::Once::new();
    FIRST.call_once(|| {
        if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
            eprintln!("token-scan: selected nuis/quoted_string_span_v1");
        }
    });
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::super::{tokenize, tokenize_reference, Token};
    use super::*;

    fn check_literal(after_open: &str, value: &str, tail: &str) {
        for read in [
            selected as fn(&mut Chars<'_>) -> Result<String, String>,
            reference,
        ] {
            let mut chars = after_open.chars();
            assert_eq!(read(&mut chars).unwrap(), value);
            assert_eq!(chars.as_str(), tail);
        }
    }

    #[test]
    fn first_unescaped_quote_in_each_lane_preserves_the_tail() {
        for pad in 0..8 {
            let prefix = format!("{}\u{753b}", "x".repeat(pad));
            for count in 0..=17 {
                let input = format!("{prefix}{}\"z\"next", "\\".repeat(count));
                let plain = format!("{prefix}{}", "\\".repeat(count / 2));
                if count % 2 == 0 {
                    check_literal(&input, &plain, "z\"next");
                } else {
                    check_literal(&input, &format!("{plain}\"z"), "next");
                }
            }
        }
        check_literal("\"\"next", "", "\"next");
        let long = "\u{1f3a8}".repeat(4097);
        check_literal(&format!("{long}\"tail"), &long, "tail");
    }

    #[test]
    fn decoding_keeps_existing_scalar_escape_and_raw_text_rules() {
        check_literal(
            "\\n\\r\\t\\\\\\\"\\q\\\u{1f3a8}\n\0\"tail",
            "\n\r\t\\\"q\u{1f3a8}\n\0",
            "tail",
        );
        let source = r#"id""12"a\"b"end"#;
        let want = [
            Token::Word("id".into()),
            Token::String(String::new()),
            Token::Integer(12),
            Token::String("a\"b".into()),
            Token::Word("end".into()),
        ];
        assert_eq!(tokenize(source).unwrap(), want);
        assert_eq!(tokenize_reference(source).unwrap(), want);
    }

    #[test]
    fn eof_without_a_real_delimiter_is_always_unterminated() {
        for len in 0..=9 {
            for suffix in ["", "\\", "\\\"", "\u{1f3a8}", "\\\u{1f3a8}"] {
                let src = format!("\"{}{suffix}", "a".repeat(len));
                for result in [tokenize(&src), tokenize_reference(&src)] {
                    assert_eq!(result.unwrap_err(), "unterminated string literal");
                }
            }
        }
    }

    #[test]
    fn escape_mapping_matches_for_ascii_and_utf8_at_every_lane() {
        for pad in 0..4 {
            for ch in (0..=127).map(char::from).chain([
                '\u{80}',
                '\u{7ff}',
                '\u{800}',
                '\u{d7ff}',
                '\u{e000}',
                '\u{ffff}',
                '\u{10000}',
                '\u{10ffff}',
            ]) {
                // A first escape anchors the windows; vary the second escape's lane.
                let fill = "x".repeat(pad);
                let source = format!("plain\\q{fill}\\{ch}\\t\"tail");
                let decoded = match ch {
                    'n' => '\n',
                    'r' => '\r',
                    't' => '\t',
                    _ => ch,
                };
                check_literal(&source, &format!("plainq{fill}{decoded}\t"), "tail");
            }
        }
        check_literal(r#"\u0041\x41\0"next"#, "u0041x410", "next");
    }

    #[cfg(nuis_token_hex_native)]
    #[test]
    fn padding_cannot_resolve_an_incomplete_body_escape() {
        for pad in 0..8 {
            let body = format!("\\q{}\\", "x".repeat(pad));
            assert_eq!(
                native_decode_body(&body).unwrap_err(),
                "unterminated string literal"
            );
        }
    }
}
