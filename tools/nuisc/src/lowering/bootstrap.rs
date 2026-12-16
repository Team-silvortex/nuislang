use super::*;
use crate::lowering::direct_calls::collect_async_loop_step_functions;
use crate::lowering::direct_calls::collect_owned_external_buffer_return_helpers;
use crate::lowering::direct_calls::collect_recursive_async_helper_functions;
use crate::lowering::direct_calls::collect_scheduler_async_thunk_functions;
use crate::lowering::direct_calls::owned_external_buffer_helper_lowering_order;
use crate::lowering::direct_calls::{
    collect_aggregate_param_direct_call_functions, collect_guarded_loop_direct_call_functions,
    collect_recursive_direct_call_functions,
};

pub(super) trait BootstrapLoweringProvider {
    fn domain(&self) -> &'static str;
    fn lowering_entry(&self) -> &'static str;
    fn register_semantics(&self, registry: &mut ModRegistry) -> bool {
        yir_verify::register_static_nustar_semantics(self.lowering_entry(), registry)
    }
    fn lower(
        &self,
        module: &NirModule,
        manifest: &NustarPackageManifest,
        target_config: Option<&LoweringTargetConfig>,
        host_entries: &BTreeSet<String>,
    ) -> Result<YirModule, String>;
}

pub(super) fn dispatch_nustar_lowering(
    module: &NirModule,
    nustar_manifest: &NustarPackageManifest,
    target_config: Option<&LoweringTargetConfig>,
    host_entries: &BTreeSet<String>,
) -> Result<YirModule, String> {
    if nustar_manifest.domain_family != module.domain {
        return Err(format!(
            "nustar package `{}` cannot lower mod domain `{}`",
            nustar_manifest.package_id, module.domain
        ));
    }
    let provider = bootstrap_lowering_provider(nustar_manifest)
        .ok_or_else(|| {
            format!(
                "nuisc scheduler has no bootstrap compatibility shim for lowering entry `{}`; this must be provided by the loaded nustar implementation",
                nustar_manifest.yir_lowering_entry
            )
        })?;
    validate_lowering_target(module, nustar_manifest, target_config)?;
    provider.lower(module, nustar_manifest, target_config, host_entries)
}

#[cfg(test)]
#[path = "tests_mock_device.rs"]
mod tests_mock_device;

fn bootstrap_lowering_provider(
    manifest: &NustarPackageManifest,
) -> Option<&'static dyn BootstrapLoweringProvider> {
    static CFFI_PROVIDER: CffiBootstrapLoweringProvider = CffiBootstrapLoweringProvider;
    static CPU_PROVIDER: CpuBootstrapLoweringProvider = CpuBootstrapLoweringProvider;
    [
        (&CFFI_PROVIDER as &dyn BootstrapLoweringProvider),
        (&CPU_PROVIDER as &dyn BootstrapLoweringProvider),
        #[cfg(test)]
        &tests_mock_device::PROVIDER,
    ]
    .into_iter()
    .find(|provider| {
        provider.domain() == manifest.domain_family
            && provider.lowering_entry() == manifest.yir_lowering_entry
    })
}

pub(crate) fn register_manifest_semantics(
    manifest: &NustarPackageManifest,
    registry: &mut ModRegistry,
) -> bool {
    // Companion domains may provide YIR semantics without a source entry point.
    match bootstrap_lowering_provider(manifest) {
        Some(provider) => provider.register_semantics(registry),
        None => {
            yir_verify::register_static_nustar_semantics(&manifest.yir_lowering_entry, registry)
        }
    }
}

struct CffiBootstrapLoweringProvider;

impl BootstrapLoweringProvider for CffiBootstrapLoweringProvider {
    fn domain(&self) -> &'static str {
        "cffi"
    }

    fn lowering_entry(&self) -> &'static str {
        "cffi.yir.lowering.v1"
    }

    fn lower(
        &self,
        module: &NirModule,
        manifest: &NustarPackageManifest,
        target_config: Option<&LoweringTargetConfig>,
        host_entries: &BTreeSet<String>,
    ) -> Result<YirModule, String> {
        // The CFFI package owns the source boundary while CPU remains the
        // registered host object-code provider during the bootstrap phase.
        lower_nir_to_yir_builtin_cpu_with_manifest(module, manifest, target_config, host_entries)
    }
}

