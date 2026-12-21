use super::{parser_match_patterns::Position, AstMatchPattern, AstTypeRef, Parser, Token};

#[path = "parser_match_pattern_steps.rs"]
mod steps;
use steps::{alternative, step, Action, Alternative, Site, INVALID};

impl Parser {
    pub(super) fn parse_match_pattern(&mut self) -> Result<AstMatchPattern, String> {
        self.parse_native_pattern(Position::Arm)
    }

    pub(super) fn parse_native_pattern(
        &mut self,
        position: Position,
    ) -> Result<AstMatchPattern, String> {
        let mut patterns = Vec::new();
        let mut previous = None;
        loop {
            let atom = self.parse_pattern_atom(position)?;
            let decision = alternative(position, previous, &atom, &self.tokens[self.cursor..])?;
            match decision {
                Alternative::More | Alternative::PendingError => {
                    self.expect_symbol('|')?;
                    patterns.push(atom);
                    previous = Some(decision);
                }
                Alternative::Single => return Ok(atom),
                Alternative::Alternatives => {
                    patterns.push(atom);
                    return Ok(AstMatchPattern::Or(patterns));
                }
                Alternative::Reject => return Err(position.invalid_alternatives()),
            }
        }
    }

    fn parse_pattern_atom(&mut self, position: Position) -> Result<AstMatchPattern, String> {
        use Action::*;
        let action = step(Site::Atom, &self.tokens[self.cursor..])?;
        match action {
            Wildcard => {
                self.expect_word("_")?;
                Ok(AstMatchPattern::Wildcard)
            }
            Boolean | Binding => match self.next() {
                Some(Token::Word(word)) if action == Boolean => {
                    Ok(AstMatchPattern::Bool(word == "true"))
                }
                Some(Token::Word(word)) => Ok(AstMatchPattern::Bind(word)),
                _ => Err(INVALID.into()),
            },
            Integer | Range => match self.next() {
                Some(Token::Integer(n)) if action == Range => self.parse_match_range_end(n),
                Some(Token::Integer(n)) => Ok(AstMatchPattern::Int(n)),
                _ => Err(INVALID.into()),
            },
            Type => self.parse_typed_pattern(position),
            OpenFields => self.parse_pattern_fields(None),
            Paren => self.parse_pattern_parens(position),
            BadPattern => Err(position.invalid_atom(self.next())),
            _ => Err(INVALID.into()),
        }
    }

    fn parse_typed_pattern(&mut self, position: Position) -> Result<AstMatchPattern, String> {
        let ty = self.parse_type_ref()?;
        let site = if ty.name.contains('.') {
            Site::Qualified
        } else {
            Site::Typed
        };
        match step(site, &self.tokens[self.cursor..])? {
            Action::OpenFields => self.parse_pattern_fields(Some(ty)),
            Action::Payload => {
                self.expect_symbol('(')?;
                if self.peek_symbol(')') {
                    return Err(format!(
                        "payload-style struct match pattern `{}` requires exactly one inner pattern",
                        ty.name
                    ));
                }
                let payload = self.parse_native_pattern(Position::Field)?;
                self.expect_symbol(')')?;
                Ok(AstMatchPattern::PayloadStruct {
                    type_ref: ty,
                    payload: Box::new(payload),
                })
            }
            Action::Unit => Ok(AstMatchPattern::StructFields {
                type_ref: Some(ty),
                fields: Vec::new(),
            }),
            Action::BadType => Err(position.invalid_type()),
            _ => Err(INVALID.into()),
        }
    }

    fn parse_pattern_fields(
        &mut self,
        type_ref: Option<AstTypeRef>,
    ) -> Result<AstMatchPattern, String> {
        self.expect_symbol('{')?;
        let mut site = Site::Fields;
        let mut fields = Vec::new();
        loop {
            match step(site, &self.tokens[self.cursor..])? {
                Action::Field => {
                    let name = self.parse_match_field_name()?;
                    self.expect_symbol(':')?;
                    fields.push((name, self.parse_native_pattern(Position::Field)?));
                    site = Site::AfterField;
                }
                Action::Comma => {
                    self.expect_symbol(',')?;
                    site = Site::Fields;
                }
                Action::EndFields => {
                    self.expect_symbol('}')?;
                    return Ok(AstMatchPattern::StructFields { type_ref, fields });
                }
                _ => return Err(INVALID.into()),
            }
        }
    }

    fn parse_pattern_parens(&mut self, position: Position) -> Result<AstMatchPattern, String> {
        self.expect_symbol('(')?;
        let first = self.parse_pattern_atom(position)?;
        let mut action = step(Site::First, &self.tokens[self.cursor..])?;
        if action == Action::Group {
            self.expect_symbol(')')?;
            return Ok(first);
        }
        let mut items = vec![first];
        loop {
            match action {
                Action::Element => {
                    self.expect_symbol(',')?;
                    // Tuple tails use the arm atom grammar even inside a field.
                    items.push(self.parse_pattern_atom(Position::Arm)?);
                    action = step(Site::Tuple, &self.tokens[self.cursor..])?;
                }
                Action::Trailing | Action::EndTuple => {
                    if action == Action::Trailing {
                        self.expect_symbol(',')?;
                    }
                    self.expect_symbol(')')?;
                    return Ok(AstMatchPattern::Tuple(items));
                }
                _ => return Err(INVALID.into()),
            }
        }
    }
}
