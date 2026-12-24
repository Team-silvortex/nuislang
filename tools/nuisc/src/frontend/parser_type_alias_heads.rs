#[cfg(any(not(nuis_token_hex_native), test))]
use super::{AstAttribute, Parser};
use super::{AstGenericParam, AstTypeRef, AstWherePredicate};

pub(super) const CONTEXT: &str = "top-level type alias";

#[derive(Debug, PartialEq, Eq)]
pub(super) struct TypeAliasHead {
    pub(super) name: String,
    pub(super) generic_params: Vec<AstGenericParam>,
    pub(super) where_bounds: Vec<AstWherePredicate>,
    pub(super) target: AstTypeRef,
}

#[cfg(any(not(nuis_token_hex_native), test))]
impl Parser {
    #[cfg(not(nuis_token_hex_native))]
    pub(super) fn parse_type_alias_head(
        &mut self,
        attributes: &[AstAttribute],
    ) -> Result<TypeAliasHead, String> {
        self.parse_reference_type_alias_head(attributes)
    }

    pub(super) fn parse_reference_type_alias_head(
        &mut self,
        attributes: &[AstAttribute],
    ) -> Result<TypeAliasHead, String> {
        self.expect_word("type")?;
        let name = self.expect_ident()?;
        self.ensure_doc_only_attributes(CONTEXT, attributes)?;
        let generic_params = if self.peek_symbol('<') {
            self.parse_reference_generic_param_decl_list()?
        } else {
            Vec::new()
        };
        let where_bounds = self.parse_reference_where_predicate_list()?;
        self.expect_symbol('=')?;
        let target = self.parse_reference_type_ref()?;
        self.expect_symbol(';')?;
        Ok(TypeAliasHead {
            name,
            generic_params,
            where_bounds,
            target,
        })
    }
}
