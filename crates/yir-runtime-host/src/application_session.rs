use crate::application_failure::FailureState;
use yir_core::{ApplicationFailureKind, ModRegistry, Value, YirModule};
use yir_exec::{ExecutionTrace, FunctionSession};

mod boundary;
mod execution;
mod state_shape;
use boundary::SessionBoundary;
use execution::SessionExecution;

pub use yir_core::{ApplicationSessionEntries, APPLICATION_SESSION_CONTRACT};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplicationSessionPhase {
    Open,
    Faulted,
    Closed,
}

/// Host transport for a Nuis-owned scalar aggregate, not an application policy.
///
/// Each event calls one helper in the same verified execution context. No main
/// entry replay occurs. The caller must explicitly close; Drop does not run Nuis
/// code. A failed event stops event delivery, but permits one close attempt with
/// the last accepted scalar state. Effects are never rolled back or retried.
/// Resource handles in state are not part of this boundary. Native scalar
/// dispatch is an explicit static binding, never a reference fallback.
/// Window/parent pumps remain separate adapters.
pub struct ApplicationSession<'a> {
    execution: SessionExecution<'a>,
    boundary: SessionBoundary<'a>,
    state: Value,
    phase: ApplicationSessionPhase,
    close_error: Option<String>,
    event_error: Option<String>,
    failures: FailureState,
}

impl<'a> ApplicationSession<'a> {
    /// Explicit native selection shares lifecycle policy with reference sessions,
    /// but does not construct an interpreter or run unrelated global/main nodes.
    pub fn open_native_registered(
        module: &'a YirModule,
        id: &str,
        binding: crate::NativeSessionBindings<'a>,
        arguments: Vec<Value>,
    ) -> Result<(Self, ExecutionTrace), String> {
        let binding = binding.admit(module, id)?;
        let registration = yir_core::registered_application_session(module, id)?;
        let boundary = SessionBoundary::bind(module, registration.entries())?;
        FunctionSession::validate_arguments(&boundary.open.parameters, &arguments)?;
        let mut execution = SessionExecution::Native(binding);
        let opened = execution.invoke(&boundary.open.name, arguments, None)?;
        let state = boundary.normalize_state(opened.value)?;
        Ok((
            Self {
                execution,
                boundary,
                state,
                phase: ApplicationSessionPhase::Open,
                close_error: None,
                event_error: None,
                failures: FailureState::default(),
            },
            opened.trace,
        ))
    }

    pub fn open_registered(
        module: &'a YirModule,
        registry: &'a ModRegistry,
        id: &str,
        arguments: Vec<Value>,
    ) -> Result<(Self, ExecutionTrace), String> {
        let registration = yir_core::registered_application_session(module, id)?;
        Self::open(module, registry, registration.entries(), arguments)
    }

    pub fn open(
        module: &'a YirModule,
        registry: &'a ModRegistry,
        entries: ApplicationSessionEntries<'_>,
        arguments: Vec<Value>,
    ) -> Result<(Self, ExecutionTrace), String> {
        Self::open_with_failures(
            module,
            registry,
            entries,
            arguments,
            FailureState::default(),
        )
    }

    pub(crate) fn open_with_failures(
        module: &'a YirModule,
        registry: &'a ModRegistry,
        entries: ApplicationSessionEntries<'_>,
        arguments: Vec<Value>,
        failures: FailureState,
    ) -> Result<(Self, ExecutionTrace), String> {
        Self::open_with_limit(module, registry, entries, arguments, failures, None, false)
    }

    /// Give initialization and open their own step budgets, without replaying
    /// either when this session later receives an outcome.
    pub fn open_registered_budgeted(
        module: &'a YirModule,
        registry: &'a ModRegistry,
        id: &str,
        arguments: Vec<Value>,
        max_steps: usize,
    ) -> Result<(Self, ExecutionTrace), String> {
        let registration = yir_core::registered_application_session(module, id)?;
        Self::open_with_limit(
            module,
            registry,
            registration.entries(),
            arguments,
            FailureState::default(),
            Some(max_steps),
            false,
        )
    }

