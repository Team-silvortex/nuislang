use super::*;
use crate::frontend::lexer::tokenize;

fn parser(source: &str) -> Parser {
    Parser::new(tokenize(source).unwrap())
}

#[test]
fn mixed_members_keep_metadata_visibility_and_abi() {
    use AstVisibility::Public;
    let source = include_str!("../../../../scripts/bootstrap/fixtures/module_items.ns");
    let m = parser(source).parse_module().unwrap();
    #[cfg(nuis_token_hex_native)]
    {
        let mut seed = parser(source);
        seed.reference_control = true;
        seed.reference_blocks = true;
        assert_eq!(m, seed.parse_module().unwrap());
    }
    assert_eq!(m.attributes.len(), 1);
    assert_eq!(m.externs.len(), 2);
    for (f, name, host) in [
        (&m.externs[0], "count", "argv.count"),
        (&m.externs[1], "write_label", "stdout.write"),
    ] {
        assert_eq!(f.name, name);
        assert_eq!(f.visibility, Public);
        assert_eq!(f.abi, "c");
        assert_eq!(f.host_symbol.as_deref(), Some(host));
    }
    let sample = &m.structs[0];
    assert_eq!(sample.attributes.len(), 2);
    assert_eq!(sample.fields[0].name, "value");
    assert_eq!(m.enums[0].variants.len(), 2);
    assert_eq!(m.traits[0].methods[0].name, "combine");
    assert_eq!(m.impls[0].trait_name, "Combine");
    assert_eq!(m.impls[0].methods[0].name, "combine");
    assert_eq!(m.consts[0].value, AstExpr::Int(4));
    assert_eq!(m.type_aliases[0].target.name, "Sample");
    assert_eq!(m.functions[0].attributes[1].name, "noinline");
    assert_eq!(m.functions[1].name, "main");
    for (visibility, attrs) in [
        (sample.visibility, &sample.attributes),
        (m.enums[0].visibility, &m.enums[0].attributes),
        (m.traits[0].visibility, &m.traits[0].attributes),
        (m.consts[0].visibility, &m.consts[0].attributes),
        (m.type_aliases[0].visibility, &m.type_aliases[0].attributes),
        (m.functions[0].visibility, &m.functions[0].attributes),
    ] {
        assert_eq!(visibility, Public);
        assert_eq!(attrs[0].name, "doc");
    }
}

#[test]
fn preamble_and_body_end_at_their_own_boundaries() {
    let mut p = parser(
        r#"
        /// First.
        use cpu Utility;
        /// Before extern.
        pub extern interface Input { fn read() -> i64; }
        /// After extern.
        mod cpu First {
            pub extern "c" interface Output {
                @host_symbol("stdout.write") fn write(text: i64) -> i64;
            }
            /// Not a module comment.
            pub async fn run() { return; }
            test("case") fn sample() {}
            benchmark("measure") fn bench() {}
        }
        /// Second.
        extern fn clock() -> i64;
        mod cpu Second {}
    "#,
    );
    let modules = p.parse_modules().unwrap();
    assert_eq!(modules.len(), 2);
    let (first, second) = (&modules[0], &modules[1]);
    assert_eq!(first.attributes.len(), 3);
    assert_eq!(first.uses[0].unit, "Utility");
    assert_eq!(first.extern_interfaces.len(), 2);
    let input = &first.extern_interfaces[0];
    assert_eq!(input.abi, "nurs");
    assert_eq!(input.visibility, AstVisibility::Public);
    assert_eq!(input.methods[0].interface.as_deref(), Some("Input"));
    let output = &first.extern_interfaces[1];
    assert_eq!(output.methods[0].abi, "c");
    assert_eq!(
        output.methods[0].host_symbol.as_deref(),
        Some("stdout.write")
    );
    assert!(first.functions[0].is_async);
    assert_eq!(first.functions[0].attributes.len(), 1);
    assert_eq!(first.functions[1].test_name.as_deref(), Some("case"));
    assert_eq!(
        first.functions[2].benchmark_name.as_deref(),
        Some("measure")
    );
    assert_eq!(second.unit, "Second");
    assert_eq!(second.attributes.len(), 1);
    assert_eq!(second.externs[0].name, "clock");
    assert_eq!(p.cursor, p.tokens.len());
}

#[test]
fn rejected_prefixes_leave_the_diagnostic_at_the_original_token() {
    for (body, expected, rest) in [
        ("mod cpu Bad {}", "nested mod definitions", "mod cpu Bad {}"),
        (
            "pub mod cpu Bad {}",
            "expected `fn`, found identifier `mod`",
            "cpu Bad {}",
        ),
        (
            "pub pub enum E {}",
            "duplicate `pub` visibility",
            "pub enum E {}",
        ),
        (
            "pub @tag pub fn f() {}",
            "duplicate `pub` visibility",
            "pub fn f() {}",
        ),
        ("pub } after", "expected `fn`, found symbol `}`", "after"),
        (
            "@ ; struct Bad {}",
            "expected identifier, found symbol `;`",
            "struct Bad {}",
        ),
        (
            "@tag((x)) struct Bad {}",
            "expected annotation attribute value",
            "(x)) struct Bad {}",
        ),
        (
            "@tag impl T for X {}",
            "expected `impl`, found symbol `@`",
            "tag impl T for X {}",
        ),
        (
            "pub impl T for X {}",
            "expected `impl`, found identifier `pub`",
            "impl T for X {}",
        ),
        (
            "@tag extern fn f();",
            "only support `pub` before `extern`",
            "extern fn f();",
        ),
        (
            "@tag type T = X;",
            "top-level type alias currently only supports",
            "= X;",
        ),
        (
            "@tag const X = 1;",
            "top-level const currently only supports",
            "= 1;",
        ),
        ("@tag trait X {}", "trait currently only supports", "{}"),
        ("pub", "expected `fn`, found end of input", ""),
    ] {
        let mut p = parser(&format!("mod cpu Main {{ {body}"));
        let error = p.parse_module_item().unwrap_err();
        assert!(error.contains(expected), "{body}: {error}");
        assert_eq!(p.tokens[p.cursor..], tokenize(rest).unwrap(), "{body}");
    }
}

