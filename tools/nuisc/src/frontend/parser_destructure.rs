use super::*;
use nuis_semantics::model::{AstDestructureBinding, AstDestructureField};

pub(super) fn nested_binding(
    type_ref: Option<AstTypeRef>,
    fields: Vec<AstDestructureField>,
) -> Result<AstDestructureBinding, String> {
    if fields.is_empty() {
        return Err("nested destructuring let pattern requires at least one field".to_owned());
    }
    Ok(AstDestructureBinding::Nested { type_ref, fields })
}

pub(super) fn invalid_binding(actual: Option<Token>) -> String {
    let found = actual
        .as_ref()
        .map(describe_token)
        .unwrap_or_else(|| "end of input".to_owned());
    format!("expected identifier, `_`, or nested destructuring pattern, found {found}")
}

pub(super) fn duplicate_field(field: &str) -> String {
    format!("duplicate field `{field}` in destructuring let pattern")
}

pub(super) fn duplicate_binding(name: &str) -> String {
    format!("duplicate binding `{name}` in destructuring let pattern")
}

// Candidate tests must re-enter the independent seed readers at every depth.
#[cfg(any(not(nuis_token_hex_native), test))]
impl Parser {
    pub(super) fn starts_destructure_let(&self) -> bool {
        matches!(self.tokens.get(self.cursor), Some(Token::Symbol('{')))
            || matches!(self.tokens.get(self.cursor), Some(Token::Word(_)))
                && (matches!(self.tokens.get(self.cursor + 1), Some(Token::Symbol('{')))
                    || matches!(self.tokens.get(self.cursor + 1), Some(Token::Symbol('<'))))
    }

    #[cfg(all(test, not(nuis_token_hex_native)))]
    pub(super) fn parse_destructure_fields(&mut self) -> Result<Vec<AstDestructureField>, String> {
        self.parse_reference_destructure_fields()
    }

    pub(super) fn parse_reference_destructure_fields(
        &mut self,
    ) -> Result<Vec<AstDestructureField>, String> {
        self.expect_symbol('{')?;
        let mut fields = Vec::new();
        while !self.peek_symbol('}') {
            let field = self.expect_ident()?;
            if fields
                .iter()
                .any(|existing: &AstDestructureField| existing.field == field)
            {
                return Err(duplicate_field(&field));
            }
            let binding = if self.peek_symbol(':') {
                self.expect_symbol(':')?;
                self.parse_reference_destructure_binding()?
            } else {
                AstDestructureBinding::Bind(field.clone())
            };
            let mut bindings = Vec::new();
            collect_destructure_bindings(&binding, &mut bindings);
            for binding_name in bindings {
                if fields
                    .iter()
                    .any(|existing: &AstDestructureField| field_binds_name(existing, &binding_name))
                {
                    return Err(duplicate_binding(&binding_name));
                }
            }
            fields.push(AstDestructureField { field, binding });
            if !self.peek_symbol(',') {
                break;
            }
            self.expect_symbol(',')?;
        }
        self.expect_symbol('}')?;
        Ok(fields)
    }

    fn parse_reference_destructure_binding(&mut self) -> Result<AstDestructureBinding, String> {
        if matches!(self.tokens.get(self.cursor), Some(Token::Word(word)) if word == "_") {
            self.cursor += 1;
            return Ok(AstDestructureBinding::Ignore);
        }
        if self.peek_symbol('{') {
            return nested_binding(None, self.parse_reference_destructure_fields()?);
        }
        if self.starts_destructure_let() {
            let type_ref = self.parse_reference_type_ref()?;
            return nested_binding(Some(type_ref), self.parse_reference_destructure_fields()?);
        }
        match self.next() {
            Some(Token::Word(actual)) if actual != "true" && actual != "false" => {
                Ok(AstDestructureBinding::Bind(actual))
            }
            actual => Err(invalid_binding(actual)),
        }
    }
}

#[cfg(any(not(nuis_token_hex_native), test))]
fn collect_destructure_bindings(binding: &AstDestructureBinding, bindings: &mut Vec<String>) {
    match binding {
        AstDestructureBinding::Bind(name) => bindings.push(name.clone()),
        AstDestructureBinding::Ignore => {}
        AstDestructureBinding::Nested { fields, .. } => {
            for field in fields {
                collect_destructure_bindings(&field.binding, bindings);
            }
        }
    }
}

#[cfg(any(not(nuis_token_hex_native), test))]
fn field_binds_name(field: &AstDestructureField, binding_name: &str) -> bool {
    let mut bindings = Vec::new();
    collect_destructure_bindings(&field.binding, &mut bindings);
    bindings
        .into_iter()
        .any(|existing| existing == binding_name)
}
