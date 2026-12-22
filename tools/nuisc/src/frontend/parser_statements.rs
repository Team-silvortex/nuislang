use super::*;

pub(super) const NESTED_MODULE: &str =
    "nested mod definitions are not allowed in function bodies; put this `mod` at top-level";
pub(super) const EXPECTED_LINK_DIRECTION: &str =
    "link statement currently expects `output <expr>`, `input <expr>`, or `marker <expr>`";

pub(super) fn link_binding(
    name: String,
    ty: Option<AstTypeRef>,
    callee: &str,
    payload: AstExpr,
) -> AstStmt {
    AstStmt::Let {
        mutable: false,
        name,
        ty,
        value: AstExpr::Call {
            callee: callee.to_owned(),
            generic_args: Vec::new(),
            args: vec![payload],
        },
    }
}

// Assemble the same nested statement tree for the recursive seed and the
// candidate's iterative else-if reader. A binding has no guard or third arm.
pub(super) struct IfBranch {
    pub(super) value: AstExpr,
    pub(super) pattern: Option<AstMatchPattern>,
    pub(super) body: Vec<AstStmt>,
}

fn binding_arms(
    pattern: AstMatchPattern,
    body: Vec<AstStmt>,
    other: Vec<AstStmt>,
) -> Vec<AstMatchArm> {
    vec![
        AstMatchArm {
            pattern,
            guard: None,
            body,
        },
        AstMatchArm {
            pattern: AstMatchPattern::Wildcard,
            guard: None,
            body: other,
        },
    ]
}

impl IfBranch {
    pub(super) fn with_else(self, other: Vec<AstStmt>) -> AstStmt {
        match self.pattern {
            None => AstStmt::If {
                condition: self.value,
                then_body: self.body,
                else_body: other,
            },
            Some(pattern) => AstStmt::Match {
                value: self.value,
                arms: binding_arms(pattern, self.body, other),
            },
        }
    }

    #[cfg(nuis_token_hex_native)]
    pub(super) fn with_value_else(self, other: Vec<AstStmt>) -> AstExpr {
        match self.pattern {
            None => AstExpr::If {
                condition: Box::new(self.value),
                then_body: self.body,
                else_body: other,
            },
            Some(pattern) => AstExpr::Match {
                value: Box::new(self.value),
                arms: binding_arms(pattern, self.body, other),
            },
        }
    }
}

#[cfg(test)]
impl Parser {
    // Single-statement probes must not silently discard generated bindings.
    pub(super) fn parse_stmt(&mut self) -> Result<AstStmt, String> {
        let mut prefix = Vec::new();
        let stmt = self.parse_stmt_with_prefix(&mut prefix);
        assert!(
            prefix.is_empty(),
            "use parse_stmt_into for an expanded statement"
        );
        stmt
    }

    pub(super) fn try_parse_assignment_stmt(&mut self) -> Result<Option<AstStmt>, String> {
        let mut prefix = Vec::new();
        let stmt = self.try_assignment_with_prefix(&mut prefix);
        assert!(
            prefix.is_empty(),
            "use try_assignment_with_prefix for an expanded statement"
        );
        stmt
    }
}

impl Parser {
    pub(super) fn parse_stmt_into(&mut self, body: &mut Vec<AstStmt>) -> Result<(), String> {
        let stmt = self.parse_stmt_with_prefix(body)?;
        body.push(stmt);
        Ok(())
    }

    pub(super) fn finish_local_stmt(
        &mut self,
        head: super::parser_local_heads::LocalHead,
    ) -> Result<AstStmt, String> {
        let value = self.parse_expr()?;
        self.expect_symbol(';')?;
        Ok(head.with_value(value))
    }

    #[cfg(not(nuis_token_hex_native))]
    fn parse_stmt_with_prefix(&mut self, prefix: &mut Vec<AstStmt>) -> Result<AstStmt, String> {
        self.parse_reference_stmt_with_prefix(prefix)
    }