#[test]
fn preview_does_not_consume_or_recurse_through_attributes() {
    use ModuleMember::*;
    use ModuleSite::*;
    let long = format!(
        "{}pub {}enum E {{}}",
        "@tag ".repeat(2048),
        "/// doc\n".repeat(2048)
    );
    let deep = format!(
        "@tag({}fn{}) const X = 1;",
        "(".repeat(4096),
        ")".repeat(4096)
    );
    for (source, preamble, body) in [
        (long.as_str(), End, Enum),
        (deep.as_str(), End, Const),
        ("@tag(\"@\\\"})\") pub @next struct S {}", End, Struct),
        ("@a pub /// x\n@b extern fn f();", Extern, Extern),
        ("pub @a pub extern fn f();", End, Function),
        ("@tag((type) extern", End, Function),
        ("@ }", End, Function),
        ("pub mod cpu X {}", End, Function),
        ("mod cpu X {}", End, NestedModule),
        ("}", End, End),
        ("", End, Function),
    ] {
        let mut p = parser(&format!("skip {source}"));
        p.expect_word("skip").unwrap();
        assert_eq!(p.module_member(Preamble).unwrap(), preamble);
        assert_eq!(p.module_member(Body).unwrap(), body);
        assert_eq!(p.cursor, 1);
    }
}

#[cfg(nuis_token_hex_native)]
#[test]
fn candidate_module_items_match_seed_selection_ast_error_and_cursor() {
    let mut cases = 0;
    for prefix in [
        "",
        "pub ",
        "/// note\n",
        "@tag ",
        "@doc(\"text\") ",
        "pub @doc(\"x\") ",
        "@doc(\"x\") pub ",
        "/// a\npub /// b\n",
        "pub pub ",
        "@tag pub @other pub ",
        "@a @b(1) ",
        "@a(ok = true) pub ",
        "pub @a(name = \"a),(@}\") ",
        "@true ",
        "@fn ",
        "@ ",
        "@() ",
        "@a((1)) ",
        "@a( ",
        "@a(1, ",
        "@a(1 = x) ",
        "@doc(\"x\") @doc(\"y\") pub ",
        "///\n@tag() ",
        "pub /// x\n@tag // note\n",
    ] {
        for item in [
            "extern fn foo() -> i64;",
            "extern \"c\" @host_symbol(\"argv.count\") fn n() -> i64;",
            "extern interface X { fn f() -> i64; }",
            "extern \"c\" interface X { bad }",
            "extern",
            "extern \"c\" @tag fn f();",
            "external fn f() {}",
            "struct S { value: i64 }",
            "struct S { x }",
            "structural S {}",
            "enum E { A, B(i64) }",
            "enum E {",
            "trait T { fn f(self: Self) -> i64; }",
            "trait T { pub fn f() {} }",
            "impl T for i64 {}",
            "impl T i64 {}",
            "const C: i64 = 1;",
            "const C = ;",
            "type X = i64;",
            "type X i64;",
            "fn f() {}",
            "fn f() -> i64 { (3) }",
            "async fn main() {}",
            "test(\"case\") fn g() {}",
            "benchmark(\"bench\") fn h() {}",
            "async struct S {}",
            "mod cpu Other {}",
            "mod",
            "fn",
            "use cpu U;",
            "pub",
            "@doc(\"hi\")",
            "/// next\n",
            "}",
            ")",
            ";",
            "->",
            "0",
            "\"struct\"",
            "",
        ] {
            for suffix in ["", " }", " fn tail() {} }", " } mod cpu More {}"] {
                let input = format!("{prefix}{item}{suffix}");
                let tokens = tokenize(&format!("skip {input}")).unwrap();
                let mut probe = Parser::new(tokens);
                probe.expect_word("skip").unwrap();
                for (site, start) in [
                    (ModuleSite::Preamble, "extern fn anchor() -> i64;"),
                    (ModuleSite::Body, "mod cpu Main {"),
                ] {
                    assert_eq!(
                        probe.module_member(site).unwrap(),
                        probe.reference_module_member(site),
                        "{site:?}: {input:?}"
                    );
                    assert_eq!(probe.cursor, 1);
                    let tokens = tokenize(&format!("skip {start} {input}")).unwrap();
                    let parse = |reference| {
                        let mut p = Parser::new(tokens.clone());
                        p.reference_control = reference;
                        p.reference_blocks = reference;
                        p.expect_word("skip").unwrap();
                        let result = p.parse_module_item();
                        (
                            result,
                            p.cursor,
                            p.allow_struct_literals,
                            p.expression_depth,
                        )
                    };
                    assert_eq!(parse(false), parse(true), "{site:?}: {input:?}");
                    cases += 1;
                }
            }
        }
    }
    assert_eq!(cases, 7_680);
}
