use yir_core::Value;

pub fn member<'a>(value: &'a Value, key: &str) -> &'a Value {
    let Value::Struct(record) = value else {
        panic!("expected showcase record for {key}");
    };
    record
        .fields
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value)
        .unwrap_or_else(|| panic!("missing showcase field {key}"))
}

pub fn app(window: &Value) -> &Value {
    member(window, "app")
}
