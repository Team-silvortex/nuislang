use super::parser_tokens::packed_ascii;
use super::{ModuleMember, ModuleSite, Parser, Token};
use std::sync::Once;

extern "C" {
    fn nuis_fn_module_item_step_v1(site: i64, prefix: i64, atom: i64) -> i64;
}

const INVALID: &str = "invalid native module item transition";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i64)]
enum Prefix {
    Bare,
    Decorated,
    Public,
}

#[derive(Clone, Copy, Debug)]
enum Head<'a> {
    Doc,
    Attribute(usize),
    Word(&'a str),
    Close,
    Other,
}

#[derive(Debug, PartialEq, Eq)]
enum Step {
    Doc,
    Attribute(usize),
    Public,
    Select(ModuleMember),
}

impl Head<'_> {
    fn atom(self) -> i64 {
        match self {
            Self::Doc => -1,
            Self::Attribute(_) => -2,
            Self::Close => -3,
            Self::Word(word) => packed_ascii::<1>(word)[0],
            Self::Other => 0,
        }
    }
}

// Validate against the original token. A bad tag cannot finish the body,
// change the declaration kind, or skip a second visibility modifier.
fn decode(site: ModuleSite, prefix: Prefix, head: Head<'_>, tag: i64) -> Result<Step, String> {
    use Head::*;
    use ModuleMember::*;
    use ModuleSite::*;
    use Step::Select;

    match (head, tag) {
        (Doc, 1) => return Ok(Step::Doc),
        (Attribute(end), 2) => return Ok(Step::Attribute(end)),
        (Doc | Attribute(_), _) => return Err(INVALID.into()),
        (Word("pub"), 3) if prefix != Prefix::Public => return Ok(Step::Public),
        (Word("pub"), _) if prefix != Prefix::Public => return Err(INVALID.into()),
        _ => {}
    }
    let member = match (site, head, tag) {
        (Preamble, Word("extern"), 4) => Extern,
        (Preamble, Word("extern"), _) => return Err(INVALID.into()),
        (Preamble, _, 5) => End,
        (Body, Close, 6) if prefix == Prefix::Bare => End,
        (Body, Word("mod"), 7) if prefix == Prefix::Bare => NestedModule,
        (Body, Close | Word("mod"), _) if prefix == Prefix::Bare => return Err(INVALID.into()),
        (Body, Word("extern"), 8) => Extern,
        (Body, Word("struct"), 9) => Struct,
        (Body, Word("enum"), 10) => Enum,
        (Body, Word("trait"), 11) => Trait,
        (Body, Word("impl"), 12) => Impl,
        (Body, Word("const"), 13) => Const,
        (Body, Word("type"), 14) => Type,
        (Body, Word("extern" | "struct" | "enum" | "trait" | "impl" | "const" | "type"), _) => {
            return Err(INVALID.into());
        }
        (Body, _, 15) => Function,
        _ => return Err(INVALID.into()),
    };
    Ok(Select(member))
}

fn step(site: ModuleSite, prefix: Prefix, head: Head<'_>) -> Result<Step, String> {
    let tag = unsafe { nuis_fn_module_item_step_v1(site as i64, prefix as i64, head.atom()) };
    let action = decode(site, prefix, head, tag)?;
    static FIRST: [Once; 15] = [const { Once::new() }; 15];
    let index = tag as usize - 1;
    FIRST[index].call_once(|| {
        if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
            let label = [
                "doc",
                "attribute",
                "pub",
                "leading-extern",
                "header",
                "close",
                "nested-mod",
                "extern",
                "struct",
                "enum",
                "trait",
                "impl",
                "const",
                "type",
                "function",
            ][index];
            eprintln!("declaration-parse: selected nuis/module_item_step_v1 {label}");
        }
    });
    Ok(action)
}

impl Parser {
    pub(super) fn module_member(&self, site: ModuleSite) -> Result<ModuleMember, String> {
        #[cfg(test)]
        if self.reference_control {
            return Ok(self.reference_module_member(site));
        }

        // Only the preview advances. The selected reader sees the complete
        // original prefix, including decorations it may have to reject.
        let mut index = self.cursor;
        let mut prefix = Prefix::Bare;
        loop {
            let head = match self.tokens.get(index) {
                Some(Token::DocComment(_)) => Head::Doc,
                Some(Token::Symbol('@')) => self
                    .item_attribute_end(index)
                    .map_or(Head::Other, Head::Attribute),
                Some(Token::Word(word)) => Head::Word(word),
                Some(Token::Symbol('}')) => Head::Close,
                _ => Head::Other,
            };
            match step(site, prefix, head)? {
                Step::Doc => index += 1,
                Step::Attribute(end) => index = end,
                Step::Public => {
                    prefix = Prefix::Public;
                    index += 1;
                }
                Step::Select(member) => return Ok(member),
            }
            if prefix == Prefix::Bare {
                prefix = Prefix::Decorated;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replies_cannot_skip_prefixes_close_early_or_redirect_members() {
        use Head::*;
        use ModuleMember::*;
        use ModuleSite::*;
        use Prefix::*;
        for site in [Preamble, Body] {
            for prefix in [Bare, Decorated, Public] {
                for head in [
                    Doc,
                    Attribute(9),
                    Word("pub"),
                    Word("mod"),
                    Word("extern"),
                    Word("struct"),
                    Word("enum"),
                    Word("trait"),
                    Word("impl"),
                    Word("const"),
                    Word("type"),
                    Word("fn"),
                    Word("async"),
                    Word("benchmark"),
                    Word("test"),
                    Word("external"),
                    Word("structural"),
                    Word("pub\0"),
                    Word("enum\0\0\0\0x"),
                    Word("Type"),
                    Word("\u{e9}"),
                    Close,
                    Other,
                ] {
                    let expected = match head {
                        Doc => Step::Doc,
                        Attribute(end) => Step::Attribute(end),
                        Word("pub") if prefix != Public => Step::Public,
                        Word("extern") => Step::Select(Extern),
                        _ if site == Preamble => Step::Select(End),
                        Close if prefix == Bare => Step::Select(End),
                        Word("mod") if prefix == Bare => Step::Select(NestedModule),
                        Word("struct") => Step::Select(Struct),
                        Word("enum") => Step::Select(Enum),
                        Word("trait") => Step::Select(Trait),
                        Word("impl") => Step::Select(Impl),
                        Word("const") => Step::Select(Const),
                        Word("type") => Step::Select(Type),
                        _ => Step::Select(Function),
                    };
                    assert_eq!(
                        step(site, prefix, head).unwrap(),
                        expected,
                        "{site:?} {prefix:?} {head:?}"
                    );
                    let valid: Vec<_> = (-1..=16)
                        .chain([i64::MIN, i64::MAX])
                        .filter_map(|tag| decode(site, prefix, head, tag).ok())
                        .collect();
                    assert_eq!(valid, [expected], "{site:?} {prefix:?} {head:?}");
                }
            }
        }
        assert!(decode(Preamble, Bare, Word("extern"), 8).is_err());
        assert!(decode(Body, Bare, Word("extern"), 4).is_err());
        for (site, prefix, atom) in [(2, 0, 0), (0, -1, 0), (1, 3, -1), (1, 2, -4)] {
            assert_eq!(
                unsafe { nuis_fn_module_item_step_v1(site, prefix, atom) },
                -1
            );
        }
    }
}
