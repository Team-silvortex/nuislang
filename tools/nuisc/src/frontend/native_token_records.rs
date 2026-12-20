use super::{Token, STAGE_NEUTRAL_TOKEN_STREAM_PROTOCOL};

extern "C" {
    fn nuis_fn_token_record_chunk_v1(kind: i64, slot: i64, scalar: i64, byte: i64) -> i64;
}

// Selector zero carries no payload. Token IDs remain 1 through 7.
const STREAM_HEADER: i64 = 0;

pub(super) fn render(tokens: Vec<Token>) -> Result<String, String> {
    let mut out = String::new();
    write_record(&mut out, STREAM_HEADER, 0, &[])?;
    if out.strip_suffix('\n') != Some(STAGE_NEUTRAL_TOKEN_STREAM_PROTOCOL) {
        return Err("invalid Nuis token stream header".into());
    }
    static FIRST_HEADER: std::sync::Once = std::sync::Once::new();
    FIRST_HEADER.call_once(|| {
        if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
            eprintln!("token-handoff: verified nuis/token_record_chunk_v1 header");
        }
    });
    for token in tokens {
        // Only the source kind and its value cross the boundary. Framing is Nuis-owned.
        let (kind, scalar, text): (i64, i64, &[u8]) = match &token {
            Token::Word(v) => (1, 0, v.as_bytes()),
            Token::Integer(v) => (2, *v, &[]),
            Token::Float(v) => (3, 0, v.as_bytes()),
            Token::Symbol(v) => (4, i64::from(*v as u32), &[]),
            Token::Arrow => (5, 0, &[]),
            Token::String(v) => (6, 0, v.as_bytes()),
            Token::DocComment(v) => (7, 0, v.as_bytes()),
        };
        write_record(&mut out, kind, scalar, text)?;
    }
    Ok(out)
}

fn write_record(out: &mut String, kind: i64, scalar: i64, text: &[u8]) -> Result<(), String> {
    let mut consumed = 0;
    // A payload byte costs at most one step; numeric records need ten fixed slots.
    for slot in 0..text.len().saturating_add(10) {
        let byte = text.get(consumed).copied().map_or(-1, i64::from);
        // Only scalars, no pointers or allocator, are shared with the linked Nuis code.
        let chunk = unsafe { nuis_fn_token_record_chunk_v1(kind, slot as i64, scalar, byte) };
        let action = chunk >> 32;
        match action {
            0 => {}
            1 if byte >= 0 => consumed += 1,
            2 if consumed == text.len() => {}
            _ => return Err("invalid Nuis token record cursor transition".into()),
        }
        let mut packed = chunk as u32;
        while packed != 0 {
            let ascii = packed as u8;
            if ascii == 0 || !ascii.is_ascii() {
                return Err("invalid packed ASCII in Nuis token record".into());
            }
            out.push(char::from(ascii));
            packed >>= 8;
        }
        if action == 2 {
            if kind == STREAM_HEADER {
                return Ok(());
            }
            static FIRST_RECORD: std::sync::Once = std::sync::Once::new();
            FIRST_RECORD.call_once(|| {
                if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
                    eprintln!("token-handoff: completed nuis/token_record_chunk_v1");
                }
            });
            return Ok(());
        }
    }
    Err("Nuis token writer did not finish within its record budget".into())
}

#[cfg(test)]
mod token_hex_component_tests {
    use super::*;

    #[test]
    fn native_header_alone_is_the_canonical_empty_stream() {
        let mut header = String::new();
        write_record(&mut header, STREAM_HEADER, 0, &[]).unwrap();
        let expected = super::super::render_reference_tokens(Vec::new());
        assert_eq!(header, expected);
        assert_eq!(render(Vec::new()).unwrap(), expected);
        super::super::verify_stage_neutral_token_stream("", &header).unwrap();
    }

    #[test]
    fn native_header_rejects_payloads_before_emitting_bytes() {
        for (scalar, text) in [(1, &b""[..]), (0, &b"x"[..])] {
            let mut out = String::new();
            assert!(write_record(&mut out, STREAM_HEADER, scalar, text).is_err());
            assert!(out.is_empty());
        }
    }

    #[test]
    fn native_payload_covers_every_byte() {
        let bytes = (u8::MIN..=u8::MAX).collect::<Vec<_>>();
        let mut expected = String::from("string\t");
        super::super::push_reference_hex(&mut expected, &bytes);
        expected.push('\n');
        let mut actual = String::new();
        write_record(&mut actual, 6, 0, &bytes).unwrap();
        assert_eq!(actual, expected);
    }
}
