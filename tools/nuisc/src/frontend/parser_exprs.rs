#[cfg(not(nuis_token_hex_native))]
use super::arithmetic_op::Level;
use super::name_suffix::{NameSite, NameSuffix};
use super::*;

impl Parser {
    pub(super) fn parse_expr(&mut self) -> Result<AstExpr, String> {
        // Each nested argument/group starts a new expression.
        // Reject before exhausting the parser stack, independently of NIR limits.
        if self.expression_depth >= 32 {
            return Err("source expression nesting exceeds parser limit of 32".to_owned());
        }
        self.expression_depth += 1;
        #[cfg(not(nuis_token_hex_native))]
        let result = self.parse_or();
        #[cfg(nuis_token_hex_native)]
        let result = self.parse_infix_stack();
        self.expression_depth -= 1;
        result
    }
}

// Stage0 keeps an independent recursive grammar for differential builds.
#[cfg(not(nuis_token_hex_native))]
impl Parser {
    fn parse_or(&mut self) -> Result<AstExpr, String> {
        let mut expr = self.parse_and()?;
        while self.consume_logical(AstBinaryOp::Or)? {
            let rhs = self.parse_and()?;
            expr = AstExpr::Binary {
                op: AstBinaryOp::Or,
                lhs: Box::new(expr),
                rhs: Box::new(rhs),
            };
        }
        Ok(expr)
    }

    fn parse_and(&mut self) -> Result<AstExpr, String> {
        let mut expr = self.parse_equality()?;
        while self.consume_logical(AstBinaryOp::And)? {
            let rhs = self.parse_equality()?;
            expr = AstExpr::Binary {
                op: AstBinaryOp::And,
                lhs: Box::new(expr),
                rhs: Box::new(rhs),
            };
        }
        Ok(expr)
    }

    fn parse_equality(&mut self) -> Result<AstExpr, String> {
        let mut expr = self.parse_comparison()?;
        while let Some((op, width)) =
            comparison_op::recognize_equality(&self.tokens[self.cursor..])?
        {
            self.cursor += width;
            let rhs = self.parse_comparison()?;
            expr = AstExpr::Binary {
                op,
                lhs: Box::new(expr),
                rhs: Box::new(rhs),
            };
        }
        Ok(expr)
    }

    fn parse_comparison(&mut self) -> Result<AstExpr, String> {
        let mut expr = self.parse_xor()?;
        while let Some((op, width)) = comparison_op::recognize(&self.tokens[self.cursor..])? {
            self.cursor += width;
            let rhs = self.parse_xor()?;
            expr = AstExpr::Binary {
                op,
                lhs: Box::new(expr),
                rhs: Box::new(rhs),
            };
        }
        Ok(expr)
    }

    fn parse_xor(&mut self) -> Result<AstExpr, String> {
        let mut expr = self.parse_additive()?;
        while let Some(op) = self.consume_arithmetic(Level::Xor)? {
            let rhs = self.parse_additive()?;
            expr = AstExpr::Binary {
                op,
                lhs: Box::new(expr),
                rhs: Box::new(rhs),
            };
        }
        Ok(expr)
    }

    fn parse_additive(&mut self) -> Result<AstExpr, String> {
        let mut expr = self.parse_multiplicative()?;
        while let Some(op) = self.consume_arithmetic(Level::Additive)? {
            let rhs = self.parse_multiplicative()?;
            expr = AstExpr::Binary {
                op,
                lhs: Box::new(expr),
                rhs: Box::new(rhs),
            };
        }
        Ok(expr)
    }

    fn parse_multiplicative(&mut self) -> Result<AstExpr, String> {
        let mut expr = self.parse_unary()?;
        while let Some(op) = self.consume_arithmetic(Level::Multiplicative)? {
            let rhs = self.parse_unary()?;
            expr = AstExpr::Binary {
                op,
                lhs: Box::new(expr),
                rhs: Box::new(rhs),
            };
        }
        Ok(expr)
    }
}

impl Parser {
    pub(super) fn parse_unary(&mut self) -> Result<AstExpr, String> {
        if self.peek_word("await") {
            self.expect_word("await")?;
            let value = self.parse_unary()?;
            return Ok(AstExpr::Await(Box::new(value)));
        }
        if let Some(op) = self.consume_unary_op()? {
            let operand = self.parse_unary()?;
            return Ok(AstExpr::Unary {
                op,
                operand: Box::new(operand),
            });
        }
        self.parse_postfix()
    }

    #[cfg(not(nuis_token_hex_native))]
    pub(super) fn parse_postfix(&mut self) -> Result<AstExpr, String> {
        self.parse_reference_postfix()
    }

