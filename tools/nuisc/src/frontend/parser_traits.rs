use super::*;

pub(super) const PUBLIC_METHOD: &str =
    "trait methods do not support independent `pub` visibility in the current frontend";

impl Parser {
    pub(super) fn parse_trait_def(&mut self) -> Result<AstTraitDef, String> {
        let (visibility, attributes) = self.parse_visibility_and_attribute_list()?;
        #[cfg(not(nuis_token_hex_native))]
        let (name, methods) = self.parse_reference_trait_declaration(&attributes)?;
        #[cfg(nuis_token_hex_native)]
        let (name, methods) = self.parse_native_trait_declaration(&attributes)?;
        Ok(AstTraitDef {
            visibility,
            attributes,
            name,
            methods,
        })
    }

    #[cfg(any(not(nuis_token_hex_native), test))]
    pub(super) fn parse_reference_trait_declaration(
        &mut self,
        attributes: &[AstAttribute],
    ) -> Result<(String, Vec<AstTraitMethodSig>), String> {
        self.expect_word("trait")?;
        let name = self.expect_ident()?;
        self.ensure_doc_only_attributes("trait", attributes)?;
        self.expect_symbol('{')?;
        let mut methods = Vec::new();
        while !self.peek_symbol('}') {
            methods.push(self.parse_reference_trait_method_sig()?);
        }
        self.expect_symbol('}')?;
        Ok((name, methods))
    }

    #[cfg(any(not(nuis_token_hex_native), test))]
    fn parse_reference_trait_method_sig(&mut self) -> Result<AstTraitMethodSig, String> {
        let (visibility, attributes) = self.parse_visibility_and_attribute_list()?;
        if visibility != AstVisibility::Private {
            return Err(PUBLIC_METHOD.into());
        }
        self.ensure_doc_only_attributes("trait method", &attributes)?;
        self.expect_word("fn")?;
        let name = self.expect_ident()?;
        self.expect_symbol('(')?;
        let params = self.parse_reference_param_list(')')?;
        self.expect_symbol(')')?;
        let return_type = if self.peek_arrow() {
            self.expect_arrow()?;
            Some(self.parse_reference_type_ref()?)
        } else {
            None
        };
        let default_body = if self.peek_symbol('{') {
            Some(self.parse_block_with_tail_expr()?)
        } else {
            self.expect_symbol(';')?;
            None
        };
        Ok(AstTraitMethodSig {
            attributes,
            name,
            params,
            return_type,
            default_body,
        })
    }
}
