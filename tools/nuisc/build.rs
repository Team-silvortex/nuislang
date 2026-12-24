use std::{env, fs, path::PathBuf, process::Command};

fn run(command: &mut Command) {
    let output = command
        .output()
        .unwrap_or_else(|e| panic!("{command:?}: {e}"));
    assert!(
        output.status.success(),
        "{command:?} failed ({}):\n{}\n{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

fn main() {
    println!("cargo:rustc-check-cfg=cfg(nuis_token_hex_native)");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=components");
    println!("cargo:rerun-if-env-changed=NUISC_TOKEN_HEX_STAGE0");
    let Some(stage0) = env::var_os("NUISC_TOKEN_HEX_STAGE0") else {
        return;
    };
    assert_eq!(
        env::var("HOST").unwrap(),
        env::var("TARGET").unwrap(),
        "the optional token encoder currently builds for the native compiler host only"
    );
    assert!(
        matches!(
            env::var("CARGO_CFG_TARGET_OS").as_deref(),
            Ok("macos" | "linux")
        ),
        "native token encoder requires a Darwin or Linux host toolchain"
    );
    let stage0 =
        fs::canonicalize(stage0).expect("NUISC_TOKEN_HEX_STAGE0 must name a frozen compiler");
    println!("cargo:rerun-if-changed={}", stage0.display());
    println!("cargo:rerun-if-changed=../../nustar-packages");
    println!("cargo:rerun-if-env-changed=NUISC_LLVM_BIN");
    let mut llvm = PathBuf::from(env::var_os("NUISC_LLVM_BIN").unwrap_or_default());
    let mut seed_path = env::var_os("PATH").unwrap_or_default();
    if !llvm.as_os_str().is_empty() {
        // A frozen seed invokes clang by name for native-cpu-llvm. Check the
        // selected tool before PATH lookup can fall through to another clang.
        llvm = fs::canonicalize(llvm).expect("resolve NUISC_LLVM_BIN");
        run(Command::new(llvm.join("clang")).arg("--version"));
        seed_path =
            env::join_paths(std::iter::once(llvm.clone()).chain(env::split_paths(&seed_path)))
                .expect("add NUISC_LLVM_BIN to the seed PATH");
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    // A private cwd isolates stage0's relative compile cache, including after a toolchain change.
    let scratch = out.join("token-hex-build");
    if scratch.exists() {
        fs::remove_dir_all(&scratch).unwrap();
    }
    fs::create_dir(&scratch).unwrap();
    // A frozen compiler can outlive its source checkout. Give its existing
    // cwd fallback access to the tracked registry without sharing compile caches.
    #[cfg(unix)]
    std::os::unix::fs::symlink(
        fs::canonicalize("../../nustar-packages").expect("resolve workspace NuStar packages"),
        scratch.join("nustar-packages"),
    )
    .expect("link workspace NuStar packages into the seed directory");
    let mut archive = Command::new("ar");
    archive
        .current_dir(&scratch)
        .args(["crs", "libnuis_token_hex.a"]);
    for (module, entries) in [
        ("token_hex", "nuis_fn_token_record_chunk_v1"),
        (
            "ascii_identifier",
            "nuis_fn_ascii_identifier_span_v1,nuis_fn_ascii_symbol_v1,nuis_fn_ascii_token_start_v1",
        ),
        ("decimal_span", "nuis_fn_decimal_span_v1"),
        ("decimal_i64", "nuis_fn_decimal_i64_v1"),
        (
            "comparison_op",
            "nuis_fn_comparison_op_v1,nuis_fn_arithmetic_op_v1,nuis_fn_name_suffix_v1,nuis_fn_infix_step_v1",
        ),
        (
            "equality_op",
            "nuis_fn_equality_op_v1,nuis_fn_assignment_op_v1",
        ),
        ("logical_op", "nuis_fn_logical_op_v1,nuis_fn_unary_op_v1"),
        (
            "postfix",
            "nuis_fn_postfix_step_v1,nuis_fn_postfix_member_v1,nuis_fn_postfix_argument_v1",
        ),
        ("literal_fields", "nuis_fn_literal_field_step_v1"),
        ("declaration_fields", "nuis_fn_declaration_field_step_v1"),
        (
            "type_lists",
            "nuis_fn_generic_parameter_step_v1,nuis_fn_type_list_step_v1",
        ),
        ("signature_lists", "nuis_fn_signature_step_v1"),
        ("type_reference", "nuis_fn_type_reference_step_v1"),
        ("enum_variants", "nuis_fn_enum_variant_step_v1"),
        ("attribute_arguments", "nuis_fn_attribute_argument_step_v1"),
        ("match_arms", "nuis_fn_match_arm_step_v1"),
        (
            "match_patterns",
            "nuis_fn_match_pattern_step_v1,nuis_fn_match_alternative_v1",
        ),
        ("destructure_fields", "nuis_fn_destructure_field_step_v1"),
        ("local_heads", "nuis_fn_local_head_step_v1"),
        ("blocks", "nuis_fn_block_step_v1"),
        ("statement_entry", "nuis_fn_statement_entry_v1"),
        ("primary", "nuis_fn_primary_step_v1,nuis_fn_primary_paren_v1"),
        ("module_items", "nuis_fn_module_item_step_v1"),
        ("module_headers", "nuis_fn_module_header_step_v1"),
        ("function_heads", "nuis_fn_function_head_step_v1"),
        ("nominal_heads", "nuis_fn_nominal_head_step_v1"),
        ("type_alias_heads", "nuis_fn_type_alias_head_step_v1"),
        ("trait_declarations", "nuis_fn_trait_declaration_step_v1"),
        (
            "control_flow",
            "nuis_fn_control_statement_step_v1,nuis_fn_if_expression_step_v1",
        ),
        ("simple_statements", "nuis_fn_simple_statement_step_v1"),
        ("link_statements", "nuis_fn_link_statement_step_v1"),
        (
            "assignment_statements",
            "nuis_fn_assignment_statement_step_v1",
        ),
        ("quoted_string", "nuis_fn_quoted_string_span_v1"),
        ("string_unescape", "nuis_fn_string_unescape_v1"),
    ] {
        let source = fs::canonicalize(format!("components/{module}.ns")).unwrap();
        run(Command::new(&stage0)
            .env("PATH", &seed_path)
            .current_dir(&scratch)
            .arg("compile")
            .arg(source)
            .args([module, "--packaging-mode", "native-cpu-llvm"]));
        // Link only the selected leaves from each module, never its application entry.
        run(Command::new(llvm.join("opt")).current_dir(&scratch).args([
            "-passes=internalize,globaldce,default<O2>",
            &format!("-internalize-public-api-list={entries}"),
            &format!("{module}/{module}.ll"),
            "-o",
            "leaf.bc",
        ]));
        let object = format!("{module}.o");
        run(Command::new(llvm.join("clang"))
            .current_dir(&scratch)
            .args(["-c", "-fPIC", "leaf.bc", "-o", &object]));
        archive.arg(object);
    }
    run(&mut archive);
    fs::copy(
        scratch.join("libnuis_token_hex.a"),
        out.join("libnuis_token_hex.a"),
    )
    .unwrap();
    fs::remove_dir_all(scratch).unwrap();
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=nuis_token_hex");
    println!("cargo:rustc-cfg=nuis_token_hex_native");
}
