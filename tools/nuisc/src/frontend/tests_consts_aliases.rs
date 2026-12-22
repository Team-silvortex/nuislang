use super::parse_nuis_ast;
use super::parse_nuis_module;
use nuis_semantics::model::{AstVisibility, NirExpr, NirStmt};

#[test]
fn helper_pub_consts_can_cross_module_but_private_ones_cannot() {
    let entry = parse_nuis_ast(
        r#"
        use cpu Limits;

        mod cpu Main {
          fn main() -> i64 {
            return LIMIT;
          }
        }
        "#,
    )
    .unwrap();
    let helper = parse_nuis_ast(
        r#"
        mod cpu Limits {
          pub const LIMIT: i64 = 9;
          const SECRET: i64 = 5;
        }
        "#,
    )
    .unwrap();
    let module = super::lower_project_ast_to_nir(&entry, std::slice::from_ref(&helper)).unwrap();
    let main_function = module
        .functions
        .iter()
        .find(|function| function.name == "main")
        .unwrap();
    assert!(matches!(
        main_function.body.first(),
        Some(NirStmt::Return(Some(NirExpr::Int(9))))
    ));

    let hidden_entry = parse_nuis_ast(
        r#"
        use cpu Limits;

        mod cpu Main {
          fn main() -> i64 {
            return SECRET;
          }
        }
        "#,
    )
    .unwrap();
    let error = super::lower_project_ast_to_nir(&hidden_entry, &[helper]).unwrap_err();
    assert!(
        error.contains("unknown value `SECRET`"),
        "unexpected error: {error}"
    );
}

#[test]
fn named_arguments_inline_visible_constants_without_exposing_private_ones() {
    let imports = [
        parse_nuis_ast("mod cpu Limits { const BASE = 7; pub const LIMIT: i64 = BASE; }").unwrap(),
        parse_nuis_ast("mod shader Grid { pub const W: i64 = 7; pub const ALIAS: i64 = W; }")
            .unwrap(),
    ];
    let lower = |value: &str| {
        let entry = parse_nuis_ast(&format!(
            "use cpu Limits; use shader Grid;
             mod cpu Main {{
                 fn keep(v: i64) -> i64 {{ return v; }}
                 fn main() -> i64 {{ return keep({value}); }}
             }}"
        ))
        .unwrap();
        super::lower_project_ast_to_nir(&entry, &imports)
    };
    for value in ["LIMIT", "Grid.W"] {
        let module = lower(value).unwrap();
        let main = module.functions.iter().find(|f| f.name == "main").unwrap();
        assert!(
            matches!(
                main.body.last(),
                Some(NirStmt::Return(Some(NirExpr::Call { callee, args })))
                    if callee == "keep" && matches!(args.as_slice(), [NirExpr::Int(7)])
            ),
            "{value}: {:?}",
            main.body
        );
    }
    assert!(lower("BASE").unwrap_err().contains("unknown value `BASE`"));
    assert!(lower("Limits.BASE").is_err());
    assert!(lower("Grid.ALIAS").is_err());
    assert!(lower("W").is_err());
}

#[test]
fn module_constant_is_visible_before_local_binding_and_after_branch() {
    let module = parse_nuis_module(
        "mod cpu Main {
            const LIMIT = 7;
            fn keep(v: i64) -> i64 { return v; }
            fn select(flag: bool) -> i64 {
                if flag {
                    let LIMIT: i64 = keep(LIMIT);
                    return keep(LIMIT);
                }
                return keep(LIMIT);
            }
        }",
    )
    .unwrap();
    let select = module
        .functions
        .iter()
        .find(|f| f.name == "select")
        .unwrap();
    let NirStmt::If { then_body, .. } = &select.body[0] else {
        panic!("missing branch")
    };
    assert!(matches!(&then_body[0],
        NirStmt::Let { value: NirExpr::Call { args, .. }, .. }
            if matches!(args.as_slice(), [NirExpr::Int(7)])));
    assert!(matches!(&then_body[1],
        NirStmt::Return(Some(NirExpr::Call { args, .. }))
            if matches!(args.as_slice(), [NirExpr::Var(name)] if name == "LIMIT")));
    assert!(matches!(&select.body[1],
        NirStmt::Return(Some(NirExpr::Call { args, .. }))
            if matches!(args.as_slice(), [NirExpr::Int(7)])));
}

