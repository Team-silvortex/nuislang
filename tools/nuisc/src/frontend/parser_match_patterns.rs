use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i64)]
pub(super) enum Position {
    Arm,
    Field,
}

impl Position {
    pub(super) fn invalid_alternatives(self) -> String {
        match self {
            Self::Arm => "minimal `match` does not allow `_` inside multi-pattern arms; use a final standalone `_ => ...` arm",
            Self::Field => "minimal struct field match patterns do not allow `_` or bindings inside `|` multi-pattern arms; use a standalone binding arm or move the extra condition into a guard",
        }.to_owned()
    }

    pub(super) fn invalid_type(self) -> String {
        match self {
            Self::Arm => "expected `{` or `(` after struct match pattern type",
            Self::Field => "expected `{` or `(` after nested struct match pattern type",
        }
        .to_owned()
    }

    pub(super) fn invalid_atom(self, token: Option<Token>) -> String {
        match (self, token) {
            (Self::Arm, Some(other)) => format!(
                "expected `true`, `false`, integer literal, integer range, struct field pattern, or `_` in match arm pattern, found {}",
                describe_token(&other)
            ),
            (Self::Arm, None) => "unexpected end of input in match arm pattern".to_owned(),
            (Self::Field, Some(other)) => format!(
                "expected field binding, literal pattern, nested struct pattern, or `_` in struct match field, found {}",
                describe_token(&other)
            ),
            (Self::Field, None) => "unexpected end of input in struct match field pattern".to_owned(),
        }
    }
}

impl Parser {
    pub(super) fn parse_match_range_end(&mut self, value: i64) -> Result<AstMatchPattern, String> {
        self.expect_symbol('.')?;
        self.expect_symbol('.')?;
        self.expect_symbol('=')?;
        let end = match self.next() {
            Some(Token::Integer(value)) => value,
            Some(other) => {
                return Err(format!(
                    "expected integer literal after `..=` in match range pattern, found {}",
                    describe_token(&other)
                ))
            }
            None => {
                return Err("unexpected end of input after `..=` in match range pattern".to_owned())
            }
        };
        if value > end {
            return Err(format!(
                "inclusive match range `{value}..={end}` must have start <= end"
            ));
        }
        Ok(AstMatchPattern::IntRangeInclusive(value, end))
    }

    pub(super) fn parse_match_field_name(&mut self) -> Result<String, String> {
        match self.next() {
            Some(Token::Word(name)) => Ok(name),
            Some(other) => Err(format!(
                "expected field name in struct match pattern, found {}",
                describe_token(&other)
            )),
            None => Err("unexpected end of input in struct match pattern field list".to_owned()),
        }
    }

    pub(super) fn parse_condition_expr(&mut self) -> Result<AstExpr, String> {
        let old = self.allow_struct_literals;
        self.allow_struct_literals = false;
        let parsed = self.parse_expr();
        self.allow_struct_literals = old;
        parsed
    }

    #[cfg(not(nuis_token_hex_native))]
    pub(super) fn parse_match_pattern(&mut self) -> Result<AstMatchPattern, String> {
        self.parse_reference_match_pattern()
    }
}

#[cfg(any(not(nuis_token_hex_native), test))]
impl Parser {
    pub(super) fn parse_reference_match_pattern(&mut self) -> Result<AstMatchPattern, String> {
        let mut patterns = vec![self.parse_single_match_pattern()?];
        while self.peek_symbol('|') && !self.peek_symbol_pair('|', '|') {
            self.expect_symbol('|')?;
            patterns.push(self.parse_single_match_pattern()?);
        }
        if patterns.len() == 1 {
            return Ok(patterns.pop().expect("pattern exists"));
        }
        if patterns
            .iter()
            .any(|pattern| matches!(pattern, AstMatchPattern::Wildcard))
        {
            return Err(Position::Arm.invalid_alternatives());
        }
        Ok(AstMatchPattern::Or(patterns))
    }

    fn parse_payload_struct_match_pattern(
        &mut self,
        type_ref: AstTypeRef,
    ) -> Result<AstMatchPattern, String> {
        self.expect_symbol('(')?;
        if self.peek_symbol(')') {
            return Err(format!(
                "payload-style struct match pattern `{}` requires exactly one inner pattern",
                type_ref.name
            ));
        }
        let payload = self.parse_reference_field_pattern()?;
        self.expect_symbol(')')?;
        Ok(AstMatchPattern::PayloadStruct {
            type_ref,
            payload: Box::new(payload),
        })
    }

    pub(super) fn parse_reference_field_pattern(&mut self) -> Result<AstMatchPattern, String> {
        let mut patterns = vec![self.parse_single_struct_field_match_pattern()?];
        while self.peek_symbol('|') && !self.peek_symbol_pair('|', '|') {
            self.expect_symbol('|')?;
            patterns.push(self.parse_single_struct_field_match_pattern()?);
        }
        if patterns.len() == 1 {
            return Ok(patterns.pop().expect("pattern exists"));
        }
        if patterns.iter().any(|pattern| {
            matches!(
                pattern,
                AstMatchPattern::Wildcard | AstMatchPattern::Bind(_)
            )
        }) {
            return Err(Position::Field.invalid_alternatives());
        }
        Ok(AstMatchPattern::Or(patterns))
    }

