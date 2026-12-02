use crate::{
    branch_effect_merge_is_valid, parse_branch_effect_args, BranchEffectAccess, BranchEffectResult,
    Node,
};
use std::collections::BTreeMap;

/// A single terminal consumer. No other branch actions may be elided.
pub struct FramePresentation<'a> {
    pub input: &'a str,
    pub guard: Option<(&'a str, bool)>,
}

impl<'a> FramePresentation<'a> {
    pub fn parse(node: &'a Node) -> Option<Self> {
        if node.op.module != "cpu" {
            return None;
        }
        if node.op.instruction == "present_frame" {
            let [input] = node.op.args.as_slice() else {
                return None;
            };
            return Some(Self { input, guard: None });
        }
        if node.op.instruction != "branch_effect" {
            return None;
        }
        let args = parse_branch_effect_args(&node.op.args)?;
        let (action, when) = match (&args.then_actions[..], &args.else_actions[..]) {
            ([a], []) => (a, true),
            ([], [a]) => (a, false),
            _ => return None,
        };
        let [frame] = &action.operands[..] else {
            return None;
        };
        (args.merge_result == BranchEffectResult::Unit
            && branch_effect_merge_is_valid(&args)
            && action.module == "cpu"
            && action.instruction == "present_frame"
            && action.result == BranchEffectResult::Unit
            && frame.access == BranchEffectAccess::ValueRead)
            .then_some(Self {
                input: frame.value,
                guard: Some((args.condition, when)),
            })
    }
}

/// Identity of a single native frame delivery, traced backwards from its sink.
/// Recognition alone grants no authority: the producer verifies edges/scope and
/// the live host binds this path to a physical completion in one callback.
pub struct FrameDownlink<'a> {
    pub draw: &'a Node,
    pub observe: &'a Node,
    pub value: &'a Node,
    pub window: &'a Node,
    pub output: &'a Node,
    pub input: &'a Node,
    pub present: &'a Node,
}

impl<'a> FrameDownlink<'a> {
    pub fn from_present(present: &'a Node, nodes: &BTreeMap<&str, &'a Node>) -> Option<Self> {
        let source = |n: &Node, name: &str, arity: usize| {
            let p = *nodes.get(n.op.args.first()?.as_str())?;
            (p.op.full_name() == name && p.op.args.len() == arity).then_some(p)
        };
        let sink = FramePresentation::parse(present)?;
        let input = *nodes.get(sink.input)?;
        if input.op.full_name() != "data.input_pipe" || input.op.args.len() != 1 {
            return None;
        }
        let output = source(input, "data.output_pipe", 1)?;
        let window = source(output, "data.immutable_window", 3)?;
        let value = source(window, "shader.value", 1)?;
        let observe = source(value, "shader.observe", 2)?;
        let draw = source(observe, "shader.draw_instanced", 5)?;
        (observe.op.args[1] == "frame_ready"
            && value.resource == observe.resource
            && observe.resource == draw.resource
            && window.resource == output.resource
            && output.resource == input.resource)
            .then_some(Self {
                draw,
                observe,
                value,
                window,
                output,
                input,
                present,
            })
    }
}
