use super::parser_statements::NESTED_MODULE;
use super::{AstStmt, Parser, Token};
use std::sync::Once;

extern "C" {
    fn nuis_fn_statement_entry_v1(word: i64) -> i64;
}

const INVALID: &str = "invalid native statement entry";

// Transport spelling, not a Rust classification. Never pass a truncated
// prefix: in particular, "continueX" must not look like "continue".
fn packed_word(word: &str) -> i64 {
    super::parser_tokens::packed_ascii::<1>(word)[0]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i64)]
enum Entry {
    Local = 1,
    Link,
    Control,
    Match,
    Simple,
    NestedModule,
    AssignmentOrExpr,
}

// A wrong reply must not redirect an error into another reader. Validate
// against the original word, independently of its packed representation.
fn decode(word: &str, tag: i64) -> Result<Entry, String> {
    use Entry::*;
    let entry = match tag {
        1 => Local,
        2 => Link,
        3 => Control,
        4 => Match,
        5 => Simple,
        6 => NestedModule,
        7 => AssignmentOrExpr,
        _ => return Err(INVALID.into()),
    };
    let valid = match word {
        "let" | "const" => entry == Local,
        "link" => entry == Link,
        "if" | "while" | "loop" => entry == Control,
        "match" => entry == Match,
        "return" | "break" | "continue" | "await" => entry == Simple,
        "mod" => entry == NestedModule,
        _ => entry == AssignmentOrExpr,
    };
    if !valid {
        return Err(INVALID.into());
    }
    Ok(entry)
}

fn select(token: Option<&Token>) -> Result<Entry, String> {
    let word = match token {
        Some(Token::Word(word)) => word.as_str(),
        _ => "",
    };
    let tag = unsafe { nuis_fn_statement_entry_v1(packed_word(word)) };
    let entry = decode(word, tag)?;
    static FIRST: [Once; 7] = [const { Once::new() }; 7];
    let index = entry as usize - 1;
    FIRST[index].call_once(|| {
        if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
            let label = [
                "local",
                "link",
                "control",
                "match",
                "simple",
                "nested-mod",
                "assignment-or-expr",
            ][index];
            eprintln!("statement-parse: selected nuis/statement_entry_v1 {label}");
        }
    });
    Ok(entry)
}

impl Parser {
    pub(super) fn parse_stmt_with_prefix(
        &mut self,
        prefix: &mut Vec<AstStmt>,
    ) -> Result<AstStmt, String> {
        #[cfg(test)]
        if self.reference_control {
            return self.parse_reference_stmt_with_prefix(prefix);
        }

        use Entry::*;
        // The block owns any tail probe. The selected reader starts at
        // the original cursor and owns every subsequent commit or rewind.
        match select(self.tokens.get(self.cursor))? {
            Local => {
                let head = self.parse_local_head()?.ok_or(INVALID)?;
                self.finish_local_stmt(head)
            }
            Link => self.parse_link_stmt()?.ok_or_else(|| INVALID.into()),
            Control => self.parse_control_stmt()?.ok_or_else(|| INVALID.into()),
            Match => self.parse_match_stmt(),
            Simple => self.parse_simple_stmt()?.ok_or_else(|| INVALID.into()),
            NestedModule => Err(NESTED_MODULE.into()),
            AssignmentOrExpr => self.parse_assignment_or_expr_stmt(prefix),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replies_cannot_redirect_keywords_or_truncate_identifiers() {
        use Entry::*;
        for (word, entry) in [
            ("let", Local),
            ("const", Local),
            ("link", Link),
            ("if", Control),
            ("while", Control),
            ("loop", Control),
            ("match", Match),
            ("return", Simple),
            ("break", Simple),
            ("continue", Simple),
            ("await", Simple),
            ("mod", NestedModule),
            ("", AssignmentOrExpr),
            ("f", AssignmentOrExpr),
            ("linker", AssignmentOrExpr),
            ("continueX", AssignmentOrExpr),
            ("let\0", AssignmentOrExpr),
            ("match_1", AssignmentOrExpr),
            ("Let", AssignmentOrExpr),
            ("else", AssignmentOrExpr),
            ("print", AssignmentOrExpr),
        ] {
            let token = Token::Word(word.into());
            assert_eq!(select(Some(&token)), Ok(entry), "{word}");
            for tag in (-1..=8).chain([i64::MIN, i64::MAX]) {
                let expected = if tag == entry as i64 {
                    Ok(entry)
                } else {
                    Err(INVALID.into())
                };
                assert_eq!(decode(word, tag), expected, "{word}: {tag}");
            }
        }
        for token in [
            Token::Integer(7628140),
            Token::String("let".into()),
            Token::Symbol('!'),
            Token::DocComment("match".into()),
            Token::Arrow,
        ] {
            assert_eq!(select(Some(&token)), Ok(AssignmentOrExpr));
        }
        assert_eq!(select(None), Ok(AssignmentOrExpr));
        assert_eq!(packed_word("continueX"), 0);
        for invalid in [-1, i64::MIN] {
            assert_eq!(unsafe { nuis_fn_statement_entry_v1(invalid) }, -1);
        }
    }
}
