//! A session's YIR completion ledger, not a graph executor. Pass preparation
//! advances logical order; only a checked physical fence can complete a draw.
use crate::application_failure::ProviderFailure;
use std::collections::BTreeMap;
use yir_core::{
    issue_provider_completion_receipt, ExecutionState, Node, ProviderCompletionReceipt,
    ProviderCompletionRegistration, ProviderPhysicalCompletion, RegisteredMod, YirModule,
};
use yir_domain_shader::ShaderMod;

pub(super) struct DrawCompletion {
    passes: BTreeMap<String, Node>,
    ledger: ExecutionState,
}

impl DrawCompletion {
    pub fn new(module: &YirModule) -> Self {
        Self {
            passes: module
                .nodes
                .iter()
                .filter(|n| n.op.full_name() == "shader.begin_pass")
                .map(|n| (n.name.clone(), n.clone()))
                .collect(),
            ledger: ExecutionState::default(),
        }
    }

    pub fn prepare_pass(&mut self, site: &str) -> Result<(), String> {
        let pass = self.passes.get(site).ok_or("unregistered strict pass")?;
        let registration = ShaderMod
            .provider_completion_registration(pass)
            .ok_or("missing pass clock")?;
        self.ledger.begin_registered_provider_completion(pass)?;
        self.ledger
            .finish_registered_provider_completion(registration, pass)?;
        Ok(())
    }

    pub fn complete(
        &mut self,
        draw: &Node,
        fence: ProviderPhysicalCompletion,
    ) -> Result<ProviderCompletionReceipt, ProviderFailure> {
        let reg = ShaderMod
            .provider_completion_registration(draw)
            .ok_or("missing shader draw clock")?;
        self.ledger.begin_registered_provider_completion(draw)?;
        self.ledger
            .stage_provider_physical_completion(draw, fence)?;
        let witness = self
            .ledger
            .finish_registered_provider_completion(
                ProviderCompletionRegistration::physical_fence_required(
                    reg.family,
                    reg.clock_domain,
                ),
                draw,
            )
            .map_err(ProviderFailure::invalid_completion)?;
        Ok(issue_provider_completion_receipt(
            reg.family,
            &draw.resource,
            &draw.name,
            "frame_ready",
            witness.completion_clock,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejected_fences_cannot_advance_the_strict_draw_clock() {
        let node = |op: &str| Node {
            name: op.into(),
            resource: "gpu".into(),
            op: yir_core::Operation {
                module: "shader".into(),
                instruction: op.into(),
                args: vec![],
            },
        };
        let draw = node("draw_instanced");
        let mut module = YirModule::new("test");
        module.nodes.push(node("begin_pass"));
        let mut ledger = DrawCompletion::new(&module);
        let domain = ShaderMod
            .provider_completion_registration(&draw)
            .unwrap()
            .clock_domain;
        let fence = |target: &str, source: &str, clock| {
            ProviderPhysicalCompletion::new(target, "device.clock", source, clock).unwrap()
        };
        ledger.prepare_pass("begin_pass").unwrap();
        let first = ledger.complete(&draw, fence(domain, "queue", 100)).unwrap();
        assert_eq!(first.completion_clock, 2);
        ledger.prepare_pass("begin_pass").unwrap();
        for bad in [
            fence(domain, "queue", 100),
            fence(domain, "queue", 99),
            fence(domain, "other", 200),
            fence("other.domain", "queue", 200),
        ] {
            assert!(ledger.complete(&draw, bad).is_err());
        }
        let next = ledger.complete(&draw, fence(domain, "queue", 101)).unwrap();
        assert_eq!(next.completion_clock, 4);
        assert_eq!(first.root, next.root);
        assert_ne!(first.token, next.token);
    }
}
