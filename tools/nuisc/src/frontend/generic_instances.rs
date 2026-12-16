use std::borrow::Cow;
use std::collections::BTreeMap;

use nuis_semantics::model::{AstFunction, AstModule, NirFunction};

use super::generic_rewrite::{GenericInstance, SpecializationCache};
use super::FunctionSignature;

struct HelperMethod<'a> {
    provider: &'a AstModule,
    trait_name: &'a str,
    signature: FunctionSignature,
    eligible: bool,
}

impl HelperMethod<'_> {
    fn local_to(&self, scope: &AstModule) -> bool {
        scope.domain == self.provider.domain && scope.unit == self.provider.unit
    }

    fn visible_to(&self, scope: &AstModule) -> bool {
        self.local_to(scope)
            || scope
                .uses
                .iter()
                .any(|item| item.domain == self.provider.domain && item.unit == self.provider.unit)
    }

    // With multiple providers, require independent agreement from the
    // template's direct bound and the concrete receiver. No new resolution
    // rule for aliases, multiple bounds or competing visible implementations.
    fn bound_by(&self, template: &AstFunction, instance: &GenericInstance) -> bool {
        let [parameter] = template.generic_params.as_slice() else {
            return false;
        };
        let [bound] = parameter.bounds.as_slice() else {
            return false;
        };
        template.where_bounds.is_empty()
            && bound.name == self.trait_name
            && bound.generic_args.is_empty()
            && !bound.is_ref
            && !bound.is_optional
            && matches!(instance.arguments.as_slice(), [ty] if self.signature.params.first() == Some(ty))
    }
}

// Unqualified symbols may also denote different private declarations. Track
// a defining module only when its template name is unambiguous in this project.
pub(super) struct ProjectInstances<'a> {
    first: BTreeMap<String, (GenericInstance, usize)>,
    owners: BTreeMap<String, Option<(&'a AstModule, &'a AstFunction)>>,
    imports: BTreeMap<String, Vec<HelperMethod<'a>>>,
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
                        .or_insert(Some((scope, template)));
                }
            }
        }
        Self {
            first: BTreeMap::new(),
            owners,
            imports: BTreeMap::new(),
        }
    }

    pub(super) fn declare_method(
        &mut self,
        lookup: String,
        provider: &'a AstModule,
        trait_name: &'a str,
        signature: &FunctionSignature,
        eligible: bool,
    ) {
        self.imports.entry(lookup).or_default().push(HelperMethod {
            provider,
            trait_name,
            signature: signature.clone(),
            eligible,
        });
    }

    // Resolve from the defining scope. A sibling imported by the entry alone
    // must not intercept an unambiguous method of an imported template.
    pub(super) fn signatures<'s>(
        &self,
        scope: &AstModule,
        function: &AstFunction,
        cache: &SpecializationCache,
        signatures: &'s BTreeMap<String, FunctionSignature>,
    ) -> Cow<'s, BTreeMap<String, FunctionSignature>> {
        let mut table = Cow::Borrowed(signatures);
        let Some(instance) = cache.get(&function.name) else {
            return table;
        };
        let Some(Some((owner, template))) = self.owners.get(&instance.template) else {
            return table;
        };
        for (key, candidates) in &self.imports {
            if candidates.iter().any(|item| !item.eligible) {
                continue;
            }
            let mut visible = candidates.iter().filter(|item| item.visible_to(owner));
            let Some(selected) = visible.next() else {
                continue;
            };
            if visible.next().is_some()
                || !selected.visible_to(scope)
                || (candidates.len() > 1 && !selected.bound_by(template, instance))
            {
                continue;
            }
            let signature = &selected.signature;
            if let Some(current) = signatures.get(key) {
                // Replace only a lookup inherited from a different, invisible
                // helper. Preserve local and explicitly visible declarations.
                if current.symbol_name == signature.symbol_name
                    || !candidates.iter().any(|item| {
                        item.signature.symbol_name == current.symbol_name
                            && !item.visible_to(owner)
                            && !item.local_to(scope)
                    })
                {
                    continue;
                }
            } else if signatures.contains_key(&signature.symbol_name) {
                continue;
            }
            let local = table.to_mut();
            local.insert(key.clone(), signature.clone());
            local
                .entry(signature.symbol_name.clone())
                .or_insert_with(|| signature.clone());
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
