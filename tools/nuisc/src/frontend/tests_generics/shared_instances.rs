use crate::frontend::{lower_project_ast_to_nir, parse_nuis_ast};
use nuis_semantics::model::NirModule;

fn project(main: &str, helpers: &[&str]) -> Result<NirModule, String> {
    let entry = parse_nuis_ast(main)?;
    let helpers = helpers
        .iter()
        .map(|s| parse_nuis_ast(s))
        .collect::<Result<Vec<_>, _>>()?;
    lower_project_ast_to_nir(&entry, &helpers)
}

fn count(m: &NirModule, symbol: &str) -> usize {
    m.functions.iter().filter(|f| f.name == symbol).count()
}

const CORE: &str = r#"mod cpu A {
    pub enum Wrap<T> { Val(T), Empty }
    pub fn wrap<T>(v: T) -> Wrap<T> { return Wrap.Val(v); }
}"#;
const PART: &str = r#"use cpu A; mod cpu B {
    pub fn part() -> i64 {
        let x: Wrap<i64> = wrap(4);
        match x { Wrap.Val(v) => { return v; } Wrap.Empty => { return 0; } }
    }
}"#;
const ENTRY: &str = r#"use cpu A; use cpu B; mod cpu Main {
    fn main() -> i64 {
        let x: Wrap<i64> = wrap(3);
        match x { Wrap.Val(v) => { return v + part(); } Wrap.Empty => { return 0; } }
    }
}"#;

#[test]
fn entry_and_helper_share_a_concrete_instance_in_both_import_orders() {
    for spelling in ["wrap", "A.wrap"] {
        let entry = ENTRY.replace("wrap(", &format!("{spelling}("));
        let part = PART.replace("wrap(", &format!("{spelling}("));
        for uses in ["use cpu A; use cpu B;", "use cpu B; use cpu A;"] {
            let main = entry.replace("use cpu A; use cpu B;", uses);
            let m = project(&main, &[CORE, &part]).unwrap();
            assert_eq!(count(&m, &format!("{spelling}__i64")), 1);
        }
    }
}

#[test]
fn two_helpers_can_request_the_same_generic_without_an_entry_request() {
    let second = PART.replace("cpu B", "cpu C").replace("part()", "other()");
    let main = "use cpu A; use cpu B; use cpu C; mod cpu Main {
        fn main() -> i64 { return part() + other(); }
    }";
    let m = project(main, &[CORE, PART, &second]).unwrap();
    assert_eq!(count(&m, "wrap__i64"), 1);
}

#[test]
fn different_arguments_remain_distinct_and_all_call_sites_are_checked() {
    let part = PART
        .replace("Wrap<i64>", "Wrap<bool>")
        .replace("wrap(4)", "wrap(true)")
        .replace("return v;", "return if v { 4 } else { 0 };");
    let m = project(ENTRY, &[CORE, &part]).unwrap();
    for name in ["wrap__i64", "wrap__bool"] {
        assert_eq!(count(&m, name), 1);
    }
    let bad = PART.replace("wrap(4)", "wrap<i64>(true)");
    let error = project(ENTRY, &[CORE, &bad]).unwrap_err();
    assert!(error.contains("expects `i64`, found `bool`"), "{error}");
}

const LOCAL: &str = r#"mod cpu Main {
    trait Addable { fn add(lhs: Self, rhs: Self) -> Self; }
    impl Addable for i64 { fn add(lhs: i64, rhs: i64) -> i64 { return lhs + rhs; } }
    fn twice<T: Addable>(v: T) -> T { return EXPR; }
    fn main() -> i64 { return twice(7); }
}"#;

#[test]
fn specialized_method_rejects_extra_arguments_before_pairing_with_parameters() {
    for expr in ["v.add(v, v)", "Addable.add(v, v, v)"] {
        let err = project(&LOCAL.replace("EXPR", expr), &[]).unwrap_err();
        assert!(err.contains("expects 2 args, found 3"), "{expr}: {err}");
    }
}

#[test]
fn specialized_method_checks_the_argument_after_the_receiver() {
    for expr in ["v.add(true)", "Addable.add(v, true)"] {
        let err = project(&LOCAL.replace("EXPR", expr), &[]).unwrap_err();
        assert!(
            err.contains("argument 2 expects `i64`, found `bool`"),
            "{expr}: {err}"
        );
    }
    for expr in ["v.add(v)", "Addable.add(v, v)"] {
        project(&LOCAL.replace("EXPR", expr), &[]).unwrap();
    }
}

const TRAIT: &str = r#"mod cpu A {
    pub trait Addable { fn add(lhs: Self, rhs: Self) -> Self; }
    impl Addable for i64 { fn add(lhs: i64, rhs: i64) -> i64 { return lhs + rhs; } }
}"#;
const TWICE: &str = r#"use cpu A; mod cpu B {
    pub fn twice<T: Addable>(v: T) -> T { return v.add(v); }
    pub fn part() -> i64 { return twice(4); }
}"#;

