use std::borrow::Cow;
use std::collections::BTreeMap;

use nuis_semantics::model::{AstFunction, AstModule, NirFunction};

use super::generic_rewrite::{GenericInstance, SpecializationCache};
use super::FunctionSignature;

// Unqualified symbols may also denote different private declarations. Track
// a defining module only when its template name is unambiguous in this project.
pub(super) struct ProjectInstances<'a> {
    first: BTreeMap<String, (GenericInstance, usize)>,
    owners: BTreeMap<String, Option<&'a AstModule>>,
    imports: BTreeMap<String, Option<(&'a AstModule, FunctionSignature)>>,
}

impl<'a> ProjectInstances<'a> {
    pub(super) fn new(module: &'a AstModule, helpers: &[&'a AstModule]) -> Self {
        let mut owners = BTreeMap::new();
        for scope in std::iter::once(module).chain(helpers.iter().copied()) {
            for template in scope
                .functions
                .iter()
                .filter(|f| !f.generic_params.is_empty())
            {
                for name in [
                    template.name.clone(),
                    format!("{}.{}", scope.unit, template.name),
                ] {
                    owners
                        .entry(name)
                        .and_modify(|owner| *owner = None)
                        .or_insert(Some(scope));
                }
            }
        }
        Self {
            first: BTreeMap::new(),
            owners,
            imports: BTreeMap::new(),
        }
    }

    // A second declaration makes the receiver lookup ambiguous, even if
    // an individual implementation would not be eligible for early binding.
    pub(super) fn declare_method(
        &mut self,
        lookup: String,
        provider: &'a AstModule,
        signature: &FunctionSignature,
        eligible: bool,
    ) {
        self.imports
            .entry(lookup)
            .and_modify(|declaration| *declaration = None)
            .or_insert_with(|| eligible.then(|| (provider, signature.clone())));
    }

    // Only fill a missing lookup when the concrete public implementation is
    // available both where the generic is defined and where it is requested.
    pub(super) fn signatures<'s>(
        &self,
        scope: &AstModule,
        function: &AstFunction,
        cache: &SpecializationCache,
        signatures: &'s BTreeMap<String, FunctionSignature>,
    ) -> Cow<'s, BTreeMap<String, FunctionSignature>> {
        let mut table = Cow::Borrowed(signatures);
        let Some(owner) = cache
            .get(&function.name)
            .and_then(|key| self.owners.get(&key.template))
            .copied()
            .flatten()
        else {
            return table;
        };
        for (key, declaration) in &self.imports {
            let Some((provider, signature)) = declaration else {
                continue;
            };
            let visible = |module: &AstModule| {
                (module.domain == provider.domain && module.unit == provider.unit)
                    || module
                        .uses
                        .iter()
                        .any(|item| item.domain == provider.domain && item.unit == provider.unit)
            };
            if !visible(scope)
                || !visible(owner)
                || signatures.contains_key(key)
                || signatures.contains_key(&signature.symbol_name)
            {
                continue;
            }
            let local = table.to_mut();
            local.insert(key.clone(), signature.clone());
            local.insert(signature.symbol_name.clone(), signature.clone());
        }
        table
    }

    pub(super) fn emit(
        &mut self,
        output: &mut Vec<NirFunction>,
        function: NirFunction,
        cache: &SpecializationCache,
    ) {
        if let Some(key) = cache.get(&function.name) {
            if let Some((previous, index)) = self.first.get(&function.name) {
                if previous == key
                    && output[*index] == function
                    && matches!(self.owners.get(&key.template), Some(Some(_)))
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
