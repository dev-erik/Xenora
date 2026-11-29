// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(all(target_arch = "aarch64", target_os = "macos", feature = "gpu-tests"))]
use xenora_shader::Architecture::Gfx1030;
#[path = "../../ref/tests/support/memory_batch8.rs"]
mod cases;
#[test]
#[ignore = "requires native Metal"]
fn native_eighth_fifty_memory_forms() {
    for key in [
        "MTL_DEBUG_LAYER",
        "MTL_SHADER_VALIDATION",
        "MTL_SHADER_VALIDATION_REPORT_TO_STDERR",
        "MTL_SHADER_VALIDATION_ABORT_ON_FAULT",
    ] {
        assert_eq!(std::env::var(key).as_deref(), Ok("1"));
    }
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    let mut count = 0;
    for lanes in [1, 13, 32, 64] {
        for c in cases::matrix(lanes)
            .into_iter()
            .chain(cases::interaction_cases(lanes))
        {
            let config = xenora_shader::WaveConfig {
                size: if lanes == 64 {
                    xenora_shader::WaveSize::Wave64
                } else {
                    xenora_shader::WaveSize::Wave32
                },
                launch: if lanes >= 32 {
                    xenora_shader::WaveLaunch::FullWavesRequired
                } else {
                    xenora_shader::WaveLaunch::PartialAllowed
                },
            };
            let shader = xenora_shader::compile_with_wave_config(Gfx1030, &c.code, config)
                .unwrap_or_else(|e| panic!("{}: {e}", c.label));
            assert_eq!(
                gpu.run_compiled_words(&shader, &c.input)
                    .unwrap_or_else(|e| panic!("{}: {e}", c.label)),
                c.expected,
                "{}",
                c.label
            );
            count += 1;
        }
    }
    assert_eq!(count, 5684);
    println!("eighth memory batch: {count} native dispatches");
}

#[test]
#[ignore = "requires native Metal"]
fn exceptional_float_inputs_reject_before_gpu_work() {
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    for c in cases::input_negative_cases() {
        let shader =
            xenora_shader::compile(Gfx1030, &c.code).unwrap_or_else(|e| panic!("{}: {e}", c.label));
        let error = gpu.run_compiled_words(&shader, &c.input).unwrap_err();
        assert!(
            error.to_string().contains("sampling requires"),
            "{}: {error}",
            c.label
        );
    }
}

#[test]
#[ignore = "requires native Metal"]
fn fixed_point_sample_and_depth_comparison_answers() {
    for key in [
        "MTL_DEBUG_LAYER",
        "MTL_SHADER_VALIDATION",
        "MTL_SHADER_VALIDATION_REPORT_TO_STDERR",
        "MTL_SHADER_VALIDATION_ABORT_ON_FAULT",
    ] {
        assert_eq!(std::env::var(key).as_deref(), Ok("1"));
    }
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    for compare in [false, true] {
        let mut words = Vec::new();
        let mut mov = |dst: u32, bits: u32| {
            words.extend([0x7e0002ff | dst << 17, bits]);
        };
        if compare {
            mov(2, 1.5f32.to_bits());
        }
        mov(if compare { 3 } else { 2 }, (15.0f32 / 32.0).to_bits());
        mov(20, 0);
        mov(21, 0);
        words.extend([
            0xf0000100 | (if compare { 40 } else { 32 }) << 18,
            0x00802002,
            0xbf8c3f70,
            0xf0240100,
            0x00022014,
            0xbbfd0000,
            0xbf810000,
        ]);
        let code: Vec<u8> = words.into_iter().flat_map(u32::to_le_bytes).collect();
        let mut input: Vec<u32> = (1..=16).map(|x| (x as f32).to_bits()).collect();
        input.extend([0xdeadbeef; 8]);
        let mut expected = input.clone();
        expected[16] = if compare {
            1.0f32.to_bits()
        } else {
            8.0f32.to_bits()
        };
        let shader = xenora_shader::compile(Gfx1030, &code).unwrap();
        assert_eq!(gpu.run_compiled_words(&shader, &input).unwrap(), expected);
    }
}
