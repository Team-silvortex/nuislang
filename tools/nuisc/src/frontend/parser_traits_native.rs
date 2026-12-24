use super::parser_attributes::doc_only_attribute_error;
use super::parser_tokens::packed_ascii;
use super::parser_traits::PUBLIC_METHOD;
use super::{AstAttribute, AstTraitMethodSig, AstVisibility, Parser, Token};
use std::sync::Once;

extern "C" {
    fn nuis_fn_trait_declaration_step_v1(previous: i64, atom: i64) -> i64;
}

const INVALID: &str = "invalid native trait declaration transition";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i64)]
enum Action {
    Start,
    Keyword,
    Name,
    TraitDoc,
    TraitReady,
    Open,
    Method,
    PrivateMethod,
    MethodDoc,
    MethodReady,
    Function,
    MethodName,
    Parameters,
    Arrow,
    ResultType,
    Signature,
    DefaultBody,
    Finish,
    MissingKeyword,
    MissingName,
    BadTraitAttribute,
    MissingOpen,
    PublicMethod,
    BadMethodAttribute,
    MissingFn,
    MissingMethodName,
    MissingSemicolon,
}

#[derive(Clone, Copy, Debug)]
enum Input<'a> {
    Lookahead(Option<&'a Token>),
    Attribute(Option<&'a str>),
    Visibility(AstVisibility),
}

impl Input<'_> {
    fn atom(self) -> i64 {
        match self {
            Self::Lookahead(Some(Token::Word(word))) => packed_ascii::<1>(word)[0],
            Self::Lookahead(Some(Token::Symbol('{'))) => -1,
            Self::Lookahead(Some(Token::Symbol('}'))) => -2,
            Self::Lookahead(Some(Token::Arrow)) => -3,
            Self::Lookahead(Some(Token::Symbol(';'))) => -4,
            Self::Lookahead(_) => -5,
            Self::Attribute(Some(name)) => packed_ascii::<1>(name)[0],
            Self::Attribute(None) => -6,
            Self::Visibility(AstVisibility::Private) => -7,
            Self::Visibility(AstVisibility::Public) => -8,
        }
    }
}

// Validate against the unencoded input before changing the cursor. Only
// a completed signature or block may return to the method-list boundary.
fn decode(previous: Action, input: Input<'_>, tag: i64) -> Result<Action, String> {
    use Action::*;
    use Input::*;
    let token = match (previous, input, tag) {
        (Name | TraitDoc, Attribute(Some("doc")), 3) => return Ok(TraitDoc),
        (Name | TraitDoc, Attribute(None), 4) => return Ok(TraitReady),
        (Name | TraitDoc, Attribute(Some(n)), 20) if n != "doc" => return Ok(BadTraitAttribute),
        (Method, Visibility(AstVisibility::Private), 7) => return Ok(PrivateMethod),
        (Method, Visibility(AstVisibility::Public), 22) => return Ok(PublicMethod),
        (PrivateMethod | MethodDoc, Attribute(Some("doc")), 8) => return Ok(MethodDoc),
        (PrivateMethod | MethodDoc, Attribute(None), 9) => return Ok(MethodReady),
        (PrivateMethod | MethodDoc, Attribute(Some(n)), 23) if n != "doc" => {
            return Ok(BadMethodAttribute);
        }
        (_, Lookahead(token), _) => token,
        _ => return Err(INVALID.into()),
    };
    let word = match token {
        Some(Token::Word(s)) => Some(s.as_str()),
        _ => None,
    };
    let ident = word.is_some() && !matches!(word, Some("true" | "false"));
    let open = matches!(token, Some(Token::Symbol('{')));
    let close = matches!(token, Some(Token::Symbol('}')));
    let arrow = previous == Parameters && matches!(token, Some(Token::Arrow));
    let semicolon = matches!(token, Some(Token::Symbol(';')));
    match (previous, tag) {
        (Start, 1) if word == Some("trait") => Ok(Keyword),
        (Keyword, 2) if ident => Ok(Name),
        (TraitReady, 5) if open => Ok(Open),
        (Open | Signature | DefaultBody, 6) if !close => Ok(Method),
        (MethodReady, 10) if word == Some("fn") => Ok(Function),
        (Function, 11) if ident => Ok(MethodName),
        (MethodName, 12) => Ok(Parameters),
        (Parameters, 13) if arrow => Ok(Arrow),
        (Arrow, 14) => Ok(ResultType),
        (Parameters | ResultType, 15) if semicolon => Ok(Signature),
        (Parameters | ResultType, 16) if open => Ok(DefaultBody),
        (Open | Signature | DefaultBody, 17) if close => Ok(Finish),
        (Start, 18) if word != Some("trait") => Ok(MissingKeyword),
        (Keyword, 19) if !ident => Ok(MissingName),
        (TraitReady, 21) if !open => Ok(MissingOpen),
        (MethodReady, 24) if word != Some("fn") => Ok(MissingFn),
        (Function, 25) if !ident => Ok(MissingMethodName),
        (Parameters | ResultType, 26) if !arrow && !open && !semicolon => Ok(MissingSemicolon),
        _ => Err(INVALID.into()),
    }
}

