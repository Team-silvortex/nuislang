//! Static devices supplied by the caller, not the installed package index.
//! One link unit per domain; domain cycles need a finer-grained schedule.
use super::{
    linker_clock_protocol::{clock_domain_for_unit, clock_for_domains, validate_clock_protocol},
    linker_hetero_calculate::plan_ordered_units,
    LinkPlanClockEdge, LinkPlanClockProtocol, LinkPlanDomainUnit, LinkPlanHeteroCalculate,
    LinkPlanLifecycle,
};
use crate::registry::NustarPackageManifest;
use nuis_runtime::device_image::DeviceFlow;
use std::collections::{BTreeMap, BTreeSet};

/// Build a deterministic device schedule from the transfer edges of verified host YIR.
/// Explicit registrations are authoritative: never fall back to a similarly named domain.
pub fn build_registered_device_plan(
    lifecycle: &LinkPlanLifecycle,
    time_mode: &str,
    units: &[LinkPlanDomainUnit],
    manifests: &[NustarPackageManifest],
    host_yir: &str,
) -> Result<(LinkPlanHeteroCalculate, LinkPlanClockProtocol), String> {
    let graph = yir_syntax::parse_explicit_module(host_yir)?;
    let mut pending = BTreeMap::new();
    let mut domains = Vec::new();
    let mut clocks = BTreeSet::new();
    for unit in units.iter().filter(|u| u.kind == "heterogeneous") {
        let family = unit.domain_family.as_str();
        let mut matching = manifests.iter().filter(|m| m.domain_family == family);
        let manifest = matching
            .next()
            .ok_or_else(|| format!("missing registration for {family}"))?;
        if matching.next().is_some()
            || manifest.package_id != unit.package_id
            || pending.insert(family, unit).is_some()
        {
            return Err(format!("ambiguous or mismatched registration for {family}"));
        }
        if !graph.nodes.iter().any(|n| n.op.module == family) {
            return Err(format!("no YIR operation for {family}"));
        }
        let domain = clock_domain_for_unit(domains.len(), unit, Some(manifest));
        if !clocks.insert(domain.clock_domain_id.clone()) {
            return Err(format!(
                "duplicate registered clock {}",
                domain.clock_domain_id
            ));
        }
        domains.push(domain);
    }
    if pending.is_empty() || pending.len() != manifests.len() {
        return Err("expected one link unit per registered device".into());
    }
    let flow = DeviceFlow::derive(&graph, pending.keys().copied())?;
    let ordered = flow
        .order
        .iter()
        .map(|family| pending[family.as_str()])
        .collect::<Vec<_>>();
    let mut schedule = plan_ordered_units(lifecycle, &ordered);
    let timestamps = schedule
        .nodes
        .iter()
        .map(|node| (node.domain_family.clone(), node.timestamp.clone()))
        .collect::<BTreeMap<_, _>>();
    for node in &mut schedule.nodes {
        let parents = &flow.parents[&node.domain_family];
        node.wait_on = if parents.is_empty() {
            vec![format!("t0000.{}", lifecycle.bootstrap_entry)]
        } else {
            parents.iter().map(|p| timestamps[p].clone()).collect()
        };
    }
    schedule.validation = super::linker_hetero_calculate::validate_hetero_calculate_plan(&schedule);
    if !schedule.validation.valid {
        return Err(schedule.validation.issues.join("; "));
    }
    let mut clock = clock_for_domains(lifecycle, time_mode, domains, &schedule);
    let mut wait_for_commit = |from: &str, to: String, source: &str| {
        clock.edges.push(LinkPlanClockEdge {
            index: clock.edges.len(),
            from: format!("{}.data_commit", timestamps[from]),
            to,
            relation: "happens-before".into(),
            source: source.into(),
        });
    };
    for (to, parents) in &flow.parents {
        for from in parents {
            wait_for_commit(from, format!("{}.submit", timestamps[to]), "yir.data-pipe");
        }
    }
    if flow.returns.len() > 1 {
        for from in &flow.returns {
            wait_for_commit(from, format!("cpu.join.{}", flow.result), "yir.cpu-join");
        }
    }
    clock.validation = validate_clock_protocol(&clock, lifecycle);
    if !clock.validation.valid {
        return Err(clock.validation.issues.join("; "));
    }
    Ok((schedule, clock))
}
