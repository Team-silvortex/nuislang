use yir_core::{YirFunctionParameter, YirValueOwnership};

use super::*;
mod initialization;

/// One explicit function call. Events/frames are per-call; completion witnesses
/// are a snapshot of the current context, not a history of every invocation.
#[derive(Debug)]
pub struct FunctionInvocation {
    pub value: Value,
    pub trace: ExecutionTrace,
}

/// A verified reference-execution context shared by independent host calls.
///
/// Ordinary construction runs all global nodes once, but never invokes entry
/// functions. Root-scoped construction explicitly selects a dependency closure.
/// Heap and provider clock state persist; function locals and delivered traces do
/// not. Ordinary calls admit scalars only. Worker graphs can also receive a
/// checked immutable word or a routed window, never a raw capability.
/// Errors do not roll back effects. The caller is responsible for fault policy.
pub struct FunctionSession<'a> {
    engine: ExecutionEngine<'a>,
    admitted_functions: Option<BTreeSet<String>>,
}

enum Arguments<'a> {
    Scalars(Vec<Value>),
    WorkerInput(Value),
    Writes(&'a mut yir_core::OrderedWindows),
}

impl<'a> FunctionSession<'a> {
    pub fn new(module: &'a YirModule, registry: &'a ModRegistry) -> Result<Self, String> {
        Self::initialize(module, registry, None, None)
    }

    /// Bound global-node execution separately from later invocations. Verification
    /// and registered operations are not preempted by this reference-executor fuel.
    pub fn new_budgeted(
        module: &'a YirModule,
        registry: &'a ModRegistry,
        max_steps: usize,
    ) -> Result<Self, String> {
        Self::initialize(module, registry, Some(max_steps), None)
    }

    /// Explicit root-scoped initialization, rather than whole-module startup.
    /// Only globals in the static callback/dependency closure execute. Ordering
    /// dependencies remain roots; unrelated functions cannot be invoked later.
    pub fn new_rooted_budgeted(
        module: &'a YirModule,
        registry: &'a ModRegistry,
        roots: &[&str],
        max_steps: usize,
    ) -> Result<Self, String> {
        Self::initialize(module, registry, Some(max_steps), Some(roots))
    }

    fn initialize(
        module: &'a YirModule,
        registry: &'a ModRegistry,
        max_steps: Option<usize>,
        roots: Option<&[&str]>,
    ) -> Result<Self, String> {
        let (mut engine, order) = ExecutionEngine::prepare(module, registry)?;
        let closure = roots
            .map(|roots| initialization::rooted_nodes(module, registry, roots))
            .transpose()?;
        engine.remaining_steps = max_steps;
        let bodies = module
            .functions
            .iter()
            .flat_map(|function| &function.body_nodes)
            .collect::<BTreeSet<_>>();
        let mut delayed = BTreeMap::new();
        for node in order {
            if !bodies.contains(&node)
                && closure
                    .as_ref()
                    .is_none_or(|(nodes, _)| nodes.contains(&node))
            {
                engine.execute_named_node(&node, &mut delayed)?;
            }
        }
        reject_remaining_delayed(&delayed)?;
        engine.remaining_steps = None;
        Ok(Self {
            engine,
            admitted_functions: closure.map(|(_, functions)| functions),
        })
    }

    pub fn invoke(
        &mut self,
        name: &str,
        arguments: Vec<Value>,
    ) -> Result<FunctionInvocation, String> {
        self.invoke_with_limit(name, Arguments::Scalars(arguments), None)
    }

    pub fn invoke_worker_word(
        &mut self,
        name: &str,
        view: yir_core::SharedWord,
    ) -> Result<FunctionInvocation, String> {
        self.invoke_with_limit(name, Arguments::WorkerInput(Value::SharedWord(view)), None)
    }

    pub fn invoke_worker_windows(
        &mut self,
        name: &str,
        windows: yir_core::SharedWindows,
    ) -> Result<FunctionInvocation, String> {
        self.invoke_with_limit(
            name,
            Arguments::WorkerInput(Value::SharedWindows(windows)),
            None,
        )
    }

    /// Failure consumes the owner rather than exposing uncommitted writes.
    /// Scoped worker borrows have all ended before ownership is returned.
    pub fn invoke_worker_writes(
        &mut self,
        name: &str,
        mut windows: yir_core::OrderedWindows,
    ) -> Result<(FunctionInvocation, yir_core::HeapBuffer), String> {
        let call = self.invoke_with_limit(name, Arguments::Writes(&mut windows), None)?;
        Ok((call, windows.into_buffer()))
    }