    // Only tests link this independent oracle alongside the native component.
    #[cfg(any(not(nuis_token_hex_native), test))]
    pub(super) fn parse_reference_postfix(&mut self) -> Result<AstExpr, String> {
        let mut expr = self.parse_primary()?;
        loop {
            if self.peek_symbol('(') {
                let args = self.parse_call_arguments()?;
                expr = match expr {
                    AstExpr::Var(callee) => AstExpr::Call {
                        callee,
                        generic_args: Vec::new(),
                        args,
                    },
                    other if self.qualified_expr_prefers_constructor(&other) => AstExpr::Call {
                        callee: self
                            .qualified_expr_path(&other)
                            .expect("qualified constructor path exists"),
                        generic_args: Vec::new(),
                        args,
                    },
                    other => AstExpr::Invoke {
                        callee: Box::new(other),
                        args,
                    },
                };
            } else if self.peek_symbol('.') {
                self.expect_symbol('.')?;
                let member = self.expect_ident()?;
                if let NameSuffix::Call(generic_args) = self.parse_name_suffix(NameSite::Member)? {
                    let args = self.parse_call_arguments()?;
                    let namespace_candidate = AstExpr::FieldAccess {
                        base: Box::new(expr.clone()),
                        field: member.clone(),
                    };
                    expr = if self.qualified_expr_prefers_constructor(&namespace_candidate)
                        && (!args.is_empty() || matches!(expr, AstExpr::Var(_)))
                    {
                        AstExpr::Call {
                            callee: self
                                .qualified_expr_path(&namespace_candidate)
                                .expect("qualified constructor path exists"),
                            generic_args,
                            args,
                        }
                    } else {
                        AstExpr::MethodCall {
                            receiver: Box::new(expr),
                            method: member,
                            generic_args,
                            args,
                        }
                    };
                } else {
                    expr = AstExpr::FieldAccess {
                        base: Box::new(expr),
                        field: member,
                    };
                }
            } else if self.peek_symbol('[') {
                self.expect_symbol('[')?;
                let index = self.parse_expr()?;
                self.expect_symbol(']')?;
                expr = AstExpr::Call {
                    callee: "load_at".to_owned(),
                    generic_args: Vec::new(),
                    args: vec![expr, index],
                };
            } else if self.allow_struct_literals
                && self.peek_symbol('{')
                && self.qualified_expr_prefers_constructor(&expr)
            {
                let type_name = self
                    .qualified_expr_path(&expr)
                    .expect("qualified constructor path exists");
                self.expect_symbol('{')?;
                let fields = self.parse_struct_field_list()?;
                self.expect_symbol('}')?;
                expr = AstExpr::StructLiteral {
                    type_name,
                    type_args: Vec::new(),
                    fields,
                };
            } else if self.peek_symbol('?') {
                self.expect_symbol('?')?;
                expr = AstExpr::Try(Box::new(expr));
            } else {
                break;
            }
        }
        Ok(expr)
    }

    pub(super) fn parse_call_arguments(&mut self) -> Result<Vec<AstExpr>, String> {
        self.expect_symbol('(')?;
        let args = self.parse_argument_list(')')?;
        self.expect_symbol(')')?;
        Ok(args)
    }

    #[cfg(not(nuis_token_hex_native))]
    pub(super) fn parse_primary(&mut self) -> Result<AstExpr, String> {
        self.parse_reference_primary()
    }

    #[cfg(any(not(nuis_token_hex_native), test))]
    pub(super) fn parse_reference_primary(&mut self) -> Result<AstExpr, String> {
        match self.next() {
            Some(Token::Symbol('|')) => self.parse_lambda_after_pipe(),
            Some(Token::Word(word)) if word == "if" => self.parse_if_expr_after_keyword(),
            Some(Token::Word(word)) if word == "match" => {
                self.cursor -= 1;
                self.parse_match_value()
            }
            Some(Token::Word(word)) if word == "instantiate" => self.parse_instance_value(),
            Some(Token::Word(word)) if word == "true" => Ok(AstExpr::Bool(true)),
            Some(Token::Word(word)) if word == "false" => Ok(AstExpr::Bool(false)),
            Some(Token::String(text)) => Ok(AstExpr::Text(text)),
            Some(Token::Integer(value)) => Ok(AstExpr::Int(value)),
            Some(Token::Float(value)) => Ok(AstExpr::Float(value)),
            Some(Token::Word(name)) => self.parse_primary_name(name),
            Some(Token::Symbol('(')) => {
                let expr = self.parse_expr()?;
                if self.peek_symbol(',') {
                    self.parse_tuple_expr_from_first(expr)
                } else {
                    self.expect_symbol(')')?;
                    Ok(expr)
                }
            }
            other => Err(Self::expected_primary(other.as_ref())),
        }
    }

    pub(super) fn expected_primary(token: Option<&Token>) -> String {
        match token {
            Some(other) => format!(
                "minimal nuisc frontend expected instantiate, string, integer, identifier, or grouped expression, found {}",
                describe_token(other)
            ),
            None => "minimal nuisc frontend expected value, found end of input".to_owned(),
        }
    }

    pub(super) fn parse_lambda_after_pipe(&mut self) -> Result<AstExpr, String> {
        let params = self.parse_param_list('|')?;
        self.expect_symbol('|')?;
        let return_type = self.parse_optional_return_type()?;
        let body = self.parse_block_with_tail_expr()?;
        Ok(AstExpr::Lambda {
            params,
            return_type,
            body,
        })
    }

