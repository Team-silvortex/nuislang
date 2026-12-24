#[cfg(any(not(nuis_token_hex_native), test))]
use super::Parser;
use super::{AstGenericParam, AstWherePredicate};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i64)]
pub(super) enum NominalKind {
    Struct = 1,
    Enum = 2,
}

impl NominalKind {
    pub(super) fn keyword(self) -> &'static str {
        match self {
            Self::Struct => "struct",
            Self::Enum => "enum",
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct NominalHead {
    pub(super) name: String,
    pub(super) generic_params: Vec<AstGenericParam>,
    pub(super) where_bounds: Vec<AstWherePredicate>,
}

#[cfg(any(not(nuis_token_hex_native), test))]
impl Parser {
    #[cfg(not(nuis_token_hex_native))]
    pub(super) fn parse_nominal_head(&mut self, kind: NominalKind) -> Result<NominalHead, String> {
        self.parse_reference_nominal_head(kind)
    }

    pub(super) fn parse_reference_nominal_head(
        &mut self,
        kind: NominalKind,
    ) -> Result<NominalHead, String> {
        self.expect_word(kind.keyword())?;
        let name = self.expect_ident()?;
        let generic_params = if self.peek_symbol('<') {
            self.parse_reference_generic_param_decl_list()?
        } else {
            Vec::new()
        };
        let where_bounds = self.parse_reference_where_predicate_list()?;
        // The body owns a valid brace. On error consume exactly its offending token.
        if !self.peek_symbol('{') {
            self.expect_symbol('{')?;
        }
        Ok(NominalHead {
            name,
            generic_params,
            where_bounds,
        })
    }
}
