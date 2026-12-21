use super::{compile_pipeline_report, resolve_compile_input};
use std::{
    fs,
    time::{SystemTime, UNIX_EPOCH},
};

fn temp_dir(label: &str) -> std::path::PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("nuis_pipeline_{label}_{unique}"));
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn compile_pipeline_report_marks_single_source_ready_for_aot() {
    let dir = temp_dir("single_source_report");
    let input = dir.join("main.ns");
    fs::write(
        &input,
        "mod cpu Main {\n  fn main() -> i64 {\n    return 7;\n  }\n}\n",
    )
    .unwrap();

    let resolved = resolve_compile_input(&input).unwrap();
    let artifacts = resolved.compile().unwrap();
    let report = compile_pipeline_report(&resolved, &artifacts);

    assert_eq!(report.source_kind, "single_source");
    assert_eq!(report.domain, "cpu");
    assert_eq!(report.unit, "Main");
    assert!(report.ready_for_aot);
    assert_eq!(report.recommended_next_step, "build");
    assert!(report.stage_count() >= 5);
    assert_eq!(report.stage_count(), report.ok_stage_count());
    assert!(report
        .stages
        .iter()
        .any(|stage| stage.id == "llvm_emit" && stage.status == "ok"));
    assert!(report.loaded_nustar.contains(&"official.cpu".to_owned()));
    assert!(report.summary_line().contains("ready_for_aot=true"));
}

#[test]
fn verified_project_handoff_keeps_the_resolved_entry_and_helpers() {
    let dir = temp_dir("project_snapshot");
    let entry = dir.join("main.ns");
    let helper = dir.join("helper.ns");
    let source = "use cpu Helper;\nmod cpu Main { fn main() -> i64 { return pick() + 2 * 3; } }\n";
    let dependency = "mod cpu Helper { pub fn pick() -> i64 { return 7; } }\n";
    for modules in ["\"main.ns\", \"helper.ns\"", "\"helper.ns\""] {
        fs::write(
            dir.join("nuis.toml"),
            format!("name = \"snapshot\"\nentry = \"main.ns\"\nmodules = [{modules}]\n"),
        )
        .unwrap();
        fs::write(&entry, source).unwrap();
        fs::write(&helper, dependency).unwrap();
        let resolved = resolve_compile_input(&dir).unwrap();
        let initial = resolved
            .compile_to_verified_yir(&Default::default())
            .unwrap();

        fs::write(&entry, source.replace("2 * 3", "2 * 5")).unwrap();
        fs::write(&helper, dependency.replace("return 7", "return 9")).unwrap();
        assert_eq!(resolved.source_text().unwrap(), source);
        let pinned = resolved
            .compile_to_verified_yir(&Default::default())
            .unwrap();
        let (_, decoded) = crate::frontend::parse_nuis_ast_with_token_stream(source).unwrap();
        assert_eq!(pinned.ast, decoded);
        assert_eq!(pinned.nir, initial.nir);
        assert_eq!(
            crate::render::render_yir(pinned.yir()),
            crate::render::render_yir(initial.yir())
        );

        let refreshed = resolve_compile_input(&dir).unwrap();
        assert_ne!(refreshed.source_text().unwrap(), source);
        let changed = refreshed
            .compile_to_verified_yir(&Default::default())
            .unwrap();
        assert_ne!(changed.ast, decoded);
        assert_ne!(changed.nir, initial.nir);
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn project_contracts_preserve_the_selected_cpu_resource_and_abi() {
    let dir = temp_dir("cpu_resource");
    fs::write(
        dir.join("nuis.toml"),
        "name = \"cpu_resource\"\nversion = \"0.1.0\"\nentry = \"main.ns\"\nmodules = [\"main.ns\"]\n",
    )
    .unwrap();
    fs::write(
        dir.join("main.ns"),
        "mod cpu Main {\n  fn main() -> i64 {\n    return 7;\n  }\n}\n",
    )
    .unwrap();
    let target = crate::aot::resolve_cpu_build_target_from_abi(
        std::path::Path::new(crate::NUSTAR_REGISTRY_ROOT),
        "cpu.x86_64.sysv64",
    )
    .unwrap();
    let options = super::PipelineCompileOptions {
        lowering_target: Some(
            crate::lowering::LoweringTargetConfig::from_cpu_build_target(&target),
        ),
    };
    let verified = resolve_compile_input(&dir)
        .unwrap()
        .compile_to_verified_yir(&options)
        .unwrap();
    let yir = verified.yir();
    let mut cpus = yir.resources.iter().filter(|r| r.name == "cpu0");
    let cpu = cpus.next().unwrap();
    assert!(cpus.next().is_none());
    let config = yir
        .nodes
        .iter()
        .find(|node| node.op.module == "cpu" && node.op.instruction == "target_config")
        .unwrap();
    assert_eq!(config.resource, cpu.name);
    assert_eq!(config.op.args[0], target.machine_arch);
    assert_eq!(config.op.args[1], target.abi);
    assert_eq!(cpu.kind.raw, format!("cpu.{}", target.machine_arch));
}

#[test]
fn private_generics_in_different_helpers_do_not_become_one_declaration() {
    use crate::frontend::parse_nuis_ast;
    let entry = parse_nuis_ast(
        "use cpu A; use cpu B; use cpu C; mod cpu Main {
            fn main() -> i64 { return first() + second(); }
        }",
    )
    .unwrap();
    let shared = parse_nuis_ast("mod cpu A { pub enum Wrap<T> { Val(T), Empty } }").unwrap();
    let helper = |unit: &str, caller: &str| {
        let source = r#"use cpu A; mod cpu Unit {
            fn pack<T>(v: T) -> Wrap<T> { return Wrap.Val(v); }
            pub fn caller() -> i64 {
                let x: Wrap<i64> = pack(3);
                match x { Wrap.Val(n) => { return n; } Wrap.Empty => { return 0; } }
            }
        }"#;
        parse_nuis_ast(&source.replace("Unit", unit).replace("caller", caller)).unwrap()
    };
    // Both bodies are identical. The current shared symbol is still a
    // collision between private declarations and must not pass verification.
    let err = super::compile_ast_with_helper_modules(
        entry,
        &[shared, helper("B", "first"), helper("C", "second")],
        &Default::default(),
    )
    .err()
    .expect("two private declarations were treated as one");
    assert!(
        err.contains("duplicate node") && err.contains("pack__i64"),
        "{err}"
    );
}
