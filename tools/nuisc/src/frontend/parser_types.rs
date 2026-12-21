use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TypeList {
    Arguments,
    Tuple,
}

impl TypeList {
    pub(super) fn delimiters(self) -> (char, char) {
        match self {
            Self::Arguments => ('<', '>'),
            Self::Tuple => ('(', ')'),
        }
    }
}

// A failed syntax probe after a name can mean '<' was a comparison. A bad
// component reply, even in a nested tuple, must never be treated that way.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum TypeParseError {
    Syntax(String),
    #[cfg(nuis_token_hex_native)]
    InvalidListAction,
    #[cfg(nuis_token_hex_native)]
    InvalidReferenceAction,
}

impl From<String> for TypeParseError {
    fn from(error: String) -> Self {
        Self::Syntax(error)
    }
}

impl From<TypeParseError> for String {
    fn from(error: TypeParseError) -> Self {
        match error {
            TypeParseError::Syntax(message) => message,
            #[cfg(nuis_token_hex_native)]
            TypeParseError::InvalidListAction => "invalid native type list transition".into(),
            #[cfg(nuis_token_hex_native)]
            TypeParseError::InvalidReferenceAction => {
                "invalid native type reference transition".into()
            }
        }
    }
}

impl Parser {
    #[cfg(not(nuis_token_hex_native))]
    pub(super) fn parse_generic_param_decl_list(&mut self) -> Result<Vec<AstGenericParam>, String> {
        self.parse_reference_generic_param_decl_list()
    }

    #[cfg(any(not(nuis_token_hex_native), test))]
    pub(super) fn parse_reference_generic_param_decl_list(
        &mut self,
    ) -> Result<Vec<AstGenericParam>, String> {
        self.expect_symbol('<')?;
        let mut params = Vec::new();
        loop {
            let name = self.expect_ident()?;
            let bounds = if self.peek_symbol(':') {
                self.expect_symbol(':')?;
                let mut bounds = vec![self.parse_reference_type_ref()?];
                while self.peek_symbol('+') {
                    self.expect_symbol('+')?;
                    bounds.push(self.parse_reference_type_ref()?);
                }
                bounds
            } else {
                Vec::new()
            };
            params.push(AstGenericParam { name, bounds });
            if self.peek_symbol(',') {
                self.expect_symbol(',')?;
            } else {
                break;
            }
        }
        self.expect_symbol('>')?;
        Ok(params)
    }

    #[cfg(not(nuis_token_hex_native))]
    pub(super) fn parse_where_predicate_list(&mut self) -> Result<Vec<AstWherePredicate>, String> {
        self.parse_reference_where_predicate_list()
    }

    #[cfg(any(not(nuis_token_hex_native), test))]
    pub(super) fn parse_reference_where_predicate_list(
        &mut self,
    ) -> Result<Vec<AstWherePredicate>, String> {
        if !self.peek_word("where") {
            return Ok(Vec::new());
        }
        self.expect_word("where")?;
        let mut predicates = Vec::new();
        loop {
            let param_name = self.expect_ident()?;
            self.expect_symbol(':')?;
            let mut bounds = vec![self.parse_reference_type_ref()?];
            while self.peek_symbol('+') {
                self.expect_symbol('+')?;
                bounds.push(self.parse_reference_type_ref()?);
            }
            predicates.push(AstWherePredicate { param_name, bounds });
            if self.peek_symbol(',') {
                self.expect_symbol(',')?;
                if self.peek_symbol('{') {
                    break;
                }
            } else {
                break;
            }
        }
        Ok(predicates)
    }

    pub(super) fn parse_function_params(&mut self) -> Result<Vec<AstParam>, String> {
        self.expect_symbol('(')?;
        let params = self.parse_param_list(')')?;
        self.expect_symbol(')')?;
        Ok(params)
    }

    #[cfg(not(nuis_token_hex_native))]
    pub(super) fn parse_param_list(&mut self, close: char) -> Result<Vec<AstParam>, String> {
        self.parse_reference_param_list(close)
    }