fn step(previous: Action, input: Input<'_>) -> Result<Action, String> {
    let tag = unsafe { nuis_fn_trait_declaration_step_v1(previous as i64, input.atom()) };
    let action = decode(previous, input, tag)?;
    const LABELS: [&str; 26] = [
        "keyword",
        "name",
        "trait-doc",
        "trait-ready",
        "open",
        "method",
        "private-method",
        "method-doc",
        "method-ready",
        "fn",
        "method-name",
        "parameters",
        "arrow",
        "result-type",
        "signature",
        "default-body",
        "finish",
        "missing-keyword",
        "missing-name",
        "bad-trait-attribute",
        "missing-open",
        "public-method",
        "bad-method-attribute",
        "missing-fn",
        "missing-method-name",
        "missing-semicolon",
    ];
    static FIRST: [Once; LABELS.len()] = [const { Once::new() }; LABELS.len()];
    let index = action as usize - 1;
    FIRST[index].call_once(|| {
        if std::env::var_os("NUISC_TRACE_TOKEN_HEX").is_some() {
            eprintln!(
                "declaration-parse: selected nuis/trait_declaration_step_v1 {}",
                LABELS[index]
            );
        }
    });
    Ok(action)
}

fn check_docs(mut action: Action, attributes: &[AstAttribute]) -> Result<Action, String> {
    use Action::*;
    for attribute in attributes {
        action = step(action, Input::Attribute(Some(&attribute.name)))?;
        match action {
            TraitDoc | MethodDoc => {}
            BadTraitAttribute => return Err(doc_only_attribute_error("trait")),
            BadMethodAttribute => return Err(doc_only_attribute_error("trait method")),
            _ => return Err(INVALID.into()),
        }
    }
    step(action, Input::Attribute(None))
}

impl Parser {
    pub(super) fn parse_native_trait_declaration(
        &mut self,
        attributes: &[AstAttribute],
    ) -> Result<(String, Vec<AstTraitMethodSig>), String> {
        #[cfg(test)]
        if self.reference_control {
            return self.parse_reference_trait_declaration(attributes);
        }

        use Action::*;
        let mut action = Start;
        let mut name = None;
        let mut methods = Vec::new();
        loop {
            action = step(action, Input::Lookahead(self.tokens.get(self.cursor)))?;
            match action {
                Keyword => self.expect_word("trait")?,
                Name => {
                    name = Some(self.expect_ident()?);
                    action = check_docs(action, attributes)?;
                }
                Open => self.expect_symbol('{')?,
                Method => {
                    let (method, end) = self.parse_native_trait_method()?;
                    methods.push(method);
                    action = end;
                }
                Finish => {
                    self.expect_symbol('}')?;
                    return Ok((name.ok_or(INVALID)?, methods));
                }
                MissingKeyword => return self.expect_word("trait").and(Err(INVALID.into())),
                MissingName => return self.expect_ident().and(Err(INVALID.into())),
                MissingOpen => return self.expect_symbol('{').and(Err(INVALID.into())),
                _ => return Err(INVALID.into()),
            }
        }
    }

