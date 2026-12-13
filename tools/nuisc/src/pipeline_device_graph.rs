//! Lower a typed straight-line entry. Cross-domain values must pass through Data.
use super::*;
use nuis_semantics::model::{NirBinaryOp, NirExpr, NirStmt};
use yir_core::{
    Edge, EdgeKind, Node, Operation, Resource, ResourceKind, YirFunction, YirFunctionParameter,
    YirFunctionResult, YirFunctionRole, YirValueOwnership,
};

struct Builder<'a> {
    graph: YirModule,
    bindings: &'a BTreeMap<String, BoundFunction>,
    invoked: BTreeSet<String>,
    input: String,
    exports: BTreeSet<String>,
}

impl Builder<'_> {
    fn fresh_name(&self, mut name: String) -> String {
        while self.graph.nodes.iter().any(|node| node.name == name) {
            name.push('_');
        }
        name
    }

    fn node(
        &mut self,
        name: &str,
        resource: &str,
        module: &str,
        instruction: &str,
        args: Vec<String>,
    ) -> Result<(), String> {
        if self.graph.nodes.iter().any(|n| n.name == name)
            || name.starts_with("scheduler_contract_")
        {
            return Err(format!("duplicate or reserved device value: {name}"));
        }
        self.graph.nodes.push(Node {
            name: name.into(),
            resource: resource.into(),
            op: Operation {
                module: module.into(),
                instruction: instruction.into(),
                args,
            },
        });
        Ok(())
    }

    fn dependency(&mut self, from: &str, to: &str, exchange: bool) {
        self.graph.edges.push(Edge {
            kind: if exchange {
                EdgeKind::CrossDomainExchange
            } else {
                EdgeKind::Dep
            },
            from: from.into(),
            to: to.into(),
        });
    }

    fn source(&self, name: &str) -> Result<&Node, String> {
        self.graph
            .nodes
            .iter()
            .find(|n| n.name == name)
            .ok_or_else(|| format!("undefined value: {name}"))
    }

    fn value(&mut self, name: &str, expr: &NirExpr) -> Result<(), String> {
        match expr {
            NirExpr::Int(value) => {
                self.node(name, "cpu0", "cpu", "const_i64", vec![value.to_string()])
            }
            NirExpr::DataOutputPipe(inner) => {
                let NirExpr::Var(value) = inner.as_ref() else {
                    return Err("expected a named pipe payload".into());
                };
                if value == &self.input && !self.graph.nodes.iter().any(|n| n.name == *value) {
                    self.node(value, "cpu0", "cpu", "param_i64", vec!["0".into()])?;
                }
                let producer = self.source(value)?;
                if producer.op.module == "data" {
                    return Err("nested pipe is not a scalar export".into());
                }
                self.dependency(value, name, true);
                self.node(name, "fabric0", "data", "output_pipe", vec![value.clone()])
            }
            NirExpr::DataInputPipe(inner) => {
                let NirExpr::Var(value) = inner.as_ref() else {
                    return Err("expected a named output pipe".into());
                };
                if self.source(value)?.op.full_name() != "data.output_pipe" {
                    return Err("expected output pipe".into());
                }
                self.dependency(value, name, false);
                self.node(name, "fabric0", "data", "input_pipe", vec![value.clone()])
            }
            NirExpr::Call { callee, args } => self.call(name, callee, args),
            NirExpr::Binary {
                op: NirBinaryOp::Add,
                lhs,
                rhs,
            } => {
                let NirExpr::Var(received) = lhs.as_ref() else {
                    return Err("expected a received value before CPU addition".into());
                };
                if self.invoked.len() != self.bindings.len()
                    || !self.exports.contains(self.received(received)?)
                {
                    return Err("CPU result must wait for the last device export".into());
                }
                let right = match rhs.as_ref() {
                    NirExpr::Int(bias) => {
                        let constant = self.fresh_name(format!("{name}_bias"));
                        self.node(
                            &constant,
                            "cpu0",
                            "cpu",
                            "const_i64",
                            vec![bias.to_string()],
                        )?;
                        self.dependency(&constant, name, false);
                        constant
                    }
                    NirExpr::Var(other) if self.exports.contains(self.received(other)?) => {
                        self.dependency(other, name, true);
                        other.clone()
                    }
                    _ => return Err("expected a device result or literal for CPU addition".into()),
                };
                self.dependency(received, name, true);
                self.node(name, "cpu0", "cpu", "add", vec![received.clone(), right])
            }
            _ => Err(format!("unsupported scalar device expression for {name}")),
        }
    }

    fn received(&self, value: &str) -> Result<&str, String> {
        let node = self.source(value)?;
        if node.op.full_name() != "data.input_pipe" {
            return Err(format!(
                "cross-domain argument {value} must arrive through Data"
            ));
        }
        Ok(&self.source(&node.op.args[0])?.op.args[0])
    }

    fn call(&mut self, name: &str, callee: &str, args: &[NirExpr]) -> Result<(), String> {
        let bound = self
            .bindings
            .get(callee)
            .ok_or_else(|| format!("unknown device call: {callee}"))?;
        if !self.invoked.insert(callee.into()) {
            return Err(format!("duplicate device call: {callee}"));
        }
        let family = &bound.device.manifest.domain_family;
        let provider = bound.device.provider;
        let resource = format!("device{}", self.invoked.len() - 1);
        self.graph.resources.push(Resource {
            name: resource.clone(),
            kind: ResourceKind::parse(provider.resource),
        });
        let mut operands = Vec::new();
        for op in &bound.operands {
            match op {
                Operand::Immediate(k) => operands.push(k.to_string()),
                Operand::Argument(index) => {
                    let Some(NirExpr::Var(value)) = args.get(*index) else {
                        return Err(format!("expected named argument {index} for {callee}"));
                    };
                    if value == &self.input && self.exports.is_empty() {
                        self.node(value, &resource, family, "param_i64", vec!["0".into()])?;
                        self.dependency(value, name, false);
                    } else {
                        self.received(value)?;
                        self.dependency(value, name, true);
                    }
                    operands.push(value.clone());
                }
            }
        }
        self.exports.insert(name.into());
        self.node(name, &resource, family, provider.instruction, operands)
    }
}

