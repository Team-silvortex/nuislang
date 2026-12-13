use std::collections::BTreeMap;

use crate::{
    BranchEffectAction, BranchEffectActionCapability, ExecutionState, Node,
    PlannedBranchEffectAction, PlannedBranchEffectOperand, Resource, Value, YirResultFamily,
    YirValueOwnership,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstructionSemantics {
    pub dependencies: Vec<String>,
    pub has_effect: bool,
}

/// Domain-owned parameter declaration, checked against the common function table.
pub struct FunctionParameterContract {
    pub index: usize,
    pub ty: String,
    pub ownership: YirValueOwnership,
}

impl InstructionSemantics {
    pub fn pure(dependencies: Vec<String>) -> Self {
        Self {
            dependencies,
            has_effect: false,
        }
    }

    pub fn effect(dependencies: Vec<String>) -> Self {
        Self {
            dependencies,
            has_effect: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProviderCompletionRegistration {
    pub family: YirResultFamily,
    pub clock_domain: &'static str,
    pub evidence_policy: ProviderCompletionEvidencePolicy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderCompletionEvidencePolicy {
    RuntimeOrderAllowed,
    PhysicalFenceRequired,
}

impl ProviderCompletionRegistration {
    pub const fn new(family: YirResultFamily, clock_domain: &'static str) -> Self {
        Self {
            family,
            clock_domain,
            evidence_policy: ProviderCompletionEvidencePolicy::RuntimeOrderAllowed,
        }
    }

    pub const fn physical_fence_required(
        family: YirResultFamily,
        clock_domain: &'static str,
    ) -> Self {
        Self {
            family,
            clock_domain,
            evidence_policy: ProviderCompletionEvidencePolicy::PhysicalFenceRequired,
        }
    }
}

/// Cooperative reference execution. Each resume and nested function call shares
/// the caller's fuel; a resume must bound its own private work.
pub trait RegisteredExecution {
    fn resume(
        &mut self,
        state: &mut ExecutionState,
        call_result: Option<Value>,
    ) -> Result<RegisteredExecutionStep, String>;
}

pub enum RegisteredExecutionStep {
    Continue,
    Call {
        function: String,
        arguments: Vec<Value>,
    },
    Complete(Value),
}

/// An uncommitted submission either caused the abort or was discarded while
/// draining the failed invocation. Neither outcome is a successful completion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScalarRetirement {
    Failed,
    Drained,
}

/// Provider-owned scalar projection of a borrowed, read-only word interval.
pub type ScalarWindowReader = fn(&[i64]) -> Result<i64, String>;
/// Apply a successful instruction result to its private output interval.
pub type ScalarWindowWriter = fn(&mut [i64], i64) -> Result<(), String>;

/// An opt-in device operation with only i64 inputs, an i64 result and trace
/// events. Submission and receipt belong to the calling lane; execute runs on
/// an isolated worker and never borrows the caller's execution state.
pub trait ScalarWorker: Send + Sync {
    fn submit(&self) -> Result<(), String>;
    fn read_window(&self, _start: usize, _words: &[i64]) -> Result<i64, String> {
        Err("worker does not support read-only windows".into())
    }
    /// Called on the worker after a checked immutable Data read. The device
    /// gets the scalar only; it cannot retain a lease in its own state.
    fn shared_read(
        &self,
        _kind: crate::SharedKind,
        _index: usize,
        _value: i64,
    ) -> Result<(), String> {
        Ok(())
    }
    fn execute_scalar(
        &self,
        node: &Node,
        resource: &Resource,
        state: &mut ExecutionState,
        output: Option<&mut [i64]>,
    ) -> Result<i64, String>;
    /// Only the coordinator may publish the written slice, after its Data export.
    fn publish_window(&self, start: usize, words: &[i64]) -> Result<(), String>;
    fn complete(&self) -> Result<(), String>;
    fn retire(&self, reason: ScalarRetirement) -> Result<(), String>;
}

pub trait RegisteredMod: Send + Sync {
    fn module_name(&self) -> &'static str;

    fn scalar_window_reader(&self) -> Option<ScalarWindowReader> {
        None
    }

    fn scalar_window_writer(&self) -> Option<ScalarWindowWriter> {
        None
    }

    fn scalar_worker(&self) -> Option<&dyn ScalarWorker> {
        None
    }

    fn provider_completion_registration(
        &self,
        _node: &Node,
    ) -> Option<ProviderCompletionRegistration> {
        None
    }

    fn branch_effect_action_capabilities(&self) -> &'static [BranchEffectActionCapability] {
        &[]
    }

    fn describe(&self, node: &Node, resource: &Resource) -> Result<InstructionSemantics, String>;

    fn function_parameter(
        &self,
        _node: &Node,
        _resource: &Resource,
    ) -> Result<Option<FunctionParameterContract>, String> {
        Ok(None)
    }

    /// Validate an already evaluated argument before changing a call frame.
    fn validate_function_argument(
        &self,
        _node: &Node,
        _resource: &Resource,
        _value: &Value,
    ) -> Result<(), String> {
        Ok(())
    }

    fn begin_execution(
        &self,
        _node: &Node,
        _resource: &Resource,
        _state: &ExecutionState,
    ) -> Result<Option<Box<dyn RegisteredExecution>>, String> {
        Ok(None)
    }

    fn execute(
        &self,
        node: &Node,
        resource: &Resource,
        state: &mut ExecutionState,
    ) -> Result<Value, String>;

    /// Observe a successfully executed node inside a function. A returned value
    /// exits only that invocation; this hook must not execute work or reset fuel.
    fn function_exit(
        &self,
        _node: &Node,
        _resource: &Resource,
        _state: &ExecutionState,
    ) -> Result<Option<Value>, String> {
        Ok(None)
    }

    fn execute_branch_effect_action(
        &self,
        action: &BranchEffectAction<'_>,
        _parent: &Node,
        _resource: &Resource,
        _state: &mut ExecutionState,
    ) -> Result<Value, String> {
        Err(format!(
            "registered mod `{}` does not implement branch action `{}`",
            self.module_name(),
            action.instruction
        ))
    }
}

#[derive(Default)]
pub struct ModRegistry {
    mods: BTreeMap<String, Box<dyn RegisteredMod>>,
}

impl ModRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register<M>(&mut self, module: M)
    where
        M: RegisteredMod + 'static,
    {
        self.mods
            .insert(module.module_name().to_owned(), Box::new(module));
    }

    pub fn lookup(&self, name: &str) -> Option<&dyn RegisteredMod> {
        self.mods.get(name).map(|module| module.as_ref())
    }

    /// Move an admitted implementation into a session-local adapter.
    pub fn remove(&mut self, name: &str) -> Option<Box<dyn RegisteredMod>> {
        self.mods.remove(name)
    }

    pub fn provider_completion_registration(
        &self,
        node: &Node,
    ) -> Option<ProviderCompletionRegistration> {
        self.lookup(&node.op.module)?
            .provider_completion_registration(node)
    }

    pub fn provider_completion_family(&self, node: &Node) -> Option<YirResultFamily> {
        self.provider_completion_registration(node)
            .map(|registration| registration.family)
    }

    pub fn branch_effect_action_capability(
        &self,
        module: &str,
        instruction: &str,
    ) -> Option<&'static BranchEffectActionCapability> {
        self.lookup(module)?
            .branch_effect_action_capabilities()
            .iter()
            .find(|capability| capability.instruction == instruction)
    }

    pub fn plan_branch_effect_action(
        &self,
        module: &str,
        instruction: &str,
        operand_values: Vec<String>,
    ) -> Result<PlannedBranchEffectAction, String> {
        let capability = self
            .branch_effect_action_capability(module, instruction)
            .ok_or_else(|| format!("unregistered branch action `{module}.{instruction}`"))?;
        if operand_values.len() != capability.operand_accesses.len() {
            return Err(format!(
                "branch action `{module}.{instruction}` expects {} operands, got {}",
                capability.operand_accesses.len(),
                operand_values.len()
            ));
        }
        let operands = capability
            .operand_accesses
            .iter()
            .copied()
            .zip(operand_values)
            .map(|(access, value)| PlannedBranchEffectOperand { access, value })
            .collect();
        Ok(PlannedBranchEffectAction {
            module: capability.module.to_owned(),
            instruction: capability.instruction.to_owned(),
            result: capability.result,
            operands,
        })
    }
}