    #[cfg(any(not(nuis_token_hex_native), test))]
    pub(super) fn parse_reference_stmt_with_prefix(
        &mut self,
        prefix: &mut Vec<AstStmt>,
    ) -> Result<AstStmt, String> {
        if let Some(head) = self.parse_local_head()? {
            return self.finish_local_stmt(head);
        }
        if let Some(stmt) = self.parse_link_stmt()? {
            return Ok(stmt);
        }
        if let Some(stmt) = self.parse_control_stmt()? {
            return Ok(stmt);
        }
        if self.peek_word("match") {
            return self.parse_match_stmt();
        }
        if let Some(stmt) = self.parse_simple_stmt()? {
            return Ok(stmt);
        }
        if self.peek_word("mod") {
            return Err(NESTED_MODULE.into());
        }

        self.parse_assignment_or_expr_stmt(prefix)
    }

    #[cfg(not(nuis_token_hex_native))]
    fn parse_assignment_or_expr_stmt(
        &mut self,
        prefix: &mut Vec<AstStmt>,
    ) -> Result<AstStmt, String> {
        self.parse_reference_assignment_or_expr_stmt(prefix)
    }

    #[cfg(any(not(nuis_token_hex_native), test))]
    pub(super) fn parse_reference_assignment_or_expr_stmt(
        &mut self,
        prefix: &mut Vec<AstStmt>,
    ) -> Result<AstStmt, String> {
        if let Some(stmt) = self.try_reference_assignment_stmt(prefix)? {
            return Ok(stmt);
        }

        let expr = self.parse_expr()?;
        // Only plain assignment can follow a full expression. Use the same
        // recognizer as the postfix probe before rewriting or rejecting its target.
        if self.peek_symbol('=') && self.consume_assignment_op()? == Some(AssignmentOp::Assign) {
            let value = self.parse_expr()?;
            self.expect_symbol(';')?;
            return self.rewrite_assignment_stmt(expr, value);
        }
        self.expect_symbol(';')?;
        match expr {
            AstExpr::Call {
                callee,
                generic_args,
                args,
            } if callee == "print" => Self::print_stmt(generic_args, args),
            other => Ok(AstStmt::Expr(other)),
        }
    }

    pub(super) fn print_stmt(
        generic_args: Vec<AstTypeRef>,
        args: Vec<AstExpr>,
    ) -> Result<AstStmt, String> {
        if !generic_args.is_empty() {
            return Err("print does not accept explicit generic arguments".to_owned());
        }
        if args.len() != 1 {
            return Err("print requires exactly one argument".to_owned());
        }
        Ok(AstStmt::Print(
            args.into_iter().next().expect("checked arity"),
        ))
    }

    #[cfg(all(not(nuis_token_hex_native), test))]
    pub(super) fn try_assignment_with_prefix(
        &mut self,
        prefix: &mut Vec<AstStmt>,
    ) -> Result<Option<AstStmt>, String> {
        self.try_reference_assignment_stmt(prefix)
    }

    #[cfg(any(not(nuis_token_hex_native), test))]
    pub(super) fn try_reference_assignment_stmt(
        &mut self,
        prefix: &mut Vec<AstStmt>,
    ) -> Result<Option<AstStmt>, String> {
        let checkpoint = self.cursor;
        let target = match self.parse_reference_postfix() {
            Ok(target) => target,
            Err(_) => {
                self.cursor = checkpoint;
                return Ok(None);
            }
        };
        let Some(op) = self.consume_assignment_op()? else {
            self.cursor = checkpoint;
            return Ok(None);
        };
        self.finish_assignment(target, op, prefix).map(Some)
    }

    pub(super) fn finish_assignment(
        &mut self,
        target: AstExpr,
        op: AssignmentOp,
        prefix: &mut Vec<AstStmt>,
    ) -> Result<AstStmt, String> {
        let value = self.parse_expr()?;
        self.expect_symbol(';')?;
        let binary = match op {
            AssignmentOp::Assign => return self.rewrite_assignment_stmt(target, value),
            AssignmentOp::AddAssign => AstBinaryOp::Add,
            AssignmentOp::SubAssign => AstBinaryOp::Sub,
            AssignmentOp::MulAssign => AstBinaryOp::Mul,
            AssignmentOp::DivAssign => AstBinaryOp::Div,
            AssignmentOp::RemAssign => AstBinaryOp::Rem,
        };
        self.rewrite_compound_assignment_stmt(target, binary, value, prefix)
    }

