use super::{NirExpr, NirStmt};

fn contains_serialize_intrinsic(expr: &NirExpr) -> bool {
    match expr {
        NirExpr::CpuExternCall { callee, .. } => {
            callee == "host_text_len"
                || callee == "host_serialize_text_into"
                || callee == "host_serialize_i64_into"
                || callee == "host_serialize_byte_into"
        }
        NirExpr::Binary { lhs, rhs, .. } => {
            contains_serialize_intrinsic(lhs) || contains_serialize_intrinsic(rhs)
        }
        _ => false,
    }
}

#[test]
fn compiles_inline_float_arithmetic_with_cpu_float_consts() {
    let artifacts = nuisc::pipeline::compile_source(
        r#"
        mod cpu Main {
          fn add32() -> f32 {
            let sum: f32 = 1.5 + 2.25;
            return sum;
          }

          fn add64() -> f64 {
            return 1.5 + 2.25;
          }

          fn main() -> i64 {
            let lhs: f32 = add32();
            let rhs: f64 = add64();
            if lhs < 10.0 {
              return 1;
            }
            if rhs > 1.0 {
              return 2;
            }
            return 0;
          }
        }
        "#,
    )
    .expect("inline float arithmetic source should compile");

    assert!(artifacts
        .yir
        .nodes
        .iter()
        .any(|node| node.op.module == "cpu" && node.op.instruction == "const_f32"));
    assert!(artifacts
        .yir
        .nodes
        .iter()
        .any(|node| node.op.module == "cpu" && node.op.instruction == "const_f64"));
}

#[test]
fn compiles_float_tail_recursion_with_float_loop_llvm_lowering() {
    let artifacts = nuisc::pipeline::compile_source(
        r#"
        mod cpu Main {
          fn walk(current: f64, acc: f64) -> f64 {
            if current <= 0.0 {
              return acc;
            }
            if current > 2.0 {
              return walk(current - 1.0, acc + current);
            }
            return walk(current - 1.0, acc * current);
          }

          fn main() -> i64 {
            let result: f64 = walk(4.0, 1.0);
            if result > 1.0 {
              return 7;
            }
            return 9;
          }
        }
        "#,
    )
    .expect("float tail recursion source should compile");

    assert!(artifacts.yir.nodes.iter().any(|node| {
        node.op.module == "cpu" && node.op.instruction == "loop_while_scalar_cond_chain"
    }));
    assert!(artifacts.llvm_ir.contains("fcmp ogt double"));
    assert!(artifacts.llvm_ir.contains("fsub double"));
    assert!(artifacts.llvm_ir.contains("fmul double"));
    assert!(artifacts.llvm_ir.contains("select i1"));
}

#[test]
fn compiles_text_serialization_intrinsics_into_buffer() {
    let artifacts = nuisc::pipeline::compile_source(
        r#"
        mod cpu Main {
          fn main() -> i64 {
            let buffer: ref Buffer = alloc_buffer(32, 0);
            let text_bytes: i64 = serialize_text_into("ok", buffer, 1);
            let digits: i64 = serialize_i64_into(42, buffer, 4);
            return
              text_len("ok")
              + text_bytes
              + digits
              + load_at(buffer, 1)
              + load_at(buffer, 4);
          }
        }
        "#,
    )
    .expect("text serialization intrinsics source should compile");

    assert!(artifacts.nir.functions.iter().any(|function| {
        function.body.iter().any(|stmt| match stmt {
            NirStmt::Let { value, .. } | NirStmt::Return(Some(value)) => {
                contains_serialize_intrinsic(value)
            }
            _ => false,
        })
    }));
    let llvm = &artifacts.llvm_ir;
    assert!(llvm.contains("call i64 @host_serialize_text_into"));
    assert!(llvm.contains("call i64 @host_serialize_i64_into"));
    assert!(llvm.contains("declare i64 @host_serialize_text_into("));
    assert!(llvm.contains("declare i64 @host_serialize_i64_into(i64, i64, i64)"));
}

#[test]
fn compiles_scalar_serialization_roundtrip_intrinsics() {
    let artifacts = nuisc::pipeline::compile_source(
        r#"
        mod cpu Main {
          fn main() -> i64 {
            let buffer: ref Buffer = alloc_buffer(32, 0);
            let bool_bytes: i64 = serialize_bool_into(true, buffer, 0);
            let digits: i64 = serialize_i64_into(314, buffer, 6);
            let parsed: i64 = deserialize_i64_from(buffer, 6, digits);
            return
              bool_bytes
              + digits
              + parsed
              + load_at(buffer, 0)
              + load_at(buffer, 6);
          }
        }
        "#,
    )
    .expect("scalar serialization roundtrip source should compile");

    assert!(artifacts
        .llvm_ir
        .contains("call i64 @host_serialize_bool_into"));
    assert!(artifacts
        .llvm_ir
        .contains("call i64 @host_deserialize_i64_from"));
}

#[test]
fn compiles_byte_serialization_intrinsics() {
    let artifacts = nuisc::pipeline::compile_source(
        r#"
        mod cpu Main {
          fn main() -> i64 {
            let buffer: ref Buffer = alloc_buffer(32, 0);
            let wrote: i64 = serialize_byte_into(13, buffer, 2);
            let byte: i64 = deserialize_byte_from(buffer, 2);
            let missing: i64 = serialize_byte_into(999, buffer, 3);
            return wrote + byte + missing + load_at(buffer, 2);
          }
        }
        "#,
    )
    .expect("byte serialization source should compile");

    assert!(artifacts
        .llvm_ir
        .contains("call i64 @host_serialize_byte_into"));
    assert!(artifacts
        .llvm_ir
        .contains("call i64 @host_deserialize_byte_from"));
}

#[test]
fn compiles_text_deserialization_intrinsics() {
    let artifacts = nuisc::pipeline::compile_source(
        r#"
        mod cpu Main {
          fn bool_score(flag: bool) -> i64 { if flag { return 1; } return 0; }
          fn main() -> i64 {
            let buffer: ref Buffer = alloc_buffer(32, 0);
            let written: i64 = serialize_text_into("hello", buffer, 2);
            let restored: String = deserialize_text_from(buffer, 2, written);
            let parsed_flag: bool = deserialize_bool_from(buffer, 0, 1);
            return text_len(restored) + bool_score(parsed_flag);
          }
        }
        "#,
    )
    .expect("text deserialization source should compile");

    assert!(artifacts
        .llvm_ir
        .contains("call i64 @host_deserialize_text_from"));
    assert!(artifacts.llvm_ir.contains("call ptr @nuis_host_text_ptr"));
}