pub(super) fn lower(
    entry: &NirFunction,
    bindings: &BTreeMap<String, BoundFunction>,
) -> Result<YirModule, String> {
    let [param] = entry.params.as_slice() else {
        return Err("expected one i64 input".into());
    };
    let mut b = Builder {
        graph: YirModule::new("0.1"),
        bindings,
        invoked: BTreeSet::new(),
        input: param.name.clone(),
        exports: BTreeSet::new(),
    };
    for (id, kind) in [("cpu0", "cpu.host"), ("fabric0", "data.fabric")] {
        b.graph.resources.push(Resource {
            name: id.into(),
            kind: ResourceKind::parse(kind),
        });
    }
    let [prefix @ .., NirStmt::Return(Some(result))] = entry.body.as_slice() else {
        return Err("expected a final scalar return".into());
    };
    for stmt in prefix {
        let NirStmt::Let { name, value, .. } = stmt else {
            return Err("expected straight-line device bindings".into());
        };
        if name == &param.name {
            return Err("device parameter shadowed".into());
        }
        b.value(name, value)?;
    }
    let result = match result {
        NirExpr::Var(name) => name.clone(),
        expr => {
            let result = b.fresh_name("answer".into());
            b.value(&result, expr)?;
            result
        }
    };
    if b.invoked.len() != bindings.len()
        || b.source(&param.name)?.op.instruction != "param_i64"
        || b.source(&result)?.op.full_name() != "cpu.add"
    {
        return Err("expected a complete device graph returning the CPU result".into());
    }
    b.graph.functions.push(YirFunction {
        name: entry.name.clone(),
        domain: b.source(&param.name)?.op.module.clone(),
        role: YirFunctionRole::Helper,
        parameters: vec![YirFunctionParameter {
            name: param.name.clone(),
            ty: "i64".into(),
            ownership: YirValueOwnership::Value,
            node: param.name.clone(),
        }],
        result: Some(YirFunctionResult {
            ty: "i64".into(),
            ownership: YirValueOwnership::Value,
            node: result,
        }),
        body_nodes: b.graph.nodes.iter().map(|n| n.name.clone()).collect(),
    });
    Ok(b.graph)
}
