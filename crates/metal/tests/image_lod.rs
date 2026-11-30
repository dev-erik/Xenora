// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(all(target_arch = "aarch64", target_os = "macos", feature = "gpu-tests"))]
use xenora_metal::NativeCompute;
use xenora_shader::{Architecture::Gfx1030, ImageLodClamp, ImageLodConfig, compile_image_lod};
fn bytes(w: &[u32]) -> Vec<u8> {
    w.iter().flat_map(|x| x.to_le_bytes()).collect()
}
fn gpu() -> NativeCompute {
    for key in [
        "MTL_DEBUG_LAYER",
        "MTL_SHADER_VALIDATION",
        "MTL_SHADER_VALIDATION_REPORT_TO_STDERR",
        "MTL_SHADER_VALIDATION_ABORT_ON_FAULT",
    ] {
        assert_eq!(std::env::var(key).as_deref(), Ok("1"));
    }
    NativeCompute::new().unwrap()
}
fn run(gpu: &NativeCompute, words: &[u32], config: ImageLodConfig, known: [u32; 4], index: usize) {
    let code = bytes(words);
    let program = compile_image_lod(Gfx1030, &code, config).unwrap();
    // Nonconstant original mip contents; no CPU LOD answers enter the native inputs.
    let texture: Vec<u32> = (0..5461).map(|i| ((i % 97 + 1) as f32).to_bits()).collect();
    let expected = xenora_ref::image_lod::execute(
        &code,
        i32::from(config.exponent),
        config.clamp.bounds().map(u32::from),
        config.readback,
    )
    .unwrap();
    assert_eq!(expected, known);
    let actual = gpu.run_compiled_image_lod(&program, &texture).unwrap();
    assert_eq!(actual.len(), 256);
    for (pixel, got) in actual.iter().enumerate() {
        assert_eq!(*got, expected, "draw{index} pixel{pixel}");
    }
    println!("LOD draw{index}: 256 full raw readbacks exact");
}
#[test]
#[ignore = "requires exclusive native GPU and all four Metal validation flags"]
fn exact_domain_aliases_moves_and_full_pixel_reference() {
    let gpu = gpu();
    assert_eq!(
        bytes(&[0xf1800308, 0x00401002, 0xbf8c3f70, 0xbf810000]),
        include_bytes!("../../../fixtures/rdna2/image-lod.bin")
    );
    let mut count = 0;
    for clamp in [
        ImageLodClamp::ZeroToSix,
        ImageLodClamp::ZeroToTwo,
        ImageLodClamp::OneToThree,
    ] {
        for exponent in -2..=4 {
            let [low, high] = clamp.bounds();
            let raw = (exponent as f32).to_bits();
            let clamped =
                (i32::from(exponent).clamp(i32::from(low), i32::from(high)) as f32).to_bits();
            count += 1;
            run(
                &gpu,
                &[0xf1800308, 0x00401002, 0xbf8c3f70, 0xbf810000],
                ImageLodConfig {
                    exponent,
                    clamp,
                    readback: [16, 17, 17, 16],
                },
                [clamped, raw, raw, clamped],
                count,
            );
        }
    }
    for dst in [2u32, 3, 16, 253, 254] {
        count += 1;
        run(
            &gpu,
            &[0xf1800308, 0x00400002 | (dst << 8), 0xbc7d0000, 0xbf810000],
            ImageLodConfig {
                exponent: -2,
                clamp: ImageLodClamp::OneToThree,
                readback: [dst as u8, (dst + 1) as u8, dst as u8, (dst + 1) as u8],
            },
            [
                1f32.to_bits(),
                (-2f32).to_bits(),
                1f32.to_bits(),
                (-2f32).to_bits(),
            ],
            count,
        );
    }
    // Coordinate copies to the upper pair; query replaces them only after capture.
    // Pre-query NaN/raw sentinels must survive the query and post-query result reversal.
    count += 1;
    run(
        &gpu,
        &[
            0x7e2c02ff, 0x7fc12345, 0x7e2e02ff, 0xdeadbeef, 0x7ffc0302, 0x7ffe0303, 0xf1800308,
            0x0040fefe, 0xbf8c3f70, 0x7e2803ff, 0x7e2a03fe, 0xbf810000,
        ],
        ImageLodConfig {
            exponent: 4,
            clamp: ImageLodClamp::ZeroToTwo,
            readback: [20, 21, 22, 23],
        },
        [4f32.to_bits(), 2f32.to_bits(), 0x7fc12345, 0xdeadbeef],
        count,
    );
    assert_eq!(count, 27);
    println!(
        "PASS {count} draws / {} pixels / {} raw words",
        count * 256,
        count * 1024
    );
}
#[test]
#[ignore = "requires native Metal device; invalid bindings submit no draw"]
fn invalid_texture_sizes_fail_before_draw() {
    let gpu = gpu();
    let p = compile_image_lod(
        Gfx1030,
        &bytes(&[0xf1800308, 0x00401002, 0xbf8c3f70, 0xbf810000]),
        ImageLodConfig {
            exponent: 0,
            clamp: ImageLodClamp::ZeroToSix,
            readback: [16, 17, 16, 17],
        },
    )
    .unwrap();
    for n in [0, 5460, 5462] {
        assert!(
            gpu.run_compiled_image_lod(&p, &vec![0; n])
                .unwrap_err()
                .to_string()
                .contains("LOD texture")
        );
    }
}
