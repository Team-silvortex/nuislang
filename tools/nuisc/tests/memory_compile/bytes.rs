use super::{compiled_source, nir_contains_host_callee, NirExpr, NirStmt, Path};

#[test]
fn compiles_hello_byte_buffer_memory_source() {
    let source = Path::new("../../examples/ns/memory/hello_byte_buffer.ns");
    nuisc::pipeline::compile_source_path(source)
        .expect("hello_byte_buffer memory source should compile");
}

#[test]
fn lowers_hello_byte_buffer_memory_source_with_byte_intrinsic_shape() {
    let artifacts = compiled_source("../../examples/ns/memory/hello_byte_buffer.ns");

    assert!(
        artifacts
            .llvm_ir
            .matches("call i64 @host_serialize_byte_into")
            .count()
            >= 2,
        "expected byte serialization host intrinsic path"
    );
    assert!(
        artifacts
            .yir
            .nodes
            .iter()
            .filter(|node| { node.op.module == "cpu" && node.op.instruction == "struct" })
            .count()
            >= 2,
        "expected bytes/subbytes lowering to materialize byte slice struct nodes"
    );
    assert!(
        artifacts
            .yir
            .nodes
            .iter()
            .any(|node| { node.op.module == "cpu" && node.op.instruction == "field" }),
        "expected byte subslice lowering to project slice fields"
    );
    assert!(
        artifacts
            .yir
            .nodes
            .iter()
            .any(|node| { node.op.module == "cpu" && node.op.instruction == "load_at" }),
        "expected byte slice read path to lower through load_at"
    );
    assert!(artifacts
        .llvm_ir
        .contains("call i64 @host_buffer_find_byte"));
}

#[test]
fn lowers_hello_byte_buffer_memory_source_with_alias_resolved_ref_buffer_type() {
    let artifacts = compiled_source("../../examples/ns/memory/hello_byte_buffer.ns");

    let main = artifacts
        .nir
        .functions
        .iter()
        .find(|function| function.name == "main")
        .expect("expected main function");
    assert!(main.body.iter().any(|stmt| {
        matches!(
            stmt,
            NirStmt::Let {
                name,
                ty: Some(ty),
                value: NirExpr::AllocBuffer { .. },
            } if name == "buffer" && ty.render() == "ref Buffer"
        )
    }));
}

#[test]
fn compiles_byte_buffer_alias_workflow_intrinsics() {
    let artifacts = nuisc::pipeline::compile_source(
        r#"
        mod cpu Main {
          type ByteBuffer = ref Buffer;

          fn write_hi(bytes: ByteBuffer) -> i64 {
            let wrote_h: i64 = serialize_byte_into(72, bytes, 0);
            let wrote_i: i64 = serialize_byte_into(105, bytes, 1);
            return wrote_h + wrote_i;
          }

          fn main() -> i64 {
            let bytes: ByteBuffer = alloc_buffer(16, 0);
            let wrote: i64 = write_hi(bytes);
            let second: i64 = deserialize_byte_from(bytes, 1);
            let marker: i64 = buffer_find_byte(bytes, 0, wrote, 105);
            return wrote + second + marker;
          }
        }
        "#,
    )
    .expect("byte buffer alias workflow source should compile");

    assert!(artifacts
        .llvm_ir
        .contains("call i64 @host_serialize_byte_into"));
    assert!(artifacts
        .llvm_ir
        .contains("call i64 @host_deserialize_byte_from"));
    assert!(artifacts
        .llvm_ir
        .contains("call i64 @host_buffer_find_byte"));
}

#[test]
fn compiles_byte_slice_fill_copy_compare_intrinsics() {
    let artifacts = nuisc::pipeline::compile_source(
        r#"
        mod cpu Main {
          type ByteSlice = Slice<i64>;

          fn main() -> i64 {
            let lhs_buffer: ref Buffer = alloc_buffer(8, 0);
            let rhs_buffer: ref Buffer = alloc_buffer(8, 0);
            let lhs: ByteSlice = bytes(lhs_buffer, 0, 4);
            let rhs: ByteSlice = bytes(rhs_buffer, 2, 4);
            let filled: i64 = fillbytes(lhs, 65);
            let copied: i64 = copybytes(rhs, lhs);
            let cmp: i64 = comparebytes(lhs, rhs);
            return filled + copied + cmp + rhs[0];
          }
        }
        "#,
    )
    .expect("byte slice fill/copy/compare source should compile");

    assert!(artifacts.llvm_ir.contains("call i64 @host_fill_bytes"));
    assert!(artifacts.llvm_ir.contains("call i64 @host_copy_bytes"));
    assert!(artifacts.llvm_ir.contains("call i64 @host_compare_bytes"));
}

