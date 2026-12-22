use super::*;

// Send complete spellings to scalar leaves. Never let a long word alias
// a keyword by passing only its prefix or by treating NUL as padding.
#[cfg(nuis_token_hex_native)]
pub(super) fn packed_ascii<const N: usize>(word: &str) -> [i64; N] {
    let mut parts = [0; N];
    if word.len() > 8 * N || !word.is_ascii() || word.as_bytes().contains(&0) {
        return parts;
    }
    for (part, chunk) in parts.iter_mut().zip(word.as_bytes().chunks(8)) {
        let mut bytes = [0; 8];
        bytes[..chunk.len()].copy_from_slice(chunk);
        *part = i64::from_le_bytes(bytes);
    }
    parts
}

impl Parser {
    pub(super) fn expect_word(&mut self, expected: &str) -> Result<(), String> {
        match self.next() {
            Some(Token::Word(actual)) if actual == expected => Ok(()),
            Some(other) => Err(format!(
                "expected `{expected}`, found {}",
                describe_token(&other)
            )),
            None => Err(format!("expected `{expected}`, found end of input")),
        }
    }

    pub(super) fn expect_ident(&mut self) -> Result<String, String> {
        match self.next() {
            Some(Token::Word(actual)) if actual != "true" && actual != "false" => Ok(actual),
            Some(other) => Err(format!(
                "expected identifier, found {}",
                describe_token(&other)
            )),
            None => Err("expected identifier, found end of input".to_owned()),
        }
    }

    pub(super) fn expect_arrow(&mut self) -> Result<(), String> {
        match self.next() {
            Some(Token::Arrow) => Ok(()),
            Some(other) => Err(format!("expected `->`, found {}", describe_token(&other))),
            None => Err("expected `->`, found end of input".to_owned()),
        }
    }

    pub(super) fn expect_symbol(&mut self, expected: char) -> Result<(), String> {
        match self.next() {
            Some(Token::Symbol(actual)) if actual == expected => Ok(()),
            Some(other) => Err(format!(
                "expected `{expected}`, found {}",
                describe_token(&other)
            )),
            None => Err(format!("expected `{expected}`, found end of input")),
        }
    }

    pub(super) fn expect_eof(&self) -> Result<(), String> {
        if self.cursor == self.tokens.len() {
            Ok(())
        } else {
            Err("unexpected trailing tokens after module".to_owned())
        }
    }

    pub(super) fn current_symbol(&self) -> Option<char> {
        match self.tokens.get(self.cursor) {
            Some(Token::Symbol(c)) => Some(*c),
            _ => None,
        }
    }

    pub(super) fn peek_symbol(&self, expected: char) -> bool {
        self.current_symbol() == Some(expected)
    }

    pub(super) fn peek_word(&self, expected: &str) -> bool {
        matches!(self.tokens.get(self.cursor), Some(Token::Word(actual)) if actual == expected)
    }

    pub(super) fn peek_doc_comment(&self) -> bool {
        matches!(self.tokens.get(self.cursor), Some(Token::DocComment(_)))
    }

    #[cfg(any(not(nuis_token_hex_native), test))]
    pub(super) fn peek_symbol_pair(&self, first: char, second: char) -> bool {
        matches!(self.tokens.get(self.cursor), Some(Token::Symbol(actual)) if *actual == first)
            && matches!(self.tokens.get(self.cursor + 1), Some(Token::Symbol(actual)) if *actual == second)
    }

    pub(super) fn peek_arrow(&self) -> bool {
        matches!(self.tokens.get(self.cursor), Some(Token::Arrow))
    }

    pub(super) fn next(&mut self) -> Option<Token> {
        let token = self.tokens.get(self.cursor).cloned();
        if token.is_some() {
            self.cursor += 1;
        }
        token
    }
}