    /// Opt into root-scoped globals for these three registered callbacks. This
    /// is not whole-module initialization with selected effects silently dropped.
    pub fn open_registered_rooted_budgeted(
        module: &'a YirModule,
        registry: &'a ModRegistry,
        id: &str,
        arguments: Vec<Value>,
        max_steps: usize,
    ) -> Result<(Self, ExecutionTrace), String> {
        let registration = yir_core::registered_application_session(module, id)?;
        Self::open_with_limit(
            module,
            registry,
            registration.entries(),
            arguments,
            FailureState::default(),
            Some(max_steps),
            true,
        )
    }

    fn open_with_limit(
        module: &'a YirModule,
        registry: &'a ModRegistry,
        entries: ApplicationSessionEntries<'_>,
        arguments: Vec<Value>,
        failures: FailureState,
        max_steps: Option<usize>,
        rooted: bool,
    ) -> Result<(Self, ExecutionTrace), String> {
        let boundary = SessionBoundary::bind(module, entries)?;
        FunctionSession::validate_arguments(&boundary.open.parameters, &arguments)?;
        let mut execution = match max_steps {
            Some(limit) if rooted => FunctionSession::new_rooted_budgeted(
                module,
                registry,
                &[entries.open, entries.event, entries.close],
                limit,
            )?,
            Some(limit) => FunctionSession::new_budgeted(module, registry, limit)?,
            None => FunctionSession::new(module, registry)?,
        };
        let opened = match max_steps {
            Some(limit) => execution.invoke_budgeted(&boundary.open.name, arguments, limit),
            None => execution.invoke(&boundary.open.name, arguments),
        }
        .inspect_err(|_| failures.record(ApplicationFailureKind::Callback))?;
        let state = boundary
            .normalize_state(opened.value)
            .inspect_err(|_| failures.record(ApplicationFailureKind::Callback))?;
        Ok((
            Self {
                execution: SessionExecution::Reference(execution),
                boundary,
                state,
                phase: ApplicationSessionPhase::Open,
                close_error: None,
                event_error: None,
                failures,
            },
            opened.trace,
        ))
    }

    pub fn state(&self) -> &Value {
        &self.state
    }

    pub fn phase(&self) -> ApplicationSessionPhase {
        self.phase
    }

    pub fn failure_kind(&self) -> ApplicationFailureKind {
        self.failures.kind()
    }

    pub(crate) fn record_host_failure(&mut self, kind: ApplicationFailureKind) {
        if self.phase != ApplicationSessionPhase::Closed {
            self.failures.record(kind);
            self.phase = ApplicationSessionPhase::Faulted;
            self.event_error
                .get_or_insert_with(|| "application host requested failed cleanup".to_owned());
        }
    }

    /// Cleanup may succeed after a failed event, but that is not a successful
    /// application lifecycle and must not authorize provider evidence persistence.
    pub fn completion_status(&self) -> Result<(), String> {
        if self.phase != ApplicationSessionPhase::Closed {
            return Err("application session was not explicitly closed".to_owned());
        }
        if let (Some(event), Some(close)) = (&self.event_error, &self.close_error) {
            return Err(format!(
                "application session did not complete successfully: {event}; cleanup failed: {close}"
            ));
        }
        if let Some(error) = self.event_error.as_ref().or(self.close_error.as_ref()) {
            return Err(format!(
                "application session did not complete successfully: {error}"
            ));
        }
        if self.failure_kind().is_failure() {
            return Err("application session retained a producer failure".to_owned());
        }
        Ok(())
    }

    pub(crate) fn preflight(
        module: &YirModule,
        entries: ApplicationSessionEntries<'_>,
        arguments: &[Value],
    ) -> Result<(), String> {
        let boundary = SessionBoundary::bind(module, entries)?;
        FunctionSession::validate_arguments(&boundary.open.parameters, arguments)
    }

    pub fn event(&mut self, arguments: Vec<Value>) -> Result<ExecutionTrace, String> {
        self.deliver_event(arguments, None, |_| true)
    }