#[test]
fn concrete_method_is_bound_before_specializing_an_imported_generic() {
    for uses in ["use cpu A; use cpu B;", "use cpu B; use cpu A;"] {
        for body in ["twice(3) + part()", "part()"] {
            let entry = format!("{uses} mod cpu Main {{ fn main() -> i64 {{ return {body}; }} }}");
            let m = project(&entry, &[TRAIT, TWICE]).unwrap();
            assert_eq!(count(&m, "twice__i64"), 1);
            assert!(calls_concrete_add(&m), "{uses} / {body}");
        }
    }
}

#[test]
fn entry_only_specialization_resolves_a_visible_helper_method() {
    let main = r#"use cpu A; mod cpu Main {
        fn twice<T: Addable>(v: T) -> T { return v.add(v); }
        fn main() -> i64 { return twice(7); }
    }"#;
    let m = project(main, &[TRAIT]).unwrap();
    assert!(calls_concrete_add(&m));
}

fn calls_concrete_add(m: &NirModule) -> bool {
    use nuis_semantics::model::{NirExpr, NirStmt};
    let function = m.functions.iter().find(|f| f.name == "twice__i64").unwrap();
    matches!(&function.body[..], [NirStmt::Return(Some(NirExpr::Call { callee, args }))]
        if callee == "impl.Addable.for.i64.add" && args.len() == 2)
}

#[test]
fn imported_method_does_not_bypass_validation_or_choose_between_traits() {
    let entry = r#"use cpu A; mod cpu Main {
        fn twice<T: Addable>(v: T) -> T { return v.add(v); }
        fn main() -> i64 { return twice(7); }
    }"#;
    for (call, expected) in [
        ("v.add(v, v)", "expects 2 args, found 3"),
        ("v.add(true)", "argument 2 expects `i64`, found `bool`"),
        (
            "Addable.add(v, true)",
            "argument 2 expects `i64`, found `bool`",
        ),
    ] {
        let err = project(&entry.replace("v.add(v)", call), &[TRAIT]).unwrap_err();
        assert!(err.contains(expected), "{call}: {err}");
    }
    let private = TRAIT.replace("pub trait", "trait");
    assert!(project(entry, &[&private]).is_err());
    let second = TRAIT.replace("cpu A", "cpu C").replace("Addable", "Other");
    for uses in ["use cpu A; use cpu C;", "use cpu C; use cpu A;"] {
        let main = entry.replace("use cpu A;", uses);
        let m = project(&main, &[TRAIT, &second]).unwrap();
        let f = m.functions.iter().find(|f| f.name == "twice__i64").unwrap();
        assert!(
            matches!(&f.body[..], [nuis_semantics::model::NirStmt::Return(Some(
            nuis_semantics::model::NirExpr::MethodCall { method, .. }
        ))] if method == "add")
        );
    }
}

#[test]
fn a_consumer_import_is_not_a_declaration_in_the_template_module() {
    let part = TWICE
        .replace("use cpu A;", "")
        .replace("return twice(4);", "return 8;");
    for uses in ["use cpu A; use cpu B;", "use cpu B; use cpu A;"] {
        let main = format!("{uses} mod cpu Main {{ fn main() -> i64 {{ return twice(3); }} }}");
        let m = project(&main, &[TRAIT, &part]).unwrap();
        assert!(!calls_concrete_add(&m), "{uses}");
    }
}

#[test]
fn a_sibling_implementation_outside_the_template_scope_cannot_intercept_a_method() {
    let other = TRAIT
        .replace("cpu A", "cpu C")
        .replace("Addable", "Other")
        .replace("lhs + rhs", "lhs - rhs");
    for order in ["ACB", "ABC", "BAC", "BCA", "CAB", "CBA"] {
        let uses: String = order
            .chars()
            .map(|unit| format!("use cpu {unit}; "))
            .collect();
        for body in ["part()", "twice(3) + part()"] {
            let main = format!("{uses} mod cpu Main {{ fn main() -> i64 {{ return {body}; }} }}");
            let module = project(&main, &[TRAIT, TWICE, &other]).unwrap();
            assert_eq!(count(&module, "twice__i64"), 1, "{order} / {body}");
            assert!(calls_concrete_add(&module), "{order} / {body}");
        }
    }
}

#[test]
fn a_visible_spelling_alone_is_not_proof_of_the_declared_bound() {
    let other = TRAIT.replace("cpu A", "cpu C").replace("Addable", "Other");
    let main = "use cpu A; use cpu B; use cpu C; mod cpu Main {
        fn main() -> i64 { return twice(3); }
    }";
    let part = TWICE.replace("return twice(4);", "return 8;");
    // The entry sees C, but B does not. Neither B's import alone nor the
    // caller's import alone supplies the missing matching implementation.
    let wrong_bound = part.replace("T: Addable", "T: Other");
    let both_visible = format!("use cpu C; {part}");
    for helper in [&wrong_bound, &both_visible] {
        let m = project(main, &[TRAIT, helper, &other]).unwrap();
        let function = m.functions.iter().find(|f| f.name == "twice__i64").unwrap();
        assert!(
            matches!(&function.body[..], [nuis_semantics::model::NirStmt::Return(Some(
            nuis_semantics::model::NirExpr::MethodCall { method, .. }
        ))] if method == "add")
        );
    }
}