#[test]
fn compiles_standardized_byte_slice_helper_api() {
    let artifacts = nuisc::pipeline::compile_source(
        r#"
        mod cpu Main {
          type ByteSlice = Slice<i64>;

          fn main() -> i64 {
            let lhs_buffer: ref Buffer = alloc_buffer(8, 0);
            let rhs_buffer: ref Buffer = alloc_buffer(8, 0);
            let lhs: ByteSlice = bytes(lhs_buffer, 0, 4);
            let rhs: ByteSlice = bytes(rhs_buffer, 1, 3);
            let filled: i64 = bytes_fill(lhs, 65);
            let copied: i64 = bytes_copy_from(lhs, rhs);
            let cmp: i64 = bytes_compare(lhs, rhs);
            let eq: bool = bytes_eq(lhs, rhs);
            let starts: bool = bytes_starts_with(lhs, rhs);
            let ends: bool = bytes_ends_with(lhs, rhs);
            return filled
              + copied
              + cmp
              + if eq { 1 } else { 0 }
              + if starts { 1 } else { 0 }
              + if ends { 1 } else { 0 };
          }
        }
        "#,
    )
    .expect("standardized byte helper API source should compile");

    assert!(artifacts.llvm_ir.contains("call i64 @host_fill_bytes"));
    assert!(artifacts.llvm_ir.contains("call i64 @host_copy_bytes"));
    assert!(artifacts.llvm_ir.contains("call i64 @host_compare_bytes"));
    assert!(artifacts.llvm_ir.contains("icmp eq i64"));
    assert!(
        artifacts
            .llvm_ir
            .matches("call i64 @host_compare_bytes")
            .count()
            >= 3
    );
}

#[test]
fn compiles_standardized_byte_slice_search_api() {
    let artifacts = nuisc::pipeline::compile_source(
        r#"
        mod cpu Main {
          type ByteSlice = Slice<i64>;

          fn main() -> i64 {
            let buffer: ref Buffer = alloc_buffer(64, 0);
            let written: i64 = serialize_text_into("Header: value\r\n", buffer, 0);
            let view: ByteSlice = bytes(buffer, 0, written);
            let colon: i64 = bytes_find_byte(view, 58);
            let value: i64 = bytes_find_text(view, "value");
            let line_end: i64 = bytes_find_line_end(view);
            let trimmed: i64 = bytes_trim_line_end(view);
            return colon + value + line_end + trimmed;
          }
        }
        "#,
    )
    .expect("standardized byte search API source should compile");

    assert!(nir_contains_host_callee(
        &artifacts.nir,
        "host_buffer_find_byte"
    ));
    assert!(nir_contains_host_callee(
        &artifacts.nir,
        "host_buffer_find_text"
    ));
    assert!(nir_contains_host_callee(
        &artifacts.nir,
        "host_buffer_find_line_end"
    ));
    assert!(nir_contains_host_callee(
        &artifacts.nir,
        "host_buffer_trim_line_end"
    ));
}

#[test]
fn compiles_standardized_byte_slice_contains_api() {
    let artifacts = nuisc::pipeline::compile_source(
        r#"
        mod cpu Main {
          type ByteSlice = Slice<i64>;

          fn main() -> i64 {
            let buffer: ref Buffer = alloc_buffer(64, 0);
            let written: i64 = serialize_text_into("Header: value\r\n", buffer, 0);
            let view: ByteSlice = bytes(buffer, 0, written);
            let has_colon: bool = bytes_contains_byte(view, 58);
            let has_value: bool = bytes_contains_text(view, "value");
            return if has_colon && has_value { 1 } else { 0 };
          }
        }
        "#,
    )
    .expect("standardized byte contains API source should compile");

    assert!(nir_contains_host_callee(
        &artifacts.nir,
        "host_buffer_find_byte"
    ));
    assert!(nir_contains_host_callee(
        &artifacts.nir,
        "host_buffer_find_text"
    ));
    assert!(artifacts.llvm_ir.contains("icmp ne i64"));
}

#[test]
fn compiles_standardized_byte_slice_partition_api() {
    let artifacts = nuisc::pipeline::compile_source(
        r#"
        mod cpu Main {
          type ByteSlice = Slice<i64>;

          fn main() -> i64 {
            let buffer: ref Buffer = alloc_buffer(64, 0);
            let written: i64 = serialize_text_into("Header: value\r\n", buffer, 0);
            let view: ByteSlice = bytes(buffer, 0, written);
            let colon: i64 = bytes_find_byte(view, 58);
            let name: ByteSlice = bytes_slice_before(view, colon);
            let value: ByteSlice = bytes_slice_after(view, colon);
            return name.len + value.len + value[0];
          }
        }
        "#,
    )
    .expect("standardized byte partition API source should compile");

    let struct_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "struct")
        .count();
    assert!(
        struct_count >= 3,
        "expected bytes + before + after struct nodes"
    );
    assert!(artifacts
        .yir
        .nodes
        .iter()
        .any(|node| node.op.module == "cpu" && node.op.instruction == "load_at"));
}

#[test]
fn compiles_standardized_byte_split_once_api() {
    let artifacts = nuisc::pipeline::compile_source(
        r#"
        mod cpu Main {
          type ByteSlice = Slice<i64>;

          fn main() -> i64 {
            let buffer: ref Buffer = alloc_buffer(64, 0);
            let written: i64 = serialize_text_into("Header: value\r\n", buffer, 0);
            let view: ByteSlice = bytes(buffer, 0, written);
            let colon_split = bytes_split_once_byte(view, 58);
            let value_split = bytes_split_once_text(view, "value");
            return colon_split.index
              + value_split.index
              + colon_split.before.len
              + value_split.after.len
              + if colon_split.found { 1 } else { 0 };
          }
        }
        "#,
    )
    .expect("standardized byte split-once API source should compile");

    let struct_count = artifacts
        .yir
        .nodes
        .iter()
        .filter(|node| node.op.module == "cpu" && node.op.instruction == "struct")
        .count();
    assert!(
        struct_count >= 5,
        "expected bytes + byte split + text split + nested slice structs"
    );
    assert!(nir_contains_host_callee(
        &artifacts.nir,
        "host_buffer_find_byte"
    ));
    assert!(nir_contains_host_callee(
        &artifacts.nir,
        "host_buffer_find_text"
    ));
}
