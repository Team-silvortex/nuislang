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
fn crop_size_encodes_canonical_p6_prefix_or_an_empty_descriptor() {
    let yir = viewport_yir(
        "fn main() -> i64 {
            let w: i64 = session_input_byte(0) + 256 * session_input_byte(1) + 65536 * session_input_byte(2);
            let h: i64 = session_input_byte(3) + 256 * session_input_byte(4) + 65536 * session_input_byte(5);
            let s: CropSize = crop_size(w, h);
            print(s.width); print(s.height); print(s.prefix_lo); print(s.prefix_hi); print(s.prefix_len);
            return 0;
        }",
    );
    let registry = yir_verify::default_registry();
    for (w, h, valid) in [
        (1_u32, 1_u32, true),
        (9, 10, true),
        (37, 109, true),
        (80, 60, true),
        (1, 100003, true),
        (100003, 1, true),
        (349520, 1, true),
        (349521, 1, false),
        (1000, 1000, false),
        (0, 1, false),
    ] {
        let bytes = [&w.to_le_bytes()[..3], &h.to_le_bytes()[..3]].concat();
        let trace = yir_core::session_input_bytes::scoped(Some(bytes.into_boxed_slice()), || {
            yir_runtime_host::execute_module_source_with_registry(&yir, &registry)
        })
        .unwrap()
        .unwrap();
        let printed: Vec<i64> = trace
            .events
            .iter()
            .filter(|e| e.contains("cpu.print "))
            .map(|e| e.split_whitespace().last().unwrap().parse().unwrap())
            .collect();
        let mut expected = [0; 5];
        if valid {
            let header = format!("P6\n{w} {h}\n255\n");
            let mut packed = [0; 16];
            packed[..header.len()].copy_from_slice(header.as_bytes());
            expected = [
                i64::from(w),
                i64::from(h),
                i64::from_le_bytes(packed[..8].try_into().unwrap()),
                i64::from_le_bytes(packed[8..].try_into().unwrap()),
                header.len() as i64,
            ];
        }
        assert_eq!(printed, expected, "{w}x{h}");
    }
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
        ("P6\n0 60\n255\n", 0, 0),
        ("P6\n80 0\n255\n", 0, 0),
        ("P6\n080 60\n255\n", 14400, 0),
        ("P6\n80 060\n255\n", 14400, 0),
        ("P6\n-2 60\n255\n", 360, 0),
        ("P6\n1000000 1\n255\n", 3, 0),
        ("P6\n999999 999999\n255\n", 3, 0),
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
fn header_accepts_one_to_six_digits_without_consuming_raster_whitespace() {
    let yir = viewport_yir(
        "fn main() -> i64 {
            let h: PpmHeader = saved_ppm_header();
            print(h.width); print(h.height); print(h.offset);
            print(session_input_byte(h.offset)); return 0;
        }",
    );
    let registry = yir_verify::default_registry();
    for (width, height) in [(1, 1), (1009, 11), (1, 100003)] {
        let mut bytes = format!("P6\n{width} {height}\n255\n").into_bytes();
        let offset = bytes.len();
        bytes.resize(offset + 3 * width * height, b'\n');
        let trace = yir_core::session_input_bytes::scoped(Some(bytes.into_boxed_slice()), || {
            yir_runtime_host::execute_module_source_with_registry(&yir, &registry)
        })
        .unwrap()
        .unwrap();
        let printed: Vec<usize> = trace
            .events
            .iter()
            .filter(|e| e.contains("cpu.print "))
            .map(|e| e.split_whitespace().last().unwrap().parse().unwrap())
            .collect();
        assert_eq!(printed, [width, height, offset, 10]);
    }
}

