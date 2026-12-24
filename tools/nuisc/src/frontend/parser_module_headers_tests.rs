use super::*;
use crate::frontend::lexer::tokenize;

fn parser(source: &str) -> Parser {
    Parser::new(tokenize(source).unwrap())
}

fn docs(attributes: &[AstAttribute]) -> Vec<&str> {
    attributes
        .iter()
        .map(|attr| {
            assert_eq!(attr.name, "doc");
            match &attr.args[0].value {
                AstAttributeValue::String(text) => text.as_str(),
                _ => panic!("expected text"),
            }
        })
        .collect()
}

#[test]
fn header_preserves_import_order_docs_and_the_first_body_token() {
    let source = include_str!("../../../../scripts/bootstrap/fixtures/module_headers.ns");
    let mut p = parser(source);
    let header = p.parse_module_header().unwrap();
    assert_eq!(
        docs(&header.attributes),
        ["Before imports.", "After imports.", "After externs."]
    );
    assert_eq!(header.uses.len(), 2);
    assert_eq!(header.uses[0].domain, "data");
    assert_eq!(header.uses[0].unit, "FabricPlane");
    assert_eq!(header.uses[1].domain, "cpu");
    assert_eq!(header.uses[1].unit, "CpuWorker");
    assert_eq!(header.domain, "cffi");
    assert_eq!(header.unit, "Main");
    assert_eq!(header.externs.len(), 2);
    assert_eq!(header.externs[0].host_symbol.as_deref(), Some("argv.count"));
    assert_eq!(
        header.externs[1].host_symbol.as_deref(),
        Some("stdout.write")
    );
    assert!(header.extern_interfaces.is_empty());
    assert!(p.peek_doc_comment());
    let module = parser(source).parse_module().unwrap();
    assert_eq!(
        docs(&module.functions[0].attributes),
        ["Count through the preamble."]
    );
    assert_eq!(module.attributes, header.attributes);
    assert_eq!(module.uses, header.uses);
    assert_eq!(module.externs, header.externs);
}

#[test]
fn adjacent_headers_have_independent_imports_and_preambles() {
    let source = r#"
        /// A
        use mod use; /* between */ use mod use;
        extern interface In { fn read() -> i64; }
        /// B
        mod use mod { extern fn local() -> i64; }
        /// C
        use custom VeryLongDeviceName;
        /// D
        pub extern fn f() -> i64;
        extern fn g() -> i64;
        /// E
        mod custom AnotherUnit {}
        mod cpu Last {}
    "#;
    let mut p = parser(source);
    assert_eq!(
        p.parse_module().unwrap_err(),
        "unexpected trailing tokens after module"
    );
    assert!(p.peek_doc_comment());
    let rest = p.parse_modules().unwrap();
    let mut all = parser(source);
    let modules = all.parse_modules().unwrap();
    assert_eq!(modules.len(), 3);
    assert_eq!(rest, &modules[1..]);
    assert_eq!(all.cursor, all.tokens.len());
    let a = &modules[0];
    assert_eq!(docs(&a.attributes), ["A", "B"]);
    assert_eq!(a.uses.len(), 2);
    assert_eq!(a.uses[0], a.uses[1]);
    assert_eq!((&*a.domain, &*a.unit), ("use", "mod"));
    assert_eq!(a.extern_interfaces[0].name, "In");
    assert_eq!(a.externs[0].name, "local");
    let b = &modules[1];
    assert_eq!(docs(&b.attributes), ["C", "D", "E"]);
    assert_eq!(b.uses.len(), 1);
    assert_eq!(b.uses[0].unit, "VeryLongDeviceName");
    assert_eq!(b.externs[0].visibility, AstVisibility::Public);
    assert_eq!(b.externs[1].visibility, AstVisibility::Private);
    assert!(b.extern_interfaces.is_empty());
    let c = &modules[2];
    assert_eq!(c.unit, "Last");
    assert!(c.attributes.is_empty() && c.uses.is_empty());
    assert!(c.externs.is_empty() && c.extern_interfaces.is_empty());
    assert!(parser("").parse_modules().unwrap().is_empty());
}

