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
    println!("cargo:rerun-if-changed=components/token_hex.ns");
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
    let llvm = PathBuf::from(env::var_os("NUISC_LLVM_BIN").unwrap_or_default());
    let source = fs::canonicalize("components/token_hex.ns").unwrap();
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    // A private cwd isolates stage0's relative compile cache, including after a toolchain change.
    let scratch = out.join("token-hex-build");
    if scratch.exists() {
        fs::remove_dir_all(&scratch).unwrap();
    }
    fs::create_dir(&scratch).unwrap();
    run(Command::new(stage0)
        .current_dir(&scratch)
        .arg("compile")
        .arg(source)
        .args(["aot", "--packaging-mode", "native-cpu-llvm"]));
    // Keep the record writer, not a second application entry or its host runtime.
    run(Command::new(llvm.join("opt")).current_dir(&scratch).args([
        "-passes=internalize,globaldce,default<O2>",
        "-internalize-public-api-list=nuis_fn_token_record_chunk_v1",
        "aot/token_hex.ll",
        "-o",
        "leaf.bc",
    ]));
    run(Command::new(llvm.join("clang"))
        .current_dir(&scratch)
        .args(["-c", "-fPIC", "leaf.bc", "-o", "leaf.o"]));
    run(Command::new("ar")
        .current_dir(&scratch)
        .args(["crs", "libnuis_token_hex.a", "leaf.o"]));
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
