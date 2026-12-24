use nuis_semantics::model::{
    AstAttribute, AstAttributeArg, AstAttributeValue, AstBinaryOp, AstConstItem, AstEnumDef,
    AstEnumVariant, AstEnumVariantKind, AstExpr, AstExternFunction, AstExternInterface,
    AstFunction, AstGenericParam, AstImplDef, AstImplMethod, AstMatchArm, AstMatchPattern,
    AstModule, AstParam, AstStmt, AstStructDef, AstStructField, AstTraitDef, AstTraitMethodSig,
    AstTypeAlias, AstTypeRef, AstUse, AstVisibility, AstWherePredicate, TestClockDomain,
    TestClockPolicy,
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
#[path = "parser_assignment_statements_native.rs"]
mod parser_assignment_statements_native;
#[cfg(test)]
#[path = "parser_assignment_statements_tests.rs"]
mod parser_assignment_statements_tests;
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
#[path = "parser_control_native.rs"]
mod parser_control_native;
#[cfg(test)]
#[path = "parser_control_tests.rs"]
mod parser_control_tests;
#[cfg(nuis_token_hex_native)]
#[path = "parser_control_value_native.rs"]
mod parser_control_value_native;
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
#[path = "parser_function_heads.rs"]
mod parser_function_heads;
#[cfg(nuis_token_hex_native)]
#[path = "parser_function_heads_native.rs"]
mod parser_function_heads_native;
#[cfg(test)]
#[path = "parser_function_heads_tests.rs"]
mod parser_function_heads_tests;
#[cfg(any(nuis_token_hex_native, test))]
#[path = "parser_infix.rs"]
mod parser_infix;
#[cfg(any(nuis_token_hex_native, test))]
#[path = "parser_infix_stack.rs"]
mod parser_infix_stack;
#[path = "parser_items.rs"]
mod parser_items;
#[cfg(nuis_token_hex_native)]
#[path = "parser_link_statements_native.rs"]
mod parser_link_statements_native;
#[cfg(test)]
#[path = "parser_link_statements_tests.rs"]
mod parser_link_statements_tests;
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
#[path = "parser_module_headers_native.rs"]
mod parser_module_headers_native;
#[cfg(test)]
#[path = "parser_module_headers_tests.rs"]
mod parser_module_headers_tests;
#[cfg(nuis_token_hex_native)]
#[path = "parser_module_items_native.rs"]
mod parser_module_items_native;
#[cfg(test)]
#[path = "parser_module_items_tests.rs"]
mod parser_module_items_tests;
#[path = "parser_nominal_heads.rs"]
mod parser_nominal_heads;
#[cfg(nuis_token_hex_native)]
#[path = "parser_nominal_heads_native.rs"]
mod parser_nominal_heads_native;
#[cfg(test)]
#[path = "parser_nominal_heads_tests.rs"]
mod parser_nominal_heads_tests;
#[cfg(nuis_token_hex_native)]
#[path = "parser_postfix.rs"]
mod parser_postfix;
#[cfg(test)]
#[path = "parser_postfix_tests.rs"]
mod parser_postfix_tests;
#[cfg(nuis_token_hex_native)]
#[path = "parser_primary_native.rs"]
mod parser_primary_native;
#[cfg(test)]
#[path = "parser_primary_tests.rs"]
mod parser_primary_tests;
#[cfg(nuis_token_hex_native)]
#[path = "parser_signature_lists.rs"]
mod parser_signature_lists;
#[cfg(test)]
#[path = "parser_signature_lists_tests.rs"]
mod parser_signature_lists_tests;
#[cfg(nuis_token_hex_native)]
#[path = "parser_simple_statements_native.rs"]
mod parser_simple_statements_native;
#[cfg(test)]
#[path = "parser_simple_statements_tests.rs"]
mod parser_simple_statements_tests;
#[cfg(nuis_token_hex_native)]
#[path = "parser_statement_entry_native.rs"]
mod parser_statement_entry_native;
#[cfg(test)]
#[path = "parser_statement_entry_tests.rs"]
mod parser_statement_entry_tests;
#[path = "parser_statements.rs"]
mod parser_statements;
#[path = "parser_test_metadata.rs"]
mod parser_test_metadata;
#[path = "parser_tokens.rs"]
mod parser_tokens;
#[path = "parser_traits.rs"]
mod parser_traits;
#[cfg(nuis_token_hex_native)]
#[path = "parser_traits_native.rs"]
mod parser_traits_native;
#[cfg(test)]
#[path = "parser_traits_tests.rs"]
mod parser_traits_tests;
#[path = "parser_type_alias_heads.rs"]
mod parser_type_alias_heads;
#[cfg(nuis_token_hex_native)]
#[path = "parser_type_alias_heads_native.rs"]
mod parser_type_alias_heads_native;
#[cfg(test)]
#[path = "parser_type_alias_heads_tests.rs"]
mod parser_type_alias_heads_tests;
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

struct ModuleHeader {
    attributes: Vec<AstAttribute>,
    uses: Vec<AstUse>,
    externs: Vec<AstExternFunction>,
    extern_interfaces: Vec<AstExternInterface>,
    domain: String,
    unit: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i64)]
