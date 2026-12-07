use super::LIBRARY;

fn viewport_yir(main: &str) -> String {
    let source = format!("{}\n{main}\n}}", &LIBRARY[..LIBRARY.rfind('}').unwrap()]).replacen(
        "mod cpu PixelMagicPixels",
        "mod cpu Main",
        1,
    );
    nuisc::render::render_yir(&nuisc::pipeline::compile_source(&source).unwrap().yir)
}

#[test]
fn compact_source_samples_across_rows_at_the_compact_stride() {
    let yir = viewport_yir(
        "fn main() -> i64 {
            let pixels: ref Buffer = alloc_buffer(768, 7);
            let filled: bool = fill_saved_ppm_viewport(pixels, 1);
            if !filled { return 1; }
            print(pixels[0]); print(pixels[31]); print(pixels[32]); print(pixels[767]);
            let flipped: bool = fill_saved_ppm_preview(pixels, 1, 0, 0, true);
            if !flipped { return 1; }
            print(pixels[0]); print(pixels[31]); print(pixels[32]); print(pixels[767]);
            free(pixels); return 0;
        }",
    );
    let mut ppm = b"P6\n80 60\n255\n".to_vec();
    for y in 0..60 {
        for x in 0..80 {
            ppm.extend_from_slice(&[x, y, 31]);
        }
    }
    let trace = yir_core::session_input_bytes::scoped(Some(ppm.into_boxed_slice()), || {
        yir_runtime_host::execute_module_source_with_registry(&yir, &yir_verify::default_registry())
    })
    .unwrap()
    .unwrap();
    let pixels: Vec<u32> = trace
        .events
        .iter()
        .filter(|e| e.contains("cpu.print "))
        .map(|e| e.split_whitespace().last().unwrap().parse().unwrap())
        .collect();
    let expected = [
        (0, 0),
        (77, 0),
        (0, 2),
        (77, 57),
        (77, 0),
        (0, 0),
        (77, 2),
        (0, 57),
    ]
    .map(|(x, y)| u32::from_le_bytes([x, y, 31, 255]));
    assert_eq!(pixels, expected);
}

#[test]
fn compact_source_requires_an_exact_header_and_extent_before_sampling() {
    let main = "fn main() -> i64 {
        let w: i64 = saved_ppm_width();
        print(w);
        let pixels: ref Buffer = alloc_buffer(768, 7);
        let zoom: i64 = if w == 0 { 1 } else { 2 };
        let sampled: bool = fill_saved_ppm_region(pixels, zoom, 0, 0);
        if sampled { return 1; }
        let shifted: bool = fill_saved_ppm_region(pixels, 1, 1, 0);
        if shifted { return 1; }
        print(pixels[767]); free(pixels); return 0;
    }";
    let yir = viewport_yir(main);
    let registry = yir_verify::default_registry();
    for (header, payload_len, width) in [
        ("P6\n80 60\n255\n", 14400, 80),
        ("P3\n80 60\n255\n", 14400, 0),
        ("P6\n81 60\n255\n", 14400, 0),
        ("P6\n80 61\n255\n", 14400, 0),
        ("P6\n80\t60\n255\n", 14400, 0),
        ("P6\n80 60\n254\n", 14400, 0),
        ("P6\n80 60\n255 ", 14400, 0),
        ("P6\n80 60\n255\n", 14399, 0),
        ("P6\n80 60\n255\n", 14401, 0),
        ("P6\n80 60\n255\n", 57600, 0),
        ("P6\n160 120\n255\n", 14400, 0),
    ] {
        let mut ppm = header.as_bytes().to_vec();
        ppm.resize(ppm.len() + payload_len, 128);
        let trace = yir_core::session_input_bytes::scoped(Some(ppm.into_boxed_slice()), || {
            yir_runtime_host::execute_module_source_with_registry(&yir, &registry)
        })
        .unwrap()
        .unwrap();
        let printed: Vec<_> = trace
            .events
            .iter()
            .filter(|e| e.contains("cpu.print "))
            .map(|e| e.split_whitespace().last().unwrap())
            .collect();
        let expected = width.to_string();
        assert_eq!(
            printed,
            [expected.as_str(), "7"],
            "{header:?}/{payload_len}"
        );
        assert!(!trace
            .lane_steps
            .values()
            .flatten()
            .any(|s| s.starts_with("cpu.store_at ")));
    }
}

#[test]
fn invalid_ppm_regions_do_not_write_any_texels() {
    let mut main = String::from(
        "fn main() -> i64 { let pixels: ref Buffer = alloc_buffer(768, 7); \
         if !valid_saved_ppm() { return 1; }\n",
    );
    for (i, (zoom, x, y)) in [
        ("1", "1", "0"),
        ("1", "0", "1"),
        ("2", "0 - 1", "0"),
        ("2", "0", "0 - 1"),
        ("2", "81", "60"),
        ("2", "80", "61"),
        ("2", "9223372036854775807", "0"),
        ("0", "0", "0"),
        ("3", "0", "0"),
    ]
    .iter()
    .enumerate()
    {
        main.push_str(&format!(
            "let ok{i}: bool = fill_saved_ppm_region(pixels, {zoom}, {x}, {y}); \
             if ok{i} {{ return 1; }}\n"
        ));
    }
    main.push_str("print(pixels[767]); free(pixels); return 0; }");
    let yir = viewport_yir(&main);
    let mut ppm = b"P6\n160 120\n255\n".to_vec();
    ppm.resize(ppm.len() + 160 * 120 * 3, 128);
    let trace = yir_core::session_input_bytes::scoped(Some(ppm.into_boxed_slice()), || {
        yir_runtime_host::execute_module_source_with_registry(&yir, &yir_verify::default_registry())
    })
    .unwrap()
    .unwrap();
    assert!(trace
        .events
        .iter()
        .any(|e| e.contains("cpu.print ") && e.ends_with(" 7")));
    assert!(!trace
        .lane_steps
        .values()
        .flatten()
        .any(|s| s.starts_with("cpu.store_at ")));
}
