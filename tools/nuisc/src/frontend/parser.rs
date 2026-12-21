use nuis_semantics::model::{
    AstAttribute, AstAttributeArg, AstAttributeValue, AstBinaryOp, AstConstItem, AstEnumDef,
    AstEnumVariant, AstEnumVariantKind, AstExpr, AstExternFunction, AstExternInterface,
    AstFunction, AstGenericParam, AstImplDef, AstImplMethod, AstMatchArm, AstMatchPattern,
    AstModule, AstParam, AstStmt, AstStructDef, AstStructField, AstTraitDef, AstTraitMethodSig,
    AstTypeAlias, AstTypeRef, AstVisibility, AstWherePredicate, TestClockDomain, TestClockPolicy,
};

use super::lexer::{describe_token, Token};

#[path = "parser_arithmetic_op.rs"]
mod arithmetic_op;
#[path = "parser_assignment_op.rs"]
mod assignment_op;
#[path = "parser_comparison_op.rs"]
mod comparison_op;
#[path = "parser_name_suffix.rs"]
mod name_suffix;
#[cfg(nuis_token_hex_native)]
#[path = "parser_attribute_arguments.rs"]
mod parser_attribute_arguments;
#[cfg(test)]
#[path = "parser_attribute_arguments_tests.rs"]
mod parser_attribute_arguments_tests;
#[path = "parser_attributes.rs"]
mod parser_attributes;
#[path = "parser_blocks.rs"]
mod parser_blocks;
#[cfg(nuis_token_hex_native)]
#[path = "parser_blocks_native.rs"]
mod parser_blocks_native;
#[cfg(test)]
#[path = "parser_blocks_tests.rs"]
mod parser_blocks_tests;
#[cfg(test)]
#[path = "parser_condition_arguments_tests.rs"]
mod parser_condition_arguments_tests;
#[cfg(nuis_token_hex_native)]
#[path = "parser_declaration_fields.rs"]
mod parser_declaration_fields;
#[cfg(test)]
#[path = "parser_declaration_fields_tests.rs"]
mod parser_declaration_fields_tests;
#[path = "parser_destructure.rs"]
mod parser_destructure;
#[cfg(nuis_token_hex_native)]
#[path = "parser_destructure_native.rs"]
mod parser_destructure_native;
#[cfg(test)]
#[path = "parser_destructure_tests.rs"]
mod parser_destructure_tests;
#[cfg(nuis_token_hex_native)]
#[path = "parser_enum_variants.rs"]
mod parser_enum_variants;
#[cfg(test)]
#[path = "parser_enum_variants_tests.rs"]
mod parser_enum_variants_tests;
#[cfg(test)]
#[path = "parser_expression_limits.rs"]
mod parser_expression_limits;
#[path = "parser_exprs.rs"]
mod parser_exprs;
#[path = "parser_externs.rs"]
mod parser_externs;
#[cfg(any(nuis_token_hex_native, test))]
#[path = "parser_infix.rs"]
mod parser_infix;
#[cfg(any(nuis_token_hex_native, test))]
#[path = "parser_infix_stack.rs"]
mod parser_infix_stack;
#[path = "parser_items.rs"]
mod parser_items;
#[cfg(nuis_token_hex_native)]
#[path = "parser_literal_fields.rs"]
mod parser_literal_fields;
#[cfg(test)]
#[path = "parser_literal_fields_tests.rs"]
mod parser_literal_fields_tests;
#[path = "parser_local_heads.rs"]
mod parser_local_heads;
#[cfg(nuis_token_hex_native)]
#[path = "parser_local_heads_native.rs"]
mod parser_local_heads_native;
#[cfg(test)]
#[path = "parser_local_heads_tests.rs"]
mod parser_local_heads_tests;
#[path = "parser_logical_op.rs"]
mod parser_logical_op;
#[cfg(nuis_token_hex_native)]
#[path = "parser_match_arms.rs"]
mod parser_match_arms;
#[cfg(test)]
#[path = "parser_match_arms_tests.rs"]
mod parser_match_arms_tests;
#[cfg(nuis_token_hex_native)]
#[path = "parser_match_pattern_native.rs"]
mod parser_match_pattern_native;
#[path = "parser_match_patterns.rs"]
mod parser_match_patterns;
#[cfg(test)]
#[path = "parser_match_patterns_tests.rs"]
mod parser_match_patterns_tests;
#[cfg(nuis_token_hex_native)]
#[path = "parser_postfix.rs"]
mod parser_postfix;
#[cfg(test)]
#[path = "parser_postfix_tests.rs"]
mod parser_postfix_tests;
#[cfg(nuis_token_hex_native)]
#[path = "parser_signature_lists.rs"]
mod parser_signature_lists;
#[cfg(test)]
#[path = "parser_signature_lists_tests.rs"]
mod parser_signature_lists_tests;
#[path = "parser_statements.rs"]
mod parser_statements;
#[path = "parser_test_metadata.rs"]
mod parser_test_metadata;
#[path = "parser_tokens.rs"]
mod parser_tokens;
#[cfg(nuis_token_hex_native)]
#[path = "parser_type_lists.rs"]
mod parser_type_lists;
#[cfg(test)]
#[path = "parser_type_lists_tests.rs"]
mod parser_type_lists_tests;
#[cfg(nuis_token_hex_native)]
#[path = "parser_type_reference.rs"]
mod parser_type_reference;
#[cfg(test)]
#[path = "parser_type_reference_tests.rs"]
mod parser_type_reference_tests;
#[path = "parser_types.rs"]
mod parser_types;
#[path = "parser_unary_op.rs"]
mod unary_op;

