use super::{i64_type, AstExpr, AstStmt, NirTypeRef};

// '$' cannot occur in source names. A committed statement's end token is
// stable across speculative parses and distinct even for adjacent updates.
const BASE: &str = "__nuis_base$";
const INDEX: &str = "__nuis_index$";

pub(crate) fn is_update_receiver(name: &str) -> bool {
    name.starts_with(BASE)
}

pub(crate) fn is_update_capture(name: &str) -> bool {
    is_update_receiver(name) || name.starts_with(INDEX)
}

fn capture(prefix: &mut Vec<AstStmt>, expr: &mut AstExpr, name: String) {
    let value = std::mem::replace(expr, AstExpr::Var(name.clone()));
    prefix.push(AstStmt::Let {
        mutable: false,
        name,
        ty: None,
        value,
    });
}

pub(super) fn capture_place(prefix: &mut Vec<AstStmt>, args: &mut [AstExpr], end: usize) {
    // Capture in source order before cloning the load into the update.
    if !matches!(args[0], AstExpr::Var(_)) {
        capture(prefix, &mut args[0], format!("{BASE}{end}"));
    }
    if !matches!(
        args[1],
        AstExpr::Var(_) | AstExpr::Int(_) | AstExpr::Bool(_) | AstExpr::Float(_) | AstExpr::Text(_)
    ) {
        capture(prefix, &mut args[1], format!("{INDEX}{end}"));
    }
}

// load_at/store_at provide an i64 context, not a user type annotation.
pub(super) fn index_hint(name: &str) -> Option<NirTypeRef> {
    name.starts_with(INDEX).then(i64_type)
}

pub(super) fn local_context(context: &str, name: &str) -> String {
    if is_update_capture(name) {
        context.to_owned()
    } else {
        format!("{context} local `{name}`")
    }
}

#[cfg(test)]
mod tests {
    use crate::frontend::parse_nuis_module;

    fn check(statement: &str) -> Result<(), String> {
        let source = format!(
            "mod cpu Main {{
                fn zero<T>() -> T {{ return 0; }}
                fn id<T>(value: T) -> T {{ return value; }}
                fn main() -> i64 {{
                    let n = 1;
                    let b: ref Buffer = alloc_buffer(4, 0);
                    {statement}
                    return b[0];
                }}
            }}"
        );
        parse_nuis_module(&source).map(|_| ())
    }

    #[test]
    fn index_capture_preserves_context_without_changing_declared_locals() {
        for index in [
            "if true { n } else { 2 }",
            "match n { _ => { 1 } }",
            "id(n)",
        ] {
            check(&format!("b[{index}] += n;")).unwrap();
        }
        assert!(check("let i: i64 = true;").is_err());
    }

    #[test]
    fn index_errors_keep_the_original_expression_context() {
        for index in [
            "1.0 + 2.0",
            "(1, 2)",
            "no_such(n)",
            "zero()",
            "zero() + 1",
            "null()",
        ] {
            let explicit = check(&format!("b[{index}] = b[{index}] + n;")).unwrap_err();
            let captured = check(&format!("b[{index}] += n;")).unwrap_err();
            assert_eq!(captured, explicit, "{index}");
            assert!(!captured.contains("__nuis_"), "{captured}");
        }
    }
}
