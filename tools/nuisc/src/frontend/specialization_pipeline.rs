use std::collections::{BTreeMap, BTreeSet};

use nuis_semantics::model::{
    AstFunction, AstImplDef, AstModule, AstStructDef, AstTypeAlias, AstTypeRef, NirFunction,
    NirStructDef,
};

use super::generic_rewrite::{GenericInstance, SpecializationCache};
use super::higher_order::{
    is_callable_type_with_aliases, rewrite_higher_order_calls_in_function,
    HigherOrderFunctionRewriteInput,
};
use super::stmt_lowering::{lower_stmt_sequence_with_async, StmtSequenceLoweringInput};
use super::{
    build_default_impl_method, build_default_impl_method_function,
    build_function_return_type_table, build_impl_method_function, build_module_struct_table,
    build_visible_struct_defs, build_visible_type_alias_map, impl_method_lookup_key,
    impl_method_symbol_name, infer_missing_function_return_type, is_public_visibility,
    lower_function, lower_param_with_aliases, lower_type_ref_with_aliases, lower_visibility,
    rewrite_generic_calls_in_function, FunctionSignature, GenericFunctionRewriteInput,
    GenericImplMethodTemplate, ModuleConstValue,
};
use nuis_semantics::model::{
    NirImplDef, NirImplMethod, NirTraitDef, NirTraitMethodSig, NirTypeRef,
};

pub(super) struct LoweredFunctionsInput<'a> {
    pub(super) module: &'a AstModule,
    pub(super) local_cpu_helpers: &'a [&'a AstModule],
    pub(super) visible_type_aliases: &'a BTreeMap<String, AstTypeAlias>,
    pub(super) module_const_values: &'a BTreeMap<String, ModuleConstValue>,
    pub(super) module_const_env: &'a BTreeMap<String, AstTypeRef>,
    pub(super) helper_const_maps: &'a BTreeMap<String, BTreeMap<String, ModuleConstValue>>,
    pub(super) signatures: &'a mut BTreeMap<String, FunctionSignature>,
    pub(super) struct_table: &'a BTreeMap<String, NirStructDef>,
    pub(super) module_struct_table: &'a BTreeMap<String, AstStructDef>,
    pub(super) impl_lookup: &'a BTreeMap<(String, String), AstImplDef>,
    pub(super) generic_templates: &'a BTreeMap<String, AstFunction>,
    pub(super) concrete_module_functions: &'a [AstFunction],
}

pub(super) struct LoweredFunctionsOutput {
    pub(super) functions: Vec<NirFunction>,
    pub(super) traits: Vec<NirTraitDef>,
    pub(super) impls: Vec<NirImplDef>,
}

