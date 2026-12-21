use super::*;

pub(super) fn ready_rhs(
    rhs: &NirExpr,
    state: &LoweringState<'_>,
    bindings: &BTreeMap<String, String>,
) -> bool {
    logical_rhs_with_variants(rhs, |expr| match expr {
        NirExpr::VariantIs { .. } => known_tag(expr, state, bindings).is_some(),
        NirExpr::VariantFieldAccess {
            base,
            variant,
            field,
        } => constructed_variant(base, state, bindings).is_some_and(|(actual, fields)| {
            actual == variant
                && fields
                    .iter()
                    .any(|entry| entry.split_once('=').is_some_and(|(name, _)| name == field))
        }),
        NirExpr::Binary { op, lhs, .. } => skips_payload(*op, lhs, state, bindings),
        _ => false,
    })
}

// Only a previously evaluated constructor proves the active variant. Calls,
// parameters, selects and a different value of the same type prove nothing.
fn constructed_variant<'a>(
    base: &NirExpr,
    state: &'a LoweringState<'_>,
    bindings: &BTreeMap<String, String>,
) -> Option<(&'a str, &'a [String])> {
    let NirExpr::Var(name) = base else {
        return None;
    };
    let producer = bindings.get(name)?;
    let op = &state
        .yir
        .nodes
        .iter()
        .rev()
        .find(|n| &n.name == producer)?
        .op;
    if op.module != "cpu" || op.instruction != "struct" {
        return None;
    }
    let (tag, fields) = op.args.split_first()?;
    let (parent, member) = tag.rsplit_once('.')?;
    let definition = state.enum_defs.get(parent)?;
    definition
        .variants
        .iter()
        .any(|v| v.name == member)
        .then_some((tag, fields))
}

fn known_tag(
    expr: &NirExpr,
    state: &LoweringState<'_>,
    bindings: &BTreeMap<String, String>,
) -> Option<bool> {
    let NirExpr::VariantIs { base, variant } = expr else {
        return None;
    };
    let (actual, _) = constructed_variant(base, state, bindings)?;
    let (parent, member) = variant.rsplit_once('.')?;
    if actual.rsplit_once('.')?.0 != parent
        || !state
            .enum_defs
            .get(parent)?
            .variants
            .iter()
            .any(|v| v.name == member)
    {
        return None;
    }
    Some(actual == variant)
}

// Use exactly the same proof when admitting a nested operand and when
// emitting it. A skipped subtree must not produce any field reads.
pub(super) fn skips_payload(
    op: NirBinaryOp,
    lhs: &NirExpr,
    state: &LoweringState<'_>,
    bindings: &BTreeMap<String, String>,
) -> bool {
    match op {
        NirBinaryOp::And => known_tag(lhs, state, bindings) == Some(false),
        NirBinaryOp::Or => known_tag(lhs, state, bindings) == Some(true),
        _ => false,
    }
}

// The last arm of an exhaustive match may read the remaining variant
// unconditionally. Its guard is the whole preceding chain, not merely the
// innermost select. Do not materialize that select for an earlier hit.
pub(in crate::lowering) fn skips_variant_chain(
    condition: &NirExpr,
    remaining: &[NirStmt],
    state: &LoweringState<'_>,
    bindings: &BTreeMap<String, String>,
) -> bool {
    let [NirStmt::If {
        condition: next, ..
    }] = remaining
    else {
        return false;
    };
    let NirExpr::VariantIs { base, .. } = condition else {
        return false;
    };
    let mut head = next;
    while let NirExpr::Binary {
        op: NirBinaryOp::And,
        lhs,
        ..
    } = head
    {
        head = lhs;
    }
    matches!(head, NirExpr::VariantIs { base: other, .. } if base == other)
        && known_tag(condition, state, bindings) == Some(true)
        && known_tag(head, state, bindings) == Some(false)
}