    fn parse_native_trait_method(&mut self) -> Result<(AstTraitMethodSig, Action), String> {
        use Action::*;
        let (visibility, attributes) = self.parse_visibility_and_attribute_list()?;
        let mut action = step(Method, Input::Visibility(visibility))?;
        if action == PublicMethod {
            return Err(PUBLIC_METHOD.into());
        }
        action = check_docs(action, &attributes)?;
        let mut name = None;
        let mut params = None;
        let mut return_type = None;
        let default_body = loop {
            action = step(action, Input::Lookahead(self.tokens.get(self.cursor)))?;
            match action {
                Function => self.expect_word("fn")?,
                MethodName => name = Some(self.expect_ident()?),
                Parameters => params = Some(self.parse_function_params()?),
                Arrow => self.expect_arrow()?,
                ResultType => return_type = Some(self.parse_type_ref()?),
                Signature => {
                    self.expect_symbol(';')?;
                    break None;
                }
                DefaultBody => break Some(self.parse_block_with_tail_expr()?),
                MissingFn => return self.expect_word("fn").and(Err(INVALID.into())),
                MissingMethodName => return self.expect_ident().and(Err(INVALID.into())),
                MissingSemicolon => return self.expect_symbol(';').and(Err(INVALID.into())),
                _ => return Err(INVALID.into()),
            }
        };
        let method = AstTraitMethodSig {
            attributes,
            name: name.ok_or(INVALID)?,
            params: params.ok_or(INVALID)?,
            return_type,
            default_body,
        };
        Ok((method, action))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replies_cannot_skip_prefixes_types_or_cross_method_boundaries() {
        use Action::*;
        use Input::*;
        let words = [
            "trait",
            "fn",
            "true",
            "false",
            "Other",
            "LongNameHere",
            "traitX",
            "fn\0",
            "true\0",
            "trait\0",
            "\u{3b1}",
        ]
        .map(|s| Token::Word(s.into()));
        let symbols = [
            Token::Symbol('{'),
            Token::Symbol('}'),
            Token::Symbol(';'),
            Token::Symbol('('),
            Token::Arrow,
            Token::Integer(1),
        ];
        let mut inputs = vec![
            Lookahead(None),
            Attribute(None),
            Visibility(AstVisibility::Private),
            Visibility(AstVisibility::Public),
        ];
        inputs.extend(words.iter().chain(&symbols).map(|t| Lookahead(Some(t))));
        for name in ["doc", "doc\0", "fn", "docMore", "an_annotation", "\u{3b1}"] {
            inputs.push(Attribute(Some(name)));
        }
        for previous in [
            Start,
            Keyword,
            Name,
            TraitDoc,
            TraitReady,
            Open,
            Method,
            PrivateMethod,
            MethodDoc,
            MethodReady,
            Function,
            MethodName,
            Parameters,
            Arrow,
            ResultType,
            Signature,
            DefaultBody,
            Finish,
            MissingKeyword,
            MissingName,
            BadTraitAttribute,
            MissingOpen,
            PublicMethod,
            BadMethodAttribute,
            MissingFn,
            MissingMethodName,
            MissingSemicolon,
        ] {
            for &input in &inputs {
                let accepted: Vec<_> = (-1..=27)
                    .chain([i64::MIN, i64::MAX])
                    .filter_map(|tag| decode(previous, input, tag).ok())
                    .collect();
                let appropriate = match previous {
                    Name | TraitDoc | PrivateMethod | MethodDoc => matches!(input, Attribute(_)),
                    Method => matches!(input, Visibility(_)),
                    _ => matches!(input, Lookahead(_)),
                };
                if !appropriate {
                    assert!(accepted.is_empty(), "{previous:?} {input:?}");
                    continue;
                }
                let tag =
                    unsafe { nuis_fn_trait_declaration_step_v1(previous as i64, input.atom()) };
                if (previous as i64) < Finish as i64 {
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
            (i64::MAX, 0),
            (0, -8),
            (1, -6),
            (2, -1),
            (3, -7),
            (4, -6),
            (6, -6),
            (6, 0),
            (7, -8),
            (8, -5),
            (12, -7),
            (13, i64::MIN),
        ] {
            assert_eq!(
                unsafe { nuis_fn_trait_declaration_step_v1(previous, atom) },
                -1
            );
        }
    }
}