pub(super) fn build_lowered_functions_and_impls(
    input: LoweredFunctionsInput<'_>,
) -> Result<LoweredFunctionsOutput, String> {
    let LoweredFunctionsInput {
        module,
        local_cpu_helpers,
        visible_type_aliases,
        module_const_values,
        module_const_env,
        helper_const_maps,
        signatures,
        struct_table,
        module_struct_table,
        impl_lookup,
        generic_templates,
        concrete_module_functions,
    } = input;
    let mut trait_defs = module
        .traits
        .iter()
        .map(|definition| (definition.name.clone(), definition))
        .collect::<BTreeMap<_, _>>();
    for helper in local_cpu_helpers {
        for definition in helper
            .traits
            .iter()
            .filter(|definition| is_public_visibility(definition.visibility))
        {
            trait_defs.insert(definition.name.clone(), definition);
            trait_defs.insert(format!("{}.{}", helper.unit, definition.name), definition);
        }
    }
    let generic_impl_method_templates = module
        .impls
        .iter()
        .filter(|definition| {
            !definition.generic_params.is_empty() || !definition.where_bounds.is_empty()
        })
        .flat_map(|definition| {
            let Some(trait_def) = trait_defs.get(&definition.trait_name) else {
                return Vec::new().into_iter();
            };
            let lowered_for_type =
                lower_type_ref_with_aliases(&definition.for_type, visible_type_aliases).ok();
            let mut impl_methods = definition.methods.clone();
            for trait_method in &trait_def.methods {
                if trait_method.default_body.is_none()
                    || impl_methods
                        .iter()
                        .any(|method| method.name == trait_method.name)
                {
                    continue;
                }
                impl_methods.push(build_default_impl_method(definition, trait_method));
            }
            impl_methods
                .into_iter()
                .filter_map(move |method| {
                    lowered_for_type
                        .as_ref()
                        .map(|lowered_for_type| GenericImplMethodTemplate {
                            trait_name: definition.trait_name.clone(),
                            method_name: method.name.clone(),
                            function: build_impl_method_function(
                                definition,
                                &method,
                                &impl_method_symbol_name(
                                    &definition.trait_name,
                                    lowered_for_type,
                                    &method.name,
                                ),
                            ),
                        })
                })
                .collect::<Vec<_>>()
                .into_iter()
        })
        .collect::<Vec<_>>();
    let higher_order_templates = module
        .functions
        .iter()
        .filter(|function| {
            function.params.iter().any(|param| {
                is_callable_type_with_aliases(&param.ty, visible_type_aliases).unwrap_or(false)
            })
        })
        .map(|function| (function.name.clone(), function.clone()))
        .collect::<BTreeMap<_, _>>();
    let higher_order_function_table = module
        .functions
        .iter()
        .map(|function| (function.name.clone(), function.clone()))
        .collect::<BTreeMap<_, _>>();
    let function_return_types = build_function_return_type_table(
        module,
        concrete_module_functions,
        generic_templates,
        local_cpu_helpers,
        visible_type_aliases,
    )?;
    let mut inferred_function_return_types = function_return_types.clone();
    let mut specialized_functions = Vec::new();
    let mut specialized_signatures = Vec::new();
    let mut specialization_cache = SpecializationCache::new();
    let mut rewritten_module_functions = concrete_module_functions
        .iter()
        .map(|function| {
            rewrite_generic_calls_in_function(GenericFunctionRewriteInput {
                function,
                module_const_env,
                visible_type_aliases,
                generic_templates,
                generic_impl_method_templates: &generic_impl_method_templates,
                higher_order_templates: &higher_order_templates,
                function_table: &higher_order_function_table,
                signatures,
                impl_lookup,
                struct_table: module_struct_table,
                function_return_types: &inferred_function_return_types,
                specialization_cache: &mut specialization_cache,
                specialized_functions: &mut specialized_functions,
                specialized_signatures: &mut specialized_signatures,
            })
        })
        .collect::<Result<Vec<_>, _>>()?;

    let mut changed = true;
    while changed {
        changed = false;
        for function in &mut rewritten_module_functions {
            if function.return_type.is_none() {
                if let Some(inferred_return_type) = infer_missing_function_return_type(
                    function,
                    module_const_env,
                    impl_lookup,
                    module_struct_table,
                    &inferred_function_return_types,
                )? {
                    function.return_type = Some(inferred_return_type.clone());
                    inferred_function_return_types
                        .insert(function.name.clone(), Some(inferred_return_type));
                    changed = true;
                }
            }
            if let Some(return_type) = &function.return_type {
                if let Some(signature) = signatures.get_mut(&function.name) {
                    signature.return_type = Some(lower_type_ref_with_aliases(
                        return_type,
                        visible_type_aliases,
                    )?);
                }
            }
        }
    }
    for (name, signature) in specialized_signatures {
        signatures.insert(name, signature);
    }

    let original_specialized_functions = std::mem::take(&mut specialized_functions);
    let mut postprocessed_specialized_functions = Vec::new();
    let mut postprocessed_specialized_signatures = Vec::new();
    let mut higher_order_specialization_cache = BTreeSet::new();
    for function in original_specialized_functions {
        let mut higher_order_specialized_templates = Vec::new();
        let higher_order_rewritten =
            rewrite_higher_order_calls_in_function(HigherOrderFunctionRewriteInput {
                function: &function,
                templates: &higher_order_templates,
                function_table: &higher_order_function_table,
                module_impls: &[],
                visible_structs: &BTreeMap::new(),
                method_template_lookup: &BTreeMap::new(),
                visible_type_aliases,
                specialized_cache: &mut higher_order_specialization_cache,
                specialized_functions: &mut higher_order_specialized_templates,
            })?;
        let mut extended_generic_templates = generic_templates.clone();
        for template in higher_order_specialized_templates {
            if !template.generic_params.is_empty() {
                extended_generic_templates.insert(template.name.clone(), template);
            }
        }
        let rewritten = rewrite_generic_calls_in_function(GenericFunctionRewriteInput {
            function: &higher_order_rewritten,
            module_const_env: &BTreeMap::new(),
            visible_type_aliases,
            generic_templates: &extended_generic_templates,
            generic_impl_method_templates: &generic_impl_method_templates,
            higher_order_templates: &higher_order_templates,
            function_table: &higher_order_function_table,
            signatures,
            impl_lookup,
            struct_table: module_struct_table,
            function_return_types: &inferred_function_return_types,
            specialization_cache: &mut specialization_cache,
            specialized_functions: &mut postprocessed_specialized_functions,
            specialized_signatures: &mut postprocessed_specialized_signatures,
        })?;
        postprocessed_specialized_functions.push(rewritten);
    }
    specialized_functions = postprocessed_specialized_functions;
    for (name, signature) in postprocessed_specialized_signatures {
        signatures.insert(name, signature);
    }

    for definition in &module.impls {
        if !definition.generic_params.is_empty() || !definition.where_bounds.is_empty() {
            continue;
        }
        let Some(trait_def) = trait_defs.get(&definition.trait_name) else {
            continue;
        };
        let lowered_for_type =
            lower_type_ref_with_aliases(&definition.for_type, visible_type_aliases)?;
        let mut impl_methods = definition.methods.to_vec();
        for trait_method in &trait_def.methods {
            if trait_method.default_body.is_none()
                || impl_methods
                    .iter()
                    .any(|method| method.name == trait_method.name)
            {
                continue;
            }
            impl_methods.push(build_default_impl_method(definition, trait_method));
        }
        for method in &impl_methods {
            if method.params.iter().any(|param| {
                is_callable_type_with_aliases(&param.ty, visible_type_aliases).unwrap_or(false)
            }) {
                continue;
            }
            let symbol_name =
                impl_method_symbol_name(&definition.trait_name, &lowered_for_type, &method.name);
            let signature = FunctionSignature {
                abi: "nuis".to_owned(),
                interface: None,
                symbol_name: symbol_name.clone(),
                params: method
                    .params
                    .iter()
                    .map(|param| lower_type_ref_with_aliases(&param.ty, visible_type_aliases))
                    .collect::<Result<Vec<_>, _>>()?,
                return_type: method
                    .return_type
                    .as_ref()
                    .map(|ty| lower_type_ref_with_aliases(ty, visible_type_aliases))
                    .transpose()?,
                is_extern: false,
                is_async: false,
            };
            signatures.insert(
                impl_method_lookup_key(&lowered_for_type, &method.name),
                signature.clone(),
            );
            signatures.insert(symbol_name.clone(), signature);
            if definition
                .methods
                .iter()
                .any(|candidate| candidate.name == method.name)
            {
                rewritten_module_functions.push(build_impl_method_function(
                    definition,
                    method,
                    &symbol_name,
                ));
            } else if let Some(trait_method) = trait_def
                .methods
                .iter()
                .find(|candidate| candidate.name == method.name)
            {
                rewritten_module_functions.push(build_default_impl_method_function(
                    definition,
                    trait_method,
                    &symbol_name,
                ));
            }
        }
    }

    let mut lowered_functions = rewritten_module_functions
        .iter()
        .map(|function| {
            lower_function(
                function,
                &module.domain,
                &module_struct_table.keys().cloned().collect(),
                module_const_values,
                visible_type_aliases,
                signatures,
                struct_table,
            )
        })
        .collect::<Result<Vec<_>, _>>()?;

    for function in &mut specialized_functions {
        if function.return_type.is_none() {
            if let Some(inferred_return_type) = infer_missing_function_return_type(
                function,
                module_const_env,
                impl_lookup,
                module_struct_table,
                &inferred_function_return_types,
            )? {
                function.return_type = Some(inferred_return_type.clone());
                inferred_function_return_types
                    .insert(function.name.clone(), Some(inferred_return_type));
            }
        }
        if let Some(return_type) = &function.return_type {
            if let Some(signature) = signatures.get_mut(&function.name) {
                signature.return_type = Some(lower_type_ref_with_aliases(
                    return_type,
                    visible_type_aliases,
                )?);
            }
        }
    }

    // Each scope must still infer and check its own calls. Only the final
    // emission of an identical instance can be shared between those scopes.
    let mut instances = ProjectInstances::default();
    for function in &specialized_functions {
        let lowered = lower_function(
            function,
            &module.domain,
            &module_struct_table.keys().cloned().collect(),
            module_const_values,
            visible_type_aliases,
            signatures,
            struct_table,
        )?;
        instances.emit(
            &mut lowered_functions,
            lowered,
            &specialization_cache,
            module,
            local_cpu_helpers,
        );
    }

    for helper in local_cpu_helpers {
        let helper_type_aliases = build_visible_type_alias_map(helper, local_cpu_helpers)?;
        let helper_functions = super::helper_scope::implementation_functions(helper);
        let mut helper_signatures = signatures.clone();
        super::helper_scope::insert_local_signatures(
            helper,
            &helper_functions,
            &helper_type_aliases,
            &mut helper_signatures,
        )?;
        let mut helper_return_types = inferred_function_return_types.clone();
        for function in &helper_functions {
            helper_return_types.insert(function.name.clone(), function.return_type.clone());
            helper_return_types.insert(
                format!("{}.{}", helper.unit, function.name),
                function.return_type.clone(),
            );
        }
        let helper_higher_order_templates = helper_functions
            .iter()
            .filter(|function| {
                function.params.iter().any(|param| {
                    is_callable_type_with_aliases(&param.ty, &helper_type_aliases).unwrap_or(false)
                })
            })
            .flat_map(|function| {
                let mut qualified = function.clone();
                qualified.name = format!("{}.{}", helper.unit, function.name);
                [
                    (function.name.clone(), function.clone()),
                    (qualified.name.clone(), qualified),
                ]
            })
            .collect::<BTreeMap<_, _>>();
        let helper_function_table = helper_functions
            .iter()
            .flat_map(|function| {
                let mut qualified = function.clone();
                qualified.name = format!("{}.{}", helper.unit, function.name);
                [
                    (function.name.clone(), function.clone()),
                    (qualified.name.clone(), qualified),
                ]
            })
            .collect::<BTreeMap<_, _>>();
        let mut helper_generic_templates = generic_templates.clone();
        for function in helper_functions
            .iter()
            .filter(|function| !function.generic_params.is_empty())
        {
            helper_generic_templates.insert(function.name.clone(), function.clone());
            let mut qualified = function.clone();
            qualified.name = format!("{}.{}", helper.unit, function.name);
            helper_generic_templates.insert(qualified.name.clone(), qualified);
        }
        let mut helper_specialized_functions = Vec::new();
        let mut helper_specialized_signatures = Vec::new();
        let mut helper_specialization_cache = SpecializationCache::new();
        let mut helper_rewritten_functions = Vec::new();
        for definition in &helper.impls {
            if !definition.generic_params.is_empty() || !definition.where_bounds.is_empty() {
                continue;
            }
            let Some(trait_def) = trait_defs
                .get(&definition.trait_name)
                .or_else(|| trait_defs.get(&format!("{}.{}", helper.unit, definition.trait_name)))
            else {
                continue;
            };
            let lowered_for_type =
                lower_type_ref_with_aliases(&definition.for_type, &helper_type_aliases)?;
            let mut impl_methods = definition.methods.to_vec();
            for trait_method in &trait_def.methods {
                if trait_method.default_body.is_none()
                    || impl_methods
                        .iter()
                        .any(|method| method.name == trait_method.name)
                {
                    continue;
                }
                impl_methods.push(build_default_impl_method(definition, trait_method));
            }
            for method in &impl_methods {
                if method.params.iter().any(|param| {
                    is_callable_type_with_aliases(&param.ty, &helper_type_aliases).unwrap_or(false)
                }) {
                    continue;
                }
                let symbol_name = impl_method_symbol_name(
                    &definition.trait_name,
                    &lowered_for_type,
                    &method.name,
                );
                let signature = FunctionSignature {
                    abi: "nuis".to_owned(),
                    interface: None,
                    symbol_name: symbol_name.clone(),
                    params: method
                        .params
                        .iter()
                        .map(|param| lower_type_ref_with_aliases(&param.ty, &helper_type_aliases))
                        .collect::<Result<Vec<_>, _>>()?,
                    return_type: method
                        .return_type
                        .as_ref()
                        .map(|ty| lower_type_ref_with_aliases(ty, &helper_type_aliases))
                        .transpose()?,
                    is_extern: false,
                    is_async: false,
                };
                signatures.insert(
                    impl_method_lookup_key(&lowered_for_type, &method.name),
                    signature.clone(),
                );
                signatures.insert(symbol_name.clone(), signature);
                helper_signatures.insert(
                    impl_method_lookup_key(&lowered_for_type, &method.name),
                    signatures[&symbol_name].clone(),
                );
                helper_signatures.insert(symbol_name.clone(), signatures[&symbol_name].clone());
                if definition
                    .methods
                    .iter()
                    .any(|candidate| candidate.name == method.name)
                {
                    helper_rewritten_functions.push(build_impl_method_function(
                        definition,
                        method,
                        &symbol_name,
                    ));
                } else if let Some(trait_method) = trait_def
                    .methods
                    .iter()
                    .find(|candidate| candidate.name == method.name)
                {
                    helper_rewritten_functions.push(build_default_impl_method_function(
                        definition,
                        trait_method,
                        &symbol_name,
                    ));
                }
            }
        }
        for function in helper_functions
            .iter()
            .filter(|function| function.generic_params.is_empty())
        {
            let rewritten = rewrite_generic_calls_in_function(GenericFunctionRewriteInput {
                function,
                module_const_env: &BTreeMap::new(),
                visible_type_aliases: &helper_type_aliases,
                generic_templates: &helper_generic_templates,
                generic_impl_method_templates: &generic_impl_method_templates,
                higher_order_templates: &helper_higher_order_templates,
                function_table: &helper_function_table,
                signatures: &helper_signatures,
                impl_lookup,
                struct_table: module_struct_table,
                function_return_types: &helper_return_types,
                specialization_cache: &mut helper_specialization_cache,
                specialized_functions: &mut helper_specialized_functions,
                specialized_signatures: &mut helper_specialized_signatures,
            })?;
            let mut renamed = rewritten;
            renamed.name = format!("{}.{}", helper.unit, renamed.name);
            helper_rewritten_functions.push(renamed);
        }
        for (name, signature) in helper_specialized_signatures {
            helper_signatures.insert(name.clone(), signature.clone());
            signatures.insert(name, signature);
        }

        let mut helper_struct_table = build_visible_struct_defs(helper, &[], &helper_type_aliases)?
            .into_iter()
            .map(|definition| (definition.name.clone(), definition))
            .collect::<BTreeMap<_, _>>();
        for (name, definition) in struct_table {
            helper_struct_table
                .entry(name.clone())
                .or_insert_with(|| definition.clone());
        }

        let helper_struct_set = build_module_struct_table(helper).keys().cloned().collect();
        lowered_functions.extend(
            helper_rewritten_functions
                .iter()
                .map(|function| {
                    lower_function(
                        function,
                        &module.domain,
                        &helper_struct_set,
                        helper_const_maps.get(&helper.unit).unwrap(),
                        &helper_type_aliases,
                        &helper_signatures,
                        &helper_struct_table,
                    )
                })
                .collect::<Result<Vec<_>, _>>()?,
        );
        for mut function in helper_specialized_functions {
            if function.return_type.is_none() {
                if let Some(inferred_return_type) = infer_missing_function_return_type(
                    &function,
                    &BTreeMap::new(),
                    impl_lookup,
                    module_struct_table,
                    &helper_return_types,
                )? {
                    function.return_type = Some(inferred_return_type.clone());
                    helper_return_types.insert(function.name.clone(), Some(inferred_return_type));
                }
            }
            let lowered = lower_function(
                &function,
                &module.domain,
                &helper_struct_set,
                helper_const_maps.get(&helper.unit).unwrap(),
                &helper_type_aliases,
                &helper_signatures,
                &helper_struct_table,
            )?;
            instances.emit(
                &mut lowered_functions,
                lowered,
                &helper_specialization_cache,
                module,
                local_cpu_helpers,
            );
        }
    }

    let lowered_traits = module
        .traits
        .iter()
        .map(|definition| {
            Ok(NirTraitDef {
                visibility: lower_visibility(definition.visibility),
                name: definition.name.clone(),
                methods: definition
                    .methods
                    .iter()
                    .map(|method| {
                        Ok(NirTraitMethodSig {
                            name: method.name.clone(),
                            params: method
                                .params
                                .iter()
                                .map(|param| lower_param_with_aliases(param, visible_type_aliases))
                                .collect::<Result<Vec<_>, _>>()?,
                            return_type: method
                                .return_type
                                .as_ref()
                                .map(|ty| lower_type_ref_with_aliases(ty, visible_type_aliases))
                                .transpose()?,
                        })
                    })
                    .collect::<Result<Vec<_>, String>>()?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;

    let mut lowered_impls = Vec::new();
    for definition in &module.impls {
        if !definition.generic_params.is_empty() || !definition.where_bounds.is_empty() {
            continue;
        }
        let Some(trait_def) = trait_defs.get(&definition.trait_name) else {
            continue;
        };
        let mut all_methods = definition.methods.clone();
        for trait_method in &trait_def.methods {
            if trait_method.default_body.is_none()
                || all_methods
                    .iter()
                    .any(|method| method.name == trait_method.name)
            {
                continue;
            }
            all_methods.push(build_default_impl_method(definition, trait_method));
        }
        let mut methods = Vec::new();
        for method in &all_methods {
            if method.params.iter().any(|param| {
                is_callable_type_with_aliases(&param.ty, visible_type_aliases).unwrap_or(false)
            }) {
                continue;
            }
            let mut bindings = BTreeMap::<String, NirTypeRef>::new();
            for param in &method.params {
                bindings.insert(
                    param.name.clone(),
                    lower_type_ref_with_aliases(&param.ty, visible_type_aliases)?,
                );
            }
            let body = method
                .body
                .iter()
                .map(|stmt| {
                    lower_stmt_sequence_with_async(StmtSequenceLoweringInput {
                        stmt,
                        current_domain: &module.domain,
                        current_function_is_async: false,
                        bindings: &mut bindings,
                        module_consts: module_const_values,
                        return_type: method.return_type.as_ref(),
                        type_aliases: visible_type_aliases,
                        signatures,
                        struct_table,
                    })
                })
                .collect::<Result<Vec<_>, _>>()?
                .into_iter()
                .flatten()
                .collect::<Vec<_>>();
            methods.push(NirImplMethod {
                name: method.name.clone(),
                params: method
                    .params
                    .iter()
                    .map(|param| lower_param_with_aliases(param, visible_type_aliases))
                    .collect::<Result<Vec<_>, _>>()?,
                return_type: method
                    .return_type
                    .as_ref()
                    .map(|ty| lower_type_ref_with_aliases(ty, visible_type_aliases))
                    .transpose()?,
                body,
            });
        }
        lowered_impls.push(NirImplDef {
            trait_name: definition.trait_name.clone(),
            for_type: lower_type_ref_with_aliases(&definition.for_type, visible_type_aliases)?,
            methods,
        });
    }

    Ok(LoweredFunctionsOutput {
        functions: lowered_functions,
        traits: lowered_traits,
        impls: lowered_impls,
    })
}

#[derive(Default)]
struct ProjectInstances {
    first: BTreeMap<String, (GenericInstance, usize)>,
}

impl ProjectInstances {
    fn emit(
        &mut self,
        output: &mut Vec<NirFunction>,
        function: NirFunction,
        cache: &SpecializationCache,
        module: &AstModule,
        helpers: &[&AstModule],
    ) {
        if let Some(key) = cache.get(&function.name) {
            if let Some((previous, index)) = self.first.get(&function.name) {
                if previous == key
                    && output[*index] == function
                    && has_one_template(&key.template, module, helpers)
                {
                    return;
                }
            } else {
                self.first
                    .insert(function.name.clone(), (key.clone(), output.len()));
            }
        }
        output.push(function);
    }
}

// Unqualified symbols can also come from private functions in separate
// helpers. Do not merge such definitions, even if their NIR happens to match.
fn has_one_template(name: &str, module: &AstModule, helpers: &[&AstModule]) -> bool {
    let (owner, local) = name
        .split_once('.')
        .map_or((None, name), |(unit, name)| (Some(unit), name));
    std::iter::once(module)
        .chain(helpers.iter().copied())
        .filter(|m| owner.is_none_or(|unit| unit == m.unit))
        .flat_map(|m| &m.functions)
        .filter(|f| f.name == local && !f.generic_params.is_empty())
        .take(2)
        .count()
        == 1
}