    /// Deliver a synchronous event against the current input or a candidate snapshot.
    /// Replacement State is accepted on one presentation. The input is retained only
    /// after delivery succeeds. The caller must stop on error, never retry effects.
    pub fn deliver_input_event(
        &mut self,
        arguments: Vec<Value>,
        replacement: Option<Box<[u8]>>,
        deliver: impl FnOnce(&Value, &ExecutionTrace) -> Result<(), String>,
    ) -> Result<(), String> {
        let Some(bytes) = replacement else {
            let trace = self.event(arguments)?;
            return deliver(self.state(), &trace);
        };
        yir_core::session_input_bytes::try_replacement(bytes, || {
            let trace = self.replacement_event(arguments)?;
            if trace.presented_frames.len() > 1 {
                return Err("replacement event must present at most one frame".into());
            }
            deliver(self.state(), &trace)?;
            Ok(!trace.presented_frames.is_empty())
        })
    }

    /// A staged document can replace scalar state only with its own single presentation.
    /// The trace still reaches the transport; effects are never retried or rolled back.
    pub(crate) fn replacement_event(
        &mut self,
        arguments: Vec<Value>,
    ) -> Result<ExecutionTrace, String> {
        self.deliver_event(arguments, None, |trace| trace.presented_frames.len() == 1)
    }

    /// An ordinary parent-owned event with explicit reference-executor fuel.
    /// Exhaustion faults the session without rolling back effects or statefully
    /// retrying it. Registered operations retain their own execution limits.
    pub fn event_budgeted(
        &mut self,
        arguments: Vec<Value>,
        max_steps: usize,
    ) -> Result<ExecutionTrace, String> {
        self.deliver_event(arguments, Some(max_steps), |_| true)
    }

    fn deliver_event(
        &mut self,
        arguments: Vec<Value>,
        max_steps: Option<usize>,
        commit: impl FnOnce(&ExecutionTrace) -> bool,
    ) -> Result<ExecutionTrace, String> {
        if self.phase != ApplicationSessionPhase::Open {
            return Err(format!(
                "application session cannot deliver an event while {:?}",
                self.phase
            ));
        }
        self.execution.admit_limit(max_steps)?;
        let arguments =
            self.boundary
                .call_arguments(&self.state, self.boundary.event, arguments)?;
        let result = self
            .execution
            .invoke(&self.boundary.event.name, arguments, max_steps);
        match result.and_then(|mut invocation| {
            invocation.value = self.boundary.normalize_state(invocation.value)?;
            Ok(invocation)
        }) {
            Ok(invocation) => {
                if commit(&invocation.trace) {
                    self.state = invocation.value;
                }
                Ok(invocation.trace)
            }
            Err(error) => {
                self.phase = ApplicationSessionPhase::Faulted;
                self.failures.record(ApplicationFailureKind::Callback);
                self.event_error = Some(error.clone());
                Err(error)
            }
        }
    }

    /// Close at most once, including a failed close. Repeated success is a no-op;
    /// repeated failure returns the original error without re-executing teardown.
    pub fn close(&mut self, arguments: Vec<Value>) -> Result<Option<ExecutionTrace>, String> {
        self.close_with_limit(arguments, None)
    }

    pub fn close_budgeted(
        &mut self,
        arguments: Vec<Value>,
        max_steps: usize,
    ) -> Result<Option<ExecutionTrace>, String> {
        self.close_with_limit(arguments, Some(max_steps))
    }

    fn close_with_limit(
        &mut self,
        arguments: Vec<Value>,
        max_steps: Option<usize>,
    ) -> Result<Option<ExecutionTrace>, String> {
        if self.phase == ApplicationSessionPhase::Closed {
            return match &self.close_error {
                Some(error) => Err(error.clone()),
                None => Ok(None),
            };
        }
        self.execution.admit_limit(max_steps)?;
        let arguments =
            self.boundary
                .call_arguments(&self.state, self.boundary.close, arguments)?;
        self.phase = ApplicationSessionPhase::Closed;
        let result = self
            .execution
            .invoke(&self.boundary.close.name, arguments, max_steps);
        match result.and_then(|mut invocation| {
            invocation.value = self.boundary.normalize_state(invocation.value)?;
            Ok(invocation)
        }) {
            Ok(invocation) => {
                self.state = invocation.value;
                Ok(Some(invocation.trace))
            }
            Err(error) => {
                self.close_error = Some(error.clone());
                self.failures.record(ApplicationFailureKind::Callback);
                Err(error)
            }
        }
    }
}