#[test]
fn parameter_and_local_bindings_shadow_module_constants_in_value_position() {
    let module = parse_nuis_module(
        "mod cpu Main {
            const LIMIT = 7;
            fn parameter(LIMIT: bool) -> bool { return LIMIT; }
            fn immutable() -> i64 { const LIMIT = 4; return LIMIT; }
            fn mutable() -> i64 { let mut LIMIT = 4; LIMIT += 2; return LIMIT; }
        }",
    )
    .unwrap();
    for name in ["parameter", "immutable", "mutable"] {
        let f = module.functions.iter().find(|f| f.name == name).unwrap();
        assert!(
            matches!(f.body.last(),
                Some(NirStmt::Return(Some(NirExpr::Var(binding)))) if binding == "LIMIT"
            ),
            "{name}: {:?}",
            f.body
        );
    }
}

#[test]
fn named_calls_check_arity_and_shadowing_before_argument_coercion() {
    for (body, diagnostic) in [
        ("return keep();", "function `keep` expects 1 args, found 0"),
        (
            "return keep(LIMIT, 1);",
            "function `keep` expects 1 args, found 2",
        ),
        (
            "return keep(3, 2);",
            "function `keep` expects 1 args, found 2",
        ),
        (
            "let LIMIT = true; return keep(LIMIT);",
            "function `keep` argument 1 expects `i64`, found `bool`",
        ),
    ] {
        let error = parse_nuis_module(&format!(
            "mod cpu Main {{
                const LIMIT = 7;
                fn keep(v: i64) -> i64 {{ return v; }}
                fn main() -> i64 {{ {body} }}
            }}"
        ))
        .unwrap_err();
        assert!(error.contains(diagnostic), "{body}: {error}");
    }
}

#[test]
fn host_can_only_read_qualified_explicit_shader_literals() {
    let shader = parse_nuis_ast(
        "mod shader Grid {
            pub const W: i64 = 20;
            const SECRET: i64 = 1;
            pub const ALIAS: i64 = W;
            pub const COMPUTED: i64 = 2 * 4;
            pub const FLAG: bool = true;
            pub fn get() -> i64 { return W; }
            fn profile() { let local: i64 = 9; }
        }",
    )
    .unwrap();
    let lower = |imports: &str, body: &str| {
        let entry = parse_nuis_ast(&format!(
            "{imports} mod cpu Main {{ fn main() -> i64 {{ {body} }} }}"
        ))
        .unwrap();
        super::lower_project_ast_to_nir(&entry, std::slice::from_ref(&shader))
    };
    let import = "use shader Grid;";
    let host = lower(import, "return Grid.W;").unwrap();
    assert_eq!(host.functions.len(), 1);
    assert!(matches!(
        host.functions[0].body.first(),
        Some(NirStmt::Return(Some(NirExpr::Int(20))))
    ));
    assert!(lower("", "return Grid.W;").is_err());
    for expr in [
        "W",
        "Grid.SECRET",
        "Grid.COMPUTED",
        "Grid.ALIAS",
        "Grid.FLAG",
        "Grid.local",
        "Grid.get()",
    ] {
        assert!(lower(import, &format!("return {expr};")).is_err(), "{expr}");
    }
    assert!(lower(import, "let Grid: i64 = 3; return Grid.W;").is_err());
}

