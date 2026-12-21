use nuis_semantics::model::{
    AstAttribute, AstAttributeValue, NirAnnotation, NirAttributeArg, NirAttributeValue, NirExpr,
    NirStructDef, NirTypeRef, NirVisibility,
};

#[derive(Clone)]
pub(crate) struct ModuleConstValue {
    pub(crate) visibility: NirVisibility,
    pub(crate) ty: NirTypeRef,
    pub(crate) value: NirExpr,
    pub(crate) is_shader_literal: bool,
}

impl ModuleConstValue {
    pub(crate) fn shader_literal(&self) -> Option<i64> {
        match self.value {
            NirExpr::Int(value) if self.is_shader_literal => Some(value),
            _ => None,
        }
    }
}

pub(crate) fn lower_ast_attributes(attributes: &[AstAttribute]) -> Vec<NirAnnotation> {
    attributes
        .iter()
        .map(|attribute| NirAnnotation {
            name: attribute.name.clone(),
            args: attribute
                .args
                .iter()
                .map(|arg| NirAttributeArg {
                    name: arg.name.clone(),
                    value: match &arg.value {
                        AstAttributeValue::Bool(value) => NirAttributeValue::Bool(*value),
                        AstAttributeValue::Int(value) => NirAttributeValue::Int(*value),
                        AstAttributeValue::String(value) => {
                            NirAttributeValue::String(value.clone())
                        }
                        AstAttributeValue::Ident(value) => NirAttributeValue::Ident(value.clone()),
                    },
                })
                .collect(),
        })
        .collect()
}

pub(super) fn hide_private_fields(view: &mut NirStructDef) {
    let total = view.fields.len();
    view.fields
        .retain(|field| field.visibility == NirVisibility::Public);
    let hidden_private_fields = total - view.fields.len();
    if hidden_private_fields > 0 {
        view.annotations.push(NirAnnotation {
            name: "visibility_hidden_fields".to_owned(),
            args: vec![NirAttributeArg {
                name: None,
                value: NirAttributeValue::Int(hidden_private_fields as i64),
            }],
        });
    }
}

pub(crate) fn hidden_private_field_count(definition: &NirStructDef) -> usize {
    definition
        .annotations
        .iter()
        .find(|annotation| annotation.name == "visibility_hidden_fields")
        .and_then(|annotation| annotation.args.first())
        .and_then(|arg| match arg.value {
            NirAttributeValue::Int(value) if value > 0 => Some(value as usize),
            _ => None,
        })
        .unwrap_or(0)
}
