use super::{INPUT, MAX_BYTES};
use crate::Value;

/// Project only the explicitly described rows of the current input snapshot.
/// No paths, pixel formats, provider handles or mutable references cross this boundary.
pub fn export_selected(state: &Value) -> Result<Vec<u8>, &'static str> {
    let Value::Struct(root) = state else {
        return Ok(vec![]);
    };
    let Some((_, descriptor)) = root.fields.iter().find(|(k, _)| k == "source_export_v1") else {
        return Ok(vec![]);
    };
    let Value::Struct(desc) = descriptor else {
        return Err("invalid source export record");
    };
    let keys = [
        "prefix_lo",
        "prefix_hi",
        "prefix_len",
        "offset",
        "row_bytes",
        "stride",
        "rows",
    ];
    let mut words = [0; 7];
    if desc.fields.len() != keys.len() {
        return Err("invalid source export layout");
    }
    for (i, key) in keys.iter().enumerate() {
        let Some((_, Value::Int(word))) = desc.fields.iter().find(|(name, _)| name == key) else {
            return Err("invalid source export field");
        };
        words[i] = *word;
    }
    if words == [0; 7] {
        return Ok(vec![]);
    }
    INPUT.with_borrow(|input| project(input.as_deref().ok_or("no source snapshot")?, words))
}

fn project(
    input: &[u8],
    [lo, hi, prefix, start, width, stride, rows]: [i64; 7],
) -> Result<Vec<u8>, &'static str> {
    let extent = |word| usize::try_from(word).map_err(|_| "invalid source export extent");
    let (prefix, start, width, stride, rows) = (
        extent(prefix)?,
        extent(start)?,
        extent(width)?,
        extent(stride)?,
        extent(rows)?,
    );
    let invalid = "source export exceeds its bounds";
    if prefix > 16 || width == 0 || rows == 0 || stride < width {
        return Err(invalid);
    }
    let last = (rows - 1)
        .checked_mul(stride)
        .and_then(|n| start.checked_add(n))
        .and_then(|n| n.checked_add(width))
        .ok_or(invalid)?;
    let size = width
        .checked_mul(rows)
        .and_then(|n| n.checked_add(prefix))
        .ok_or(invalid)?;
    if last > input.len() || size > MAX_BYTES {
        return Err(invalid);
    }
    let mut out = Vec::with_capacity(size);
    out.extend(
        lo.to_le_bytes()
            .into_iter()
            .chain(hi.to_le_bytes())
            .take(prefix),
    );
    for row in 0..rows {
        let at = start + row * stride;
        out.extend_from_slice(&input[at..at + width]);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_rows_are_bounded_before_allocation() {
        assert_eq!(
            project(b"ab_cd", [10, 0, 1, 0, 2, 3, 2]),
            Ok(b"\nabcd".to_vec())
        );
        for words in [
            [0, 0, 17, 0, 1, 1, 1],
            [0, 0, 0, -1, 1, 1, 1],
            [0, 0, 0, 0, 2, 1, 1],
            [0, 0, 0, 0, 1, i64::MAX, 4],
            [0, 0, 0, 2, 2, 2, 2],
            [0, 0, 0, 0, 0, 1, 1],
            [0, 0, 0, 0, 1, 1, 0],
        ] {
            assert!(project(b"12345", words).is_err());
        }
    }
}
