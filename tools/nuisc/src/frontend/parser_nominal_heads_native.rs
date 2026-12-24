use super::parser_nominal_heads::{NominalHead, NominalKind};
use super::parser_tokens::packed_ascii;
use super::{Parser, Token};
use std::sync::Once;

extern "C" {
    fn nuis_fn_nominal_head_step_v1(kind: i64, previous: i64, atom: i64) -> i64;
}

const INVALID: &str = "invalid native nominal head transition";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i64)]
enum Action {
    Start,
    Keyword,
    Name,
    Generics,
    Predicates,
    Fields,
    Variants,
    MissingKeyword,
    MissingName,
    MissingBody,
}

fn atom(token: Option<&Token>) -> i64 {
    match token {
        Some(Token::Word(word)) => packed_ascii::<1>(word)[0],
        Some(Token::Symbol('<')) => -1,
        Some(Token::Symbol('{')) => -2,
        _ => -3,
    }
}

// Check the original token, not its packed representation. In particular,
// a response cannot skip a pending list, repeat it or switch body readers.
fn decode(
    kind: NominalKind,
    previous: Action,
    token: Option<&Token>,
    tag: i64,
) -> Result<Action, String> {
    use Action::*;
    let word = match token {
        Some(Token::Word(word)) => Some(word.as_str()),
        _ => None,
    };
    let keyword = word == Some(kind.keyword());
    let name = word.is_some() && !matches!(word, Some("true" | "false"));
    let generics = previous == Name && matches!(token, Some(Token::Symbol('<')));
    let predicates = matches!(previous, Name | Generics) && word == Some("where");
    let body = matches!(token, Some(Token::Symbol('{')));
    match (previous, tag) {
        (Start, 1) if keyword => Ok(Keyword),
        (Keyword, 2) if name => Ok(Name),
        (Name, 3) if generics => Ok(Generics),
        (Name | Generics, 4) if predicates => Ok(Predicates),
        (Name | Generics | Predicates, 5) if body && kind == NominalKind::Struct => Ok(Fields),
        (Name | Generics | Predicates, 6) if body && kind == NominalKind::Enum => Ok(Variants),
        (Start, 7) if !keyword => Ok(MissingKeyword),
        (Keyword, 8) if !name => Ok(MissingName),
        (Name | Generics | Predicates, 9) if !generics && !predicates && !body => Ok(MissingBody),
        _ => Err(INVALID.into()),
    }
}

fn step(kind: NominalKind, previous: Action, token: Option<&Token>) -> Result<Action, String> {
    let tag = unsafe { nuis_fn_nominal_head_step_v1(kind as i64, previous as i64, atom(token)) };
    let action = decode(kind, previous, token, tag)?;
    const LABELS: [&str; 9] = [
        "keyword",
        "name",
        "generics",
        "where",
        "fields",
        "variants",
        "missing-keyword",
        "missing-name",
        "missing-body",
    ];
    static FIRST: [[Once; LABELS.len()]; 2] = [const { [const { Once::new() }; LABELS.len()] }; 2];
    let index = action as usize - 1;
    FIRST[kind as usize - 1][index].call_once(|| {
        if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
            eprintln!(
                "declaration-parse: selected nuis/nominal_head_step_v1 {} {}",
                kind.keyword(),
                LABELS[index]
            );
        }
    });
    Ok(action)
}

impl Parser {
    pub(super) fn parse_nominal_head(&mut self, kind: NominalKind) -> Result<NominalHead, String> {
        #[cfg(test)]
        if self.reference_control {
            return self.parse_reference_nominal_head(kind);
        }

        use Action::*;
        let mut action = Start;
        let mut name = None;
        let mut generic_params = Vec::new();
        let mut where_bounds = Vec::new();
        loop {
            action = step(kind, action, self.tokens.get(self.cursor))?;
            match action {
                Keyword => self.expect_word(kind.keyword())?,
                Name => name = Some(self.expect_ident()?),
                Generics => generic_params = self.parse_generic_param_decl_list()?,
                Predicates => where_bounds = self.parse_where_predicate_list()?,
                Fields | Variants => {
                    return Ok(NominalHead {
                        name: name.ok_or(INVALID)?,
                        generic_params,
                        where_bounds,
                    });
                }
                MissingKeyword => return self.expect_word(kind.keyword()).and(Err(INVALID.into())),
                MissingName => return self.expect_ident().and(Err(INVALID.into())),
                MissingBody => return self.expect_symbol('{').and(Err(INVALID.into())),
                Start => return Err(INVALID.into()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replies_cannot_repeat_lists_or_cross_body_readers() {
        use Action::*;
        let tokens = [
            "struct",
            "enum",
            "where",
            "wherever",
            "whereverLong",
            "where\0",
            "struct\0",
            "true",
            "false",
            "true\0",
            "T",
            "\u{3b1}",
        ]
        .map(|word| Some(Token::Word(word.into())));
        for kind in [NominalKind::Struct, NominalKind::Enum] {
            for previous in [
                Start,
                Keyword,
                Name,
                Generics,
                Predicates,
                Fields,
                Variants,
                MissingKeyword,
                MissingName,
                MissingBody,
            ] {
                for token in tokens.iter().chain(&[
                    Some(Token::Symbol('<')),
                    Some(Token::Symbol('{')),
                    Some(Token::Symbol('}')),
                    Some(Token::Integer(123)),
                    Some(Token::DocComment("where".into())),
                    None,
                ]) {
                    let token = token.as_ref();
                    let valid: Vec<_> = (-1..=10)
                        .chain([i64::MIN, i64::MAX])
                        .filter_map(|tag| decode(kind, previous, token, tag).ok())
                        .collect();
                    let tag = unsafe {
                        nuis_fn_nominal_head_step_v1(kind as i64, previous as i64, atom(token))
                    };
                    if matches!(previous, Start | Keyword | Name | Generics | Predicates) {
                        let action = step(kind, previous, token).unwrap();
                        assert_eq!(valid, [action], "{kind:?} {previous:?} {token:?}");
                        assert_eq!(tag, action as i64);
                    } else {
                        assert!(valid.is_empty());
                        assert_eq!(tag, -1);
                    }
                }
            }
        }
        for (kind, previous, token) in [
            (0, 0, 0),
            (3, 1, 0),
            (-1, 2, -2),
            (1, -1, 0),
            (2, i64::MAX, -2),
            (1, 0, -4),
            (2, 1, i64::MIN),
        ] {
            assert_eq!(
                unsafe { nuis_fn_nominal_head_step_v1(kind, previous, token) },
                -1
            );
        }
    }
}
