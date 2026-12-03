use yir_core::Value;

pub fn app(window: &Value) -> &Value {
    let Value::Struct(window) = window else {
        panic!("expected showcase window state");
    };
    window
        .fields
        .iter()
        .find(|(name, _)| name == "app")
        .map(|(_, value)| value)
        .expect("showcase window must carry its application state")
}
