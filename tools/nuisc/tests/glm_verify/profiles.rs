use nuis_semantics::model::{
    nir_glm_profile, NirExpr, NirGlmEffect, NirGlmUseMode, NirGlmValueClass,
};

#[test]
fn glm_profile_classifies_borrow_as_res_read() {
    let profile = nir_glm_profile(&NirExpr::Borrow(Box::new(NirExpr::Var("head".to_owned()))))
        .expect("borrow should have a GLM profile");
    assert_eq!(profile.result_class, NirGlmValueClass::Res);
    assert_eq!(profile.accesses.len(), 1);
    assert_eq!(profile.accesses[0].class, NirGlmValueClass::Res);
    assert_eq!(profile.accesses[0].mode, NirGlmUseMode::Read);
    assert_eq!(profile.effect, NirGlmEffect::None);
}

#[test]
fn glm_profile_classifies_move_as_res_own_with_domain_move() {
    let profile = nir_glm_profile(&NirExpr::Move(Box::new(NirExpr::Var("head".to_owned()))))
        .expect("move should have a GLM profile");
    assert_eq!(profile.result_class, NirGlmValueClass::Res);
    assert_eq!(profile.accesses.len(), 1);
    assert_eq!(profile.accesses[0].class, NirGlmValueClass::Res);
    assert_eq!(profile.accesses[0].mode, NirGlmUseMode::Own);
    assert_eq!(profile.effect, NirGlmEffect::DomainMove);
}

#[test]
fn glm_profile_classifies_store_value_as_res_write() {
    let profile = nir_glm_profile(&NirExpr::StoreValue {
        target: Box::new(NirExpr::Var("head".to_owned())),
        value: Box::new(NirExpr::Int(77)),
    })
    .expect("store_value should have a GLM profile");
    assert_eq!(profile.result_class, NirGlmValueClass::Val);
    assert_eq!(profile.accesses.len(), 1);
    assert_eq!(profile.accesses[0].class, NirGlmValueClass::Res);
    assert_eq!(profile.accesses[0].mode, NirGlmUseMode::Write);
    assert_eq!(profile.effect, NirGlmEffect::None);
}

#[test]
fn glm_profile_classifies_free_as_lifetime_end() {
    let profile = nir_glm_profile(&NirExpr::Free(Box::new(NirExpr::Var("head".to_owned()))))
        .expect("free should have a GLM profile");
    assert_eq!(profile.result_class, NirGlmValueClass::Val);
    assert_eq!(profile.accesses.len(), 1);
    assert_eq!(profile.accesses[0].class, NirGlmValueClass::Res);
    assert_eq!(profile.accesses[0].mode, NirGlmUseMode::Own);
    assert_eq!(profile.effect, NirGlmEffect::LifetimeEnd);
}

#[test]
fn glm_profile_classifies_join_as_res_own() {
    let profile = nir_glm_profile(&NirExpr::CpuJoin(Box::new(NirExpr::Var("task".to_owned()))))
        .expect("join should have a GLM profile");
    assert_eq!(profile.result_class, NirGlmValueClass::Val);
    assert_eq!(profile.accesses.len(), 1);
    assert_eq!(profile.accesses[0].class, NirGlmValueClass::Res);
    assert_eq!(profile.accesses[0].mode, NirGlmUseMode::Own);
    assert_eq!(profile.effect, NirGlmEffect::None);
}

#[test]
fn glm_profile_classifies_join_result_as_res_own() {
    let profile = nir_glm_profile(&NirExpr::CpuJoinResult(Box::new(NirExpr::Var(
        "task".to_owned(),
    ))))
    .expect("join_result should have a GLM profile");
    assert_eq!(profile.result_class, NirGlmValueClass::Val);
    assert_eq!(profile.accesses.len(), 1);
    assert_eq!(profile.accesses[0].class, NirGlmValueClass::Res);
    assert_eq!(profile.accesses[0].mode, NirGlmUseMode::Own);
    assert_eq!(profile.effect, NirGlmEffect::None);
}

