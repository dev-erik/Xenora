// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(all(target_arch = "aarch64", target_os = "macos", feature = "gpu-tests"))]
use xenora_shader::Architecture::Gfx1030;
#[path = "../../ref/tests/support/memory_batch6.rs"]
mod cases;
#[test]
#[ignore = "requires native Metal"]
fn native_sixth_fifty_memory_forms() {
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
    assert_eq!(count, 592);
    println!("sixth memory batch: {count} native dispatches");
}

#[test]
#[ignore = "requires native Metal"]
fn wide_stride_known_answer_and_launch_bounds() {
    for key in [
        "MTL_DEBUG_LAYER",
        "MTL_SHADER_VALIDATION",
        "MTL_SHADER_VALIDATION_REPORT_TO_STDERR",
        "MTL_SHADER_VALIDATION_ABORT_ON_FAULT",
    ] {
        assert_eq!(std::env::var(key).as_deref(), Ok("1"));
    }
    let code = cases::words_bytes(&[
        0xd9e00100,
        0x03000002,
        cases::LGKM,
        0xdb7c0020,
        0x00000302,
        cases::LGKM,
        cases::END,
    ]);
    let shader = xenora_shader::compile(Gfx1030, &code).unwrap();
    assert_eq!(shader.memory_frame_words(), 264);
    for count in [0, 263, 265, 264 * 128 + 264] {
        assert!(shader.validate_launch(count).is_err());
    }
    assert!(shader.validate_launch(264 * 128).is_ok());
    let input: Vec<u32> = (0..264).map(|i| 0x87654321u32.wrapping_add(i)).collect();
    let mut expected = input.clone();
    expected[8..12].copy_from_slice(&[input[0], input[1], input[128], input[129]]);
    let gpu = xenora_metal::NativeCompute::new().unwrap();
    assert_eq!(gpu.run_compiled_words(&shader, &input).unwrap(), expected);
    let full = xenora_shader::compile_with_wave_config(
        Gfx1030,
        &code,
        xenora_shader::WaveConfig {
            size: xenora_shader::WaveSize::Wave64,
            launch: xenora_shader::WaveLaunch::FullWavesRequired,
        },
    )
    .unwrap();
    let input: Vec<u32> = (0..264 * 128).map(|i| 0x76543210 + i as u32).collect();
    let mut expected = input.clone();
    for (source, dest) in input
        .as_chunks::<264>()
        .0
        .iter()
        .zip(expected.as_chunks_mut::<264>().0.iter_mut())
    {
        dest[8..12].copy_from_slice(&[source[0], source[1], source[128], source[129]]);
    }
    assert_eq!(gpu.run_compiled_words(&full, &input).unwrap(), expected);
    // The larger cap belongs solely to validated compiled local frames.
    assert!(
        gpu.run_words(&shader.msl, xenora_shader::ENTRY_POINT, &vec![0; 4097])
            .is_err()
    );
}
#[test]
#[ignore = "requires native Metal"]
fn scalar_values_are_uniform_within_each_wave() {
    for key in [
        "MTL_DEBUG_LAYER",
        "MTL_SHADER_VALIDATION",
        "MTL_SHADER_VALIDATION_REPORT_TO_STDERR",
        "MTL_SHADER_VALIDATION_ABORT_ON_FAULT",
    ] {
        assert_eq!(std::env::var(key).as_deref(), Ok("1"));
    }
    let code = cases::words_bytes(&[
        0xf4000100,
        0xfa000000,
        cases::LGKM,
        0x7e060204,
        0xdc708000,
        0x007d0300,
        cases::VS,
        cases::END,
    ]);
    let shader = xenora_shader::compile_with_wave_config(
        Gfx1030,
        &code,
        xenora_shader::WaveConfig {
            size: xenora_shader::WaveSize::Wave32,
            launch: xenora_shader::WaveLaunch::FullWavesRequired,
        },
    )
    .unwrap();
    let input: Vec<u32> = (0..64 * 24).map(|i| 0x12345678 + i as u32).collect();
    let mut expected = input.clone();
    for lane in 0..64 {
        expected[lane * 24] = input[(lane / 32) * 32 * 24];
    }
    assert_eq!(
        xenora_metal::NativeCompute::new()
            .unwrap()
            .run_compiled_words(&shader, &input)
            .unwrap(),
        expected
    );
}
