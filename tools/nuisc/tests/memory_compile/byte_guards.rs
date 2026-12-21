use std::sync::{Arc, Mutex};
use yir_core::{
    ExecutionState, FunctionParameterContract, InstructionSemantics, Node, RegisteredMod, Resource,
    Value,
};

// Observe calls in the real executor, not just occurrences in the emitted IR.
// The reference CPU does not implement the external byte comparison service.
struct CompareProbe {
    cpu: Box<dyn RegisteredMod>,
    reads: Arc<Mutex<Vec<[i64; 4]>>>,
}

impl RegisteredMod for CompareProbe {
    fn module_name(&self) -> &'static str {
        "cpu"
    }

    fn describe(&self, node: &Node, resource: &Resource) -> Result<InstructionSemantics, String> {
        self.cpu.describe(node, resource)
    }

    fn function_parameter(
        &self,
        node: &Node,
        resource: &Resource,
    ) -> Result<Option<FunctionParameterContract>, String> {
        self.cpu.function_parameter(node, resource)
    }

    fn validate_function_argument(
        &self,
        node: &Node,
        resource: &Resource,
        value: &Value,
    ) -> Result<(), String> {
        self.cpu.validate_function_argument(node, resource, value)
    }

    fn function_exit(
        &self,
        node: &Node,
        resource: &Resource,
        state: &ExecutionState,
    ) -> Result<Option<Value>, String> {
        self.cpu.function_exit(node, resource, state)
    }

    fn execute(
        &self,
        node: &Node,
        resource: &Resource,
        state: &mut ExecutionState,
    ) -> Result<Value, String> {
        if node.op.instruction != "extern_call_i64" {
            return self.cpu.execute(node, resource, state);
        }
        let [abi, symbol, a, start, len, b, other, size] = node.op.args.as_slice() else {
            panic!("unexpected extern: {:?}", node.op.args);
        };
        assert_eq!(abi, "c");
        assert_eq!(symbol, "host_compare_bytes");
        let left = state.read_heap_buffer(state.expect_pointer(a)?)?;
        let right = state.read_heap_buffer(state.expect_pointer(b)?)?;
        let read = [
            state.expect_int(start)?,
            state.expect_int(len)?,
            state.expect_int(other)?,
            state.expect_int(size)?,
        ];
        self.reads.lock().unwrap().push(read);
        let [start, len, other, size] = read.map(|i| usize::try_from(i).unwrap());
        let equal = left.elements[start..start + len] == right.elements[other..other + size];
        Ok(Value::Int(i64::from(!equal)))
    }
}

fn program(predicate: &str) -> String {
    format!(
        r#"
        mod cpu Main {{
          fn main() -> i64 {{
            let storage: ref Buffer = alloc_buffer(12, 65);
            store_at(storage, 3, 66);
            store_at(storage, 4, 67);
            store_at(storage, 5, 68);
            let base = bytes(storage, 2, 4);
            let head = subbytes(base, 0, 2);
            let tail = subbytes(base, 2, 2);
            let longer = bytes(storage, 0, 5);
            let empty = bytes(storage, 8, 0);
            let enabled: bool = load_at(storage, 3) == 66;
            let hit = {predicate};
            return if hit {{ 1 }} else {{ 0 }};
          }}
        }}
    "#
    )
}

#[test]
fn compare_runs_once_only_for_selected_windows() {
    for (expression, expected, reads) in [
        ("bytes_starts_with(base, longer)", 0, vec![]),
        ("bytes_ends_with(base, longer)", 0, vec![]),
        ("bytes_starts_with(base, head)", 1, vec![[2, 2, 2, 2]]),
        ("bytes_ends_with(base, tail)", 1, vec![[4, 2, 4, 2]]),
        ("bytes_starts_with(base, tail)", 0, vec![[2, 2, 4, 2]]),
        ("bytes_ends_with(base, head)", 0, vec![[4, 2, 2, 2]]),
        ("bytes_starts_with(base, empty)", 1, vec![[2, 0, 8, 0]]),
        ("bytes_ends_with(base, empty)", 1, vec![[6, 0, 8, 0]]),
        ("bytes_ends_with(base, base)", 1, vec![[2, 4, 2, 4]]),
        ("enabled || bytes_starts_with(base, head)", 1, vec![]),
        ("!enabled && bytes_ends_with(base, tail)", 0, vec![]),
        (
            "enabled && bytes_ends_with(base, tail)",
            1,
            vec![[4, 2, 4, 2]],
        ),
        (
            "bytes_starts_with(base, head) && bytes_ends_with(base, tail)",
            1,
            vec![[2, 2, 2, 2], [4, 2, 4, 2]],
        ),
        (
            "bytes_starts_with(base, tail) && bytes_ends_with(base, tail)",
            0,
            vec![[2, 2, 4, 2]],
        ),
        (
            "bytes_starts_with(base, head) || bytes_ends_with(base, tail)",
            1,
            vec![[2, 2, 2, 2]],
        ),
        (
            "bytes_ends_with(base, longer) || bytes_starts_with(base, head)",
            1,
            vec![[2, 2, 2, 2]],
        ),
        (
            "!enabled && bytes_ends_with(base, bytes(storage, 4, 2))",
            0,
            vec![],
        ),
        (
            "bytes_ends_with(base, bytes(storage, 4, 2))",
            1,
            vec![[4, 2, 4, 2]],
        ),
        (
            "bytes_starts_with(bytes(storage, 2, 4), subbytes(base, 0, 2))",
            1,
            vec![[2, 2, 2, 2]],
        ),
    ] {
        let compiled = nuisc::pipeline::compile_source(&program(expression))
            .unwrap_or_else(|e| panic!("{expression}: {e}"));
        let mut registry = yir_verify::default_registry();
        let observed = Arc::new(Mutex::new(Vec::new()));
        let cpu = registry.remove("cpu").unwrap();
        registry.register(CompareProbe {
            cpu,
            reads: observed.clone(),
        });
        let trace = yir_exec::execute_module_with_registry(&compiled.yir, &registry)
            .unwrap_or_else(|e| panic!("{expression}: {e}"));
        assert_eq!(*observed.lock().unwrap(), reads, "{expression}");
        let result = compiled
            .yir
            .functions
            .iter()
            .find(|f| f.role == yir_core::YirFunctionRole::Entry)
            .unwrap()
            .result
            .as_ref()
            .unwrap();
        assert_eq!(
            trace.values.get(&result.node),
            Some(&Value::Int(expected)),
            "{expression}"
        );
    }
}

