//! Sealed, single-entry host YIR images with statically admitted scalar devices.
//! The image selects implementations but cannot add an implementation to the catalog.
use nuis_artifact::{nsb, nustar, ClockDomain, ClockProtocol};
use std::{
    collections::BTreeSet,
    path::Path,
    sync::{Arc, Mutex},
};
pub use yir_core::{HeapBuffer, SharedKind, WindowAccess};
use yir_core::{
    ModRegistry, RegisteredMod, SharedWindows, SharedWord, Value, WriteWindows, YirModule,
};

#[path = "device_image_clock.rs"]
mod clock;
use clock::{Clocked, Tick};
#[path = "device_image_flow.rs"]
mod flow;
pub use flow::DeviceFlow;
#[path = "device_image_frames.rs"]
mod frames;
pub use frames::{FrameEvent, MAX_FRAMES_IN_FLIGHT};
#[path = "device_image_pool.rs"]
mod pool;
pub use pool::{FrameBufferPool, PooledFrame};

pub struct DeviceRegistration {
    /// Canonical manifest text compiled into the provider, not a filesystem path.
    pub manifest: &'static str,
    pub implementation_format: &'static str,
    /// Pure admission/decoding only. Execution starts after all providers are bound.
    pub bind: fn(&YirModule, &[u8]) -> Result<Box<dyn RegisteredMod>, String>,
}

impl DeviceRegistration {
    fn field(&self, key: &str) -> Result<&str, String> {
        self.manifest
            .lines()
            .filter_map(|line| line.split_once(" = "))
            .find(|(name, _)| *name == key)
            .and_then(|(_, v)| v.strip_prefix('"')?.strip_suffix('"'))
            .filter(|v| !v.is_empty())
            .ok_or_else(|| format!("invalid static registration field: {key}"))
    }

