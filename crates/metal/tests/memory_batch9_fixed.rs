// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(all(target_arch = "aarch64", target_os = "macos", feature = "gpu-tests"))]
//! Independent fixed answers for the synthetic 4x4 gather contract.
//! Microsoft gather4 (sm5): (-,+), (+,+), (+,-), (-,-).
//! RDNA2 hardware correspondence remains an inference, documented in shader-memory.md.
use xenora_shader::Architecture::Gfx1030;

#[test]
#[ignore = "requires native Metal"]
fn four_distinct_gather_results_and_comparison_order() {
    for key in [
        "MTL_DEBUG_LAYER",
        "MTL_SHADER_VALIDATION",
        "MTL_SHADER_VALIDATION_REPORT_TO_STDERR",
        "MTL_SHADER_VALIDATION_ABORT_ON_FAULT",
    ] {
        assert_eq!(std::env::var(key).as_deref(), Ok("1"));
    }
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    for (opcode, args, expected) in [
        (
            64u32,
            vec![0.5f32.to_bits(), 0.5f32.to_bits()],
            [10.0f32, 11.0, 7.0, 6.0],
        ),
        (
            72,
            vec![10.5f32.to_bits(), 0.5f32.to_bits(), 0.5f32.to_bits()],
            [0.0, 1.0, 0.0, 0.0],
        ),
        (
            80,
            vec![0x3f01, 0.5f32.to_bits(), 0.5f32.to_bits()],
            [7.0, 8.0, 4.0, 3.0],
        ),
        (
            88,
            vec![0x3f01, 7.5f32.to_bits(), 0.5f32.to_bits(), 0.5f32.to_bits()],
            [0.0, 1.0, 0.0, 0.0],
        ),
    ] {
        let mut words = Vec::<u32>::new();
        for (n, value) in args.into_iter().enumerate() {
            words.extend([0x7e0002ff | (8 + n as u32) << 17, value]);
        }
        words.extend([0xf0000108 | opcode << 18, 0x00802008, 0xbf8c3f70]);
        for cell in 0..4 {
            words.extend([
                0x7e0002ff | 20 << 17,
                cell,
                0x7e0002ff | 21 << 17,
                0,
                0xf0241100,
                20 | (32 + cell) << 8 | 2 << 16,
                0xbbfd0000,
            ]);
        }
        words.push(0xbf810000);
        let code: Vec<u8> = words.into_iter().flat_map(u32::to_le_bytes).collect();
        let shader = xenora_shader::compile(Gfx1030, &code).unwrap();
        let mut input: Vec<u32> = (1..=16).map(|n| (n as f32).to_bits()).collect();
        input.extend([0xa5a5a5a5; 8]);
        let mut answer = input.clone();
        answer[16..20].copy_from_slice(&expected.map(f32::to_bits));
        assert_eq!(
            gpu.run_compiled_words(&shader, &input).unwrap(),
            answer,
            "opcode {opcode}"
        );
    }
    println!("four independent fixed-answer gather dispatches passed");
}

#[test]
#[ignore = "requires native Metal"]
fn addtid_read_write_preserves_frames_across_guest_wave_boundaries() {
    for key in [
        "MTL_DEBUG_LAYER",
        "MTL_SHADER_VALIDATION",
        "MTL_SHADER_VALIDATION_REPORT_TO_STDERR",
        "MTL_SHADER_VALIDATION_ABORT_ON_FAULT",
    ] {
        assert_eq!(std::env::var(key).as_deref(), Ok("1"));
    }
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    // LLVM gfx1030 cross-check: read v8 at offset0, write v8 at offset256.
    let words = [
        0xdac40000u32,
        0x08000000,
        0xbd7d0000,
        0xdac00100,
        0x00000800,
        0xbd7d0000,
        0xbf810000,
    ];
    let code: Vec<u8> = words.into_iter().flat_map(u32::to_le_bytes).collect();
    for (wave, size) in [
        (32, xenora_shader::WaveSize::Wave32),
        (64, xenora_shader::WaveSize::Wave64),
    ] {
        let input: Vec<u32> = (0..128 * 264).map(|i| 0xa0000000 | i as u32).collect();
        let mut answer = input.clone();
        for lane in 0..128 {
            let tid = lane % wave;
            answer[lane * 264 + 64 + tid] = input[lane * 264 + tid];
        }
        let shader = xenora_shader::compile_with_wave_config(
            Gfx1030,
            &code,
            xenora_shader::WaveConfig {
                size,
                launch: xenora_shader::WaveLaunch::FullWavesRequired,
            },
        )
        .unwrap();
        assert_eq!(
            gpu.run_compiled_words(&shader, &input).unwrap(),
            answer,
            "wave{wave}"
        );
    }
}

#[test]
#[ignore = "requires native Metal"]
fn floating_image_atomics_compare_signed_values_and_return_original_texel() {
    for key in [
        "MTL_DEBUG_LAYER",
        "MTL_SHADER_VALIDATION",
        "MTL_SHADER_VALIDATION_REPORT_TO_STDERR",
        "MTL_SHADER_VALIDATION_ABORT_ON_FAULT",
    ] {
        assert_eq!(std::env::var(key).as_deref(), Ok("1"));
    }
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    for (op, source, comparison, updated) in [
        (29u32, 2.0f32, -3.0f32, 2.0f32),
        (29, 2.0, -4.0, -3.0),
        (30, -5.0, -1.0, -5.0),
        (31, -1.0, -1.0, -1.0),
    ] {
        let words = [
            0x7e0602ffu32,
            0, // v3 mip0
            0x7e0802ff,
            source.to_bits(),
            0x7e0a02ff,
            comparison.to_bits(),
            0xf0003000 | op << 18 | if op == 29 { 0x300 } else { 0x100 },
            0x00000402,
            0xbf8c3f70,
            0x7e0402ff,
            15, // v2 integer coordinate
            0xf0241100,
            0x00000402,
            0xbbfd0000,
            0xbf810000,
        ];
        let code: Vec<u8> = words.into_iter().flat_map(u32::to_le_bytes).collect();
        let mut input = vec![1.0f32.to_bits(); 24];
        input[0] = (-3.0f32).to_bits();
        let mut answer = input.clone();
        answer[0] = updated.to_bits();
        answer[15] = input[0];
        let shader = xenora_shader::compile(Gfx1030, &code).unwrap();
        assert_eq!(
            gpu.run_compiled_words(&shader, &input).unwrap(),
            answer,
            "op{op}"
        );
    }
}
