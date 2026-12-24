use super::parser_attributes::doc_only_attribute_error;
use super::parser_tokens::packed_ascii;
use super::parser_type_alias_heads::{TypeAliasHead, CONTEXT};
use super::{AstAttribute, Parser, Token};
use std::sync::Once;

extern "C" {
    fn nuis_fn_type_alias_head_step_v1(previous: i64, atom: i64) -> i64;
}

const INVALID: &str = "invalid native type alias head transition";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i64)]
enum Action {
    Start,
    Keyword,
    Name,
    Doc,
    AttributesDone,
    Generics,
    Predicates,
    Equals,
    Target,
    Finish,
    MissingKeyword,
    MissingName,
    UnsupportedAttribute,
    MissingEquals,
    MissingSemicolon,
}

#[derive(Clone, Copy, Debug)]
enum Input<'a> {
    Attribute(Option<&'a str>),
    Token(Option<&'a Token>),
}

impl Input<'_> {
    fn atom(self) -> i64 {
        match self {
            Self::Attribute(Some(name)) => packed_ascii::<1>(name)[0],
            Self::Attribute(None) => -5,
            Self::Token(Some(Token::Word(word))) => packed_ascii::<1>(word)[0],
            Self::Token(Some(Token::Symbol('<'))) => -1,
            Self::Token(Some(Token::Symbol('='))) => -2,
            Self::Token(Some(Token::Symbol(';'))) => -3,
            Self::Token(_) => -4,
        }
    }
}

// Validate the actual input, not its encoding. A token cannot substitute for
// the end of the attribute list, and a target cannot be skipped even at EOF.
fn decode(previous: Action, input: Input<'_>, tag: i64) -> Result<Action, String> {
    use Action::*;
    let token = match (previous, input, tag) {
        (Name | Doc, Input::Attribute(Some("doc")), 3) => return Ok(Doc),
        (Name | Doc, Input::Attribute(None), 4) => return Ok(AttributesDone),
        (Name | Doc, Input::Attribute(Some(name)), 12) if name != "doc" => {
            return Ok(UnsupportedAttribute);
        }
        (Name | Doc, _, _) | (_, Input::Attribute(_), _) => return Err(INVALID.into()),
        (_, Input::Token(token), _) => token,
    };
    let word = match token {
        Some(Token::Word(value)) => Some(value.as_str()),
        _ => None,
    };
    let name = word.is_some() && !matches!(word, Some("true" | "false"));
    let generics = previous == AttributesDone && matches!(token, Some(Token::Symbol('<')));
    let predicates = matches!(previous, AttributesDone | Generics) && word == Some("where");
    let equals = matches!(token, Some(Token::Symbol('=')));
    let semicolon = matches!(token, Some(Token::Symbol(';')));
    match (previous, tag) {
        (Start, 1) if word == Some("type") => Ok(Keyword),
        (Keyword, 2) if name => Ok(Name),
        (AttributesDone, 5) if generics => Ok(Generics),
        (AttributesDone | Generics, 6) if predicates => Ok(Predicates),
        (AttributesDone | Generics | Predicates, 7) if equals => Ok(Equals),
        (Equals, 8) => Ok(Target),
        (Target, 9) if semicolon => Ok(Finish),
        (Start, 10) if word != Some("type") => Ok(MissingKeyword),
        (Keyword, 11) if !name => Ok(MissingName),
        (AttributesDone | Generics | Predicates, 13) if !generics && !predicates && !equals => {
            Ok(MissingEquals)
        }
        (Target, 14) if !semicolon => Ok(MissingSemicolon),
        _ => Err(INVALID.into()),
    }
}

fn step(previous: Action, input: Input<'_>) -> Result<Action, String> {
    let tag = unsafe { nuis_fn_type_alias_head_step_v1(previous as i64, input.atom()) };
    let action = decode(previous, input, tag)?;
    const LABELS: [&str; 14] = [
        "keyword",
        "name",
        "doc",
        "attributes-done",
        "generics",
        "where",
        "equals",
        "target",
        "finish",
        "missing-keyword",
        "missing-name",
        "unsupported-attribute",
        "missing-equals",
        "missing-semicolon",
    ];
    static FIRST: [Once; LABELS.len()] = [const { Once::new() }; LABELS.len()];
    let index = action as usize - 1;
    FIRST[index].call_once(|| {
        if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
            eprintln!(
                "declaration-parse: selected nuis/type_alias_head_step_v1 {}",
                LABELS[index]
            );
        }
    });
    Ok(action)
}

