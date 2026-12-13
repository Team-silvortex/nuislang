use std::collections::BTreeMap;

use nuis_semantics::model::{AstConstItem, AstExpr, AstModule, AstVisibility};

use super::{parse_parenthesized_args, starts_with_keyword, strip_comments_preserving_shape};

// Inspect the declaration, not its folded value: imports must never evaluate a shader helper.
fn shader_literal(item: &AstConstItem) -> Option<i64> {
    let AstExpr::Int(value) = item.value else {
        return None;
    };
    let ty = item.ty.as_ref()?;
    (item.visibility == AstVisibility::Public
        && ty.name == "i64"
        && !ty.is_ref
        && !ty.is_optional
        && ty.generic_args.is_empty())
    .then_some(value)
}

pub(crate) fn shader_literals(module: &AstModule) -> Result<BTreeMap<&str, i64>, String> {
    let mut literals = BTreeMap::new();
    let mut names = std::collections::BTreeSet::new();
    for item in &module.consts {
        if !names.insert(&item.name) {
            return Err(format!(
                "duplicate shader constant `{}.{}`",
                module.unit, item.name
            ));
        }
        if let Some(value) = shader_literal(item) {
            literals.insert(item.name.as_str(), value);
        }
    }
    Ok(literals)
}

fn render_literal(args: &str, lookup: &impl Fn(&str) -> Option<i64>) -> Result<String, String> {
    let (expr, kind) = match args.split_once(',') {
        Some((expr, ty)) => (expr, Some(ty.trim())),
        None => (args, None),
    };
    let literal = |name: &str| {
        let name = name.trim();
        lookup(name).ok_or_else(|| {
            format!("nuis_const: expected a public module `const {name}: i64` integer literal")
        })
    };
    // A binding can start at zero. Unlike an extent, a slot is one name, not a product.
    if kind == Some("slot") {
        return u32::try_from(literal(expr)?)
            .map(|slot| slot.to_string())
            .map_err(|_| format!("nuis_const: slot `{expr}` must fit u32"));
    }
    let factor = |name: &str| {
        u32::try_from(literal(name)?)
            .ok()
            .filter(|n| *n > 0)
            .ok_or_else(|| format!("nuis_const: `{name}` must be a positive u32"))
    };
    let value = if let Some((lhs, rhs)) = expr.split_once('*') {
        factor(lhs)?
            .checked_mul(factor(rhs)?)
            .ok_or_else(|| "nuis_const: product overflows u32".to_owned())?
    } else {
        factor(expr)?
    };
    match kind {
        None => Ok(value.to_string()),
        Some("u32") => Ok(format!("{value}u")),
        Some("f32") if value as f32 as u64 == u64::from(value) => Ok(format!("{value}.0")),
        Some("f32") => Err(format!(
            "nuis_const: {value} is not exactly representable as f32"
        )),
        Some(_) => Err("nuis_const: expected an optional u32, f32 or slot suffix".to_owned()),
    }
}

pub(crate) fn expand_inline_constants(
    source: &str,
    lookup: impl Fn(&str) -> Option<i64>,
) -> Result<String, String> {
    const MARKER: &str = "nuis_const";
    if !source.contains(MARKER) {
        return Ok(source.to_owned());
    }
    let masked = strip_comments_preserving_shape(source)
        .chars()
        .collect::<Vec<_>>();
    let chars = source.chars().collect::<Vec<_>>();
    let mut out = String::with_capacity(source.len());
    let mut copied = 0;
    let mut i = 0;
    let mut quoted = false;
    while i < masked.len() {
        if quoted && masked[i] == '\\' {
            i += 2;
            continue;
        }
        if masked[i] == '"' {
            quoted = !quoted;
        }
        if !quoted && masked[i] == 'n' && starts_with_keyword(&masked, i, MARKER) {
            let mut start = i + MARKER.len();
            while masked.get(start).is_some_and(|c| c.is_whitespace()) {
                start += 1;
            }
            if masked.get(start) == Some(&'(') {
                let (args, end) = parse_parenthesized_args(&masked, start)
                    .map_err(|err| format!("nuis_const: {err}"))?;
                out.extend(&chars[copied..i]);
                out.push_str(&render_literal(&args, &lookup)?);
                copied = end;
                i = end;
                continue;
            }
        }
        i += 1;
    }
    out.extend(&chars[copied..]);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn expand(source: &str) -> Result<String, String> {
        expand_inline_constants(source, |name| match name {
            "W" => Some(40),
            "H" => Some(20),
            "LARGE" => Some(16_777_217),
            "MAX" => Some(i64::from(u32::MAX)),
            "ZERO" => Some(0),
            "OVER" => Some(i64::from(u32::MAX) + 1),
            "NEG" => Some(-1),
            _ => None,
        })
    }

    #[test]
    fn emits_only_typed_numbers_and_preserves_unrelated_source() {
        let prefix = r#"// nuis_const(MISSING)
/* uv /* nuis_const(H) */ */ "nuis_const(W)" my_nuis_const(W) nuis_const_x(H)
"#;
        let body = "array<u32, nuis_const(W * H)>; nuis_const(H, f32) * nuis_const ( W , u32 )";
        assert_eq!(
            expand(&format!("{prefix}{body}")).unwrap(),
            format!("{prefix}array<u32, 800>; 20.0 * 40u")
        );
    }

    #[test]
    fn zero_is_a_valid_slot_but_not_a_grid_dimension() {
        assert_eq!(
            expand("binding(0, nuis_const(ZERO, slot))").unwrap(),
            "binding(0, 0)"
        );
        for arg in [
            "ZERO",
            "ZERO, u32",
            "ZERO, f32",
            "W * ZERO",
            "W * H, slot",
            "NEG, slot",
            "OVER, slot",
            "unknown, slot",
        ] {
            assert!(expand(&format!("nuis_const({arg})")).is_err(), "{arg}");
        }
    }

    #[test]
    fn rejects_lossy_conversions_overflow_and_non_literal_expressions() {
        for args in [
            "",
            "0",
            "NEG",
            "LARGE, f32",
            "MAX * W",
            "W+H",
            "W * H * W",
            "W, i64",
            "W,",
            "W, u32, f32",
            "read()",
            "unknown",
        ] {
            let error = expand(&format!("nuis_const({args})")).unwrap_err();
            assert!(error.contains("nuis_const"), "{args}: {error}");
        }
        assert!(expand("nuis_const(W").is_err());
    }
}