#[test]
fn rejected_headers_consume_only_the_original_offending_token() {
    for (input, expected, rest) in [
        ("", "expected `mod`, found end of input", ""),
        ("use", "expected identifier, found end of input", ""),
        (
            "use false x;",
            "expected identifier, found identifier `false`",
            "x;",
        ),
        (
            "use cpu ; mod cpu M {}",
            "expected identifier, found symbol `;`",
            "mod cpu M {}",
        ),
        (
            "use cpu A mod cpu M {}",
            "expected `;`, found identifier `mod`",
            "cpu M {}",
        ),
        (
            "use cpu A; /// End.\n use cpu B;",
            "expected `mod`, found identifier `use`",
            "cpu B;",
        ),
        (
            "extern fn f() -> i64; use cpu A;",
            "expected `mod`, found identifier `use`",
            "cpu A;",
        ),
        (
            "extern fn f() -> i64; /// Not module docs.\n pub extern fn g() -> i64;",
            "module-level extern declarations currently only support `pub` before `extern`",
            "extern fn g() -> i64;",
        ),
        (
            "@doc(\"x\") mod cpu M {}",
            "expected `mod`, found symbol `@`",
            "doc(\"x\") mod cpu M {}",
        ),
        (
            "mod true Main {}",
            "expected identifier, found identifier `true`",
            "Main {}",
        ),
        (
            "mod cpu false {}",
            "expected identifier, found identifier `false`",
            "{}",
        ),
        ("mod cpu M", "expected `{`, found end of input", ""),
        (
            "mod cpu M } extra",
            "expected `{`, found symbol `}`",
            "extra",
        ),
    ] {
        let mut p = parser(&format!("skip {input}"));
        p.expect_word("skip").unwrap();
        assert_eq!(p.parse_module().unwrap_err(), expected, "{input:?}");
        assert_eq!(&p.tokens[p.cursor..], tokenize(rest).unwrap(), "{input:?}");
    }
}

#[test]
fn long_preambles_are_iterative_and_keep_source_order() {
    let mut source = "/// Start\n".repeat(2048);
    for i in 0..2048 {
        source.push_str(&format!("use cpu M{i};\n"));
    }
    source.push_str(&"/// Middle\n".repeat(2048));
    source.push_str("extern fn f() -> i64;\n");
    source.push_str(&"/// End\n".repeat(2048));
    source.push_str("mod cpu Last {}");
    let m = parser(&source).parse_module().unwrap();
    assert_eq!(m.attributes.len(), 6144);
    assert_eq!(m.uses.len(), 2048);
    for (i, item) in m.uses.iter().enumerate() {
        assert_eq!(item.unit, format!("M{i}"));
    }
    assert_eq!(m.externs.len(), 1);
    assert_eq!(m.unit, "Last");
}

#[cfg(nuis_token_hex_native)]
#[test]
fn candidate_headers_match_seed_ast_diagnostic_and_cursor() {
    let mut cases = 0;
    for leading in [
        "",
        "/// first\n",
        "/// one\n/// two\n",
        "/* skip */ /// \u{753b}\n",
    ] {
        for imports in [
            "",
            "use cpu A;",
            "use mod use; use LongDomain OtherUnit;",
            "use cpu A; /// after imports\n",
        ] {
            for preamble in [
                "",
                "pub extern fn f() -> i64;",
                "extern interface A { fn f() -> i64; } pub extern fn g() -> i64;",
                "extern \"c\" @host_symbol(\"argv.count\") fn count() -> i64; /// end\n",
                "extern fn f() -> i64; /// note\n pub extern fn g() -> i64;",
                "@doc(\"x\") pub extern fn h() -> i64;",
            ] {
                for tail in [
                    "",
                    "mod",
                    "mod cpu",
                    "mod cpu A",
                    "mod cpu A }",
                    "mod cpu A {}",
                    "mod use mod { fn f() {} }",
                    "mod cpu Name { /// body\n pub struct S {} }",
                    "/// note\n mod cpu A {} /// next\n use cpu A; mod cpu B {}",
                    "mod cpu A {} mod cpu true {}",
                    "mod false Name {}",
                    "mod cpu 1 {}",
                    "use",
                    "use true X;",
                    "use cpu ;",
                    "use cpu A mod cpu B {}",
                    "use cpu A; mod cpu B {}",
                    "using cpu A;",
                    "pub extern",
                    "pub pub extern fn f() -> i64;",
                ] {
                    let input = format!("{leading}{imports} {preamble} {tail}");
                    for multiple in [false, true] {
                        let prior = if multiple { "mod cpu Prior {}" } else { "" };
                        let tokens = tokenize(&format!("skip {prior} {input}")).unwrap();
                        let parse = |reference| {
                            let mut p = Parser::new(tokens.clone());
                            p.reference_control = reference;
                            p.reference_blocks = reference;
                            p.expect_word("skip").unwrap();
                            let result = if multiple {
                                p.parse_modules()
                            } else {
                                p.parse_module().map(|m| vec![m])
                            };
                            (
                                result,
                                p.cursor,
                                p.allow_struct_literals,
                                p.expression_depth,
                            )
                        };
                        assert_eq!(parse(false), parse(true), "{multiple}: {input:?}");
                        cases += 1;
                    }
                }
            }
        }
    }
    assert_eq!(cases, 3_840);
}