impl Parser {
    pub(super) fn parse_type_alias_head(
        &mut self,
        attributes: &[AstAttribute],
    ) -> Result<TypeAliasHead, String> {
        #[cfg(test)]
        if self.reference_control {
            return self.parse_reference_type_alias_head(attributes);
        }

        use Action::*;
        let mut action = Start;
        let mut remaining = attributes.iter();
        let mut name = None;
        let mut generic_params = Vec::new();
        let mut where_bounds = Vec::new();
        let mut target = None;
        loop {
            let input = match action {
                Name | Doc => Input::Attribute(remaining.next().map(|a| a.name.as_str())),
                _ => Input::Token(self.tokens.get(self.cursor)),
            };
            action = step(action, input)?;
            match action {
                Keyword => self.expect_word("type")?,
                Name => name = Some(self.expect_ident()?),
                Doc | AttributesDone => {}
                Generics => generic_params = self.parse_generic_param_decl_list()?,
                Predicates => where_bounds = self.parse_where_predicate_list()?,
                Equals => self.expect_symbol('=')?,
                Target => target = Some(self.parse_type_ref()?),
                Finish => {
                    self.expect_symbol(';')?;
                    return Ok(TypeAliasHead {
                        name: name.ok_or(INVALID)?,
                        generic_params,
                        where_bounds,
                        target: target.ok_or(INVALID)?,
                    });
                }
                MissingKeyword => return self.expect_word("type").and(Err(INVALID.into())),
                MissingName => return self.expect_ident().and(Err(INVALID.into())),
                UnsupportedAttribute => return Err(doc_only_attribute_error(CONTEXT)),
                MissingEquals => return self.expect_symbol('=').and(Err(INVALID.into())),
                MissingSemicolon => return self.expect_symbol(';').and(Err(INVALID.into())),
                Start => return Err(INVALID.into()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replies_cannot_skip_attributes_repeat_lists_or_finish_without_a_target() {
        use Action::*;
        let tokens = [
            "type",
            "where",
            "true",
            "false",
            "whereX",
            "type\0",
            "true\0",
            "LongAlias",
            "\u{3b1}",
        ]
        .map(|s| Token::Word(s.into()));
        let mut inputs = vec![Input::Token(None), Input::Attribute(None)];
        let other = [
            Token::Symbol('<'),
            Token::Symbol('='),
            Token::Symbol(';'),
            Token::Integer(1),
        ];
        inputs.extend(tokens.iter().chain(&other).map(|t| Input::Token(Some(t))));
        for name in ["doc", "doc\0", "docx", "where", "longattribute", "\u{3b1}"] {
            inputs.push(Input::Attribute(Some(name)));
        }
        for previous in [
            Start,
            Keyword,
            Name,
            Doc,
            AttributesDone,
            Generics,
            Predicates,
            Equals,
            Target,
            Finish,
            MissingKeyword,
            MissingName,
            UnsupportedAttribute,
            MissingEquals,
            MissingSemicolon,
        ] {
            for &input in &inputs {
                let accepted: Vec<_> = (-1..=15)
                    .chain([i64::MIN, i64::MAX])
                    .filter_map(|tag| decode(previous, input, tag).ok())
                    .collect();
                let reading_attributes = matches!(previous, Name | Doc);
                if reading_attributes != matches!(input, Input::Attribute(_)) {
                    assert!(accepted.is_empty(), "{previous:?} {input:?}");
                    continue;
                }
                let tag = unsafe { nuis_fn_type_alias_head_step_v1(previous as i64, input.atom()) };
                if matches!(
                    previous,
                    Start
                        | Keyword
                        | Name
                        | Doc
                        | AttributesDone
                        | Generics
                        | Predicates
                        | Equals
                        | Target
                ) {
                    let actual = step(previous, input).unwrap();
                    assert_eq!(accepted, [actual], "{previous:?} {input:?}");
                    assert_eq!(tag, actual as i64);
                } else {
                    assert!(accepted.is_empty());
                    assert_eq!(tag, -1);
                }
            }
        }
        for (previous, atom) in [
            (-1, 0),
            (i64::MAX, -2),
            (0, -5),
            (1, -5),
            (2, -1),
            (3, -4),
            (4, -5),
            (7, -5),
            (8, i64::MIN),
        ] {
            assert_eq!(
                unsafe { nuis_fn_type_alias_head_step_v1(previous, atom) },
                -1
            );
        }
    }
}