    fn parse_single_match_pattern(&mut self) -> Result<AstMatchPattern, String> {
        match self.next() {
            Some(Token::Symbol('(')) => {
                let first = self.parse_single_match_pattern()?;
                if self.peek_symbol(',') {
                    self.parse_tuple_match_pattern_from_first(first)
                } else {
                    self.expect_symbol(')')?;
                    Ok(first)
                }
            }
            Some(Token::Symbol('{')) => {
                self.cursor = self.cursor.saturating_sub(1);
                self.parse_struct_match_pattern_with_fields(None)
            }
            Some(Token::Word(word)) if word == "_" => Ok(AstMatchPattern::Wildcard),
            Some(Token::Word(word)) if word == "true" => Ok(AstMatchPattern::Bool(true)),
            Some(Token::Word(word)) if word == "false" => Ok(AstMatchPattern::Bool(false)),
            Some(Token::Word(_word))
                if self.peek_symbol('{')
                    || self.peek_symbol('<')
                    || self.peek_symbol('(')
                    || self.peek_symbol('.') =>
            {
                self.cursor = self.cursor.saturating_sub(1);
                let type_ref = self.parse_reference_type_ref()?;
                if self.peek_symbol('{') {
                    self.parse_struct_match_pattern_with_fields(Some(type_ref))
                } else if self.peek_symbol('(') {
                    self.parse_payload_struct_match_pattern(type_ref)
                } else if type_ref.name.contains('.') {
                    Ok(AstMatchPattern::StructFields {
                        type_ref: Some(type_ref),
                        fields: Vec::new(),
                    })
                } else {
                    Err(Position::Arm.invalid_type())
                }
            }
            Some(Token::Word(word)) => Ok(AstMatchPattern::Bind(word)),
            Some(Token::Integer(value)) => {
                if self.peek_symbol('.')
                    && matches!(self.tokens.get(self.cursor + 1), Some(Token::Symbol('.')))
                {
                    self.parse_match_range_end(value)
                } else {
                    Ok(AstMatchPattern::Int(value))
                }
            }
            other => Err(Position::Arm.invalid_atom(other)),
        }
    }

    fn parse_single_struct_field_match_pattern(&mut self) -> Result<AstMatchPattern, String> {
        match self.next() {
            Some(Token::Symbol('(')) => {
                let first = self.parse_single_struct_field_match_pattern()?;
                if self.peek_symbol(',') {
                    self.parse_tuple_match_pattern_from_first(first)
                } else {
                    self.expect_symbol(')')?;
                    Ok(first)
                }
            }
            Some(Token::Word(word)) if word == "_" => Ok(AstMatchPattern::Wildcard),
            Some(Token::Word(word)) if word == "true" => Ok(AstMatchPattern::Bool(true)),
            Some(Token::Word(word)) if word == "false" => Ok(AstMatchPattern::Bool(false)),
            Some(Token::Symbol('{')) => {
                self.cursor = self.cursor.saturating_sub(1);
                self.parse_struct_match_pattern_with_fields(None)
            }
            Some(Token::Word(_word))
                if self.peek_symbol('{')
                    || self.peek_symbol('<')
                    || self.peek_symbol('(')
                    || self.peek_symbol('.') =>
            {
                self.cursor = self.cursor.saturating_sub(1);
                let type_ref = self.parse_reference_type_ref()?;
                if self.peek_symbol('{') {
                    self.parse_struct_match_pattern_with_fields(Some(type_ref))
                } else if self.peek_symbol('(') {
                    self.parse_payload_struct_match_pattern(type_ref)
                } else if type_ref.name.contains('.') {
                    Ok(AstMatchPattern::StructFields {
                        type_ref: Some(type_ref),
                        fields: Vec::new(),
                    })
                } else {
                    Err(Position::Field.invalid_type())
                }
            }
            Some(Token::Word(word)) => Ok(AstMatchPattern::Bind(word)),
            Some(Token::Integer(_value)) => {
                self.cursor = self.cursor.saturating_sub(1);
                self.parse_single_match_pattern()
            }
            other => Err(Position::Field.invalid_atom(other)),
        }
    }

    fn parse_struct_match_pattern_with_fields(
        &mut self,
        type_ref: Option<AstTypeRef>,
    ) -> Result<AstMatchPattern, String> {
        if !self.peek_symbol('{') {
            return Err("expected `{` after struct match pattern type".to_owned());
        }
        self.expect_symbol('{')?;
        let mut fields = Vec::new();
        while !self.peek_symbol('}') {
            let field_name = self.parse_match_field_name()?;
            self.expect_symbol(':')?;
            let pattern = self.parse_reference_field_pattern()?;
            fields.push((field_name, pattern));
            if self.peek_symbol(',') {
                self.expect_symbol(',')?;
            }
        }
        self.expect_symbol('}')?;
        Ok(AstMatchPattern::StructFields { type_ref, fields })
    }

    fn parse_tuple_match_pattern_from_first(
        &mut self,
        first: AstMatchPattern,
    ) -> Result<AstMatchPattern, String> {
        let mut patterns = vec![first];
        while self.peek_symbol(',') {
            self.expect_symbol(',')?;
            if self.peek_symbol(')') {
                self.expect_symbol(')')?;
                return Ok(AstMatchPattern::Tuple(patterns));
            }
            patterns.push(self.parse_single_match_pattern()?);
        }
        self.expect_symbol(')')?;
        Ok(AstMatchPattern::Tuple(patterns))
    }
}
