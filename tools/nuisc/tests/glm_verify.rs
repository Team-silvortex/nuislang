#[path = "glm_verify/ownership.rs"]
mod ownership;
#[path = "glm_verify/profiles.rs"]
mod profiles;
#[path = "glm_verify/tasks.rs"]
mod tasks;
#[path = "glm_verify/threads.rs"]
mod threads;

use nuis_semantics::model::{NirFunction, NirModule, NirStmt, NirVisibility};

fn module_with_body(body: Vec<NirStmt>) -> NirModule {
    NirModule {
        annotations: vec![],
        uses: vec![],
        domain: "cpu".to_owned(),
        unit: "Main".to_owned(),
        externs: vec![],
        extern_interfaces: vec![],
        consts: vec![],
        type_aliases: vec![],
        structs: vec![],
        enums: vec![],
        traits: vec![],
        impls: vec![],
        functions: vec![NirFunction {
            name: "main".to_owned(),
            annotations: vec![],
            visibility: NirVisibility::Private,
            test_name: None,
            test_ignored: false,
            test_should_fail: false,
            test_reason: None,
            test_timeout_ms: None,
            test_clock_domain: None,
            test_clock_policy: None,
            benchmark_name: None,
            benchmark_warmup_iters: None,
            benchmark_measure_iters: None,
            benchmark_timeout_ms: None,
            benchmark_clock_domain: None,
            benchmark_clock_policy: None,
            is_async: false,
            generic_params: vec![],
            where_bounds: vec![],
            params: vec![],
            return_type: None,
            body,
        }],
    }
}
