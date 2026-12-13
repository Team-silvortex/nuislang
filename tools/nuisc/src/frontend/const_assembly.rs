use std::collections::BTreeMap;

use nuis_semantics::model::{
    AstExpr, AstModule, AstTypeAlias, NirConstItem, NirStructDef, NirTypeRef,
};

use super::{
    ast_const_type_env, build_visible_type_alias_map, lower_module_const_items, FunctionSignature,
    ModuleConstValue, NirVisibility,
};

pub(super) type HelperConstMaps = BTreeMap<String, BTreeMap<String, ModuleConstValue>>;

// Slot arguments use the same lookup as ordinary reads, without evaluating an expression.
pub(super) fn qualified_shader_literal(
    expr: &AstExpr,
    bindings: &BTreeMap<String, NirTypeRef>,
    constants: &BTreeMap<String, ModuleConstValue>,
) -> Option<i64> {
    let AstExpr::FieldAccess { base, field } = expr else {
        return None;
    };
    let AstExpr::Var(unit) = base.as_ref() else {
        return None;
    };
    if bindings.contains_key(unit) || constants.contains_key(unit) {
        return None;
    }
    constants.get(&format!("{unit}.{field}"))?.shader_literal()
}

pub(super) struct ConstAssembly {
    pub(super) lowered_consts: Vec<NirConstItem>,
    pub(super) helper_const_maps: HelperConstMaps,
    pub(super) module_const_values: BTreeMap<String, ModuleConstValue>,
    pub(super) module_const_env: BTreeMap<String, nuis_semantics::model::AstTypeRef>,
}

pub(super) fn assemble_module_consts(
    module: &AstModule,
    local_cpu_helpers: &[&AstModule],
    local_modules: &[AstModule],
    visible_type_aliases: &BTreeMap<String, AstTypeAlias>,
    signatures: &BTreeMap<String, FunctionSignature>,
    struct_table: &BTreeMap<String, NirStructDef>,
) -> Result<ConstAssembly, String> {
    let mut helper_const_maps = BTreeMap::<String, BTreeMap<String, ModuleConstValue>>::new();
    let mut visible_helper_consts = BTreeMap::<String, ModuleConstValue>::new();
    for helper in local_cpu_helpers {
        let helper_aliases = build_visible_type_alias_map(helper, &[])?;
        let (_, helper_consts) = lower_module_const_items(
            helper,
            &BTreeMap::new(),
            &helper_aliases,
            signatures,
            struct_table,
        )?;
        for (name, constant) in &helper_consts {
            if matches!(constant.visibility, NirVisibility::Public) {
                // Inline constants must belong to this shader, never a transitive helper.
                let mut imported = constant.clone();
                imported.is_shader_literal = false;
                visible_helper_consts.insert(format!("{}.{}", helper.unit, name), imported.clone());
                visible_helper_consts
                    .entry(name.clone())
                    .or_insert(imported);
            }
        }
        helper_const_maps.insert(helper.unit.clone(), helper_consts);
    }
    // Sharing constants does not make shader code a host execution surface.
    if super::is_host_execution_domain(&module.domain) {
        for shader in local_modules.iter().filter(|candidate| {
            candidate.domain == "shader"
                && module
                    .uses
                    .iter()
                    .any(|item| item.domain == candidate.domain && item.unit == candidate.unit)
        }) {
            for (name, value) in crate::shader_source::shader_literals(shader)? {
                let key = format!("{}.{}", shader.unit, name);
                let constant = ModuleConstValue {
                    visibility: NirVisibility::Public,
                    ty: super::i64_type(),
                    value: nuis_semantics::model::NirExpr::Int(value),
                    is_shader_literal: true,
                };
                if visible_helper_consts
                    .insert(key.clone(), constant)
                    .is_some()
                {
                    return Err(format!("ambiguous imported constant `{key}`"));
                }
            }
        }
    }
    let (lowered_consts, module_local_consts) = lower_module_const_items(
        module,
        &visible_helper_consts,
        visible_type_aliases,
        signatures,
        struct_table,
    )?;
    let mut module_const_values = visible_helper_consts.clone();
    module_const_values.extend(module_local_consts);
    let module_const_env = ast_const_type_env(&module_const_values);

    Ok(ConstAssembly {
        lowered_consts,
        helper_const_maps,
        module_const_values,
        module_const_env,
    })
}
