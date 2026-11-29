use super::*;
use std::{fs, path::PathBuf, process::Command};

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn compiled_binding_preserves_slot_width_and_unprojected_words() {
    let values = [i64::MIN, 16_777_217, -16_777_217, i64::MAX];
    let mut body = vec!["define i32 @main() {".to_owned()];
    let mut next = 0;
    let mut ok = "true".to_owned();
    for width in 1..=4 {
        let slot = if width == 1 { 0 } else { 30 };
        let packet = StructLlvmValueRef {
            type_name: "Packet".into(),
            fields: values[..width]
                .iter()
                .enumerate()
                .map(|(i, v)| (format!("f{i}"), LlvmValueRef::I64(v.to_string())))
                .collect(),
        };
        let binding = materialize(slot, &packet, &mut body, &mut next).unwrap();
        for (path, ty, expected) in [
            ("0".into(), "i32", i64::from(slot)),
            ("1".into(), "i32", width as i64),
        ]
        .into_iter()
        .chain(
            values
                .iter()
                .enumerate()
                .map(|(i, v)| (format!("2, {i}"), "i64", if i < width { *v } else { 0 })),
        ) {
            let value = fresh_reg(&mut next);
            let eq = fresh_reg(&mut next);
            let both = fresh_reg(&mut next);
            body.push(format!(
                "  {value} = extractvalue {DESCRIPTOR} {binding}, {path}"
            ));
            body.push(format!("  {eq} = icmp eq {ty} {value}, {expected}"));
            body.push(format!("  {both} = and i1 {ok}, {eq}"));
            ok = both;
        }
    }
    body.extend([
        format!("  %status = select i1 {ok}, i32 0, i32 1"),
        "  ret i32 %status".into(),
        "}".into(),
    ]);
    let path = std::env::temp_dir().join(format!("nuis-packet-binding-{}", std::process::id()));
    fs::create_dir(&path).unwrap();
    let dir = Scratch(path);
    let ir = dir.0.join("binding.ll");
    let binary = dir.0.join("check");
    fs::write(&ir, body.join("\n")).unwrap();
    let built = Command::new(std::env::var_os("CLANG").unwrap_or_else(|| "clang".into()))
        .arg(&ir)
        .args(["-O0", "-o"])
        .arg(&binary)
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    assert!(Command::new(binary).status().unwrap().success());
}