#[test]
fn glm_profile_classifies_cancel_as_res_own_with_domain_move() {
    let profile = nir_glm_profile(&NirExpr::CpuCancel(Box::new(NirExpr::Var(
        "task".to_owned(),
    ))))
    .expect("cancel should have a GLM profile");
    assert_eq!(profile.result_class, NirGlmValueClass::Res);
    assert_eq!(profile.accesses.len(), 1);
    assert_eq!(profile.accesses[0].class, NirGlmValueClass::Res);
    assert_eq!(profile.accesses[0].mode, NirGlmUseMode::Own);
    assert_eq!(profile.effect, NirGlmEffect::DomainMove);
}

#[test]
fn glm_profile_classifies_timeout_as_res_own_with_domain_move() {
    let profile = nir_glm_profile(&NirExpr::CpuTimeout {
        task: Box::new(NirExpr::Var("task".to_owned())),
        limit: Box::new(NirExpr::Int(16)),
    })
    .expect("timeout should have a GLM profile");
    assert_eq!(profile.result_class, NirGlmValueClass::Res);
    assert_eq!(profile.accesses.len(), 1);
    assert_eq!(profile.accesses[0].class, NirGlmValueClass::Res);
    assert_eq!(profile.accesses[0].mode, NirGlmUseMode::Own);
    assert_eq!(profile.effect, NirGlmEffect::DomainMove);
}

#[test]
fn glm_profile_classifies_task_completed_as_res_read() {
    let profile = nir_glm_profile(&NirExpr::CpuTaskCompleted(Box::new(NirExpr::Var(
        "result".to_owned(),
    ))))
    .expect("task_completed should have a GLM profile");
    assert_eq!(profile.result_class, NirGlmValueClass::Val);
    assert_eq!(profile.accesses.len(), 1);
    assert_eq!(profile.accesses[0].class, NirGlmValueClass::Res);
    assert_eq!(profile.accesses[0].mode, NirGlmUseMode::Read);
    assert_eq!(profile.effect, NirGlmEffect::None);
}

#[test]
fn glm_profile_classifies_task_value_as_res_read() {
    let profile = nir_glm_profile(&NirExpr::CpuTaskValue(Box::new(NirExpr::Var(
        "result".to_owned(),
    ))))
    .expect("task_value should have a GLM profile");
    assert_eq!(profile.result_class, NirGlmValueClass::Val);
    assert_eq!(profile.accesses.len(), 1);
    assert_eq!(profile.accesses[0].class, NirGlmValueClass::Res);
    assert_eq!(profile.accesses[0].mode, NirGlmUseMode::Read);
    assert_eq!(profile.effect, NirGlmEffect::None);
}

#[test]
fn glm_profile_classifies_thread_join_result_as_res_own() {
    let profile = nir_glm_profile(&NirExpr::CpuThreadJoinResult(Box::new(NirExpr::Var(
        "thread".to_owned(),
    ))))
    .expect("thread_join_result should have a GLM profile");
    assert_eq!(profile.result_class, NirGlmValueClass::Val);
    assert_eq!(profile.accesses.len(), 1);
    assert_eq!(profile.accesses[0].class, NirGlmValueClass::Res);
    assert_eq!(profile.accesses[0].mode, NirGlmUseMode::Own);
    assert_eq!(profile.effect, NirGlmEffect::None);
}

#[test]
fn glm_profile_classifies_mutex_lock_as_res_own_with_domain_move() {
    let profile = nir_glm_profile(&NirExpr::CpuMutexLock(Box::new(NirExpr::Var(
        "lock".to_owned(),
    ))))
    .expect("mutex_lock should have a GLM profile");
    assert_eq!(profile.result_class, NirGlmValueClass::Res);
    assert_eq!(profile.accesses.len(), 1);
    assert_eq!(profile.accesses[0].class, NirGlmValueClass::Res);
    assert_eq!(profile.accesses[0].mode, NirGlmUseMode::Own);
    assert_eq!(profile.effect, NirGlmEffect::DomainMove);
}