#[test]
fn suffix_offset_and_read_depend_on_the_length_guard() {
    let compiled =
        nuisc::pipeline::compile_source(&program("bytes_ends_with(base, longer)")).unwrap();
    let yir = &compiled.yir;
    let compare = yir
        .nodes
        .iter()
        .find(|node| {
            node.op.instruction == "extern_call_i64"
                && node
                    .op
                    .args
                    .get(1)
                    .is_some_and(|s| s == "host_compare_bytes")
        })
        .expect("suffix comparison");
    let producer = |name: &str| yir.nodes.iter().find(|node| node.name == name).unwrap();
    let offset = producer(&compare.op.args[3]);
    assert_eq!(offset.op.instruction, "add");
    let delta = producer(&offset.op.args[1]);
    assert_eq!(delta.op.instruction, "sub");
    // An incidental ordering in the node list is not a scheduling constraint.
    let guarded = |node: &Node| {
        yir.edges.iter().any(|edge| {
            edge.kind == yir_core::EdgeKind::Effect
                && edge.to == node.name
                && producer(&edge.from).op.instruction == "guard_return"
        })
    };
    for node in [delta, offset, compare] {
        assert!(guarded(node), "unguarded suffix operation: {node:?}");
    }
}

#[test]
#[cfg(all(
    any(target_os = "macos", target_os = "linux"),
    target_pointer_width = "64"
))]
fn byte_intrinsics_link_and_execute_without_source_externs() {
    use super::fixture::temp_dir;
    use std::{fs, process::Command};
    for (source, exit, stdout) in [
        (
            include_str!("../../../../examples/ns/memory/hello_byte_buffer.ns").to_owned(),
            0,
            "186",
        ),
        (
            program("bytes_starts_with(base, head) && bytes_ends_with(base, tail)"),
            1,
            "",
        ),
        (
            program("bytes_starts_with(base, longer) || bytes_ends_with(base, longer)"),
            0,
            "",
        ),
        (
            program("bytes_starts_with(base, tail) || bytes_ends_with(base, head)"),
            0,
            "",
        ),
        (
            r#"mod cpu Main {
                fn main() -> i64 {
                    let base: ref Buffer = alloc_buffer(4, 65);
                    let other: ref Buffer = alloc_buffer(2, 65);
                    let view = bytes(base, 1, 3);
                    let needle = bytes(other, 0, 2);
                    let before = bytes_ends_with(view, needle);
                    let count = serialize_byte_into(66, other, 1);
                    let after = bytes_ends_with(view, needle);
                    let last = deserialize_byte_from(other, 1);
                    return if before && !after { last + count } else { 0 };
                }
            }"#
            .to_owned(),
            67,
            "",
        ),
        (
            r#"mod cpu Main {
                fn main() -> i64 {
                    let buffer: ref Buffer = alloc_buffer(8, 65);
                    store_at(buffer, 3, 58);
                    let view = bytes(buffer, 1, 5);
                    let split = bytes_split_once_byte(view, 58);
                    let prefix = bytes_starts_with(view, split.before);
                    let suffix = bytes_ends_with(view, split.after);
                    return if prefix && suffix { 3 } else { 0 };
                }
            }"#
            .to_owned(),
            3,
            "",
        ),
    ] {
        let root = temp_dir("byte_guards");
        let input = root.join("case.ns");
        let out = root.join("out");
        fs::write(&input, &source).unwrap();
        let compile = Command::new(env!("CARGO_BIN_EXE_nuisc"))
            .current_dir(&root)
            .arg("compile")
            .arg(&input)
            .arg(&out)
            .output()
            .unwrap();
        assert!(
            compile.status.success(),
            "{source}\n{}",
            String::from_utf8_lossy(&compile.stderr)
        );
        let run = Command::new(out.join("case"))
            .current_dir(&root)
            .output()
            .unwrap();
        assert_eq!(
            run.status.code(),
            Some(exit),
            "{source}\n{}",
            String::from_utf8_lossy(&run.stderr)
        );
        assert_eq!(
            String::from_utf8(run.stdout).unwrap().trim(),
            stdout,
            "{source}"
        );
    }
}