struct CpuBootstrapLoweringProvider;

impl BootstrapLoweringProvider for CpuBootstrapLoweringProvider {
    fn domain(&self) -> &'static str {
        "cpu"
    }

    fn lowering_entry(&self) -> &'static str {
        "cpu.yir.lowering.v1"
    }

    fn lower(
        &self,
        module: &NirModule,
        manifest: &NustarPackageManifest,
        target_config: Option<&LoweringTargetConfig>,
        host_entries: &BTreeSet<String>,
    ) -> Result<YirModule, String> {
        lower_nir_to_yir_builtin_cpu_with_manifest(module, manifest, target_config, host_entries)
    }
}

#[cfg(test)]
pub(super) fn lower_nir_to_yir_builtin_cpu(module: &NirModule) -> Result<YirModule, String> {
    lower_nir_to_yir_builtin_cpu_with_target(module, None)
}

#[cfg(test)]
pub(super) fn lower_nir_to_yir_builtin_cpu_with_target(
    module: &NirModule,
    target_config: Option<&LoweringTargetConfig>,
) -> Result<YirModule, String> {
    let branch_action_registry = yir_verify::default_registry();
    lower_nir_to_yir_builtin_cpu_with_registry(module, target_config, &branch_action_registry)
}

fn lower_nir_to_yir_builtin_cpu_with_manifest(
    module: &NirModule,
    manifest: &NustarPackageManifest,
    target_config: Option<&LoweringTargetConfig>,
    host_entries: &BTreeSet<String>,
) -> Result<YirModule, String> {
    let branch_action_registry = yir_verify::default_registry();
    let host_ffi_registry = HostFfiRegistryView::try_from_manifest(manifest)?;
    lower_nir_to_yir_builtin_cpu_with_registries(
        module,
        target_config,
        &branch_action_registry,
        Some(host_ffi_registry),
        host_entries,
    )
}

#[cfg(test)]
pub(super) fn lower_nir_to_yir_builtin_cpu_with_registry(
    module: &NirModule,
    target_config: Option<&LoweringTargetConfig>,
    branch_action_registry: &ModRegistry,
) -> Result<YirModule, String> {
    let mut graph = lower_nir_to_yir_builtin_cpu_with_registries(
        module,
        target_config,
        branch_action_registry,
        None,
        &BTreeSet::new(),
    )?;
    apply_registered_scheduler_contracts(&mut graph);
    Ok(graph)
}