    /// Charge one step before each scoped function entry and graph node,
    /// sharing the budget across nested calls and scoped loop iterations.
    /// This is not a wall-time limit or preemption of a registered executor:
    /// a provider's internal work, blocking and allocation need its own limits.
    /// Exhaustion preserves already performed effects and drains this call's trace.
    pub fn invoke_budgeted(
        &mut self,
        name: &str,
        arguments: Vec<Value>,
        max_steps: usize,
    ) -> Result<FunctionInvocation, String> {
        self.invoke_with_limit(name, Arguments::Scalars(arguments), Some(max_steps))
    }

    fn invoke_with_limit(
        &mut self,
        name: &str,
        arguments: Arguments<'_>,
        max_steps: Option<usize>,
    ) -> Result<FunctionInvocation, String> {
        if self
            .admitted_functions
            .as_ref()
            .is_some_and(|functions| !functions.contains(name))
        {
            return Err(format!(
                "function `{name}` is outside the admitted session roots"
            ));
        }
        let function = self
            .engine
            .module
            .functions
            .iter()
            .find(|function| function.name == name)
            .ok_or_else(|| format!("unknown session function `{name}`"))?;
        Self::validate_function(function)?;
        if !matches!(arguments, Arguments::Scalars(_))
            && (!self.engine.worker_functions.contains(name)
                || !matches!(function.parameters.as_slice(), [p]
                    if p.ty == "i64" && p.ownership == YirValueOwnership::Value))
        {
            return Err("shared input requires a single-input i64 worker graph".into());
        }
        let (arguments, writes) = match arguments {
            Arguments::Scalars(values) => {
                Self::validate_arguments(&function.parameters, &values)?;
                (values, None)
            }
            Arguments::WorkerInput(input) => (vec![input], None),
            Arguments::Writes(owner) => (vec![Value::WriteWindowInput], Some(owner)),
        };
        let result_type = function.result.as_ref().unwrap().ty.clone();
        self.engine.remaining_steps = max_steps;
        let result = self
            .engine
            .execute_function_with_windows(name, arguments, writes);
        self.engine.remaining_steps = None;
        // Drain even on failure: a failed callback must not retain frame history.
        let trace = self.take_trace();
        let value = result?;
        let compatible = scalar_matches(&result_type, &value)
            || matches!(&value, Value::Struct(value) if value.type_name == result_type);
        if !compatible || !scalar_tree(&value) {
            return Err(format!(
                "session function `{name}` returned an incompatible scalar-state value"
            ));
        }
        Ok(FunctionInvocation { value, trace })
    }

    /// Preflight a boundary without executing any nodes.
    pub fn validate_function(function: &YirFunction) -> Result<(), String> {
        yir_core::validate_session_function(function)
    }

    pub fn validate_arguments(
        parameters: &[YirFunctionParameter],
        arguments: &[Value],
    ) -> Result<(), String> {
        if parameters.len() != arguments.len() {
            return Err(format!(
                "session expects {} scalar arguments, got {}",
                parameters.len(),
                arguments.len()
            ));
        }
        for (parameter, argument) in parameters.iter().zip(arguments) {
            if parameter.ownership != YirValueOwnership::Value
                || !scalar_matches(&parameter.ty, argument)
            {
                return Err(format!(
                    "session parameter `{}` expects value-owned `{}`",
                    parameter.name, parameter.ty
                ));
            }
        }
        Ok(())
    }

    fn take_trace(&mut self) -> ExecutionTrace {
        ExecutionTrace {
            events: std::mem::take(&mut self.engine.state.events),
            lane_events: std::mem::take(&mut self.engine.state.lane_events),
            lane_steps: std::mem::take(&mut self.engine.lane_steps),
            // Persistent values are not an exported snapshot of resource handles.
            values: BTreeMap::new(),
            presented_frames: self.engine.state.take_presented_frames(),
            provider_completion_witnesses: self
                .engine
                .state
                .provider_completion_witnesses()
                .clone(),
        }
    }
}

fn scalar_matches(ty: &str, value: &Value) -> bool {
    matches!(
        (ty, value),
        ("bool", Value::Bool(_))
            | ("i32", Value::I32(_))
            | ("i64", Value::Int(_))
            | ("f32", Value::F32(_))
            | ("f64", Value::F64(_))
    )
}

fn scalar_tree(value: &Value) -> bool {
    match value {
        Value::Bool(_) | Value::I32(_) | Value::Int(_) | Value::F32(_) | Value::F64(_) => true,
        Value::Struct(value) => {
            let mut fields = BTreeSet::new();
            !value.type_name.is_empty()
                && value.fields.iter().all(|(name, value)| {
                    !name.is_empty()
                        && !name.contains('.')
                        && fields.insert(name)
                        && scalar_tree(value)
                })
        }
        _ => false,
    }
}