#[test]
fn non_four_three_full_view_uses_independent_source_axes() {
    let yir = viewport_yir(
        "fn main() -> i64 {
            let pixels: ref Buffer = alloc_buffer(768, 0);
            let sampled: bool = fill_saved_ppm_viewport(pixels, 1);
            if !sampled { return 1; }
            print(pixels[0]); print(pixels[32]); print(pixels[767]);
            free(pixels); return 0;
        }",
    );
    let mut landscape = b"P6\n197 93\n255\n".to_vec();
    let mut portrait = b"P6\n93 197\n255\n".to_vec();
    for y in 0..93 {
        for x in 0..197 {
            landscape.extend_from_slice(&[x, y, 10]);
            portrait.extend_from_slice(&[x, y, 10]);
        }
    }
    let registry = yir_verify::default_registry();
    let check = |expected: [(u8, u8); 3]| {
        let trace = yir_runtime_host::execute_module_source_with_registry(&yir, &registry).unwrap();
        let words: Vec<u32> = trace
            .events
            .iter()
            .filter(|e| e.contains("cpu.print "))
            .map(|e| e.split_whitespace().last().unwrap().parse().unwrap())
            .collect();
        assert_eq!(
            words,
            expected.map(|(r, g)| u32::from_le_bytes([r, g, 10, 255]))
        );
    };
    yir_core::session_input_bytes::scoped(Some(landscape.into_boxed_slice()), || {
        check([(0, 0), (0, 3), (190, 89)]);
        // With 93 pixels per row, texels 32 and 767 read raster indices 744 and 17574.
        let expected = [(0, 0), (153, 3), (41, 89)];
        yir_core::session_input_bytes::try_replacement::<String>(
            portrait.into_boxed_slice(),
            || {
                check(expected);
                Ok(true)
            },
        )
        .unwrap();
        check(expected);
    })
    .unwrap();
}

#[test]
fn preview_grid_samples_a_shifted_crop_and_reverses_only_sampled_columns() {
    let yir = viewport_yir(
        "fn main() -> i64 {
            let pixels: ref Buffer = alloc_buffer(6, 7);
            let size: CropSize = crop_size(7, 4);
            let normal: bool = fill_preview_grid(pixels, 2, 1, 2, size, false, 3, 2);
            if !normal { return 1; }
            print(pixels[0]); print(pixels[1]); print(pixels[2]);
            print(pixels[3]); print(pixels[4]); print(pixels[5]);
            let mirror: bool = fill_preview_grid(pixels, 2, 1, 2, size, true, 3, 2);
            if !mirror { return 1; }
            print(pixels[0]); print(pixels[1]); print(pixels[2]);
            print(pixels[3]); print(pixels[4]); print(pixels[5]);
            free(pixels); return 0;
        }",
    );
    let mut ppm = b"P6\n9 7\n255\n".to_vec();
    for y in 0..7 {
        for x in 0..9 {
            ppm.extend_from_slice(&[x, y, 31]);
        }
    }
    let trace = yir_core::session_input_bytes::scoped(Some(ppm.into_boxed_slice()), || {
        yir_runtime_host::execute_module_source_with_registry(&yir, &yir_verify::default_registry())
    })
    .unwrap()
    .unwrap();
    let printed: Vec<u32> = trace
        .events
        .iter()
        .filter(|e| e.contains("cpu.print "))
        .map(|e| e.split_whitespace().last().unwrap().parse().unwrap())
        .collect();
    let expected = [
        (1, 2),
        (3, 2),
        (5, 2),
        (1, 4),
        (3, 4),
        (5, 4),
        (5, 2),
        (3, 2),
        (1, 2),
        (5, 4),
        (3, 4),
        (1, 4),
    ]
    .map(|(x, y)| u32::from_le_bytes([x, y, 31, 255]));
    assert_eq!(printed, expected);
}

#[test]
fn invalid_preview_grids_leave_the_destination_untouched() {
    let mut main = String::from(
        "fn main() -> i64 { let pixels: ref Buffer = alloc_buffer(6, 7);
         let size: CropSize = default_crop();\n",
    );
    for (i, (w, h)) in [
        ("0", "6"),
        ("6", "0"),
        ("0 - 2", "0 - 3"),
        ("3", "1"),
        ("3", "3"),
        ("9223372036854775807", "2"),
        ("2", "9223372036854775807"),
    ]
    .iter()
    .enumerate()
    {
        main.push_str(&format!(
            "let ok{i}: bool = fill_preview_grid(pixels, 1, 0, 0, size, false, {w}, {h});
             if ok{i} {{ return 1; }}\n"
        ));
    }
    main.push_str("print(pixels[5]); free(pixels); return 0; }");
    let yir = viewport_yir(&main);
    let ppm = b"P6\n1 1\n255\nrgb";
    let trace =
        yir_core::session_input_bytes::scoped(Some(ppm.to_vec().into_boxed_slice()), || {
            yir_runtime_host::execute_module_source_with_registry(
                &yir,
                &yir_verify::default_registry(),
            )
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