    fn rewrite_assignment_stmt(&self, target: AstExpr, value: AstExpr) -> Result<AstStmt, String> {
        let expr = match target {
            AstExpr::Var(name) => {
                return Ok(AstStmt::AssignLocal { name, value });
            }
            AstExpr::Call {
                callee,
                generic_args,
                mut args,
            } if callee == "load_at" && generic_args.is_empty() && args.len() == 2 => {
                args.push(value);
                AstExpr::Call {
                    callee: "store_at".to_owned(),
                    generic_args: Vec::new(),
                    args,
                }
            }
            AstExpr::FieldAccess { base, field } => match field.as_str() {
                "value" => AstExpr::Call {
                    callee: "store_value".to_owned(),
                    generic_args: Vec::new(),
                    args: vec![*base, value],
                },
                "next" => AstExpr::Call {
                    callee: "store_next".to_owned(),
                    generic_args: Vec::new(),
                    args: vec![*base, value],
                },
                "len" => {
                    return Err("`.len` is read-only; assignment currently supports `buffer[index]`, `slice[index]`, `ref Node.value`, and `ref Node.next`".to_owned())
                }
                _ => {
                    return Err(format!(
                        "assignment target `.{field}` is not supported yet; current assignment sugar supports `buffer[index]`, `slice[index]`, `ref Node.value`, and `ref Node.next`"
                    ))
                }
            },
            _ => {
                return Err(
                    "assignment target is not supported yet; current assignment sugar supports `buffer[index]`, `slice[index]`, `ref Node.value`, and `ref Node.next`"
                        .to_owned(),
                )
            }
        };
        Ok(AstStmt::Expr(expr))
    }

    fn rewrite_compound_assignment_stmt(
        &self,
        mut target: AstExpr,
        op: AstBinaryOp,
        value: AstExpr,
        prefix: &mut Vec<AstStmt>,
    ) -> Result<AstStmt, String> {
        let current = match &mut target {
            AstExpr::Var(name) => AstExpr::Var(name.clone()),
            AstExpr::Call {
                callee,
                generic_args,
                args,
            } if callee == "load_at" && generic_args.is_empty() && args.len() == 2 => {
                super::super::indexed_update::capture_place(prefix, args, self.cursor);
                target.clone()
            }
            AstExpr::FieldAccess { base, field } => match field.as_str() {
                "value" => AstExpr::FieldAccess {
                    base: base.clone(),
                    field: field.clone(),
                },
                "next" => {
                    return Err(
                        "compound assignment target `.next` is not supported yet; current compound assignment sugar supports `buffer[index]` and `ref Node.value`"
                            .to_owned(),
                    )
                }
                "len" => {
                    return Err(
                        "`.len` is read-only; compound assignment currently supports `buffer[index]`, `slice[index]`, and `ref Node.value`"
                            .to_owned(),
                    )
                }
                _ => {
                    return Err(format!(
                        "compound assignment target `.{field}` is not supported yet; current compound assignment sugar supports `buffer[index]`, `slice[index]`, and `ref Node.value`"
                    ))
                }
            },
            _ => {
                return Err(
                    "compound assignment target is not supported yet; current compound assignment sugar supports `buffer[index]`, `slice[index]`, and `ref Node.value`"
                        .to_owned(),
                )
            }
        };
        self.rewrite_assignment_stmt(
            target,
            AstExpr::Binary {
                op,
                lhs: Box::new(current),
                rhs: Box::new(value),
            },
        )
    }

    #[cfg(not(nuis_token_hex_native))]
    pub(super) fn parse_simple_stmt(&mut self) -> Result<Option<AstStmt>, String> {
        self.parse_reference_simple_stmt()
    }