enum ModuleSite {
    Preamble = 0,
    Body = 1,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ModuleMember {
    End,
    NestedModule,
    Extern,
    Struct,
    Enum,
    Trait,
    Impl,
    Const,
    Type,
    Function,
}

pub struct Parser {
    tokens: Vec<Token>,
    cursor: usize,
    allow_struct_literals: bool,
    expression_depth: usize,
    #[cfg(all(nuis_token_hex_native, test))]
    reference_blocks: bool,
    // Keep nested statement decisions on the same oracle during differential tests.
    #[cfg(all(nuis_token_hex_native, test))]
    reference_control: bool,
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
            #[cfg(all(nuis_token_hex_native, test))]
            reference_control: false,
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

    #[cfg(not(nuis_token_hex_native))]
    fn parse_module_header(&mut self) -> Result<ModuleHeader, String> {
        self.parse_reference_module_header()
    }

    #[cfg(any(not(nuis_token_hex_native), test))]
    fn parse_reference_module_header(&mut self) -> Result<ModuleHeader, String> {
        let mut attributes = self.consume_module_leading_doc_comments()?;
        let mut uses = Vec::new();
        let mut externs = Vec::new();
        let mut extern_interfaces = Vec::new();
        while self.peek_word("use") {
            uses.push(self.parse_use_decl()?);
        }
        attributes.extend(self.consume_module_leading_doc_comments()?);
        while self.module_member(ModuleSite::Preamble)? == ModuleMember::Extern {
            self.parse_module_extern(&mut externs, &mut extern_interfaces)?;
        }
        attributes.extend(self.consume_module_leading_doc_comments()?);
        self.expect_word("mod")?;
        let domain = self.expect_ident()?;
        let unit = self.expect_ident()?;
        self.expect_symbol('{')?;
        Ok(ModuleHeader {
            attributes,
            uses,
            externs,
            extern_interfaces,
            domain,
            unit,
        })
    }

    fn parse_module_item(&mut self) -> Result<AstModule, String> {
        let ModuleHeader {
            attributes,
            uses,
            mut externs,
            mut extern_interfaces,
            domain,
            unit,
        } = self.parse_module_header()?;
        let mut structs = Vec::new();
        let mut enums = Vec::new();
        let mut traits = Vec::new();
        let mut impls = Vec::new();
        let mut consts = Vec::new();
        let mut type_aliases = Vec::new();
        let mut functions = Vec::new();
        loop {
            match self.module_member(ModuleSite::Body)? {
                ModuleMember::End => break,
                ModuleMember::NestedModule => return Err(
                    "nested mod definitions are not allowed in module bodies; define nested modules at top-level for now".to_owned(),
                ),
                ModuleMember::Extern => self.parse_module_extern(&mut externs, &mut extern_interfaces)?,
                ModuleMember::Struct => structs.push(self.parse_struct_def()?),
                ModuleMember::Enum => enums.push(self.parse_enum_def()?),
                ModuleMember::Trait => traits.push(self.parse_trait_def()?),
                ModuleMember::Impl => impls.push(self.parse_impl_def()?),
                ModuleMember::Const => consts.push(self.parse_const_item()?),
                ModuleMember::Type => type_aliases.push(self.parse_type_alias_item()?),
                ModuleMember::Function => functions.push(self.parse_function()?),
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

    #[cfg(not(nuis_token_hex_native))]
    fn module_member(&self, site: ModuleSite) -> Result<ModuleMember, String> {
        Ok(self.reference_module_member(site))
    }

    #[cfg(any(not(nuis_token_hex_native), test))]
    fn reference_module_member(&self, site: ModuleSite) -> ModuleMember {
        use ModuleMember::*;
        if site == ModuleSite::Body {
            if self.peek_symbol('}') {
                return End;
            }
            if self.peek_word("mod") {
                return NestedModule;
            }
        }
        if self.peek_item_keyword_after_attributes("extern") {
            return Extern;
        }
        if site == ModuleSite::Preamble {
            return End;
        }
        for (keyword, member) in [
            ("struct", Struct),
            ("enum", Enum),
            ("trait", Trait),
            ("impl", Impl),
            ("const", Const),
            ("type", Type),
        ] {
            if self.peek_item_keyword_after_attributes(keyword) {
                return member;
            }
        }
        Function
    }

    #[cfg(any(not(nuis_token_hex_native), test))]
    fn parse_use_decl(&mut self) -> Result<AstUse, String> {
        self.expect_word("use")?;
        let domain = self.expect_ident()?;
        let unit = self.expect_ident()?;
        self.expect_symbol(';')?;
        Ok(AstUse { domain, unit })
    }
}
