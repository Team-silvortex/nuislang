use super::{AstExpr, AstStmt, AstTypeRef};
use nuis_semantics::model::AstDestructureField;

/// The head owns the '=' but not the initializer or its semicolon.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum LocalHead {
    Let {
        mutable: bool,
        name: String,
        ty: Option<AstTypeRef>,
    },
    Const {
        name: String,
        ty: Option<AstTypeRef>,
    },
    Destructure {
        type_ref: Option<AstTypeRef>,
        fields: Vec<AstDestructureField>,
    },
}

impl LocalHead {
    pub(super) fn destructure(
        type_ref: Option<AstTypeRef>,
        fields: Vec<AstDestructureField>,
    ) -> Result<Self, String> {
        if fields.is_empty() {
            return Err("destructuring let pattern requires at least one field".to_owned());
        }
        Ok(Self::Destructure { type_ref, fields })
    }

    pub(super) fn with_value(self, value: AstExpr) -> AstStmt {
        match self {
            Self::Let { mutable, name, ty } => AstStmt::Let {
                mutable,
                name,
                ty,
                value,
            },
            Self::Const { name, ty } => AstStmt::Const { name, ty, value },
            Self::Destructure { type_ref, fields } => AstStmt::DestructureLet {
                type_ref,
                fields,
                value,
            },
        }
    }
}

#[cfg(any(not(nuis_token_hex_native), test))]
impl super::Parser {
    #[cfg(not(nuis_token_hex_native))]
    pub(super) fn parse_local_head(&mut self) -> Result<Option<LocalHead>, String> {
        self.parse_reference_local_head()
    }

    pub(super) fn parse_reference_local_head(&mut self) -> Result<Option<LocalHead>, String> {
        let head = if self.peek_word("let") {
            self.expect_word("let")?;
            if self.starts_destructure_let() {
                let type_ref = if self.peek_symbol('{') {
                    None
                } else {
                    Some(self.parse_reference_type_ref()?)
                };
                LocalHead::destructure(type_ref, self.parse_reference_destructure_fields()?)?
            } else {
                let mutable = self.peek_word("mut");
                if mutable {
                    self.expect_word("mut")?;
                }
                LocalHead::Let {
                    mutable,
                    name: self.expect_ident()?,
                    ty: self.reference_local_annotation()?,
                }
            }
        } else if self.peek_word("const") {
            self.expect_word("const")?;
            LocalHead::Const {
                name: self.expect_ident()?,
                ty: self.reference_local_annotation()?,
            }
        } else {
            return Ok(None);
        };
        self.expect_symbol('=')?;
        Ok(Some(head))
    }

    fn reference_local_annotation(&mut self) -> Result<Option<AstTypeRef>, String> {
        if !self.peek_symbol(':') {
            return Ok(None);
        }
        self.expect_symbol(':')?;
        Ok(Some(self.parse_reference_type_ref()?))
    }
}
