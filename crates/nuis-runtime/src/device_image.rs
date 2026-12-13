//! Sealed, single-entry host YIR images with statically admitted scalar devices.
//! The image selects implementations but cannot add an implementation to the catalog.
use nuis_artifact::{nsb, nustar, ClockDomain, ClockProtocol};
use std::{
    collections::BTreeSet,
    path::Path,
    sync::{Arc, Mutex},
};
use yir_core::{ModRegistry, RegisteredMod, Value, YirModule};

#[path = "device_image_clock.rs"]
mod clock;
use clock::{Clocked, Tick};
#[path = "device_image_flow.rs"]
mod flow;
pub use flow::DeviceFlow;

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
    pub effects: Vec<String>,
    pub clock_events: Vec<String>,
}

/// Lifecycle observations, not authority to acknowledge a device. Computed is
/// delivered on the worker before it sends its receipt; the remaining events
/// are delivered by the coordinator. No clock lock is held during callbacks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceEvent<'a> {
    Computed(&'a str),
    DataCommitted(&'a str),
    CpuJoin,
}

type Observer = Arc<dyn Fn(DeviceEvent<'_>) + Send + Sync>;

pub struct DeviceImage {
    graph: YirModule,
    registry: ModRegistry,
    tick: Arc<Mutex<Tick>>,
}

fn bind_devices(
    graph: &YirModule,
    clock: &ClockProtocol,
    backends: &[nsb::Backend<'_>],
    catalog: &[DeviceRegistration],
    tick: &Arc<Mutex<Tick>>,
) -> Result<ModRegistry, String> {
    let mut registry = ModRegistry::new();
    if !yir_verify::register_static_nustar_semantics("cpu.yir.lowering.v1", &mut registry) {
        return Err("CPU semantics unavailable".into());
    }
    let cpu = registry.remove("cpu").ok_or("missing CPU registration")?;
    registry.register(Clocked(cpu, tick.clone(), false));
    registry.register(Clocked(Box::new(yir_core::DataMod), tick.clone(), false));
    let workers = tick
        .lock()
        .map_err(|_| "device clock unavailable")?
        .has_join();
    let mut packages = BTreeSet::new();
    let mut clocks = BTreeSet::new();
    if backends.len() != clock.domains.len() {
        return Err("backend and clock domain counts disagree".into());
    }
    for domain in &clock.domains {
        let family = domain.domain_family.as_str();
        if registry.lookup(family).is_some()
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
        registry.register(Clocked(provider, tick.clone(), workers));
    }
    Ok(registry)
}

impl DeviceImage {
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
        let tick = Arc::new(Mutex::new(Tick::load(&graph, &host, clock)?));
        let registry = bind_devices(&graph, clock, &image.backends, catalog, &tick)?;
        yir_verify::verify_module_with_registry(&graph, &registry)?;
        Ok(Self {
            graph,
            registry,
            tick,
        })
    }

    /// Observe fork progress without changing image admission or scheduling.
    /// Callbacks run inline and must not wait indefinitely for another event.
    pub fn run_observed(
        self,
        inputs: &[i64],
        observer: impl Fn(DeviceEvent<'_>) + Send + Sync + 'static,
    ) -> Result<Vec<DeviceCall>, String> {
        self.tick
            .lock()
            .map_err(|_| "device clock unavailable")?
            .observer = Some(Arc::new(observer));
        self.run(inputs)
    }

    /// A failed call stops the session. No failed submission is retried or
    /// reset for the next argument; already published effects are not undone.
    pub fn run(self, inputs: &[i64]) -> Result<Vec<DeviceCall>, String> {
        let mut session = yir_exec::FunctionSession::new(&self.graph, &self.registry)?;
        let entry = &self.graph.functions[0].name;
        let mut calls = Vec::new();
        for &input in inputs {
            let call = session.invoke(entry, vec![Value::Int(input)])?;
            let Value::Int(value) = call.value else {
                return Err("expected i64 result".into());
            };
            let clock_events = self
                .tick
                .lock()
                .map_err(|_| "device clock unavailable")?
                .finish()?;
            calls.push(DeviceCall {
                value,
                effects: call.trace.events,
                clock_events,
            });
        }
        Ok(calls)
    }
}
