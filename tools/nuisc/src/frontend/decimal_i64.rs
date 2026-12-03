fn out_of_range(digits: &str) -> String {
    format!("integer literal `{digits}` is out of range")
}

// Input is the complete digit span; signs and fractions never enter this API.
pub(super) fn reference(digits: &str) -> Result<i64, String> {
    digits.parse::<i64>().map_err(|_| out_of_range(digits))
}

#[cfg(not(nuis_token_hex_native))]
pub(super) use reference as selected;

#[cfg(nuis_token_hex_native)]
pub(super) fn selected(digits: &str) -> Result<i64, String> {
    extern "C" {
        fn nuis_fn_decimal_i64_v1(value: i64, window: i64, width: i64) -> i64;
    }
    if digits.is_empty() {
        return Err("empty native decimal integer span".into());
    }
    let mut value = 0;
    for window in digits.as_bytes().chunks(4) {
        let mut packed = [0; 4];
        packed[..window.len()].copy_from_slice(window);
        // No source pointer crosses the ABI. The width excludes padding on the final call.
        value = unsafe {
            nuis_fn_decimal_i64_v1(
                value,
                i64::from(u32::from_le_bytes(packed)),
                window.len() as i64,
            )
        };
        match value {
            0.. => {}
            -1 => {
                trace(true);
                return Err(out_of_range(digits));
            }
            _ => return Err("invalid native decimal integer fold".into()),
        }
    }
    trace(false);
    Ok(value)
}

#[cfg(nuis_token_hex_native)]
fn trace(overflow: bool) {
    static VALUE: std::sync::Once = std::sync::Once::new();
    static OVERFLOW: std::sync::Once = std::sync::Once::new();
    let (once, outcome) = if overflow {
        (&OVERFLOW, "overflow")
    } else {
        (&VALUE, "value")
    };
    once.call_once(|| {
        if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
            eprintln!("token-decode: selected nuis/decimal_i64_v1 {outcome}");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checked_append_matches_stage0_at_every_final_digit_and_lane() {
        let cutoff = i64::MAX / 10;
        for zeros in 0..8 {
            for prefix in [cutoff - 1, cutoff, cutoff + 1] {
                for digit in 0..10 {
                    let input = format!("{}{prefix}{digit}", "0".repeat(zeros));
                    let want = prefix
                        .checked_mul(10)
                        .and_then(|n| n.checked_add(digit))
                        .ok_or_else(|| out_of_range(&input));
                    assert_eq!(selected(&input), want, "{input}");
                    assert_eq!(reference(&input), want);
                }
            }
        }
    }

    #[test]
    fn no_length_cutoff_and_overflow_preserves_the_entire_spelling() {
        let zeros = "0".repeat(4097);
        for value in [0, 1, 10, 9999, 10000, i64::MAX] {
            let input = format!("{zeros}{value}");
            assert_eq!(selected(&input), Ok(value));
            assert_eq!(reference(&input), Ok(value));
        }
        for tail in ["", "0", "000", "12345678"] {
            let input = format!("{zeros}9223372036854775808{tail}");
            assert_eq!(selected(&input), Err(out_of_range(&input)));
            assert_eq!(selected(&input), reference(&input));
        }
    }
}