#[test]
fn shader_binding_slots_accept_qualified_literals_including_nested_sets() {
    let shader = parse_nuis_ast(
        "mod shader Surface {
            pub const PARAMS: i64 = 0;
            pub const PIXELS: i64 = 7;
        }",
    )
    .unwrap();
    let entry = parse_nuis_ast(
        r#"
        use shader Surface;
        mod cpu Main {
            fn main() -> i64 {
                let pipeline: Pipeline = shader_pipeline("image", "triangle-strip");
                let data: ref Buffer = alloc_buffer(4, 0);
                let params: Binding = shader_uniform_binding(Surface.PARAMS, data);
                let pixels: Binding = shader_storage_binding_layout(Surface.PIXELS, "std430", data);
                let both: BindingSet = shader_bind_set(pipeline,
                    shader_uniform_binding_layout(Surface.PARAMS, "std140", data),
                    shader_storage_binding(Surface.PIXELS, data));
                return 0;
            }
        }
    "#,
    )
    .unwrap();
    let host = super::lower_project_ast_to_nir(&entry, &[shader]).unwrap();
    let body = &host.functions[0].body;
    let binding = |index: usize| {
        let NirStmt::Let { value, .. } = &body[index] else {
            panic!("expected binding")
        };
        value
    };
    assert!(matches!(
        binding(2),
        NirExpr::ShaderBinding {
            slot: 0,
            layout: None,
            ..
        }
    ));
    assert!(
        matches!(binding(3), NirExpr::ShaderBinding { slot: 7, layout: Some(layout), .. } if layout == "std430")
    );
    let NirExpr::ShaderBindSet { bindings, .. } = binding(4) else {
        panic!("expected bind set")
    };
    assert!(matches!(bindings.as_slice(), [
        NirExpr::ShaderBinding { slot: 0, layout: Some(layout), .. },
        NirExpr::ShaderBinding { slot: 7, layout: None, .. }
    ] if layout == "std140"));
}

#[test]
fn shader_binding_slots_never_evaluate_host_values_or_shader_expressions() {
    let shader = parse_nuis_ast(
        "mod shader Surface {
        pub const STORED: i64 = 3;
        pub const HUGE: i64 = 4294967296;
        pub const ALIAS: i64 = STORED;
        const PRIVATE: i64 = 3;
        pub fn slot_value() -> i64 { return STORED; }
    }",
    )
    .unwrap();
    let lower = |import: &str, prefix: &str, slot: &str| {
        let entry = parse_nuis_ast(&format!(
            "{import} mod cpu Main {{ fn main() -> i64 {{
                let data: ref Buffer = alloc_buffer(4, 0);
                {prefix}
                let b: Binding = shader_storage_binding({slot}, data);
                return 0;
            }} }}"
        ))
        .unwrap();
        super::lower_project_ast_to_nir(&entry, std::slice::from_ref(&shader))
    };
    let import = "use shader Surface;";
    for (imports, prefix, slot) in [
        ("", "", "Surface.STORED"),
        (import, "", "STORED"),
        (import, "", "Surface.PRIVATE"),
        (import, "", "Surface.ALIAS"),
        (import, "", "Surface.slot_value()"),
        (import, "", "Surface.STORED + 1"),
        (import, "let local: i64 = 3;", "local"),
        (import, "let Surface: i64 = 3;", "Surface.STORED"),
    ] {
        let err = lower(imports, prefix, slot).unwrap_err();
        assert!(
            err.contains("slot must be an integer literal"),
            "{slot}: {err}"
        );
    }
    assert!(lower(import, "", "Surface.HUGE")
        .unwrap_err()
        .contains("slot must fit u32"));
}

#[test]
fn inline_shader_resolves_the_same_public_literal_before_nir() {
    let source = "mod shader Grid {
        pub const W: i64 = 20;
        pub const H: i64 = 40;
        pub const PIXELS: i64 = 0;
        fn profile() {
            let wg: ShaderModule = shader_inline_wgsl(\"grid\", wgsl {
                binding(0, nuis_const(PIXELS, slot)) var<storage, read> pixels: array<u32, nuis_const(W * H)>;
            });
        }
    }";
    let module = parse_nuis_module(source).unwrap();
    assert!(matches!(
        module.functions[0].body.first(),
        Some(NirStmt::Let { value: NirExpr::ShaderInlineWgsl { source, .. }, .. })
            if source.contains("binding(0, 0)") && source.contains("array<u32, 800>") && !source.contains("nuis_const")
    ));
    for decl in [
        "const H: i64 = 40;",
        "pub const H: i64 = W;",
        "pub const H: i64 = 0;",
    ] {
        let bad = source.replace("pub const H: i64 = 40;", decl);
        let error = parse_nuis_module(&bad).unwrap_err();
        assert!(error.contains("nuis_const"), "{error}");
    }
}

