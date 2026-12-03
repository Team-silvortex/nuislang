use super::parse_explicit_module;

#[test]
fn unit_enum_records_require_one_nominal_declaration_with_distinct_leaves() {
    let module = parse_explicit_module("unit-enum App.Reason Ok Cancelled").unwrap();
    let cases = module.unit_enums.get("App.Reason").unwrap();
    assert_eq!(
        cases.iter().map(String::as_str).collect::<Vec<_>>(),
        ["Cancelled", "Ok"]
    );
    for bad in [
        "unit-enum",
        "unit-enum Reason",
        "unit-enum App..Reason Ok",
        "unit-enum Reason Other.Ok",
        "unit-enum Reason Ok Ok",
        "unit-enum Reason Ok\nunit-enum Reason Cancelled",
    ] {
        assert!(parse_explicit_module(bad).is_err(), "{bad}");
    }
}