fn lower_nir_to_yir_builtin_cpu_with_registries(
    module: &NirModule,
    target_config: Option<&LoweringTargetConfig>,
    branch_action_registry: &ModRegistry,
    host_ffi_registry: Option<HostFfiRegistryView>,
    host_entries: &BTreeSet<String>,
) -> Result<YirModule, String> {
    if !crate::frontend::is_host_execution_domain(&module.domain) {
        return Err(format!(
            "minimal nuisc host lowering supports `mod cpu` and `mod cffi`, found `{}`",
            module.domain
        ));
    }

    for name in host_entries {
        if name == "main"
            || !module
                .functions
                .iter()
                .any(|function| &function.name == name)
        {
            return Err(format!(
                "unknown or non-helper host entry function `{name}`"
            ));
        }
    }
    let mut rewritten_module = rewrite_self_tail_recursive_functions(module);
    let owned_return_arms =
        super::guarded_owned_returns::outline(&mut rewritten_module, host_entries)?;
    let outlined = super::buffer_loop_outline::outline_buffer_loops(&mut rewritten_module)?;
    let module = &rewritten_module;
    super::nested_owned_returns::validate_selected_owned_pointer_transfers(module)?;
    let exported_functions = module
        .functions
        .iter()
        .filter(|function| function.name != "main")
        .filter(|function| {
            function
                .annotations
                .iter()
                .any(|annotation| annotation.name == "export")
        })
        .map(|function| function.name.clone())
        .collect::<BTreeSet<_>>();
    let owned_external_buffer_return_helpers = collect_owned_external_buffer_return_helpers(module);
    // Preserve supported synchronous @noinline boundaries past NIR optimization.
    let noinline_functions = module
        .functions
        .iter()
        .filter(|function| function.name != "main" && !function.is_async)
        .filter(|function| direct_calls::supports_direct_call_signature(function))
        .filter(|function| function.annotations.iter().any(|a| a.name == "noinline"))
        .map(|function| function.name.clone())
        .collect::<BTreeSet<_>>();
    let owned_external_buffer_helper_order =
        owned_external_buffer_helper_lowering_order(module, &owned_external_buffer_return_helpers)?;
    // Guarded branches are emitted even when their source caller is unused.
    // Keep their aggregate callees in separate frames too, so an early return
    // from a callee cannot return from the branch with the wrong layout.
    let aggregate_roots = host_entries
        .union(&outlined.guarded_functions)
        .cloned()
        .collect();
    let direct_call_functions = collect_recursive_direct_call_functions(module)
        .union(&owned_return_arms.functions)
        .cloned()
        .collect::<BTreeSet<_>>()
        .union(&outlined.functions)
        .cloned()
        .collect::<BTreeSet<_>>()
        .union(&collect_guarded_loop_direct_call_functions(module))
        .cloned()
        .collect::<BTreeSet<_>>()
        .union(
            &super::scoped_loop_lowering::collect_scoped_loop_helper_functions(
                module,
                host_entries,
            ),
        )
        .cloned()
        .collect::<BTreeSet<_>>()
        .union(&collect_conditional_owned_return_helpers(module))
        .cloned()
        .collect::<BTreeSet<_>>()
        .union(&collect_aggregate_param_direct_call_functions(
            module,
            &aggregate_roots,
        ))
        .cloned()
        .collect::<BTreeSet<_>>()
        .union(&owned_external_buffer_return_helpers)
        .cloned()
        .collect::<BTreeSet<_>>()
        .union(&exported_functions)
        .cloned()
        .collect::<BTreeSet<_>>()
        .union(&noinline_functions)
        .cloned()
        .collect::<BTreeSet<_>>()
        .union(host_entries)
        .cloned()
        .collect::<BTreeSet<_>>();
    let async_helper_functions = collect_recursive_async_helper_functions(module);
    let async_loop_step_functions = collect_async_loop_step_functions(module);
    let scheduler_async_thunk_functions = collect_scheduler_async_thunk_functions(module);
    let all_async_helper_functions = async_helper_functions
        .union(&async_loop_step_functions)
        .cloned()
        .collect::<BTreeSet<_>>()
        .union(&scheduler_async_thunk_functions)
        .cloned()
        .collect::<BTreeSet<_>>();

    let main = module
        .functions
        .iter()
        .find(|function| function.name == "main")
        .ok_or_else(|| {
            "minimal nuisc lowering expects `fn main()`; add `fn main() -> ...` in module `Main`"
                .to_owned()
        })?;

    let function_map = module
        .functions
        .iter()
        .map(|function| (function.name.as_str(), function))
        .collect::<BTreeMap<_, _>>();

    let mut yir = YirModule::new("0.1");
    let cpu_resource_kind = target_config
        .map(|target| format!("cpu.{}", target.machine_arch))
        .unwrap_or_else(|| "cpu.arm64".to_owned());
    yir.resources.push(Resource {
        name: "cpu0".to_owned(),
        kind: ResourceKind::parse(&cpu_resource_kind),
    });
    let mut state = LoweringState {
        yir: &mut yir,
        node_resources: HashMap::new(),
        indexed_node_count: 0,
        edge_index: HashSet::new(),
        indexed_edge_count: 0,
        branch_action_registry,
        function_map,
        struct_defs: module
            .structs
            .iter()
            .map(|definition| (definition.name.as_str(), definition))
            .collect(),
        enum_defs: module
            .enums
            .iter()
            .map(|definition| (definition.name.as_str(), definition))
            .collect(),
        direct_call_functions: direct_call_functions.clone(),
        guarded_owned_helpers: owned_return_arms.owners.clone(),
        capture_plans: outlined.capture_plans.clone(),
        scoped_break_controls: outlined.break_controls.clone(),
        scoped_elided_record_seeds: outlined.elided_record_seeds.clone(),
        async_helper_functions: all_async_helper_functions.clone(),
        // An owned return continuation keeps its guarded call contract even
        // when this particular arm captures no Bytes and constructs only Err.
        pure_helpers: collect_pure_helper_functions(module)
            .difference(&owned_return_arms.functions)
            .cloned()
            .collect(),
        checked_arithmetic_helpers: speculation::collect_checked_arithmetic(module),
        inlineable_pure_helpers: collect_inlineable_pure_helper_exprs(module),
        pure_helper_blocks: collect_pure_helper_blocks(module),
        value_counter: 0,
        print_counter: 0,
        await_counter: 0,
        call_stack: Vec::new(),
        last_effect_anchor: None,
        target_config: target_config.cloned(),
        host_ffi_registry,
    };

    materialize_cpu_target_config_node(&mut state);

    for function_name in &owned_external_buffer_helper_order {
        let function = module
            .functions
            .iter()
            .find(|function| &function.name == function_name)
            .expect("collected owned-buffer helper must exist");
        lower_direct_call_helper_function(function, &mut state, false, false)?;
    }

    for function in module.functions.iter().filter(|function| {
        !owned_external_buffer_return_helpers.contains(&function.name)
            && (direct_call_functions.contains(&function.name)
                || all_async_helper_functions.contains(&function.name))
    }) {
        lower_direct_call_helper_function(
            function,
            &mut state,
            outlined.guarded_functions.contains(&function.name),
            outlined.functions.contains(&function.name)
                || owned_return_arms.functions.contains(&function.name),
        )?;
    }

    let main_start_index = state.yir.nodes.len();
    let main_result_node = if direct_call_functions.contains("main") {
        let entry = push_direct_call_node(main, &[], &mut state)?;
        let entry_return = next_name(&mut state, "entry_return");
        state.yir.nodes.push(Node {
            name: entry_return.clone(),
            resource: "cpu0".to_owned(),
            op: Operation {
                module: "cpu".to_owned(),
                instruction: "return_i64".to_owned(),
                args: vec![entry.clone()],
            },
        });
        push_dep_edges(&mut state, &entry, &entry_return);
        state.yir.edges.push(Edge {
            kind: EdgeKind::Effect,
            from: entry,
            to: entry_return.clone(),
        });
        entry_return
    } else {
        let mut bindings = BTreeMap::<String, String>::new();
        state.call_stack.push(main.name.clone());
        let lowered = lower_function_body(main, &mut state, &mut bindings, true);
        state.call_stack.pop();
        let returned = lowered?;
        if let Some(returned) = returned {
            returned
        } else if main
            .return_type
            .as_ref()
            .is_none_or(NirTypeRef::is_unit_scalar)
        {
            let value = next_name(&mut state, "implicit_main_return_value");
            state.yir.nodes.push(Node {
                name: value.clone(),
                resource: "cpu0".to_owned(),
                op: Operation {
                    module: "cpu".to_owned(),
                    instruction: "const_i64".to_owned(),
                    args: vec!["0".to_owned()],
                },
            });
            let name = next_name(&mut state, "implicit_main_return");
            state.yir.nodes.push(Node {
                name: name.clone(),
                resource: "cpu0".to_owned(),
                op: Operation {
                    module: "cpu".to_owned(),
                    instruction: "return_i64".to_owned(),
                    args: vec![value.clone()],
                },
            });
            push_dep_edges(&mut state, &value, &name);
            body_lowering::chain_statement_effect(&mut state, &name);
            name
        } else if let Some(structured_return) = state.yir.nodes[main_start_index..]
            .iter()
            .rev()
            .find(|node| {
                node.op.instruction.starts_with("return")
                    || node.op.instruction.ends_with("_return")
            })
            .map(|node| node.name.clone())
        {
            structured_return
        } else {
            return Err(format!(
                "entry function `{}` has a return type but produced no result node",
                main.name
            ));
        }
    };
    let main_body_nodes = state.yir.nodes[main_start_index..]
        .iter()
        .map(|node| node.name.clone())
        .collect::<Vec<_>>();
    let main_returns_unit = main
        .return_type
        .as_ref()
        .is_none_or(NirTypeRef::is_unit_scalar);
    let main_result_type = if main_returns_unit {
        "i64".to_owned()
    } else {
        main.return_type
            .as_ref()
            .expect("non-unit entry result type")
            .render()
    };
    let main_result_ownership = if main_returns_unit {
        YirValueOwnership::Value
    } else {
        yir_value_ownership(
            main.return_type
                .as_ref()
                .expect("non-unit entry result ownership"),
        )
    };
    // A retained/callable main already owns a helper boundary named `main`.
    // Entry selection is role-based; give its wrapper a distinct identity while
    // preserving every call's source-level target and the native entry ABI.
    let mut entry_name = main.name.clone();
    if direct_call_functions.contains(&main.name) {
        let mut suffix = 0usize;
        loop {
            entry_name = format!("__nuis_entry_main_{suffix}");
            if !module.functions.iter().any(|f| f.name == entry_name)
                && !module.externs.iter().any(|f| f.name == entry_name)
                && !state.yir.functions.iter().any(|f| f.name == entry_name)
            {
                break;
            }
            suffix += 1;
        }
    }
    state.yir.functions.push(YirFunction {
        name: entry_name,
        domain: module.domain.clone(),
        role: YirFunctionRole::Entry,
        parameters: Vec::new(),
        result: Some(YirFunctionResult {
            ty: main_result_type,
            ownership: main_result_ownership,
            node: main_result_node,
        }),
        body_nodes: main_body_nodes,
    });
    materialize_doc_contract_nodes(&mut yir, module);

    Ok(yir)
}