pub struct Parser {
    tokens: Vec<Token>,
    cursor: usize,
    allow_struct_literals: bool,
    expression_depth: usize,
    #[cfg(all(nuis_token_hex_native, test))]
    reference_blocks: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AssignmentOp {
    Assign,
    AddAssign,
    SubAssign,
    MulAssign,
    DivAssign,
    RemAssign,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            cursor: 0,
            allow_struct_literals: true,
            expression_depth: 0,
            #[cfg(all(nuis_token_hex_native, test))]
            reference_blocks: false,
        }
    }

    pub fn parse_module(&mut self) -> Result<AstModule, String> {
        let module = self.parse_module_item()?;
        self.expect_eof()?;
        Ok(module)
    }

    pub(super) fn parse_modules(&mut self) -> Result<Vec<AstModule>, String> {
        let mut modules = Vec::new();
        while self.cursor < self.tokens.len() {
            modules.push(self.parse_module_item()?);
        }
        Ok(modules)
    }

    fn parse_module_item(&mut self) -> Result<AstModule, String> {
        let mut attributes = self.consume_module_leading_doc_comments()?;
        let mut uses = Vec::new();
        let mut externs = Vec::new();
        let mut extern_interfaces = Vec::new();
        while self.peek_word("use") {
            uses.push(self.parse_use_decl()?);
        }
        attributes.extend(self.consume_module_leading_doc_comments()?);
        while self.peek_item_keyword_after_attributes("extern") {
            let (visibility, attributes) = self.parse_visibility_and_attribute_list()?;
            if !attributes.is_empty() {
                return Err(
                    "module-level extern declarations currently only support `pub` before `extern`"
                        .to_owned(),
                );
            }
            let abi = self.parse_extern_abi()?;
            if self.peek_word("interface") {
                extern_interfaces.push(self.parse_extern_interface(visibility, abi)?);
            } else {
                externs.push(self.parse_extern_function_with_abi(visibility, abi, None)?);
            }
        }
        attributes.extend(self.consume_module_leading_doc_comments()?);
        self.expect_word("mod")?;
        let domain = self.expect_ident()?;
        let unit = self.expect_ident()?;
        self.expect_symbol('{')?;

        let mut structs = Vec::new();
        let mut enums = Vec::new();
        let mut traits = Vec::new();
        let mut impls = Vec::new();
        let mut consts = Vec::new();
        let mut type_aliases = Vec::new();
        let mut functions = Vec::new();
        while !self.peek_symbol('}') {
            if self.peek_word("mod") {
                return Err(
                    "nested mod definitions are not allowed in module bodies; define nested modules at top-level for now".to_owned(),
                );
            }
            if self.peek_item_keyword_after_attributes("extern") {
                let (visibility, attributes) = self.parse_visibility_and_attribute_list()?;
                if !attributes.is_empty() {
                    return Err(
                        "module-level extern declarations currently only support `pub` before `extern`"
                            .to_owned(),
                    );
                }
                let abi = self.parse_extern_abi()?;
                if self.peek_word("interface") {
                    extern_interfaces.push(self.parse_extern_interface(visibility, abi)?);
                } else {
                    externs.push(self.parse_extern_function_with_abi(visibility, abi, None)?);
                }
            } else if self.peek_item_keyword_after_attributes("struct") {
                structs.push(self.parse_struct_def()?);
            } else if self.peek_item_keyword_after_attributes("enum") {
                enums.push(self.parse_enum_def()?);
            } else if self.peek_item_keyword_after_attributes("trait") {
                traits.push(self.parse_trait_def()?);
            } else if self.peek_item_keyword_after_attributes("impl") {
                impls.push(self.parse_impl_def()?);
            } else if self.peek_item_keyword_after_attributes("const") {
                consts.push(self.parse_const_item()?);
            } else if self.peek_item_keyword_after_attributes("type") {
                type_aliases.push(self.parse_type_alias_item()?);
            } else {
                functions.push(self.parse_function()?);
            }
        }

        self.expect_symbol('}')?;

        Ok(AstModule {
            attributes,
            uses,
            domain,
            unit,
            externs,
            extern_interfaces,
            consts,
            type_aliases,
            structs,
            enums,
            traits,
            impls,
            functions,
        })
    }

    fn parse_use_decl(&mut self) -> Result<nuis_semantics::model::AstUse, String> {
        self.expect_word("use")?;
        let domain = self.expect_ident()?;
        let unit = self.expect_ident()?;
        self.expect_symbol(';')?;
        Ok(nuis_semantics::model::AstUse { domain, unit })
    }
}
