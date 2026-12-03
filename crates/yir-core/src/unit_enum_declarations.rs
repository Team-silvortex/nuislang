use std::collections::{BTreeMap, BTreeSet};

/// Nominal evidence for unit-only enums used by predicates, not a runtime ABI.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct UnitEnumDeclarations(BTreeMap<String, BTreeSet<String>>);

impl UnitEnumDeclarations {
    pub fn get(&self, parent: &str) -> Option<&BTreeSet<String>> {
        self.0.get(parent)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&String, &BTreeSet<String>)> {
        self.0.iter()
    }

    pub fn declare<'a>(
        &mut self,
        parent: &str,
        cases: impl IntoIterator<Item = &'a str>,
    ) -> Result<(), String> {
        fn ident(s: &str) -> bool {
            let mut chars = s.chars();
            chars.next().is_some_and(|c| c == '_' || c.is_alphabetic())
                && chars.all(|c| c == '_' || c.is_alphanumeric())
        }
        if !parent.split('.').all(ident) || self.0.contains_key(parent) {
            return Err(format!(
                "invalid or duplicate unit-enum declaration: {parent}"
            ));
        }
        let mut leaves = BTreeSet::new();
        for case in cases {
            if !ident(case) || !leaves.insert(case.to_owned()) {
                return Err(format!(
                    "invalid or duplicate unit-enum case: {parent}.{case}"
                ));
            }
        }
        if leaves.is_empty() {
            return Err(format!("empty unit-enum declaration: {parent}"));
        }
        self.0.insert(parent.to_owned(), leaves);
        Ok(())
    }
}