    fn admit(
        &self,
        graph: &YirModule,
        domain: &ClockDomain,
        backend: &nsb::Backend<'_>,
    ) -> Result<Box<dyn RegisteredMod>, String> {
        let binary = nustar::decode(backend.bytes, Path::new("<embedded.nustar>"))?;
        if binary.abi_tag != "nustar-abi-v1"
            || binary.machine_arch != nustar::current_machine_arch()
            || binary.machine_os != nustar::current_machine_os()
            || binary.object_format != nustar::current_object_format()
            || binary.calling_abi != nustar::current_calling_abi()
        {
            return Err(format!("device ABI mismatch: {}", domain.package_id));
        }
        let target = format!("unit_types = [\"{}\"]", backend.target);
        if !binary.manifest.lines().eq(self.manifest.lines())
            || binary.implementation_format != self.implementation_format
            || backend.format != "nustar-binary-v1"
            || backend.domain != self.field("domain_family")?
            || backend.family != self.field("frontend")?
            || !self.manifest.lines().any(|line| line == target)
        {
            return Err(format!(
                "device registration mismatch: {}",
                domain.package_id
            ));
        }
        if domain.clock_domain_id != self.field("clock_domain_id")?
            || domain.clock_kind != self.field("clock_kind")?
            || domain.clock_resolution != self.field("clock_resolution")?
            || domain.clock_epoch_kind != self.field("clock_epoch_kind")?
            || domain.clock_bridge_default != self.field("clock_bridge_default")?
        {
            return Err(format!("device clock mismatch: {}", domain.package_id));
        }
        let device = (self.bind)(graph, binary.implementation_blob)?;
        if device.module_name() != backend.domain {
            return Err(format!("wrong implementation for {}", domain.package_id));
        }
        Ok(device)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct DeviceCall {
    pub value: i64,
    /// The original allocation, returned only after all writes commit and join.
    pub buffer: Option<HeapBuffer>,
    pub effects: Vec<String>,
    pub clock_events: Vec<String>,
}

/// An invocation moves the allocation into the frame. Only immutable views
/// or routing markers cross Data; a write lease is never a cloneable value.
pub struct DeviceInput(Input);

enum Input {
    Scalar(i64),
    Shared(SharedWord),
    Windows(SharedWindows),
    Writes(WriteWindows),
}

impl DeviceInput {
    pub fn scalar(value: i64) -> Self {
        Self(Input::Scalar(value))
    }

    pub fn buffer(buffer: HeapBuffer, index: usize) -> Result<Self, String> {
        SharedWord::buffer(buffer, index).map(|view| Self(Input::Shared(view)))
    }

    pub fn bytes(words: Vec<i64>, index: usize) -> Result<Self, String> {
        SharedWord::bytes(words, index).map(|view| Self(Input::Shared(view)))
    }

    /// One half-open i64 word range per registered reader. Different readers
    /// may overlap; each provider defines how its slice becomes an operand.
    pub fn buffer_windows<S: Into<String>>(
        buffer: HeapBuffer,
        windows: impl IntoIterator<Item = (S, std::ops::Range<usize>)>,
    ) -> Result<Self, String> {
        SharedWindows::buffer(buffer, windows).map(|routes| Self(Input::Windows(routes)))
    }

    /// Each registered reader also writes its own non-overlapping interval.
    pub fn buffer_writes<S: Into<String>>(
        buffer: HeapBuffer,
        windows: impl IntoIterator<Item = (S, std::ops::Range<usize>)>,
    ) -> Result<Self, String> {
        WriteWindows::buffer(buffer, windows).map(|owner| Self(Input::Writes(owner)))
    }

    /// A mixed binding is admitted against the image's verified clock at invocation.
    pub fn buffer_mixed<S: Into<String>>(
        buffer: HeapBuffer,
        windows: impl IntoIterator<Item = (S, WindowAccess, std::ops::Range<usize>)>,
    ) -> Result<Self, String> {
        WriteWindows::mixed(buffer, windows).map(|owner| Self(Input::Writes(owner)))
    }
}

/// Input reads, Computed and ComputeFailed run on the worker before its receipt.
/// Other events run on the coordinator, never under the clock lock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceEvent<'a> {
    /// The worker has pinned only its own range, just before the provider reads it.
    WindowBorrowed {
        family: &'a str,
        start: usize,
        words: &'a [i64],
    },
    SharedRead {
        family: &'a str,
        kind: SharedKind,
        index: usize,
        value: i64,
    },
    Computed(&'a str),
    ComputeFailed(&'a str),
    /// First failed submission or receipt. Other workers may still be live.
    Failed(&'a str),
    /// The unaccepted worker has exited. Its result was not published.
    Drained(&'a str),
    DataCommitted(&'a str),
    /// This branch's Data commit makes its written interval visible.
    WindowPublished {
        family: &'a str,
        start: usize,
        words: &'a [i64],
    },
    CpuJoin,
    /// All worker leases ended. Successful writes return the owner; otherwise it is dropped.
    ResourceReleased(SharedKind),
    /// The invocation has restored its caller's frame, including on error.
    FrameReleased,
}

type Observer = Arc<dyn Fn(DeviceEvent<'_>) + Send + Sync>;

pub struct DeviceImage {
    graph: YirModule,
    providers: Vec<Arc<dyn RegisteredMod>>,
    clock: Tick,
}

struct DeviceSession<'a> {
    graph: &'a YirModule,
    registry: ModRegistry,
    tick: Arc<Mutex<Tick>>,
}

fn bind_devices(
    graph: &YirModule,
    clock: &ClockProtocol,
    backends: &[nsb::Backend<'_>],
    catalog: &[DeviceRegistration],
) -> Result<Vec<Arc<dyn RegisteredMod>>, String> {
    let mut registry = ModRegistry::new();
    if !yir_verify::register_static_nustar_semantics("cpu.yir.lowering.v1", &mut registry) {
        return Err("CPU semantics unavailable".into());
    }
    let cpu = registry.remove("cpu").ok_or("missing CPU registration")?;
    let mut providers: Vec<Arc<dyn RegisteredMod>> = vec![cpu.into(), Arc::new(yir_core::DataMod)];
    let mut families = BTreeSet::from(["cpu", "data"]);
    let mut packages = BTreeSet::new();
    let mut clocks = BTreeSet::new();
    if backends.len() != clock.domains.len() {
        return Err("backend and clock domain counts disagree".into());
    }
    for domain in &clock.domains {
        let family = domain.domain_family.as_str();
        if !families.insert(family)
            || !packages.insert(&domain.package_id)
            || !clocks.insert(&domain.clock_domain_id)
        {
            return Err(format!("duplicate or reserved domain: {family}"));
        }
        let mut candidates = catalog
            .iter()
            .filter(|entry| entry.field("package_id") == Ok(&domain.package_id));
        let registration = candidates
            .next()
            .ok_or_else(|| format!("unregistered package: {}", domain.package_id))?;
        if candidates.next().is_some() {
            return Err(format!("ambiguous package: {}", domain.package_id));
        }
        let backend = backends
            .iter()
            .find(|b| b.domain == family)
            .ok_or_else(|| format!("missing image backend for {family}"))?;
        let provider = registration.admit(graph, domain, backend)?;
        providers.push(provider.into());
    }
    Ok(providers)
}

impl DeviceSession<'_> {
    fn validate_windows<'a>(
        &self,
        routes: impl Iterator<Item = &'a str>,
        readers: &BTreeSet<String>,
        write: Option<&WriteWindows>,
    ) -> Result<(), String> {
        if !routes.eq(readers.iter().map(String::as_str)) {
            return Err("Buffer windows must match all Data readers".into());
        }
        for family in readers {
            let provider = self.registry.lookup(family).ok_or("missing device")?;
            if provider.scalar_window_reader().is_none() {
                return Err(format!("device {family} does not accept Buffer windows"));
            }
            if write.is_some_and(|input| input.writes(family))
                && provider.scalar_window_writer().is_none()
            {
                return Err(format!("device {family} does not accept Buffer writes"));
            }
        }
        Ok(())
    }
}

impl DeviceImage {
    // Share admitted programs, never a running clock, frame or Data state.
    fn session(&self, observer: Option<Observer>) -> DeviceSession<'_> {
        let mut clock = self.clock.clone();
        clock.observer = observer;
        let workers = clock.needs_workers();
        let tick = Arc::new(Mutex::new(clock));
        let mut registry = ModRegistry::new();
        for provider in &self.providers {
            let worker = workers && !matches!(provider.module_name(), "cpu" | "data");
            registry.register(Clocked(provider.clone(), tick.clone(), worker));
        }
        DeviceSession {
            graph: &self.graph,
            registry,
            tick,
        }
    }

    pub fn load(bytes: &[u8], catalog: &[DeviceRegistration]) -> Result<Self, String> {
        let image = nsb::decode_image(bytes).map_err(|e| e.to_string())?;
        let clock = image
            .clock
            .as_ref()
            .ok_or("device image requires an embedded clock")?;
        let host = nuis_artifact::decode_nuis_compiled_artifact_binary(image.compiled_artifact)
            .map_err(|e| e.to_string())?;
        if host.binary_name != "host.yir"
            || host.packaging_mode != "nuis-self-contained-image"
            || !host.host_objects.is_empty()
        {
            return Err("expected a self-contained host YIR artifact".into());
        }
        let expected = clock
            .domains
            .iter()
            .map(|d| d.domain_family.as_str())
            .chain(["cpu", "data"])
            .collect::<BTreeSet<_>>();
        if host.envelope.domain_families.len() != expected.len()
            || host
                .envelope
                .domain_families
                .iter()
                .map(String::as_str)
                .collect::<BTreeSet<_>>()
                != expected
        {
            return Err("host envelope and device domains disagree".into());
        }
        let graph = yir_syntax::parse_explicit_module(
            std::str::from_utf8(&host.binary_blob).map_err(|_| "invalid host YIR encoding")?,
        )?;
        let [entry] = graph.functions.as_slice() else {
            return Err("expected one device entry".into());
        };
        if entry.parameters.len() != 1
            || entry.parameters[0].ty != "i64"
            || entry.result.as_ref().map(|result| result.ty.as_str()) != Some("i64")
        {
            return Err("expected an i64 -> i64 device entry".into());
        }
        // Do not expose the general CPU executor, host calls or global device
        // side effects to this narrow, explicit scalar invocation profile.
        for node in &graph.nodes {
            let allowed = match node.op.module.as_str() {
                "cpu" => matches!(
                    node.op.instruction.as_str(),
                    "const_i64" | "param_i64" | "add" | "text"
                ),
                "data" => matches!(node.op.instruction.as_str(), "output_pipe" | "input_pipe"),
                family => clock.find_domain(family).is_some(),
            };
            if !allowed
                || (!entry.body_nodes.contains(&node.name) && node.op.full_name() != "cpu.text")
            {
                return Err(format!("unsupported device image operation: {}", node.name));
            }
        }
        let template = Tick::load(&graph, &host, clock)?;
        let providers = bind_devices(&graph, clock, &image.backends, catalog)?;
        let image = Self {
            graph,
            providers,
            clock: template,
        };
        yir_verify::verify_module_with_registry(&image.graph, &image.session(None).registry)?;
        Ok(image)
    }

    /// Observe fork progress without changing image admission or scheduling.
    /// Callbacks run inline and must not wait indefinitely for another event.
    pub fn run_observed(
        self,
        inputs: &[i64],
        observer: impl Fn(DeviceEvent<'_>) + Send + Sync + 'static,
    ) -> Result<Vec<DeviceCall>, String> {
        self.run_inputs_observed(inputs.iter().copied().map(DeviceInput::scalar), observer)
    }

    pub fn run_inputs_observed(
        self,
        inputs: impl IntoIterator<Item = DeviceInput>,
        observer: impl Fn(DeviceEvent<'_>) + Send + Sync + 'static,
    ) -> Result<Vec<DeviceCall>, String> {
        self.session(Some(Arc::new(observer))).run_inputs(inputs)
    }

    /// A failed call stops the session. No failed submission is retried or
    /// reset for the next argument; already published effects are not undone.
    pub fn run(self, inputs: &[i64]) -> Result<Vec<DeviceCall>, String> {
        self.run_inputs(inputs.iter().copied().map(DeviceInput::scalar))
    }

    pub fn run_inputs(
        self,
        inputs: impl IntoIterator<Item = DeviceInput>,
    ) -> Result<Vec<DeviceCall>, String> {
        self.session(None).run_inputs(inputs)
    }
}

impl DeviceSession<'_> {
    fn run_inputs(
        &self,
        inputs: impl IntoIterator<Item = DeviceInput>,
    ) -> Result<Vec<DeviceCall>, String> {
        let mut session = yir_exec::FunctionSession::new(self.graph, &self.registry)?;
        inputs
            .into_iter()
            .map(|input| self.invoke(&mut session, input))
            .collect()
    }

    fn invoke(
        &self,
        session: &mut yir_exec::FunctionSession<'_>,
        DeviceInput(input): DeviceInput,
    ) -> Result<DeviceCall, String> {
        let entry = &self.graph.functions[0].name;
        let (readers, observer) = {
            let tick = self.tick.lock().map_err(|_| "device clock unavailable")?;
            (tick.input_readers.clone(), tick.observer.clone())
        };
        let mut buffer = None;
        if !matches!(input, Input::Scalar(_)) && readers.is_empty() {
            return Err("shared input requires independent Data readers".into());
        }
        // Invoke restores Data aliases and joins even discarded workers.
        // Reclaim the owner before propagating an execution error.
        let (call, released) = match input {
            Input::Scalar(value) => (session.invoke(entry, vec![Value::Int(value)]), None),
            Input::Shared(owner) => {
                let call = session.invoke_worker_word(entry, owner.clone());
                let kind = owner.kind();
                owner.release()?;
                (call, Some(kind))
            }
            Input::Windows(owner) => {
                self.validate_windows(owner.readers(), &readers, None)?;
                let call = session.invoke_worker_windows(entry, owner.clone());
                owner.release()?;
                (call, Some(SharedKind::Buffer))
            }
            Input::Writes(owner) => {
                self.validate_windows(owner.consumers(), &readers, Some(&owner))?;
                let owner = {
                    let tick = self.tick.lock().map_err(|_| "device clock unavailable")?;
                    owner.validate_order(|a, b| tick.precedes(a, b))?
                };
                let call = session
                    .invoke_worker_writes(entry, owner)
                    .map(|(call, returned)| {
                        buffer = Some(returned);
                        call
                    });
                (call, Some(SharedKind::Buffer))
            }
        };
        if let Some(observe) = &observer {
            if let Some(kind) = released {
                observe(DeviceEvent::ResourceReleased(kind));
            }
            observe(DeviceEvent::FrameReleased);
        }
        let call = call?;
        let Value::Int(value) = call.value else {
            return Err("expected i64 result".into());
        };
        let clock_events = self
            .tick
            .lock()
            .map_err(|_| "device clock unavailable")?
            .finish()?;
        Ok(DeviceCall {
            value,
            buffer,
            effects: call.trace.events,
            clock_events,
        })
    }
}
