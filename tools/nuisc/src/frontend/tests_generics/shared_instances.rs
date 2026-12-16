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
