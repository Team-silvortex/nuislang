use super::parser_tokens::packed_ascii;
use super::{AstUse, ModuleHeader, ModuleMember, ModuleSite, Parser, Token};
use std::sync::Once;

extern "C" {
    fn nuis_fn_module_header_step_v1(previous: i64, atom: i64) -> i64;
}

const INVALID: &str = "invalid native module header transition";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i64)]
enum Action {
    Start,
    LeadingDoc,
    Use,
    UseDomain,
    UseUnit,
    UseEnd,
    AfterUseDoc,
    Preview,
    Extern,
    TrailingDoc,
    Mod,
    Domain,
    Unit,
    Open,
    MissingName,
    MissingSemi,
    MissingMod,
    MissingOpen,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Head<'a> {
    Doc,
    LeadingExtern,
    Semi,
    Brace,
    Word(&'a str),
    Other,
}

impl Head<'_> {
    fn atom(self) -> i64 {
        match self {
            Self::Doc => -1,
            Self::LeadingExtern => -2,
            Self::Semi => -3,
            Self::Brace => -4,
            Self::Other => -5,
            Self::Word(word) => packed_ascii::<1>(word)[0],
        }
    }
}

// A reply must justify the exact read (or diagnostic) at the original cursor.
// In particular Preview is non-consuming and cannot transition back to itself.
fn decode(previous: Action, head: Head<'_>, tag: i64) -> Result<Action, String> {
    use Action::*;
    use Head::*;
    if head == LeadingExtern && !matches!(previous, Preview | Extern) {
        return Err(INVALID.into());
    }
    let name = matches!(head, Word(word) if !matches!(word, "true" | "false"));
    match (previous, head, tag) {
        (Start | LeadingDoc, Doc, 1) => Ok(LeadingDoc),
        (Start | LeadingDoc | UseEnd, Word("use"), 2) => Ok(Use),
        (Use, _, 3) if name => Ok(UseDomain),
        (UseDomain, _, 4) if name => Ok(UseUnit),
        (UseUnit, Semi, 5) => Ok(UseEnd),
        (UseEnd | AfterUseDoc, Doc, 6) => Ok(AfterUseDoc),
        (AfterUseDoc, Word("use"), 7) => Ok(Preview),
        (Start | LeadingDoc | UseEnd | AfterUseDoc, h, 7) if !matches!(h, Doc | Word("use")) => {
            Ok(Preview)
        }
        (Preview | Extern, LeadingExtern, 8) => Ok(Extern),
        (Preview | Extern | TrailingDoc, Doc, 9) => Ok(TrailingDoc),
        (Preview | Extern | TrailingDoc, Word("mod"), 10) => Ok(Mod),
        (Mod, _, 11) if name => Ok(Domain),
        (Domain, _, 12) if name => Ok(Unit),
        (Unit, Brace, 13) => Ok(Open),
        (Use | UseDomain | Mod | Domain, _, 14) if !name => Ok(MissingName),
        (UseUnit, h, 15) if h != Semi => Ok(MissingSemi),
        (Preview | Extern | TrailingDoc, h, 16)
            if !matches!(h, Doc | LeadingExtern | Word("mod")) =>
        {
            Ok(MissingMod)
        }
        (Unit, h, 17) if h != Brace => Ok(MissingOpen),
        _ => Err(INVALID.into()),
    }
}

fn step(previous: Action, head: Head<'_>) -> Result<Action, String> {
    let tag = unsafe { nuis_fn_module_header_step_v1(previous as i64, head.atom()) };
    let action = decode(previous, head, tag)?;
    const LABELS: [&str; 17] = [
        "leading-doc",
        "use",
        "use-domain",
        "use-unit",
        "use-end",
        "after-use-doc",
        "preview",
        "extern",
        "trailing-doc",
        "mod",
        "domain",
        "unit",
        "open",
        "missing-name",
        "missing-semi",
        "missing-mod",
        "missing-open",
    ];
    static FIRST: [Once; LABELS.len()] = [const { Once::new() }; LABELS.len()];
    let index = action as usize - 1;
    FIRST[index].call_once(|| {
        if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
            let label = LABELS[index];
            eprintln!("declaration-parse: selected nuis/module_header_step_v1 {label}");
        }
    });
    Ok(action)
}