#[test]
fn parses_pub_type_alias_items_into_ast() {
    let ast = parse_nuis_ast(
        r#"
        mod cpu Main {
          pub type Count = i64;

          fn main() -> Count {
            return 7;
          }
        }
        "#,
    )
    .unwrap();
    assert_eq!(ast.type_aliases.len(), 1);
    assert!(matches!(
        ast.type_aliases[0].visibility,
        AstVisibility::Public
    ));
    assert_eq!(ast.type_aliases[0].name, "Count");
    assert_eq!(ast.type_aliases[0].target.name, "i64");
}

#[test]
fn lowers_type_aliases_into_nir_and_resolves_declared_types() {
    let module = parse_nuis_module(
        r#"
        mod cpu Main {
          type Count = i64;

          fn main() -> Count {
            let value: Count = 7;
            return value;
          }
        }
        "#,
    )
    .unwrap();
    assert_eq!(module.type_aliases.len(), 1);
    assert_eq!(module.type_aliases[0].target.name, "i64");
    assert_eq!(
        module.functions[0]
            .return_type
            .as_ref()
            .map(|ty| ty.render()),
        Some("i64".to_owned())
    );
    assert!(matches!(
        module.functions[0].body.first(),
        Some(NirStmt::Let { ty: Some(ty), .. }) if ty.render() == "i64"
    ));
}

#[test]
fn helper_pub_type_aliases_can_cross_module() {
    let entry = parse_nuis_ast(
        r#"
        use cpu Types;

        mod cpu Main {
          fn main() -> i64 {
            let value: Count = 7;
            return value;
          }
        }
        "#,
    )
    .unwrap();
    let helper = parse_nuis_ast(
        r#"
        mod cpu Types {
          pub type Count = i64;
        }
        "#,
    )
    .unwrap();
    let module = super::lower_project_ast_to_nir(&entry, &[helper]).unwrap();
    let main_function = module
        .functions
        .iter()
        .find(|function| function.name == "main")
        .unwrap();
    assert!(matches!(
        main_function.body.first(),
        Some(NirStmt::Let { ty: Some(ty), .. }) if ty.render() == "i64"
    ));
}

#[test]
fn rejects_cyclic_type_aliases() {
    let error = parse_nuis_module(
        r#"
        mod cpu Main {
          type A = B;
          type B = A;

          fn main() -> i64 {
            return 0;
          }
        }
        "#,
    )
    .unwrap_err();
    assert!(
        error.contains("type alias `A` is cyclic") || error.contains("type alias `B` is cyclic"),
        "unexpected error: {error}"
    );
}

#[test]
fn lowers_generic_type_aliases_into_nir() {
    let module = parse_nuis_module(
        r#"
        mod cpu Main {
          pub type PipeOf<T> = Pipe<T>;

          fn use_pipe(pipe: PipeOf<i64>) -> i64 {
            return 0;
          }
        }
        "#,
    )
    .unwrap();
    assert_eq!(module.type_aliases.len(), 1);
    assert_eq!(module.type_aliases[0].generic_params.len(), 1);
    assert_eq!(module.type_aliases[0].target.render(), "Pipe<T>");
    let use_pipe = module
        .functions
        .iter()
        .find(|function| function.name == "use_pipe")
        .unwrap();
    assert_eq!(use_pipe.params[0].ty.render(), "Pipe<i64>");
}

#[test]
fn helper_pub_generic_type_aliases_can_cross_module() {
    let entry = parse_nuis_ast(
        r#"
        use cpu Types;

        mod cpu Main {
          fn use_pipe(pipe: PipeOf<i64>) -> i64 {
            return 0;
          }
        }
        "#,
    )
    .unwrap();
    let helper = parse_nuis_ast(
        r#"
        mod cpu Types {
          pub type PipeOf<T> = Pipe<T>;
        }
        "#,
    )
    .unwrap();
    let module = super::lower_project_ast_to_nir(&entry, &[helper]).unwrap();
    let use_pipe = module
        .functions
        .iter()
        .find(|function| function.name == "use_pipe")
        .unwrap();
    assert_eq!(use_pipe.params[0].ty.render(), "Pipe<i64>");
}
