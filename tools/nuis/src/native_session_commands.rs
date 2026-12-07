use std::collections::BTreeMap;
use yir_core::{native_scalar_session::ScalarKind, YirFunctionParameter};

/// An opt-in event signature: one bool do_NAME per command and at most one
/// scalar arg_NAME per selector. State and the target's positional ABI do not change.
pub(super) fn expand(
    params: &[YirFunctionParameter],
    arguments: &mut [String],
) -> Result<(), String> {
    let mut commands = BTreeMap::<&str, (Option<usize>, Option<usize>)>::new();
    let mut empty = Vec::new();
    for (index, p) in params.iter().enumerate() {
        let kind = ScalarKind::parse(&p.ty)?;
        let (name, selector) = if let Some(name) = p.name.strip_prefix("do_") {
            if kind != ScalarKind::Bool {
                return Err(format!("command selector {} must be bool", p.name));
            }
            (name, true)
        } else if let Some(name) = p.name.strip_prefix("arg_") {
            (name, false)
        } else {
            return Err("--event-command requires a do_NAME/arg_NAME event signature".into());
        };
        if name.is_empty() {
            return Err("empty native event command name".into());
        }
        let slots = commands.entry(name).or_default();
        let slot = if selector { &mut slots.0 } else { &mut slots.1 };
        if slot.replace(index).is_some() {
            return Err(format!("duplicate native event parameter {}", p.name));
        }
        empty.push(if kind == ScalarKind::Bool {
            "false"
        } else {
            "0"
        });
    }
    if commands.values().any(|(selector, _)| selector.is_none()) {
        return Err("native event command argument has no selector".into());
    }
    for pair in arguments
        .chunks_exact_mut(2)
        .filter(|p| p[0] == "--event-command")
    {
        let raw = pair[1].as_str();
        let (name, value) = raw
            .split_once('=')
            .map_or((raw, None), |(n, v)| (n, Some(v)));
        let Some(&(Some(selector), arg)) = commands.get(name) else {
            return Err(format!("unknown native event command `{name}`"));
        };
        let mut values = empty.clone();
        values[selector] = "true";
        match (arg, value) {
            (Some(i), Some(v)) if !v.is_empty() && !v.contains([',', '=']) => values[i] = v,
            (None, None) => (),
            (Some(_), _) => return Err(format!("command `{name}` requires one scalar value")),
            _ => return Err(format!("command `{name}` takes no value")),
        }
        // The normal native validator checks types, event count and the complete
        // script before the provider starts. Do not interpret payloads here.
        let encoded = values.join(",");
        pair[0] = "--event-args".into();
        pair[1] = encoded;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(spec: &[(&str, &str)]) -> Vec<YirFunctionParameter> {
        spec.iter()
            .map(|&(name, ty)| YirFunctionParameter {
                name: name.into(),
                ty: ty.into(),
                node: name.into(),
                ownership: yir_core::YirValueOwnership::Value,
            })
            .collect()
    }

    #[test]
    fn binds_by_name_not_position_and_preserves_event_order() {
        let schema = params(&[
            ("arg_rate", "f32"),
            ("do_stop", "bool"),
            ("do_rate", "bool"),
        ]);
        let mut args = [
            "--event-command",
            "rate=0.5",
            "--event-args",
            "0,false,false",
            "--event-command",
            "stop",
        ]
        .map(String::from);
        expand(&schema, &mut args).unwrap();
        assert_eq!(
            args,
            [
                "--event-args",
                "0.5,false,true",
                "--event-args",
                "0,false,false",
                "--event-args",
                "0,true,false"
            ]
        );
    }

    #[test]
    fn rejects_ambiguous_signatures_and_malformed_commands() {
        for spec in [
            vec![("do_go", "i64")],
            vec![("arg_go", "bool")],
            vec![("code", "i64")],
            vec![("do_", "bool")],
            vec![("do_go", "bool"), ("do_go", "bool")],
        ] {
            assert!(expand(
                &params(&spec),
                &mut ["--event-command", "go"].map(String::from)
            )
            .is_err());
        }
        let schema = params(&[("do_go", "bool"), ("do_rate", "bool"), ("arg_rate", "i64")]);
        for raw in ["", "typo", "go=0", "rate", "rate=", "rate=0,1", "rate=1=2"] {
            assert!(
                expand(&schema, &mut ["--event-command", raw].map(String::from)).is_err(),
                "{raw}"
            );
        }
    }
}
