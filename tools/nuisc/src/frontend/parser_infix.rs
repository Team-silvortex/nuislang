use super::{AstBinaryOp, Token};

#[cfg(nuis_token_hex_native)]
pub(super) fn symbol_pair_reply(
    rest: &[Token],
    leaf: unsafe extern "C" fn(i64, i64) -> i64,
) -> i64 {
    let Some(Token::Symbol(first)) = rest.first() else {
        return 0;
    };
    let second = match rest.get(1) {
        Some(Token::Symbol(ch)) => i64::from(*ch as u32),
        _ => -1,
    };
    // Only symbol scalars cross this boundary. The leaf cannot move the cursor.
    unsafe { leaf(i64::from(*first as u32), second) }
}

pub(super) fn checked_pick(
    rest: &[Token],
    op: AstBinaryOp,
    spelling: &[char],
) -> Result<Option<(AstBinaryOp, usize)>, String> {
    if !spelling
        .iter()
        .enumerate()
        .all(|(i, ch)| matches!(rest.get(i), Some(Token::Symbol(actual)) if actual == ch))
    {
        return Err("native infix operator does not match source tokens".into());
    }
    Ok(Some((op, spelling.len())))
}