impl Parser {
    fn module_header_head(&self, previous: Action) -> Result<Head<'_>, String> {
        if matches!(previous, Action::Preview | Action::Extern)
            && self.module_member(ModuleSite::Preamble)? == ModuleMember::Extern
        {
            return Ok(Head::LeadingExtern);
        }
        Ok(match self.tokens.get(self.cursor) {
            Some(Token::DocComment(_)) => Head::Doc,
            Some(Token::Word(word)) => Head::Word(word),
            Some(Token::Symbol(';')) => Head::Semi,
            Some(Token::Symbol('{')) => Head::Brace,
            _ => Head::Other,
        })
    }

    pub(super) fn parse_module_header(&mut self) -> Result<ModuleHeader, String> {
        #[cfg(test)]
        if self.reference_control {
            return self.parse_reference_module_header();
        }

        use Action::*;
        let mut attributes = Vec::new();
        let mut uses = Vec::new();
        let mut externs = Vec::new();
        let mut extern_interfaces = Vec::new();
        let (mut domain, mut unit) = (String::new(), String::new());
        let mut action = Start;
        loop {
            action = step(action, self.module_header_head(action)?)?;
            match action {
                LeadingDoc | AfterUseDoc | TrailingDoc => {
                    attributes.push(self.parse_doc_comment_attribute()?);
                }
                Use => self.expect_word("use")?,
                UseDomain | Domain => domain = self.expect_ident()?,
                UseUnit | Unit => unit = self.expect_ident()?,
                UseEnd => {
                    self.expect_symbol(';')?;
                    uses.push(AstUse {
                        domain: std::mem::take(&mut domain),
                        unit: std::mem::take(&mut unit),
                    });
                }
                Preview => {}
                Extern => self.parse_module_extern(&mut externs, &mut extern_interfaces)?,
                Mod => self.expect_word("mod")?,
                Open => {
                    self.expect_symbol('{')?;
                    return Ok(ModuleHeader {
                        attributes,
                        uses,
                        externs,
                        extern_interfaces,
                        domain,
                        unit,
                    });
                }
                // Reuse the seed's consuming diagnostics, including the EOF case.
                MissingName => return self.expect_ident().and(Err(INVALID.into())),
                MissingSemi => return self.expect_symbol(';').and(Err(INVALID.into())),
                MissingMod => return self.expect_word("mod").and(Err(INVALID.into())),
                MissingOpen => return self.expect_symbol('{').and(Err(INVALID.into())),
                Start => return Err(INVALID.into()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replies_cannot_skip_imports_steal_docs_or_reenter_preview() {
        use Action::*;
        use Head::*;
        for previous in [
            Start,
            LeadingDoc,
            Use,
            UseDomain,
            UseUnit,
            UseEnd,
            AfterUseDoc,
            Preview,
            Extern,
            TrailingDoc,
            Mod,
            Domain,
            Unit,
            Open,
            MissingName,
            MissingSemi,
            MissingMod,
            MissingOpen,
        ] {
            for head in [
                Doc,
                LeadingExtern,
                Semi,
                Brace,
                Other,
                Word("use"),
                Word("mod"),
                Word("true"),
                Word("false"),
                Word("ModuleWithALongName"),
                Word("mod\0"),
                Word("use\0\0\0\0\0x"),
                Word("true\0"),
                Word("\u{e9}"),
            ] {
                let accepted: Vec<_> = (-1..=18)
                    .chain([i64::MIN, i64::MAX])
                    .filter_map(|tag| decode(previous, head, tag).ok())
                    .collect();
                if previous as i64 >= Open as i64
                    || (head == LeadingExtern && !matches!(previous, Preview | Extern))
                {
                    assert!(accepted.is_empty());
                    assert_eq!(
                        unsafe { nuis_fn_module_header_step_v1(previous as i64, head.atom()) },
                        -1
                    );
                } else {
                    let action = step(previous, head).unwrap();
                    assert_eq!(accepted, [action], "{previous:?} {head:?}");
                    assert_eq!(action as i64, unsafe {
                        nuis_fn_module_header_step_v1(previous as i64, head.atom())
                    });
                }
            }
        }
        for (previous, atom) in [(-1, 0), (0, -6), (i64::MAX, -4), (1, i64::MIN)] {
            assert_eq!(unsafe { nuis_fn_module_header_step_v1(previous, atom) }, -1);
        }
    }
}