    #[cfg(any(not(nuis_token_hex_native), test))]
    pub(super) fn parse_reference_param_list(
        &mut self,
        close: char,
    ) -> Result<Vec<AstParam>, String> {
        let mut params = Vec::new();
        if self.peek_symbol(close) {
            return Ok(params);
        }
        loop {
            let name = self.expect_ident()?;
            self.expect_symbol(':')?;
            let ty = self.parse_reference_type_ref()?;
            params.push(AstParam { name, ty });
            if self.peek_symbol(',') {
                self.expect_symbol(',')?;
            } else {
                break;
            }
        }
        Ok(params)
    }

    pub(super) fn parse_type_ref(&mut self) -> Result<AstTypeRef, String> {
        #[cfg(not(nuis_token_hex_native))]
        let result = self.parse_reference_type_ref();
        #[cfg(nuis_token_hex_native)]
        let result = self.parse_native_type_ref();
        result.map_err(Into::into)
    }

    // Re-enter the seed reader at every depth, including in candidate tests.
    #[cfg(any(not(nuis_token_hex_native), test))]
    pub(super) fn parse_reference_type_ref(&mut self) -> Result<AstTypeRef, TypeParseError> {
        let is_ref = if self.peek_word("ref") {
            self.expect_word("ref")?;
            true
        } else {
            false
        };
        let (name, generic_args) = if self.peek_symbol('(') {
            (
                "Tuple".to_owned(),
                self.parse_reference_type_list(TypeList::Tuple)?,
            )
        } else {
            let name = self.parse_qualified_ident()?;
            let generic_args = if self.peek_symbol('<') {
                self.parse_reference_type_list(TypeList::Arguments)?
            } else {
                Vec::new()
            };
            (name, generic_args)
        };
        let is_optional = if self.peek_symbol('?') {
            self.expect_symbol('?')?;
            true
        } else {
            false
        };
        Ok(AstTypeRef {
            name,
            generic_args,
            is_optional,
            is_ref,
        })
    }

    #[cfg(not(nuis_token_hex_native))]
    pub(super) fn parse_type_list(
        &mut self,
        kind: TypeList,
    ) -> Result<Vec<AstTypeRef>, TypeParseError> {
        self.parse_reference_type_list(kind)
    }

    #[cfg(any(not(nuis_token_hex_native), test))]
    pub(super) fn parse_reference_type_list(
        &mut self,
        kind: TypeList,
    ) -> Result<Vec<AstTypeRef>, TypeParseError> {
        let (open, close) = kind.delimiters();
        self.expect_symbol(open)?;
        let mut args = Vec::new();
        while kind != TypeList::Tuple || !self.peek_symbol(close) {
            args.push(self.parse_reference_type_ref()?);
            if !self.peek_symbol(',') {
                break;
            }
            self.expect_symbol(',')?;
        }
        self.expect_symbol(close)?;
        Ok(args)
    }

    pub(super) fn parse_qualified_ident(&mut self) -> Result<String, String> {
        let mut name = self.expect_ident()?;
        while self.peek_symbol('.') {
            self.expect_symbol('.')?;
            name.push('.');
            name.push_str(&self.expect_ident()?);
        }
        Ok(name)
    }

    pub(super) fn qualified_expr_path(&self, expr: &AstExpr) -> Option<String> {
        match expr {
            AstExpr::Var(name) => Some(name.clone()),
            AstExpr::FieldAccess { base, field } => {
                Some(format!("{}.{}", self.qualified_expr_path(base)?, field))
            }
            _ => None,
        }
    }

    #[cfg(any(not(nuis_token_hex_native), test))]
    pub(super) fn qualified_expr_prefers_constructor(&self, expr: &AstExpr) -> bool {
        self.qualified_expr_path(expr)
            .and_then(|path| path.split('.').next().map(str::to_owned))
            .and_then(|head| head.chars().next())
            .is_some_and(|ch| ch.is_ascii_uppercase())
    }

    #[rustfmt::skip]
    pub(super) fn parse_optional_type_annotation(&mut self) -> Result<Option<AstTypeRef>, String> { if self.peek_symbol(':') { self.expect_symbol(':')?; Ok(Some(self.parse_type_ref()?)) } else { Ok(None) } }
    #[rustfmt::skip]
    pub(super) fn parse_optional_return_type(&mut self) -> Result<Option<AstTypeRef>, String> { if self.peek_arrow() { self.expect_arrow()?; Ok(Some(self.parse_type_ref()?)) } else { Ok(None) } }
}