    #[cfg(any(not(nuis_token_hex_native), test))]
    pub(super) fn parse_reference_simple_stmt(&mut self) -> Result<Option<AstStmt>, String> {
        let stmt = if self.peek_word("break") {
            self.expect_word("break")?;
            AstStmt::Break
        } else if self.peek_word("continue") {
            self.expect_word("continue")?;
            AstStmt::Continue
        } else if self.peek_word("return") {
            self.expect_word("return")?;
            if self.peek_symbol(';') {
                AstStmt::Return(None)
            } else {
                AstStmt::Return(Some(self.parse_expr()?))
            }
        } else if self.peek_word("await") {
            self.expect_word("await")?;
            AstStmt::Await(self.parse_expr()?)
        } else {
            return Ok(None);
        };
        self.expect_symbol(';')?;
        Ok(Some(stmt))
    }

    #[cfg(not(nuis_token_hex_native))]
    pub(super) fn parse_link_stmt(&mut self) -> Result<Option<AstStmt>, String> {
        self.parse_reference_link_stmt()
    }

    #[cfg(any(not(nuis_token_hex_native), test))]
    pub(super) fn parse_reference_link_stmt(&mut self) -> Result<Option<AstStmt>, String> {
        if !self.peek_word("link") {
            return Ok(None);
        }
        self.expect_word("link")?;
        let name = self.expect_ident()?;
        let ty = self.parse_optional_type_annotation()?;
        self.expect_symbol('=')?;
        let callee = if self.peek_word("output") {
            self.expect_word("output")?;
            "data_output_pipe"
        } else if self.peek_word("input") {
            self.expect_word("input")?;
            "data_input_pipe"
        } else if self.peek_word("marker") {
            self.expect_word("marker")?;
            "data_marker"
        } else {
            return Err(EXPECTED_LINK_DIRECTION.to_owned());
        };
        let payload = self.parse_expr()?;
        self.expect_symbol(';')?;
        Ok(Some(link_binding(name, ty, callee, payload)))
    }

    #[cfg(not(nuis_token_hex_native))]
    pub(super) fn parse_control_stmt(&mut self) -> Result<Option<AstStmt>, String> {
        self.parse_reference_control_stmt()
    }

    #[cfg(any(not(nuis_token_hex_native), test))]
    pub(super) fn parse_reference_control_stmt(&mut self) -> Result<Option<AstStmt>, String> {
        if self.peek_word("if") {
            self.parse_if_stmt().map(Some)
        } else if self.peek_word("while") {
            self.expect_word("while")?;
            if self.peek_word("let") {
                self.parse_while_let_stmt_after_keyword().map(Some)
            } else {
                self.parse_while_condition_after_keyword().map(Some)
            }
        } else if self.peek_word("loop") {
            self.parse_loop_stmt().map(Some)
        } else {
            Ok(None)
        }
    }

    #[cfg(any(not(nuis_token_hex_native), test))]
    fn parse_if_stmt(&mut self) -> Result<AstStmt, String> {
        self.expect_word("if")?;
        let branch = if self.peek_word("let") {
            self.parse_if_let_stmt_after_keyword()?
        } else {
            self.parse_if_condition_after_keyword()?
        };
        Ok(branch.with_else(self.parse_optional_else_stmt_body()?))
    }

    pub(super) fn parse_if_condition_after_keyword(&mut self) -> Result<IfBranch, String> {
        Ok(IfBranch {
            value: self.parse_condition_expr()?,
            pattern: None,
            body: self.parse_stmt_block()?,
        })
    }

    pub(super) fn parse_control_binding(
        &mut self,
        wildcard_error: &str,
    ) -> Result<(AstMatchPattern, AstExpr), String> {
        self.expect_word("let")?;
        let pattern = self.parse_match_pattern()?;
        if matches!(pattern, AstMatchPattern::Wildcard) {
            return Err(wildcard_error.to_owned());
        }
        self.expect_symbol('=')?;
        Ok((pattern, self.parse_match_scrutinee_expr()?))
    }

