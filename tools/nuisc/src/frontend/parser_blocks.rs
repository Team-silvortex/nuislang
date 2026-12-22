use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i64)]
pub(super) enum BlockKind {
    Statements = 0,
    Function,
    Control,
}

impl Parser {
    pub(super) fn parse_block_with_tail_expr(&mut self) -> Result<Vec<AstStmt>, String> {
        self.parse_block(BlockKind::Function)
    }

    pub(super) fn parse_control_expr_block(&mut self) -> Result<Vec<AstStmt>, String> {
        self.parse_block(BlockKind::Control)
    }

    pub(super) fn parse_stmt_block(&mut self) -> Result<Vec<AstStmt>, String> {
        self.parse_block(BlockKind::Statements)
    }

    fn parse_block(&mut self, kind: BlockKind) -> Result<Vec<AstStmt>, String> {
        self.expect_symbol('{')?;
        #[cfg(not(nuis_token_hex_native))]
        let body = self.parse_reference_block_body(kind)?;
        #[cfg(nuis_token_hex_native)]
        let body = self.parse_native_block_body(kind)?;
        self.expect_symbol('}')?;
        Ok(body)
    }

    #[cfg(any(not(nuis_token_hex_native), test))]
    pub(super) fn parse_reference_block_body(
        &mut self,
        kind: BlockKind,
    ) -> Result<Vec<AstStmt>, String> {
        let mut body = Vec::new();
        while !self.peek_symbol('}') {
            if kind != BlockKind::Statements && self.can_start_tail_expr_stmt() {
                let checkpoint = self.cursor;
                match self.parse_expr() {
                    Ok(expr) if self.peek_symbol('}') => {
                        // A control-expression result is not a function exit.
                        body.push(if kind == BlockKind::Function {
                            AstStmt::Return(Some(expr))
                        } else {
                            AstStmt::Expr(expr)
                        });
                        break;
                    }
                    Ok(_) | Err(_) => {
                        self.cursor = checkpoint;
                    }
                }
            }
            self.parse_stmt_into(&mut body)?;
        }
        Ok(body)
    }

    #[cfg(any(not(nuis_token_hex_native), test))]
    fn can_start_tail_expr_stmt(&self) -> bool {
        !self.peek_symbol('}')
            && !self.peek_word("let")
            && !self.peek_word("const")
            && !self.peek_word("link")
            && !self.peek_word("while")
            && !self.peek_word("loop")
            && !self.peek_word("break")
            && !self.peek_word("continue")
            && !self.peek_word("return")
            && !self.peek_word("mod")
    }

    #[cfg(not(nuis_token_hex_native))]
    pub(super) fn parse_struct_field_list(&mut self) -> Result<Vec<(String, AstExpr)>, String> {
        self.parse_reference_struct_fields()
    }

    #[cfg(any(not(nuis_token_hex_native), test))]
    pub(super) fn parse_reference_struct_fields(
        &mut self,
    ) -> Result<Vec<(String, AstExpr)>, String> {
        let mut fields = Vec::new();
        if self.peek_symbol('}') {
            return Ok(fields);
        }
        loop {
            let name = self.expect_ident()?;
            self.expect_symbol(':')?;
            let value = self.parse_expr()?;
            fields.push((name, value));
            if self.peek_symbol(',') {
                self.expect_symbol(',')?;
                if self.peek_symbol('}') {
                    break;
                }
            } else {
                break;
            }
        }
        Ok(fields)
    }
}