fn validate_lowering_target(
    module: &NirModule,
    manifest: &NustarPackageManifest,
    target_config: Option<&LoweringTargetConfig>,
) -> Result<(), String> {
    let Some(target_config) = target_config else {
        return Ok(());
    };
    crate::registry::validate_manifest_abi(manifest, &target_config.abi)?;
    if crate::frontend::is_host_execution_domain(&module.domain) {
        let registered = crate::registry::registered_abi_target(manifest, &target_config.abi)?;
        if registered.machine_arch != target_config.machine_arch
            || registered.machine_os != target_config.machine_os
            || registered.object_format != target_config.object_format
            || registered.calling_abi != target_config.calling_abi
            || registered.clang_target != target_config.clang_target
        {
            return Err(format!(
                "lowering target `{}` does not match registered ABI target metadata for domain `{}`",
                target_config.abi, module.domain
            ));
        }
    }
    Ok(())
}

fn materialize_cpu_target_config_node(state: &mut LoweringState<'_>) {
    let Some(target_config) = state.target_config.clone() else {
        return;
    };
    let arch = target_config.machine_arch.clone();
    let abi = target_config.abi.clone();
    let vector_bits = target_config.cpu_vector_bits().to_string();
    let isa_family = target_config.isa_family.clone();
    let isa_features = target_config.isa_features.join(",");
    let name = "lowering_cpu_target_config".to_owned();
    state.yir.nodes.push(Node {
        name: name.clone(),
        resource: "cpu0".to_owned(),
        op: Operation {
            module: "cpu".to_owned(),
            instruction: "target_config".to_owned(),
            args: vec![
                arch.clone(),
                abi.clone(),
                vector_bits.clone(),
                isa_family.clone(),
                isa_features.clone(),
            ],
        },
    });
    let contract_name = "lowering_cpu_target_contract_type".to_owned();
    state.yir.nodes.push(Node {
        name: contract_name.clone(),
        resource: "cpu0".to_owned(),
        op: Operation {
            module: "cpu".to_owned(),
            instruction: "text".to_owned(),
            args: vec![format!(
                "arch=symbol:{};abi=symbol:{};vector_bits=i64:{};isa_family=symbol:{};isa_features=list:{}",
                arch, abi, vector_bits, isa_family, isa_features
            )],
        },
    });
    push_dep_edges(state, &contract_name, &name);
}