    pub(super) fn parse_if_let_stmt_after_keyword(&mut self) -> Result<IfBranch, String> {
        let (pattern, value) =
            self.parse_control_binding("`if let _ = ...` is irrefutable; use the body directly")?;
        Ok(IfBranch {
            value,
            pattern: Some(pattern),
            body: self.parse_stmt_block()?,
        })
    }

    #[cfg(any(not(nuis_token_hex_native), test))]
    fn parse_optional_else_stmt_body(&mut self) -> Result<Vec<AstStmt>, String> {
        let else_body = if self.peek_word("else") {
            self.expect_word("else")?;
            if self.peek_word("if") {
                vec![self.parse_if_stmt()?]
            } else {
                self.parse_stmt_block()?
            }
        } else {
            Vec::new()
        };
        Ok(else_body)
    }

    pub(super) fn parse_while_condition_after_keyword(&mut self) -> Result<AstStmt, String> {
        let condition = self.parse_condition_expr()?;
        let body = self.parse_stmt_block()?;
        Ok(AstStmt::While { condition, body })
    }

    pub(super) fn parse_while_let_stmt_after_keyword(&mut self) -> Result<AstStmt, String> {
        let (pattern, value) =
            self.parse_control_binding("`while let _ = ...` is irrefutable; use `loop` instead")?;
        let matched_body = self.parse_stmt_block()?;
        Ok(AstStmt::While {
            condition: AstExpr::Bool(true),
            body: vec![AstStmt::Match {
                value,
                arms: binding_arms(pattern, matched_body, vec![AstStmt::Break]),
            }],
        })
    }

    pub(super) fn parse_loop_stmt(&mut self) -> Result<AstStmt, String> {
        self.expect_word("loop")?;
        let body = self.parse_stmt_block()?;
        Ok(AstStmt::While {
            condition: AstExpr::Bool(true),
            body,
        })
    }

    pub(super) fn parse_match_stmt(&mut self) -> Result<AstStmt, String> {
        let (value, arms) = self.parse_match_expr_parts(false)?;
        Ok(AstStmt::Match { value, arms })
    }

    pub(super) fn parse_match_expr_parts(
        &mut self,
        allow_tail_expr_in_arm: bool,
    ) -> Result<(AstExpr, Vec<AstMatchArm>), String> {
        self.expect_word("match")?;
        let value = self.parse_match_scrutinee_expr()?;
        self.expect_symbol('{')?;
        let arms = self.parse_match_arms(allow_tail_expr_in_arm)?;
        self.expect_symbol('}')?;
        Ok((value, arms))
    }

    #[cfg(not(nuis_token_hex_native))]
    pub(super) fn parse_match_arms(
        &mut self,
        allow_tail_expr_in_arm: bool,
    ) -> Result<Vec<AstMatchArm>, String> {
        self.parse_reference_match_arms(allow_tail_expr_in_arm)
    }

    #[cfg(any(not(nuis_token_hex_native), test))]
    pub(super) fn parse_reference_match_arms(
        &mut self,
        allow_tail_expr_in_arm: bool,
    ) -> Result<Vec<AstMatchArm>, String> {
        let mut arms = Vec::new();
        while !self.peek_symbol('}') {
            let pattern = self.parse_reference_match_pattern()?;
            let guard = if self.peek_word("if") {
                self.expect_word("if")?;
                Some(self.parse_condition_expr()?)
            } else {
                None
            };
            self.expect_symbol('=')?;
            self.expect_symbol('>')?;
            let body = if allow_tail_expr_in_arm {
                self.parse_control_expr_block()?
            } else {
                self.parse_stmt_block()?
            };
            arms.push(AstMatchArm {
                pattern,
                guard,
                body,
            });
            if self.peek_symbol(',') {
                self.expect_symbol(',')?;
            }
        }
        Ok(arms)
    }

    pub(super) fn parse_match_scrutinee_expr(&mut self) -> Result<AstExpr, String> {
        let old = self.allow_struct_literals;
        self.allow_struct_literals = false;
        let parsed = self.parse_expr();
        self.allow_struct_literals = old;
        parsed
    }
}