    pub(super) fn parse_match_value(&mut self) -> Result<AstExpr, String> {
        let (value, arms) = self.parse_match_expr_parts(true)?;
        Ok(AstExpr::Match {
            value: Box::new(value),
            arms,
        })
    }

    pub(super) fn parse_instance_value(&mut self) -> Result<AstExpr, String> {
        let domain = self.expect_ident()?;
        let unit = self.expect_ident()?;
        Ok(AstExpr::Instantiate { domain, unit })
    }

    pub(super) fn parse_primary_name(&mut self, name: String) -> Result<AstExpr, String> {
        match self.parse_name_suffix(NameSite::Primary)? {
            NameSuffix::Call(generic_args) => {
                let args = self.parse_call_arguments()?;
                Ok(AstExpr::Call {
                    callee: name,
                    generic_args,
                    args,
                })
            }
            NameSuffix::Literal(type_args) => {
                self.expect_symbol('{')?;
                let fields = self.parse_struct_field_list()?;
                self.expect_symbol('}')?;
                Ok(AstExpr::StructLiteral {
                    type_name: name,
                    type_args,
                    fields,
                })
            }
            NameSuffix::Bare => Ok(AstExpr::Var(name)),
        }
    }

    #[cfg(any(not(nuis_token_hex_native), test))]
    pub(super) fn parse_if_expr_after_keyword(&mut self) -> Result<AstExpr, String> {
        if self.peek_word("let") {
            return self.parse_if_let_expr_after_keyword();
        }
        let condition = self.parse_condition_expr()?;
        let then_body = self.parse_control_expr_block()?;
        if !self.peek_word("else") {
            return Err("`if` expression currently requires `else`".to_owned());
        }
        self.expect_word("else")?;
        let else_body = if self.peek_word("if") {
            self.expect_word("if")?;
            vec![AstStmt::Expr(self.parse_if_expr_after_keyword()?)]
        } else {
            self.parse_control_expr_block()?
        };
        Ok(AstExpr::If {
            condition: Box::new(condition),
            then_body,
            else_body,
        })
    }

    pub(super) fn parse_if_value_binding(&mut self) -> Result<(AstMatchPattern, AstExpr), String> {
        self.parse_control_binding("`if let _ = ...` is irrefutable; use the value directly")
    }

    #[cfg(any(not(nuis_token_hex_native), test))]
    fn parse_if_let_expr_after_keyword(&mut self) -> Result<AstExpr, String> {
        let (pattern, value) = self.parse_if_value_binding()?;
        let then_body = self.parse_control_expr_block()?;
        if !self.peek_word("else") {
            return Err("`if let` expression currently requires `else`".to_owned());
        }
        self.expect_word("else")?;
        let else_body = if self.peek_word("if") {
            self.expect_word("if")?;
            vec![AstStmt::Expr(self.parse_if_expr_after_keyword()?)]
        } else {
            self.parse_control_expr_block()?
        };
        Ok(AstExpr::Match {
            value: Box::new(value),
            arms: vec![
                AstMatchArm {
                    pattern,
                    guard: None,
                    body: then_body,
                },
                AstMatchArm {
                    pattern: AstMatchPattern::Wildcard,
                    guard: None,
                    body: else_body,
                },
            ],
        })
    }

    pub(super) fn parse_argument_list(&mut self, terminator: char) -> Result<Vec<AstExpr>, String> {
        // Call delimiters disambiguate literals from an enclosing condition's block.
        let old = self.allow_struct_literals;
        self.allow_struct_literals = true;
        let parsed = self.parse_argument_list_contents(terminator);
        self.allow_struct_literals = old;
        parsed
    }

    #[cfg(not(nuis_token_hex_native))]
    fn parse_argument_list_contents(&mut self, terminator: char) -> Result<Vec<AstExpr>, String> {
        self.parse_reference_argument_list(terminator)
    }

    #[cfg(any(not(nuis_token_hex_native), test))]
    pub(super) fn parse_reference_argument_list(
        &mut self,
        terminator: char,
    ) -> Result<Vec<AstExpr>, String> {
        let mut args = Vec::new();
        if self.peek_symbol(terminator) {
            return Ok(args);
        }
        loop {
            args.push(self.parse_expr()?);
            if self.peek_symbol(',') {
                self.expect_symbol(',')?;
            } else {
                break;
            }
        }
        Ok(args)
    }

    #[cfg(any(not(nuis_token_hex_native), test))]
    fn parse_tuple_expr_from_first(&mut self, first: AstExpr) -> Result<AstExpr, String> {
        let mut fields = vec![("0".to_owned(), first)];
        let mut field_index = 1usize;
        while self.peek_symbol(',') {
            self.expect_symbol(',')?;
            if self.peek_symbol(')') {
                self.expect_symbol(')')?;
                return Ok(AstExpr::StructLiteral {
                    type_name: "Tuple".to_owned(),
                    type_args: Vec::new(),
                    fields,
                });
            }
            let value = self.parse_expr()?;
            fields.push((field_index.to_string(), value));
            field_index += 1;
        }
        self.expect_symbol(')')?;
        Ok(AstExpr::StructLiteral {
            type_name: "Tuple".to_owned(),
            type_args: Vec::new(),
            fields,
        })
    }
}
